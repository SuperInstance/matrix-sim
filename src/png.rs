//! Zero-dependency PNG writer using stored (uncompressed) deflate blocks.
//!
//! Layout: signature, IHDR (8-bit RGB), one IDAT containing a zlib stream with
//! one stored deflate block per scanline, IEND. CRC32 and Adler32 are implemented
//! here; no crates, no unsafe. The compressed stream is written directly into the
//! caller's output buffer (no intermediate allocation).

use crate::frame::{Frame, HEIGHT, WIDTH};

pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
pub const DEFAULT_SCALE: usize = 12;
pub const DEFAULT_GAP: usize = 8;
/// Max frames per strip produced by the host harness (limited by ROW_BUF).
pub const MAX_STRIP_FRAMES: usize = 24;

const OFF_RGB: [u8; 3] = [14, 18, 30];
const ON_RGB: [u8; 3] = [70, 140, 255];
const GAP_RGB: [u8; 3] = [4, 6, 12];
const ROW_BUF: usize = 8192;

/// Running CRC32 (caller starts at 0xFFFF_FFFF and inverts the result).
pub fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

pub fn crc32(data: &[u8]) -> u32 {
    !crc32_update(0xFFFF_FFFF, data)
}

pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a += u32::from(byte);
        if a >= MOD {
            a -= MOD;
        }
        b += a;
        if b >= MOD {
            b -= MOD;
        }
    }
    (b << 16) | a
}

struct Writer<'a> {
    out: &'a mut [u8],
    len: usize,
}

impl Writer<'_> {
    fn bytes(&mut self, data: &[u8]) -> Option<()> {
        let end = self.len.checked_add(data.len())?;
        if end > self.out.len() {
            return None;
        }
        self.out[self.len..end].copy_from_slice(data);
        self.len = end;
        Some(())
    }

    fn byte(&mut self, b: u8) -> Option<()> {
        self.bytes(&[b])
    }

    fn u32_be(&mut self, v: u32) -> Option<()> {
        self.bytes(&v.to_be_bytes())
    }

    fn u16_le(&mut self, v: u16) -> Option<()> {
        self.bytes(&v.to_le_bytes())
    }

    fn patch_u32_be(&mut self, at: usize, v: u32) -> Option<()> {
        let end = at.checked_add(4)?;
        if end > self.len {
            return None;
        }
        self.out[at..end].copy_from_slice(&v.to_be_bytes());
        Some(())
    }

    fn chunk(&mut self, kind: &[u8; 4], data: &[u8]) -> Option<()> {
        self.u32_be(u32::try_from(data.len()).ok()?)?;
        let start = self.len;
        self.bytes(kind)?;
        self.bytes(data)?;
        let crc = crc32(&self.out[start..self.len]);
        self.u32_be(crc)
    }
}

/// Encode a horizontal strip of frames as an RGB PNG. Each matrix pixel becomes a
/// `scale` x `scale` tile with a 1-pixel dark border so the 8 x 13 grid is visible;
/// frames are separated by `gap` columns. Returns the PNG byte length written to `out`.
pub fn encode_strip_png(
    frames: &[Frame],
    scale: usize,
    gap: usize,
    out: &mut [u8],
) -> Option<usize> {
    if frames.is_empty() || scale < 3 || frames.len() > MAX_STRIP_FRAMES {
        return None;
    }
    let mw = WIDTH * scale;
    let mh = HEIGHT * scale;
    let n = frames.len();
    let img_w = n * mw + (n - 1) * gap;
    let img_h = mh;
    let row_bytes = 1 + img_w * 3;
    if row_bytes > ROW_BUF {
        return None;
    }
    let mut w = Writer { out, len: 0 };
    if w.out.len() < 128 {
        return None;
    }
    w.bytes(&SIGNATURE)?;

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&u32::try_from(img_w).ok()?.to_be_bytes());
    ihdr[4..8].copy_from_slice(&u32::try_from(img_h).ok()?.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // colour type: truecolour RGB
    w.chunk(b"IHDR", &ihdr)?;

    let len_pos = w.len;
    w.u32_be(0)?;
    let kind_start = w.len;
    w.bytes(b"IDAT")?;
    let data_start = w.len;
    w.bytes(&[0x78, 0x01])?; // zlib header (0x7801 % 31 == 0)

    let mut adler_a = 1u32;
    let mut adler_b = 0u32;
    let mut row = [0u8; ROW_BUF];
    for y in 0..img_h {
        let my = y / scale;
        let ly = y % scale;
        let inner_y = ly >= 1 && ly + 1 < scale;
        row[0] = 0; // filter type: none
        let mut p = 1;
        for (fi, frame) in frames.iter().enumerate() {
            for mx in 0..WIDTH {
                let on = (frame.rows[my] >> mx) & 1 == 1;
                for sx in 0..scale {
                    let inner_x = sx >= 1 && sx + 1 < scale;
                    let rgb = if inner_x && inner_y {
                        if on {
                            ON_RGB
                        } else {
                            OFF_RGB
                        }
                    } else {
                        GAP_RGB
                    };
                    row[p] = rgb[0];
                    row[p + 1] = rgb[1];
                    row[p + 2] = rgb[2];
                    p += 3;
                }
            }
            if fi + 1 < n {
                for _ in 0..gap {
                    row[p] = GAP_RGB[0];
                    row[p + 1] = GAP_RGB[1];
                    row[p + 2] = GAP_RGB[2];
                    p += 3;
                }
            }
        }
        // One stored deflate block per scanline (non-final mode, last row final).
        let bfinal = u8::from(y + 1 == img_h);
        w.byte(bfinal)?;
        let block_len = u16::try_from(p).ok()?;
        w.u16_le(block_len)?;
        w.u16_le(!block_len)?;
        w.bytes(&row[..p])?;
        for &b in &row[..p] {
            adler_a += u32::from(b);
            if adler_a >= 65521 {
                adler_a -= 65521;
            }
            adler_b += adler_a;
            if adler_b >= 65521 {
                adler_b -= 65521;
            }
        }
    }
    w.u32_be((adler_b << 16) | adler_a)?;

    let data_len = w.len - data_start;
    w.patch_u32_be(len_pos, u32::try_from(data_len).ok()?)?;
    let crc = {
        let slice = &w.out[kind_start..w.len];
        crc32(slice)
    };
    w.u32_be(crc)?;
    w.chunk(b"IEND", &[])?;
    Some(w.len)
}
