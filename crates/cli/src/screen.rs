//! `android screen capture --annotate` / `screen resolve`: the same visual detection (`phonedriver-vision`), numbered
//! boxes, metadata and substitution the Android CLI uses.

use phonedriver_core::geometry::Size;
use phonedriver_vision::{
    DetectionConfig, DistanceMetric, FeatureAlgorithm, ImageView, PixelFormat,
};
use serde_json::{Value, json};

pub const DEFAULT_NAME: &str = "screenshot.png";
const ANNOTATION: [u8; 3] = [255, 0, 255];
const DIGIT_SCALE: usize = 4;
const LABEL_LIFT: i64 = 22;

pub struct DebugFile {
    pub name: &'static str,
    pub description: &'static str,
    pub png: Vec<u8>,
}

pub struct Annotated {
    pub png: Vec<u8>,
    pub debug: Vec<DebugFile>,
}

/// `android screen capture --annotate`'s tuning parameters (defaults of `AnnotateParams`).
#[derive(Debug, Clone, Copy)]
pub struct Params {
    pub canny_thresh_low: f32,
    pub canny_thresh_high: f32,
    pub min_shape_area_dp: f64,
    pub min_rectangularity: f64,
    pub min_circularity: f64,
    pub distance_metric: DistanceMetric,
    pub feature_algorithm: FeatureAlgorithm,
    pub cluster_threshold_dp: f64,
    pub parent_area_dp: f64,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            canny_thresh_low: 0.05,
            canny_thresh_high: 0.1,
            min_shape_area_dp: 10.0,
            min_rectangularity: 0.2,
            min_circularity: 0.2,
            distance_metric: DistanceMetric::MinEuclidean,
            feature_algorithm: FeatureAlgorithm::Fh,
            cluster_threshold_dp: 15.0,
            parent_area_dp: 1000.0,
        }
    }
}

impl Params {
    /// The tuning options a daemon request may carry, clamped and defaulted the way the Android CLI does.
    pub fn from_json(params: &Value) -> Params {
        let d = Params::default();
        let float = |key: &str, default: f32, low: f32, high: f32| -> f32 {
            params
                .get(key)
                .and_then(Value::as_f64)
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
                .map_or(default, |v| v.clamp(low, high))
        };
        let double = |key: &str, default: f64, low: f64| -> f64 {
            params
                .get(key)
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .map_or(default, |v| v.max(low))
        };
        let name = params
            .get("distance")
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase);
        let metrics = match name.as_deref() {
            Some("MIN_ANISOTROPIC") => DistanceMetric::MinAnisotropic,
            _ => d.distance_metric,
        };
        let algorithm = params
            .get("features")
            .and_then(Value::as_str)
            .map(str::to_ascii_uppercase);
        let features = match algorithm.as_deref() {
            Some("GREEDY") => FeatureAlgorithm::Greedy,
            _ => d.feature_algorithm,
        };
        Params {
            canny_thresh_low: float("edge_thresh_weak", d.canny_thresh_low, 0.0, 1.0),
            canny_thresh_high: float("edge_thresh_strong", d.canny_thresh_high, 0.0, 1.0),
            min_shape_area_dp: double("min_area", d.min_shape_area_dp, 0.0),
            min_rectangularity: double("min_rect", d.min_rectangularity, 0.0).min(1.0),
            min_circularity: double("min_round", d.min_circularity, 0.0).min(1.0),
            distance_metric: metrics,
            feature_algorithm: features,
            cluster_threshold_dp: double("threshold", d.cluster_threshold_dp, 0.0),
            parent_area_dp: double("min_nested_area", d.parent_area_dp, 0.0),
        }
    }
}

/// One labelled region, in image pixels; `r` and `b` are exclusive.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub label: u32,
    pub l: i64,
    pub t: i64,
    pub r: i64,
    pub b: i64,
}

