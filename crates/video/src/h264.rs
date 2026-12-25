//! The agent's video wire format (protocol section 2) and the H.264 decoder.

use std::io;
use std::sync::OnceLock;

use ffmpeg_next::codec;
use ffmpeg_next::format::Pixel;
use ffmpeg_next::threading;
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::frame_store::Frame;

const FOURCC_H264: &[u8; 4] = b"h264";
const MAX_PACKET: usize = 64 << 20;
const FLAG_BARRIER: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecHeader {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnit {
    pub pts_us: u64,
    pub config: bool,
    pub keyframe: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WirePacket {
    Access(AccessUnit),
    /// The display changed size or rotation; a new config packet and keyframe follow.
    Reconfigure(CodecHeader),
    /// Written by the agent between packets when the host asks (`video_barrier`): every packet before it is already read.
    Barrier(u64),
}

pub async fn read_header<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<CodecHeader> {
    let mut h = [0u8; 12];
    r.read_exact(&mut h).await?;
    if &h[..4] != FOURCC_H264 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported codec {:?}", &h[..4]),
        ));
    }
    Ok(CodecHeader {
        width: u32::from_be_bytes([h[4], h[5], h[6], h[7]]),
        height: u32::from_be_bytes([h[8], h[9], h[10], h[11]]),
    })
}

