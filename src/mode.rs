//! Display modes over the same 8 x 13 binary frame.
//!
//! Mode A (whole-board): rows 0..7 = 8x8 board (1 px/square, 64 px) coded with a
//! temporal piece code; rows 8..12 = 8x5 side panel (40 px).
//! Mode B (roving spotlight): 16x16 virtual canvas (2x2 px/square), panning 8x13
//! viewport, additive decay layer.
//! Mode C (hybrid) reuses both renderers and is driven in `experiment`.

use crate::board::Position;
use crate::camera::Camera;
use crate::code::PieceCode;
use crate::decay::DecayLayer;
use crate::frame::{Frame, HEIGHT, WIDTH};

pub const BOARD_ROWS: usize = 8;
pub const PANEL_ROWS: usize = HEIGHT - BOARD_ROWS; // 5
pub const PANEL_ROW: usize = BOARD_ROWS; // 8

/// Protocol-level panel state for the 8 x 5 side panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelState {
    pub turn_black: bool,
    pub eval_cp: i32,
    pub has_last: bool,
    pub last_from_file: u8,
    pub last_to_file: u8,
    pub occupied: u8,
}

impl PanelState {
    /// Eval bar length 0..=8 for an eval clamped to +-400 cp (white positive -> more columns).
    pub fn eval_lit(&self) -> usize {
        let v = (self.eval_cp + 400).clamp(0, 800) as u32;
        (((v * 8) + 400) / 800) as usize
    }
}

/// Panel layout (rows 8..12):
/// - row 8: turn indicator, cols 0..3 lit = White to move, cols 4..7 lit = Black to move
/// - row 9: ticker dot at col (frame_index / 2) % 8
/// - row 10: eval bar, cols 0..eval_lit() lit
/// - row 11: last-move file markers (from file and to file), none before the first move
/// - row 12: occupancy meter, floor(occupied / 4) columns lit (8 = 32 pieces)
pub fn render_panel(panel: &PanelState, frame_index: u32, out: &mut Frame) {
    for x in 0..WIDTH {
        let on = if panel.turn_black { x >= 4 } else { x < 4 };
        out.set(x, PANEL_ROW, on);
    }
    let dot = ((frame_index / 2) % 8) as usize;
    out.set(dot, PANEL_ROW + 1, true);
    let lit = panel.eval_lit().min(WIDTH);
    for x in 0..lit {
        out.set(x, PANEL_ROW + 2, true);
    }
    if panel.has_last {
        let from = panel.last_from_file as usize;
        let to = panel.last_to_file as usize;
        if from < WIDTH {
            out.set(from, PANEL_ROW + 3, true);
        }
        if to < WIDTH {
            out.set(to, PANEL_ROW + 3, true);
        }
    }
    let occupied_cols = ((panel.occupied as usize) / 4).min(WIDTH);
    for x in 0..occupied_cols {
        out.set(x, PANEL_ROW + 4, true);
    }
}

/// Mode A frame: board rows 0..7 (row 0 = rank 8) plus the side panel.
pub fn render_whole_board(
    pos: &Position,
    code: PieceCode,
    frame_index: u32,
    panel: &PanelState,
) -> Frame {
    let mut out = Frame::EMPTY;
    for sq in 0..64u8 {
        let state = pos.at(sq);
        if code.temporal_bit(state, frame_index) {
            out.set((sq & 7) as usize, 7 - (sq >> 3) as usize, true);
        }
    }
    render_panel(panel, frame_index, &mut out);
    out
}

/// Mode B canvas: 16x16 1-bit canvas, 2x2 px per square, top-left of square sq at
/// (2*file, 2*(7 - rank)); pattern bits run top-left, top-right, bottom-left, bottom-right.
pub fn render_canvas(pos: &Position, code: PieceCode, frame_index: u32) -> [u8; 256] {
    let mut canvas = [0u8; 256];
    for sq in 0..64u8 {
        let state = pos.at(sq);
        let pat = code.cell_pattern(state, frame_index);
        let cx = 2 * (sq & 7) as usize;
        let cy = 2 * (7 - (sq >> 3)) as usize;
        for k in 0..4usize {
            let bit = (pat >> k) & 1;
            let px = cx + (k & 1);
            let py = cy + (k >> 1);
            canvas[py * 16 + px] = bit;
        }
    }
    canvas
}

/// Mode B frame: viewport pixels = canvas bit OR decay-layer trail at the same canvas pixel.
pub fn compose_spotlight(canvas: &[u8; 256], decay: &DecayLayer, cam: &Camera) -> Frame {
    let mut out = Frame::EMPTY;
    let ox = cam.x() as usize;
    let oy = cam.y() as usize;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let cx = ox + x;
            let cy = oy + y;
            if canvas[cy * 16 + cx] != 0 || decay.is_lit(cx, cy) {
                out.set(x, y, true);
            }
        }
    }
    out
}

/// Bitmask (u64) of squares whose 2x2 cell lies entirely inside the viewport.
pub fn full_visible_squares(cam: &Camera) -> u64 {
    let ox = cam.x();
    let oy = cam.y();
    let mut mask = 0u64;
    for sq in 0..64 {
        let cx = 2 * (sq & 7);
        let cy = 2 * (7 - (sq >> 3));
        if cx >= ox && cx + 1 < ox + WIDTH as i32 && cy >= oy && cy + 1 < oy + HEIGHT as i32 {
            mask |= 1u64 << sq;
        }
    }
    mask
}

/// Bitmask (u64) of squares with at least one pixel inside the viewport.
pub fn touched_squares(cam: &Camera) -> u64 {
    let ox = cam.x();
    let oy = cam.y();
    let mut mask = 0u64;
    for sq in 0..64 {
        let cx = 2 * (sq & 7);
        let cy = 2 * (7 - (sq >> 3));
        let overlap_x = cx < ox + WIDTH as i32 && cx + 1 >= ox;
        let overlap_y = cy < oy + HEIGHT as i32 && cy + 1 >= oy;
        if overlap_x && overlap_y {
            mask |= 1u64 << sq;
        }
    }
    mask
}