const GLYPHS: [[&str; 5]; 10] = [
    ["xxx", "x x", "x x", "x x", "xxx"],
    [" x ", " x ", " x ", " x ", " x "],
    ["xxx", "  x", "xxx", "x  ", "xxx"],
    ["xxx", "  x", " xx", "  x", "xxx"],
    ["x x", "x x", "xxx", "  x", "  x"],
    ["xxx", "x  ", "xxx", "  x", "xxx"],
    ["xxx", "x  ", "xxx", "x x", "xxx"],
    ["xxx", "  x", " x ", " x ", " x "],
    ["xxx", "x x", "xxx", "x x", "xxx"],
    ["xxx", "x x", "xxx", "  x", "  x"],
];

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}

impl Canvas {
    fn put(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 3;
            self.rgb[i..i + 3].copy_from_slice(&c);
        }
    }

    fn draw_rect(&mut self, l: i64, t: i64, r: i64, b: i64, c: [u8; 3]) {
        for x in l..r {
            self.put(x, t, c);
            self.put(x, b - 1, c);
        }
        for y in t..b {
            self.put(l, y, c);
            self.put(r - 1, y, c);
        }
    }

    fn draw_digit(&mut self, x: i64, y: i64, digit: char, c: [u8; 3], scale: usize) {
        let Some(index) = digit.to_digit(10).map(|d| d as usize) else {
            return;
        };
        for (row, text) in GLYPHS[index].iter().enumerate() {
            for (col, px) in text.chars().enumerate() {
                if px != 'x' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let tx = x + (col * scale + dx) as i64;
                        let ty = y + (row * scale + dy) as i64;
                        self.put(tx, ty, c);
                    }
                }
            }
        }
    }

    fn draw_number(&mut self, x: i64, y: i64, number: u32, c: [u8; 3], scale: usize) {
        let step = (3 * scale + scale) as i64;
        for (i, digit) in number.to_string().chars().enumerate() {
            self.draw_digit(x + i as i64 * step, y, digit, c, scale);
        }
    }

    fn draw_line(&mut self, x1: i64, y1: i64, x2: i64, y2: i64, c: [u8; 3]) {
        let mut x = x1;
        let mut y = y1;
        let dx = (x2 - x1).abs();
        let dy = (y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx - dy;
        loop {
            self.put(x, y, c);
            if x == x2 && y == y2 {
                return;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x += sx;
            }
            if e2 < dx {
                err += dx;
                y += sy;
            }
        }
    }
}

fn decode(png: &[u8]) -> Result<Canvas, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("the PNG is too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err("only 8-bit PNGs can be annotated".into());
    }
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Indexed => return Err("indexed PNGs cannot be annotated".into()),
    };
    let (w, h) = (info.width as usize, info.height as usize);
    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in buf[..w * h * channels].chunks(channels) {
        match channels {
            1 | 2 => rgb.extend_from_slice(&[px[0]; 3]),
            _ => rgb.extend_from_slice(&px[..3]),
        }
    }
    Ok(Canvas { w, h, rgb })
}