pub async fn read_packet<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<WirePacket> {
    let mut h = [0u8; 13];
    r.read_exact(&mut h).await?;
    let pts_us = u64::from_be_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
    let flags = h[8];
    let len = u32::from_be_bytes([h[9], h[10], h[11], h[12]]) as usize;
    if pts_us == u64::MAX && len == 0 {
        return Ok(WirePacket::Reconfigure(read_header(r).await?));
    }
    if flags & FLAG_BARRIER != 0 && len == 8 {
        let mut id = [0u8; 8];
        r.read_exact(&mut id).await?;
        return Ok(WirePacket::Barrier(u64::from_be_bytes(id)));
    }
    if len > MAX_PACKET {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a {len} byte video packet"),
        ));
    }
    let mut data = vec![0u8; len];
    r.read_exact(&mut data).await?;
    Ok(WirePacket::Access(AccessUnit {
        pts_us,
        config: flags & 1 != 0,
        keyframe: flags & 2 != 0,
        data,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("H.264 decode failed: {0}")]
pub struct DecodeError(pub(crate) String);

static FFMPEG: OnceLock<Result<(), String>> = OnceLock::new();

const NAL_SLICE: u8 = 1;
const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;

fn ffmpeg_init() -> Result<(), DecodeError> {
    FFMPEG
        .get_or_init(|| ffmpeg_next::init().map_err(|e| e.to_string()))
        .as_ref()
        .map(|_| {
            ffmpeg_next::log::set_level(ffmpeg_next::log::Level::Quiet);
        })
        .map_err(|e| DecodeError(e.clone()))
}

pub struct Decoder {
    video: codec::decoder::Video,
    frame: ffmpeg_next::frame::Video,
    config: Option<Vec<u8>>,
    /// The planes of a frame given back, which the next picture is copied into instead of 3.6 MB of new planes for
    /// a 1080 by 2400 screen (decision D1174).
    spare: Option<(Vec<u8>, Vec<u8>, Vec<u8>)>,
}

impl Decoder {
    pub fn new() -> Result<Decoder, DecodeError> {
        ffmpeg_init()?;
        let codec = codec::decoder::find(codec::Id::H264)
            .ok_or_else(|| DecodeError("libavcodec has no H.264 decoder".to_string()))?;
        let mut context = codec::Context::new_with_codec(codec);
        context.set_flags(codec::Flags::LOW_DELAY);
        context.set_threading(threading::Config::count(1));
        let opened = context
            .decoder()
            .open_as(codec)
            .map_err(|e| DecodeError(e.to_string()))?;
        let video = opened.video().map_err(|e| DecodeError(e.to_string()))?;
        Ok(Decoder {
            video,
            frame: ffmpeg_next::frame::Video::empty(),
            config: None,
            spare: None,
        })
    }

    /// Feeds one Annex-B packet. Config packets and packets that complete no picture return `None`.
    pub fn decode(&mut self, annex_b: &[u8]) -> Result<Option<Frame>, DecodeError> {
        Ok(self.decode_pts(annex_b, None)?.map(|(_, frame)| frame))
    }

    /// Feeds one Annex-B packet with the container's presentation time, returning the picture and its time.
    pub fn decode_pts(
        &mut self,
        annex_b: &[u8],
        pts: Option<u64>,
    ) -> Result<Option<(u64, Frame)>, DecodeError> {
        let kind = packet_kind(annex_b);
        if kind.parameter_sets_only {
            self.config = Some(annex_b.to_vec());
            return Ok(None);
        }
        let mut merged;
        let annex_b = if kind.idr && !kind.has_sps {
            if let Some(config) = &self.config {
                merged = Vec::with_capacity(config.len() + annex_b.len());
                merged.extend_from_slice(config);
                merged.extend_from_slice(annex_b);
                &merged
            } else {
                annex_b
            }
        } else {
            if kind.has_sps {
                self.config = parameter_sets(annex_b);
            }
            annex_b
        };
        let mut packet = ffmpeg_next::Packet::copy(annex_b);
        if let Some(pts) = pts {
            packet.set_pts(Some(pts as i64));
        }
        match self.video.send_packet(&packet) {
            Ok(()) => {}
            Err(ffmpeg_next::Error::Other { errno }) if errno == ffmpeg_next::error::EAGAIN => {}
            Err(e) => return Err(DecodeError(e.to_string())),
        }
        self.receive(pts)
    }

    /// Drains pictures still held by the decoder's reorder buffer at the end of a file.
    pub fn flush(&mut self) -> Result<Vec<(u64, Frame)>, DecodeError> {
        match self.video.send_eof() {
            Ok(()) => {}
            Err(ffmpeg_next::Error::Other { errno }) if errno == ffmpeg_next::error::EAGAIN => {}
            Err(ffmpeg_next::Error::Eof) => {}
            Err(e) => return Err(DecodeError(e.to_string())),
        }
        let mut frames = Vec::new();
        loop {
            match self.receive(None) {
                Ok(Some(frame)) => frames.push(frame),
                Ok(None) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(frames)
    }

    fn receive(&mut self, fallback_pts: Option<u64>) -> Result<Option<(u64, Frame)>, DecodeError> {
        match self.video.receive_frame(&mut self.frame) {
            Ok(()) => {
                let format = self.frame.format();
                if format != Pixel::YUV420P && format != Pixel::YUVJ420P {
                    return Err(DecodeError(format!("unexpected pixel format {format:?}")));
                }
                let w = self.frame.width() as usize;
                let h = self.frame.height() as usize;
                let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
                let (y, u, v) = self.spare.take().unwrap_or_default();
                let y = tight(self.frame.data(0), self.frame.stride(0), w, h, y);
                let u = tight(self.frame.data(1), self.frame.stride(1), cw, ch, u);
                let v = tight(self.frame.data(2), self.frame.stride(2), cw, ch, v);
                let pts = self
                    .frame
                    .pts()
                    .map(|p| p.max(0) as u64)
                    .or(fallback_pts)
                    .unwrap_or(0);
                Ok(Some((pts, Frame::from_i420(w as u32, h as u32, y, u, v))))
            }
            Err(ffmpeg_next::Error::Other { errno }) if errno == ffmpeg_next::error::EAGAIN => {
                Ok(None)
            }
            Err(ffmpeg_next::Error::Eof) => Ok(None),
            Err(e) => Err(DecodeError(e.to_string())),
        }
    }

    /// Takes back a frame its caller is done with, for the next picture's planes.
    pub fn recycle(&mut self, frame: Frame) {
        self.spare = Some(frame.into_planes());
    }
}

fn parameter_sets(annex_b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 3 <= annex_b.len() {
        let (offset, code) = if annex_b[at..].starts_with(&[0, 0, 0, 1]) {
            (at, 4)
        } else if annex_b[at..].starts_with(&[0, 0, 1]) {
            (at, 3)
        } else {
            at += 1;
            continue;
        };
        let body = offset + code;
        let Some(&header) = annex_b.get(body) else {
            break;
        };
        let mut end = body + 1;
        while end + 3 <= annex_b.len()
            && !annex_b[end..].starts_with(&[0, 0, 0, 1])
            && !annex_b[end..].starts_with(&[0, 0, 1])
        {
            end += 1;
        }
        if end + 3 > annex_b.len() {
            end = annex_b.len();
        }
        let nal = header & 0x1f;
        if nal == NAL_SPS || nal == NAL_PPS {
            out.extend_from_slice(&annex_b[offset..end]);
        }
        at = end;
    }
    (!out.is_empty()).then_some(out)
}

struct PacketKind {
    parameter_sets_only: bool,
    idr: bool,
    has_sps: bool,
}

fn packet_kind(annex_b: &[u8]) -> PacketKind {
    let mut kind = PacketKind {
        parameter_sets_only: true,
        idr: false,
        has_sps: false,
    };
    let mut at = 0;
    let mut any = false;
    while at + 3 <= annex_b.len() {
        let start = if annex_b[at..].starts_with(&[0, 0, 0, 1]) {
            Some(at + 4)
        } else if annex_b[at..].starts_with(&[0, 0, 1]) {
            Some(at + 3)
        } else {
            None
        };
        let Some(body) = start else {
            at += 1;
            continue;
        };
        let Some(&header) = annex_b.get(body) else {
            break;
        };
        any = true;
        let nal = header & 0x1f;
        if nal == NAL_SLICE || (2..=4).contains(&nal) {
            kind.parameter_sets_only = false;
        }
        if nal == NAL_IDR {
            kind.idr = true;
            kind.parameter_sets_only = false;
        }
        if nal == NAL_SPS {
            kind.has_sps = true;
        }
        at = body + 1;
    }
    if !any {
        kind.parameter_sets_only = false;
    }
    kind
}

fn tight(plane: &[u8], stride: usize, w: usize, h: usize, mut out: Vec<u8>) -> Vec<u8> {
    out.clear();
    if stride == w {
        out.extend_from_slice(&plane[..w * h]);
        return out;
    }
    out.reserve(w * h);
    for row in 0..h {
        out.extend_from_slice(&plane[row * stride..row * stride + w]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_gives_the_pictures_ffmpeg_gives_on_a_capture_of_the_ios_stream() {
        let mut decoder = Decoder::new().unwrap();
        crate::ipad::gives_ffmpegs_pictures(|unit| decoder.decode(unit).unwrap());
    }
}
