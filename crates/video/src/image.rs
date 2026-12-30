//! Screenshots: the latest frame, scaled and encoded on the host.

use std::borrow::Cow;

use crate::frame_store::Frame;

#[derive(Debug, thiserror::Error)]
#[error("PNG encoding failed: {0}")]
pub struct EncodeError(String);

/// Source columns `[x0, x1)` that make output pixel `o` of `out` pixels over `src` pixels.
fn spans(src: usize, out: usize) -> Vec<(usize, usize)> {
    (0..out)
        .map(|o| {
            let a = o * src / out;
            (a, ((o + 1) * src).div_ceil(out).max(a + 1).min(src))
        })
        .collect()
}

/// Box-filters one plane from `sw` by `sh` down (or nearest up) to `ow` by `oh`.
fn resample(src: &[u8], sw: usize, sh: usize, ow: usize, oh: usize) -> Cow<'_, [u8]> {
    if (sw, sh) == (ow, oh) {
        return Cow::Borrowed(src);
    }
    let mut out = Vec::with_capacity(ow * oh);
    if (sw * 2, sh * 2) == (ow, oh) {
        for row in src.chunks_exact(sw) {
            let start = out.len();
            for &p in row {
                out.extend([p, p]);
            }
            out.extend_from_within(start..);
        }
        return Cow::Owned(out);
    }
    let columns = spans(sw, ow);
    let mut rows = vec![0u32; sw];
    for (y0, y1) in spans(sh, oh) {
        rows.fill(0);
        for row in y0..y1 {
            for (sum, &p) in rows.iter_mut().zip(&src[row * sw..(row + 1) * sw]) {
                *sum += u32::from(p);
            }
        }
        let height = y1 - y0;
        out.extend(columns.iter().map(|&(x0, x1)| {
            let sum: u32 = rows[x0..x1].iter().sum();
            (sum / (height * (x1 - x0)) as u32) as u8
        }));
    }
    Cow::Owned(out)
}

/// The size in pixels of a `width` by `height` image scaled by `scale`.
pub fn scaled_size(width: u32, height: u32, scale: f32) -> (u32, u32) {
    (
        ((width as f32 * scale).round() as u32).max(1),
        ((height as f32 * scale).round() as u32).max(1),
    )
}