/// RGBA with alpha 255, as the Android CLI's annotated PNG is written.
fn encode_rgba(w: usize, h: usize, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in rgb.chunks_exact(3) {
        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .and_then(|mut wr| wr.write_image_data(&rgba))
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn encode_rgb(w: usize, h: usize, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .and_then(|mut wr| wr.write_image_data(rgb))
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn feature_json(marks: &[Mark]) -> Value {
    Value::Array(
        marks
            .iter()
            .map(|m| {
                let w = m.r - m.l;
                let h = m.b - m.t;
                json!({
                    "label": m.label,
                    "bounds": {
                        "minX": m.l,
                        "minY": m.t,
                        "maxX": m.r,
                        "maxY": m.b,
                        "ll": {"x": m.l, "y": m.t},
                        "ur": {"x": m.r, "y": m.b},
                        "width": w,
                        "height": h,
                        "center": {"x": m.l + w / 2, "y": m.t + h / 2},
                    }
                })
            })
            .collect(),
    )
}

fn downscale(canvas: &Canvas, w: usize, h: usize) -> Canvas {
    if w == canvas.w && h == canvas.h {
        return Canvas {
            w,
            h,
            rgb: canvas.rgb.clone(),
        };
    }
    let span = |src: usize, out: usize| -> Vec<(usize, usize)> {
        (0..out)
            .map(|o| {
                let a = o * src / out;
                (a, ((o + 1) * src).div_ceil(out).max(a + 1).min(src))
            })
            .collect()
    };
    let columns = span(canvas.w, w);
    let rows = span(canvas.h, h);
    let mut rgb = Vec::with_capacity(w * h * 3);
    for (y0, y1) in rows {
        for &(x0, x1) in &columns {
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * canvas.w + x) * 3;
                    for (c, total) in sum.iter_mut().enumerate() {
                        *total += u32::from(canvas.rgb[i + c]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for total in sum {
                rgb.push((total / n) as u8);
            }
        }
    }
    Canvas { w, h, rgb }
}

fn scale_marks(marks: &[Mark], sx: f64, sy: f64) -> Vec<Mark> {
    marks
        .iter()
        .map(|m| Mark {
            label: m.label,
            l: (m.l as f64 * sx).round() as i64,
            t: (m.t as f64 * sy).round() as i64,
            r: ((m.r as f64 * sx).round() as i64).max((m.l as f64 * sx).round() as i64 + 1),
            b: ((m.b as f64 * sy).round() as i64).max((m.t as f64 * sy).round() as i64 + 1),
        })
        .collect()
}

/// Detects the UI features of the screenshot `png` the way `android screen capture --annotate` does (the
/// `phonedriver-vision` port of its detection pipeline), draws their numbered boxes in magenta and appends the box
/// metadata after the PNG's `IEND`. With `debug`, also returns the intermediate images `--debug` writes.
pub fn annotate(
    png: &[u8],
    params: &Params,
    screen: Size,
    dp: f32,
    debug: bool,
) -> Result<Annotated, String> {
    let canvas = decode(png).map_err(|_| {
        "Error when capturing screen: unable to decode the screenshot as a PNG".to_string()
    })?;
    let point_w = ((screen.w / dp).round() as usize).max(1);
    let point_h = ((screen.h / dp).round() as usize).max(1);
    let small = downscale(&canvas, point_w, point_h);
    let scale_x = canvas.w as f64 / small.w as f64;
    let scale_y = canvas.h as f64 / small.h as f64;
    let config = DetectionConfig {
        canny_blur_radius: 1,
        canny_thresh_low: params.canny_thresh_low,
        canny_thresh_high: params.canny_thresh_high,
        density_dpi: 160.0,
        min_shape_area_dp: params.min_shape_area_dp,
        min_rectangularity: params.min_rectangularity,
        min_circularity: params.min_circularity,
        distance_metric: params.distance_metric,
        feature_algorithm: params.feature_algorithm,
        cluster_threshold_dp: params.cluster_threshold_dp,
        parent_area_dp: params.parent_area_dp,
    };
    let image = ImageView {
        width: small.w,
        height: small.h,
        stride: small.w * 3,
        format: PixelFormat::Rgb8,
        data: &small.rgb,
    };
    let regions = phonedriver_vision::detect(image, &config).map_err(|e| e.to_string())?;
    let marks = scale_marks(&marks_of(&regions), scale_x, scale_y);
    let mut debug_files = Vec::new();
    if debug {
        let scale = scale_x.max(scale_y);
        let (png, raw, contours_png, shapes_png, all_features_png) = std::thread::scope(|scope| {
            let final_png = scope.spawn(|| draw_regions(&canvas, &marks, scale));
            let raw = scope.spawn(|| encode_rgba(small.w, small.h, &small.rgb));
            let contours_png = scope.spawn(|| {
                let contours = phonedriver_vision::diagnostics::contours(image, &config)
                    .map_err(|e| e.to_string())?;
                draw_contours(&small, &contours)
            });
            let shapes_png = scope.spawn(|| {
                let polygons = phonedriver_vision::diagnostics::polygon_stage(image, &config)
                    .map_err(|e| e.to_string())?;
                let features = phonedriver_vision::diagnostics::polygon_features(image, &config)
                    .map_err(|e| e.to_string())?;
                draw_polygons(&small, &polygons, &features)
            });
            let all_features_png = scope.spawn(|| {
                let all_config = DetectionConfig {
                    parent_area_dp: 0.0,
                    ..config.clone()
                };
                let all_regions =
                    phonedriver_vision::detect(image, &all_config).map_err(|e| e.to_string())?;
                draw_annotated(&small, &marks_of(&all_regions))
            });
            let joined = |r: std::thread::ScopedJoinHandle<'_, Result<Vec<u8>, String>>| {
                r.join()
                    .unwrap_or_else(|_| Err("the debug task failed".into()))
            };
            (
                joined(final_png),
                joined(raw),
                joined(contours_png),
                joined(shapes_png),
                joined(all_features_png),
            )
        });
        let png = png?;
        let raw = raw?;
        let contours_png = contours_png?;
        let shapes_png = shapes_png?;
        let all_features_png = all_features_png?;
        debug_files = vec![
            DebugFile {
                name: "screenshot.png",
                description: "Raw screenshot",
                png: raw,
            },
            DebugFile {
                name: "contours.png",
                description: "Contours",
                png: contours_png,
            },
            DebugFile {
                name: "shapes.png",
                description: "Detected polygons",
                png: shapes_png,
            },
            DebugFile {
                name: "all-features.png",
                description: "All detected features",
                png: all_features_png,
            },
        ];
        return Ok(Annotated {
            png,
            debug: debug_files,
        });
    }
    let _ = debug_files;
    Ok(Annotated {
        png: draw_regions(&canvas, &marks, scale_x.max(scale_y))?,
        debug: debug_files,
    })
}

fn marks_of(regions: &[phonedriver_vision::VisualRegion]) -> Vec<Mark> {
    regions
        .iter()
        .map(|r| Mark {
            label: r.label as u32,
            l: i64::from(r.bounds.min_x),
            t: i64::from(r.bounds.min_y),
            r: i64::from(r.bounds.max_x),
            b: i64::from(r.bounds.max_y),
        })
        .collect()
}

fn draw_annotated(canvas: &Canvas, marks: &[Mark]) -> Result<Vec<u8>, String> {
    draw_annotated_scaled(canvas, marks, 1.0)
}

fn draw_annotated_scaled(canvas: &Canvas, marks: &[Mark], scale: f64) -> Result<Vec<u8>, String> {
    let mut canvas = Canvas {
        w: canvas.w,
        h: canvas.h,
        rgb: canvas.rgb.clone(),
    };
    let lift = (LABEL_LIFT as f64 * scale).round() as i64;
    let digits = ((DIGIT_SCALE as f64 * scale).round() as usize).max(1);
    for m in marks {
        canvas.draw_rect(m.l, m.t, m.r, m.b, ANNOTATION);
        canvas.draw_number(m.l, (m.t - lift).max(0), m.label, ANNOTATION, digits);
    }
    encode_rgba(canvas.w, canvas.h, &canvas.rgb)
}

fn draw_regions(canvas: &Canvas, marks: &[Mark], scale: f64) -> Result<Vec<u8>, String> {
    let mut out = draw_annotated_scaled(canvas, marks, scale)?;
    out.extend_from_slice(
        serde_json::to_string(&feature_json(marks))
            .unwrap()
            .as_bytes(),
    );
    Ok(out)
}

fn draw_contours(canvas: &Canvas, contours: &[Vec<(i32, i32)>]) -> Result<Vec<u8>, String> {
    let mut out = Canvas {
        w: canvas.w,
        h: canvas.h,
        rgb: vec![0; canvas.w * canvas.h * 3],
    };
    for (idx, contour) in contours.iter().enumerate() {
        let color = [
            (idx * 37 % 255) as u8,
            (idx * 59 % 255) as u8,
            (idx * 97 % 255) as u8,
        ];
        for &(x, y) in contour {
            out.put(i64::from(x), i64::from(y), color);
        }
    }
    encode_rgb(out.w, out.h, &out.rgb)
}

fn draw_polygons(
    canvas: &Canvas,
    polygons: &[Vec<(i32, i32)>],
    features: &[phonedriver_vision::diagnostics::PolygonFeature],
) -> Result<Vec<u8>, String> {
    let mut out = Canvas {
        w: canvas.w,
        h: canvas.h,
        rgb: vec![0; canvas.w * canvas.h * 3],
    };
    let (max_x, max_y) = (canvas.w as i64 - 1, canvas.h as i64 - 1);
    for (poly_index, (vertices, feature)) in polygons.iter().zip(features).enumerate() {
        for (i, a) in vertices.iter().enumerate() {
            let b = vertices[(i + 1) % vertices.len()];
            let ax = i64::from(a.0).clamp(0, max_x);
            let ay = i64::from(a.1).clamp(0, max_y);
            let bx = i64::from(b.0).clamp(0, max_x);
            let by = i64::from(b.1).clamp(0, max_y);
            out.draw_line(ax, ay, bx, by, [255, 0, 255]);
        }
        let mut digit_x = i64::from(feature.0).clamp(0, max_x);
        let digit_y = i64::from(feature.1).clamp(0, max_y);
        for digit in poly_index.to_string().chars() {
            out.draw_digit(digit_x, digit_y, digit, [255, 255, 0], 2);
            digit_x += 8;
        }
    }
    encode_rgb(out.w, out.h, &out.rgb)
}

/// What an annotated PNG says about its labels: `(x, y)` for each `#N`.
pub fn feature_data(png: &[u8]) -> Result<Vec<(u32, i64, i64)>, String> {
    let pos = png
        .windows(4)
        .rposition(|w| w == b"IEND")
        .ok_or("No feature data found")?;
    let after = pos + 4 + 4;
    let text = png.get(after..).ok_or("No feature data found")?;
    let value: Value = serde_json::from_slice(text).map_err(|_| "No feature data found")?;
    let entries = value.as_array().ok_or("No feature data found")?;
    let mut out = Vec::new();
    for e in entries {
        let label = e.get("label").and_then(Value::as_u64).map(|n| n as u32);
        let x = e.pointer("/bounds/center/x").and_then(Value::as_i64);
        let y = e.pointer("/bounds/center/y").and_then(Value::as_i64);
        if let (Some(l), Some(x), Some(y)) = (label, x, y) {
            out.push((l, x, y));
        }
    }
    Ok(out)
}

/// Replaces every `#N` that an annotated PNG has a box for with its center coordinates, `x y`.
pub fn substitute(text: &str, features: &[(u32, i64, i64)]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 {
                let digits: String = chars[i + 1..j].iter().collect();
                let label: u32 = digits.parse().unwrap_or(u32::MAX);
                if let Some((_, x, y)) = features.iter().find(|(l, _, _)| *l == label) {
                    out.push_str(&format!("{x} {y}"));
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_resolves_to_the_center_of_its_box_and_an_unknown_one_stays() {
        let png = encode_rgba(20, 20, &[255u8; 20 * 20 * 3]).unwrap();
        let canvas = decode(&png).unwrap();
        let marks = vec![
            Mark {
                label: 0,
                l: 10,
                t: 4,
                r: 16,
                b: 9,
            },
            Mark {
                label: 12,
                l: 0,
                t: 0,
                r: 5,
                b: 5,
            },
        ];
        let annotated = draw_regions(&canvas, &marks, 1.0).unwrap();
        let features = feature_data(&annotated).unwrap();
        assert_eq!(features, vec![(0, 13, 6), (12, 2, 2)]);
        assert_eq!(
            substitute("tap #0 and #12 #9", &features),
            "tap 13 6 and 2 2 #9"
        );
    }
}
