//! Temporal / area dithering feasibility on a binary pixel.
//!
//! `flicker_hz` is the lowest dither-pattern rate assumed to be flicker-free.
//! That threshold is a design assumption, not a hardware measurement.

/// Grey levels (including off and on) available when a dither period may last
/// at most `refresh_hz / flicker_hz` frames: levels = floor(refresh / flicker) + 1.
pub const fn max_levels(refresh_hz: u32, flicker_hz: u32) -> u32 {
    if flicker_hz == 0 || refresh_hz < flicker_hz {
        return 2;
    }
    refresh_hz / flicker_hz + 1
}

/// Static grey levels in one 2x2 cell by area coverage (0..=4 lit pixels).
pub const fn spatial_cell_levels() -> u32 {
    5
}

/// 2x2 Bayer threshold offsets [0 2; 3 1].
pub fn bayer_offset_2x2(x: u32, y: u32) -> u32 {
    const M: [u32; 4] = [0, 2, 3, 1];
    M[((y & 1) * 2 + (x & 1)) as usize]
}

/// Ordered temporal dither: `levels` total levels (0..=levels-1), of which
/// `level_index` is the desired brightness. Over one period of `levels - 1`
/// frames the pixel is on exactly `level_index` times.
pub fn dither_pixel(level_index: u32, levels: u32, frame: u32, x: u32, y: u32) -> bool {
    let d = if levels <= 1 { 1 } else { levels - 1 };
    let k = level_index.min(d);
    let off = bayer_offset_2x2(x, y) % d;
    (frame + off) % d < k
}

/// Worst-case consecutive dark frames for the dimmest non-zero level (k = 1).
pub const fn dark_gap_frames(levels: u32) -> u32 {
    if levels >= 2 {
        levels - 1
    } else {
        0
    }
}