fn fill_row(frame: &Frame, y: usize, w: usize, cw: usize, out: &mut [u8]) {
    let luma = &frame.y[y * w..(y + 1) * w];
    let chroma_row = (y / 2) * cw;
    let mut x = 0;
    while x + 1 < w {
        let ci = chroma_row + x / 2;
        let (d, e) = (i32::from(frame.u[ci]) - 128, i32::from(frame.v[ci]) - 128);
        let c0 = 298 * (i32::from(luma[x]) - 16);
        let c1 = 298 * (i32::from(luma[x + 1]) - 16);
        let o = x * 3;
        out[o] = ((c0 + 409 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 1] = ((c0 - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 2] = ((c0 + 516 * d + 128) >> 8).clamp(0, 255) as u8;
        out[o + 3] = ((c1 + 409 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 4] = ((c1 - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 5] = ((c1 + 516 * d + 128) >> 8).clamp(0, 255) as u8;
        x += 2;
    }
    if x < w {
        let ci = chroma_row + x / 2;
        let (d, e) = (i32::from(frame.u[ci]) - 128, i32::from(frame.v[ci]) - 128);
        let c = 298 * (i32::from(luma[x]) - 16);
        let o = x * 3;
        out[o] = ((c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 1] = ((c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
        out[o + 2] = ((c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
    }
}

/// PNG of `frame` at `scale` times its pixel size (BT.601 limited range, as the agent's encoder writes it).
pub fn encode_png(frame: &Frame, scale: f32) -> Result<Vec<u8>, EncodeError> {
    let frame = &*frame.upright();
    let (w, h) = (frame.width as usize, frame.height as usize);
    let (ow, oh) = scaled_size(frame.width, frame.height, scale);
    let (ow, oh) = (ow as usize, oh as usize);
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let mut png = Vec::with_capacity((ow * oh).clamp(1024, 16 << 20));
    let mut enc = png::Encoder::new(&mut png, ow as u32, oh as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_deflate_compression(png::DeflateCompression::FdeflateUltraFast);
    enc.set_filter(png::Filter::Paeth);
    let mut writer = enc.write_header().map_err(|e| EncodeError(e.to_string()))?;
    let mut stream = writer
        .stream_writer()
        .map_err(|e| EncodeError(e.to_string()))?;
    if (ow, oh) == (w, h) {
        let row_len = ow * 3;
        if ow * oh >= 2_000_000 {
            const CHUNK: usize = 32;
            let chunks = oh.div_ceil(CHUNK);
            let (full_tx, full_rx) = std::sync::mpsc::sync_channel::<(Vec<u8>, usize)>(1);
            let (empty_tx, empty_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(2);
            for _ in 0..2 {
                empty_tx
                    .send(vec![0u8; CHUNK * row_len])
                    .map_err(|_| EncodeError("the PNG row pipeline closed".into()))?;
            }
            let mut write_failed: Option<String> = None;
            let produced = std::thread::scope(|scope| {
                let producer = scope.spawn(move || -> Result<(), EncodeError> {
                    for start in (0..h).step_by(CHUNK) {
                        let rows = (h - start).min(CHUNK);
                        let Ok(mut buf) = empty_rx.recv() else {
                            return Ok(());
                        };
                        for r in 0..rows {
                            fill_row(
                                frame,
                                start + r,
                                w,
                                cw,
                                &mut buf[r * row_len..(r + 1) * row_len],
                            );
                        }
                        if full_tx.send((buf, rows)).is_err() {
                            return Ok(());
                        }
                    }
                    Ok(())
                });
                for _ in 0..chunks {
                    let Ok((buf, rows)) = full_rx.recv() else {
                        break;
                    };
                    if let Err(e) = std::io::Write::write_all(&mut stream, &buf[..rows * row_len]) {
                        write_failed = Some(e.to_string());
                        break;
                    }
                    let _ = empty_tx.send(buf);
                }
                drop(full_rx);
                drop(empty_tx);
                producer
                    .join()
                    .map_err(|_| EncodeError("the PNG row pipeline failed".into()))?
            });
            produced?;
            if let Some(e) = write_failed {
                return Err(EncodeError(e));
            }
        } else {
            let mut row = vec![0u8; row_len];
            for y in 0..h {
                fill_row(frame, y, w, cw, &mut row);
                std::io::Write::write_all(&mut stream, &row)
                    .map_err(|e| EncodeError(e.to_string()))?;
            }
        }
    } else {
        let mut row = vec![0u8; ow * 3];
        let y = resample(&frame.y, w, h, ow, oh);
        let u = resample(&frame.u, cw, ch, ow, oh);
        let v = resample(&frame.v, cw, ch, ow, oh);
        for oy in 0..oh {
            for ox in 0..ow {
                let i = oy * ow + ox;
                let c = 298 * (i32::from(y[i]) - 16);
                let (d, e) = (i32::from(u[i]) - 128, i32::from(v[i]) - 128);
                let o = ox * 3;
                row[o] = ((c + 409 * e + 128) >> 8).clamp(0, 255) as u8;
                row[o + 1] = ((c - 100 * d - 208 * e + 128) >> 8).clamp(0, 255) as u8;
                row[o + 2] = ((c + 516 * d + 128) >> 8).clamp(0, 255) as u8;
            }
            std::io::Write::write_all(&mut stream, &row).map_err(|e| EncodeError(e.to_string()))?;
        }
    }
    stream.finish().map_err(|e| EncodeError(e.to_string()))?;
    drop(writer);
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_filter_per_pixel(src: &[u8], sw: usize, sh: usize, ow: usize, oh: usize) -> Vec<u8> {
        let mut out = vec![0u8; ow * oh];
        for oy in 0..oh {
            let y0 = oy * sh / oh;
            let y1 = ((oy + 1) * sh).div_ceil(oh).max(y0 + 1).min(sh);
            for ox in 0..ow {
                let x0 = ox * sw / ow;
                let x1 = ((ox + 1) * sw).div_ceil(ow).max(x0 + 1).min(sw);
                let mut sum = 0u32;
                for row in y0..y1 {
                    sum += src[row * sw + x0..row * sw + x1]
                        .iter()
                        .map(|&p| u32::from(p))
                        .sum::<u32>();
                }
                out[oy * ow + ox] = (sum / ((y1 - y0) * (x1 - x0)) as u32) as u8;
            }
        }
        out
    }

    #[test]
    fn resample_matches_the_per_pixel_box_filter_down_and_up() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut noise = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 32) as u8
        };
        for (sw, sh, ow, oh) in [
            (1080, 2424, 411, 923),
            (541, 1212, 206, 462),
            (7, 5, 3, 2),
            (4, 4, 4, 4),
            (5, 3, 10, 6),
            (3, 3, 10, 9),
            (100, 1, 7, 1),
            (1, 100, 1, 7),
        ] {
            let src: Vec<u8> = (0..sw * sh).map(|_| noise()).collect();
            assert_eq!(
                resample(&src, sw, sh, ow, oh),
                box_filter_per_pixel(&src, sw, sh, ow, oh),
                "{sw}x{sh} to {ow}x{oh}"
            );
        }
    }
}
