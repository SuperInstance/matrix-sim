//! 8 x 13 binary framebuffer (104 pixels, 1 bit per pixel, no grayscale).

pub const WIDTH: usize = 8;
pub const HEIGHT: usize = 13;
pub const PIXEL_COUNT: usize = WIDTH * HEIGHT;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Frame {
    /// One bitmask per row; bit `x` of `rows[y]` is pixel (x, y), y = 0 is the top row.
    pub rows: [u8; HEIGHT],
}

impl Frame {
    pub const EMPTY: Frame = Frame { rows: [0; HEIGHT] };

    pub const fn from_rows(rows: [u8; HEIGHT]) -> Frame {
        Frame { rows }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        (self.rows[y] >> x) & 1 == 1
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, on: bool) {
        let mask = 1u8 << x;
        if on {
            self.rows[y] |= mask;
        } else {
            self.rows[y] &= !mask;
        }
    }

    pub fn or_with(&self, other: &Frame) -> Frame {
        let mut out = *self;
        for (dst, src) in out.rows.iter_mut().zip(other.rows.iter()) {
            *dst |= *src;
        }
        out
    }

    pub fn xor_with(&self, other: &Frame) -> Frame {
        let mut out = *self;
        for (dst, src) in out.rows.iter_mut().zip(other.rows.iter()) {
            *dst ^= *src;
        }
        out
    }

    pub fn count_on(&self) -> u32 {
        self.rows.iter().map(|r| r.count_ones()).sum()
    }
}
