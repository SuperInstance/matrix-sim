//! ASCII frame rendering: '#' = lit pixel, '.' = off pixel.

use crate::frame::{Frame, HEIGHT, WIDTH};

pub const FRAME_ASCII_BYTES: usize = HEIGHT * (WIDTH + 1); // 13 lines x 9 bytes = 117

/// Writes HEIGHT lines of WIDTH chars, each terminated by '\n'. Returns bytes written.
pub fn frame_ascii(frame: &Frame, out: &mut [u8]) -> Option<usize> {
    if out.len() < FRAME_ASCII_BYTES {
        return None;
    }
    let mut p = 0;
    for &bits in frame.rows.iter().take(HEIGHT) {
        for x in 0..WIDTH {
            out[p] = if (bits >> x) & 1 == 1 { b'#' } else { b'.' };
            p += 1;
        }
        out[p] = b'\n';
        p += 1;
    }
    Some(p)
}
