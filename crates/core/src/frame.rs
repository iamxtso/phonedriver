//! A decoded screen picture in planar YUV 4:2:0.

use std::sync::Arc;

use crate::device::FrameRef;
use crate::motion::Picture;

/// A decoded picture in planar YUV 4:2:0, rows tightly packed.
#[derive(Clone)]
pub struct Frame {
    /// Assigned by `FrameStore::publish`, starting at 1.
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    /// Quarter turns clockwise still to be made before the picture is shown.
    pub turns: u8,
}

impl Frame {
    pub fn from_i420(width: u32, height: u32, y: Vec<u8>, u: Vec<u8>, v: Vec<u8>) -> Frame {
        let (w, h) = (width as usize, height as usize);
        let chroma = w.div_ceil(2) * h.div_ceil(2);
        assert_eq!(y.len(), w * h, "luma plane size");
        assert_eq!(u.len(), chroma, "U plane size");
        assert_eq!(v.len(), chroma, "V plane size");
        Frame {
            seq: 0,
            width,
            height,
            y,
            u,
            v,
            turns: 0,
        }
    }

    pub fn into_planes(self) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        (self.y, self.u, self.v)
    }

    /// Makes this frame a copy of `other` in the planes it already has.
    pub fn copy_from(&mut self, other: &Frame) {
        self.y.clone_from(&other.y);
        self.u.clone_from(&other.u);
        self.v.clone_from(&other.v);
        (self.seq, self.width, self.height, self.turns) =
            (other.seq, other.width, other.height, other.turns);
    }

    /// Marks the planes as a picture that is shown `quarters` quarter turns clockwise, without moving a pixel: one
    /// turn costs 115 ms for an iPad picture in an unoptimized build, and only a screenshot needs it.
    pub fn turned(mut self, quarters: u8) -> Frame {
        self.turns = (self.turns + quarters) % 4;
        self
    }

    /// The top-left `width` by `height` pixels, for a stream whose frame is padded past the picture. A frame that
    /// is smaller on either side is a scaled or turned picture and is kept whole.
    pub fn cropped(mut self, width: u32, height: u32) -> Frame {
        if width > self.width
            || height > self.height
            || (width, height) == (self.width, self.height)
        {
            return self;
        }
        let keep = |plane: &mut Vec<u8>, from: usize, to: usize, rows: usize| {
            for row in 1..rows {
                plane.copy_within(row * from..row * from + to, row * to);
            }
            plane.truncate(rows * to);
        };
        let (fw, w, h) = (self.width as usize, width as usize, height as usize);
        keep(&mut self.y, fw, w, h);
        keep(&mut self.u, fw.div_ceil(2), w.div_ceil(2), h.div_ceil(2));
        keep(&mut self.v, fw.div_ceil(2), w.div_ceil(2), h.div_ceil(2));
        self.width = width;
        self.height = height;
        self
    }

    /// Whether the two frames show the same pixels, even when one is a later repeat.
    pub fn same_picture(&self, other: &Frame) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.turns == other.turns
            && self.y == other.y
            && self.u == other.u
            && self.v == other.v
    }

    /// Width and height as shown, after any pending turns.
    pub fn display_size(&self) -> (u32, u32) {
        match self.turns % 2 {
            0 => (self.width, self.height),
            _ => (self.height, self.width),
        }
    }

    /// The picture with any pending turns applied.
    pub fn upright(&self) -> std::borrow::Cow<'_, Frame> {
        if self.turns == 0 {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut out = self.rotated_cw();
        for _ in 1..self.turns {
            out = out.rotated_cw();
        }
        out.seq = self.seq;
        std::borrow::Cow::Owned(out)
    }

    /// The picture turned a quarter turn clockwise: the left edge becomes the top.
    pub fn rotated_cw(&self) -> Frame {
        let turn = |src: &[u8], w: usize, h: usize| {
            let mut out = vec![0; w * h];
            for row in 0..h {
                for col in 0..w {
                    out[col * h + (h - 1 - row)] = src[row * w + col];
                }
            }
            out
        };
        let (w, h) = (self.width as usize, self.height as usize);
        Frame::from_i420(
            self.height,
            self.width,
            turn(&self.y, w, h),
            turn(&self.u, w.div_ceil(2), h.div_ceil(2)),
            turn(&self.v, w.div_ceil(2), h.div_ceil(2)),
        )
    }
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame(#{} {}x{})", self.seq, self.width, self.height)
    }
}

/// A decoded frame with its change thumbnail and the stream reference it was published with.
#[derive(Clone)]
pub struct CapturedFrame {
    pub frame: Arc<Frame>,
    pub thumb: Arc<Picture>,
    pub frame_ref: FrameRef,
}
