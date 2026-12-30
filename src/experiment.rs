//! A/B/C experiment drivers: render the scripted game under each display mode,
//! decode every emitted frame with a protocol-aware decoder, accumulate metrics.

use crate::board::{Move, Position};
use crate::camera::{tour_stops, Camera};
use crate::code::PieceCode;
use crate::decay::DecayLayer;
use crate::dither::dither_pixel;
use crate::frame::Frame;
use crate::game;
use crate::hash::{frame_digest_update, FNV64_OFFSET};
use crate::mode::{
    compose_spotlight, full_visible_squares, render_canvas, render_whole_board, PanelState,
};

/// Mode A: whole-board frames per position (48 = 12 Binary4 periods).
pub const PLY_FRAMES_WHOLE: u32 = 48;
/// Mode C: whole-board idle frames per ply (16 = 4 Binary4 periods).
pub const IDLE_FRAMES: u32 = 16;
/// Mode B cold-start tour dwell per viewport stop.
pub const COLD_TOUR_DWELL: u32 = 3;
/// Mode B/C spotlight dwell on the destination / origin squares.
pub const FOCUS_DWELL: u32 = 6;
/// Mode B/C spotlight dwell on each coverage-tour stop.
pub const TOUR_DWELL: u32 = 2;
/// Frames excluded from the steady reconstructability mean (cold-start warm-up).
pub const WARMUP_FRAMES: u32 = 4;
pub const RING_STRENGTH: u8 = 12;
pub const MOVE_TO_STRENGTH: u8 = 15;
pub const MOVE_FROM_STRENGTH: u8 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ModeReport {
    pub mode: &'static str,
    pub code: &'static str,
    pub frames: u32,
    /// FNV-1a 64 digest over all emitted frames (13 row bytes per frame).
    pub digest: u64,
    pub whole_board_frames: u32,
    pub spotlight_frames: u32,
    /// Mean fraction of the 64 squares correctly recoverable per frame, permille.
    pub mean_correct_permille: u32,
    /// Same, excluding the first WARMUP_FRAMES frames.
    pub steady_mean_correct_permille: u32,
    pub min_correct_permille: u32,
    /// Frames from the first emitted frame until all 64 squares are correct.
    pub cold_convey_frames: u32,
    /// Frames from a position change until all 64 squares are correct again, x100.
    pub move_recovery_mean_x100: u32,
    pub move_recovery_max: u32,
    pub moves_measured: u32,
    pub moves_total: u32,
    /// Mean fraction of squares fully inside the viewport per frame (board = 64/64).
    pub visible_all_permille: u32,
    pub spotlight_visible_mean_permille: u32,
    pub spotlight_visible_min_permille: u32,
    pub spotlight_visible_max_permille: u32,
}

struct Acc {
    frames: u32,
    digest: u64,
    sum_correct: u64,
    steady_sum: u64,
    steady_frames: u32,
    min_correct: u8,
    whole_frames: u32,
    spot_frames: u32,
    vis_sum: u64,
    spot_vis_sum: u64,
    spot_vis_min: u8,
    spot_vis_max: u8,
    cold_frames: Option<u32>,
    rec_sum: u64,
    rec_max: u32,
    rec_count: u32,
    moves_total: u32,
    pending_rec: bool,
    rec_elapsed: u32,
}

impl Acc {
    fn new() -> Acc {
        Acc {
            frames: 0,
            digest: FNV64_OFFSET,
            sum_correct: 0,
            steady_sum: 0,
            steady_frames: 0,
            min_correct: 64,
            whole_frames: 0,
            spot_frames: 0,
            vis_sum: 0,
            spot_vis_sum: 0,
            spot_vis_min: 64,
            spot_vis_max: 0,
            cold_frames: None,
            rec_sum: 0,
            rec_max: 0,
            rec_count: 0,
            moves_total: 0,
            pending_rec: false,
            rec_elapsed: 0,
        }
    }

    fn mark_position_change(&mut self) {
        self.moves_total += 1;
        self.pending_rec = true;
        self.rec_elapsed = 0;
    }

    fn observe(&mut self, frame: &Frame, correct: u8, full_visible: u8, spotlight: bool) {
        let t = self.frames; // 0-based index of this frame
        self.digest = frame_digest_update(self.digest, frame);
        self.frames += 1;
        self.sum_correct += u64::from(correct);
        if t >= WARMUP_FRAMES {
            self.steady_sum += u64::from(correct);
            self.steady_frames += 1;
        }
        if correct < self.min_correct {
            self.min_correct = correct;
        }
        self.vis_sum += u64::from(full_visible);
        if spotlight {
            self.spot_frames += 1;
            self.spot_vis_sum += u64::from(full_visible);
            if full_visible < self.spot_vis_min {
                self.spot_vis_min = full_visible;
            }
            if full_visible > self.spot_vis_max {
                self.spot_vis_max = full_visible;
            }
        } else {
            self.whole_frames += 1;
        }
        let all = correct == 64;
        if self.cold_frames.is_none() && all {
            self.cold_frames = Some(t + 1);
        }
        if self.pending_rec {
            self.rec_elapsed += 1;
            if all {
                self.rec_sum += u64::from(self.rec_elapsed);
                self.rec_max = self.rec_max.max(self.rec_elapsed);
                self.rec_count += 1;
                self.pending_rec = false;
            }
        }
    }

    fn finish(self, mode: &'static str, code: &'static str) -> ModeReport {
        let frames = self.frames.max(1);
        let mean_permille = |num: u64, den: u64| -> u32 {
            if den == 0 {
                0
            } else {
                (num * 1000 / (den * 64)) as u32
            }
        };
        let mean = mean_permille(self.sum_correct, u64::from(frames));
        let steady = mean_permille(self.steady_sum, u64::from(self.steady_frames));
        let vis_all = (self.vis_sum * 1000 / (u64::from(frames) * 64)) as u32;
        let spot_mean = if self.spot_frames == 0 {
            1000
        } else {
            (self.spot_vis_sum * 1000 / (u64::from(self.spot_frames) * 64)) as u32
        };
        let spot_min = u32::from(if self.spot_frames == 0 {
            64
        } else {
            self.spot_vis_min
        }) * 1000
            / 64;
        let spot_max = u32::from(if self.spot_frames == 0 {
            64
        } else {
            self.spot_vis_max
        }) * 1000
            / 64;
        ModeReport {
            mode,
            code,
            frames,
            digest: self.digest,
            whole_board_frames: self.whole_frames,
            spotlight_frames: self.spot_frames,
            mean_correct_permille: mean,
            steady_mean_correct_permille: steady,
            min_correct_permille: u32::from(self.min_correct) * 1000 / 64,
            cold_convey_frames: self.cold_frames.unwrap_or(0),
            move_recovery_mean_x100: if self.rec_count == 0 {
                0
            } else {
                (self.rec_sum * 100 / u64::from(self.rec_count)) as u32
            },
            move_recovery_max: self.rec_max,
            moves_measured: self.rec_count,
            moves_total: self.moves_total,
            visible_all_permille: vis_all,
            spotlight_visible_mean_permille: spot_mean,
            spotlight_visible_min_permille: spot_min,
            spotlight_visible_max_permille: spot_max,
        }
    }
}

/// Protocol-aware decoder state shared by whole-board and spotlight decoding.
pub struct DecoderState {
    word: [u8; 64],
    seen: [u8; 64],
    pub known: [u8; 64],
    pub valid: [u8; 64],
}

impl Default for DecoderState {
    fn default() -> DecoderState {
        DecoderState::new()
    }
}

impl DecoderState {
    pub const fn new() -> DecoderState {
        DecoderState {
            word: [0; 64],
            seen: [0; 64],
            known: [0; 64],
            valid: [0; 64],
        }
    }

    /// Mode A/C whole-board decode: store the latest bit per code phase (frame % 4);
    /// once all 4 phases were seen, decode the 4-bit word. Invalid words 13..=15 keep
    /// the previous known state. Accepting mixed words during a change means a square
    /// can be transiently wrong for up to 3 frames after a move.
    pub fn observe_whole(&mut self, code: PieceCode, frame: &Frame, frame_index: u32) {
        let phase = 1u8 << (frame_index % 4);
        for sq in 0..64 {
            let x = sq & 7;
            let y = 7 - (sq >> 3);
            let mut word = self.word[sq] & !phase;
            if frame.get(x, y) {
                word |= phase;
            }
            self.word[sq] = word;
            self.seen[sq] |= phase;
            if self.seen[sq] == 0x0F {
                if let Some(state) = code.decode_4bit_word(word) {
                    self.known[sq] = state;
                    self.valid[sq] = 1;
                }
            }
        }
    }

    /// Mode B/C spotlight decode: for every square whose 2x2 cell is fully inside
    /// the viewport and has no lit trail pixel, read the 4-bit cell pattern.
    pub fn observe_spot(
        &mut self,
        code: PieceCode,
        frame: &Frame,
        cam: &Camera,
        decay: &DecayLayer,
    ) {
        if !code.uses_spatial_cell() {
            return;
        }
        let ox = cam.x();
        let oy = cam.y();
        for sq in 0..64 {
            let cx = (2 * (sq & 7)) as i32;
            let cy = (2 * (7 - (sq >> 3))) as i32;
            if cx < ox || cy < oy || cx + 1 >= ox + 8 || cy + 1 >= oy + 13 {
                continue;
            }
            let mut blocked = false;
            for k in 0..4i32 {
                let px = cx + (k & 1);
                let py = cy + (k >> 1);
                if decay.is_lit(px as usize, py as usize) {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                continue;
            }
            let mut pat = 0u8;
            for k in 0..4i32 {
                let px = cx + (k & 1);
                let py = cy + (k >> 1);
                if frame.get((px - ox) as usize, (py - oy) as usize) {
                    pat |= 1 << k;
                }
            }
            if let Some(state) = code.decode_4bit_word(pat) {
                self.known[sq] = state;
                self.valid[sq] = 1;
            }
        }
    }

    pub fn correct_squares(&self, pos: &Position) -> u8 {
        let mut count = 0u8;
        for sq in 0..64 {
            if self.valid[sq] == 1 && self.known[sq] == pos.squares[sq] {
                count += 1;
            }
        }
        count
    }
}

struct Run {
    dec: DecoderState,
    t: u32,
    acc: Acc,
}

impl Run {
    fn new() -> Run {
        Run {
            dec: DecoderState::new(),
            t: 0,
            acc: Acc::new(),
        }
    }
}

fn panel_for(k: usize, pos: &Position, last: Option<&Move>) -> PanelState {
    PanelState {
        turn_black: game::side_to_move_after(k),
        eval_cp: pos.material_cp(),
        has_last: last.is_some(),
        last_from_file: last.map(|m| m.from & 7).unwrap_or(0),
        last_to_file: last.map(|m| m.to & 7).unwrap_or(0),
        occupied: pos.occupancy() as u8,
    }
}

fn spot_frame(
    decay: &mut DecayLayer,
    cam: &Camera,
    pos: &Position,
    code: PieceCode,
    t: u32,
) -> Frame {
    decay.decay();
    let canvas = render_canvas(pos, code, t);
    compose_spotlight(&canvas, decay, cam)
}

struct SpotRunner {
    code: PieceCode,
    cam: Camera,
    decay: DecayLayer,
}

impl SpotRunner {
    fn new(code: PieceCode) -> SpotRunner {
        SpotRunner {
            code,
            cam: Camera::home(),
            decay: DecayLayer::new(),
        }
    }

    fn emit(&mut self, run: &mut Run, pos: &Position) {
        let t = run.t;
        let frame = spot_frame(&mut self.decay, &self.cam, pos, self.code, t);
        run.dec
            .observe_spot(self.code, &frame, &self.cam, &self.decay);
        let correct = run.dec.correct_squares(pos);
        let visible = full_visible_squares(&self.cam).count_ones() as u8;
        run.acc.observe(&frame, correct, visible, true);
        run.t += 1;
    }

    fn goto_view(&mut self, run: &mut Run, pos: &Position, x: i32, y: i32, dwell: u32) {
        self.cam.point_at(x, y);
        while !self.cam.at_target() {
            self.cam.step();
            self.emit(run, pos);
        }
        for _ in 0..dwell {
            self.emit(run, pos);
        }
    }

    fn goto_square(&mut self, run: &mut Run, pos: &Position, sq: usize, dwell: u32) {
        self.cam.point_at_square(sq);
        while !self.cam.at_target() {
            self.cam.step();
            self.emit(run, pos);
        }
        self.decay.seed_ring(sq, RING_STRENGTH);
        for _ in 0..dwell {
            self.emit(run, pos);
        }
    }
}

/// Mode A: whole-board for every position, 48 frames per ply.
pub fn run_mode_a(code: PieceCode) -> ModeReport {
    let mut run = Run::new();
    let mut pos = Position::initial();
    for k in 0..=game::OPERA.len() {
        let mut last: Option<Move> = None;
        if k > 0 {
            let ply = game::OPERA[k - 1];
            pos.apply_move(&ply.mv);
            last = Some(ply.mv);
            run.acc.mark_position_change();
        }
        let panel = panel_for(k, &pos, last.as_ref());
        for _ in 0..PLY_FRAMES_WHOLE {
            let t = run.t;
            let frame = render_whole_board(&pos, code, t, &panel);
            run.dec.observe_whole(code, &frame, t);
            let correct = run.dec.correct_squares(&pos);
            run.acc.observe(&frame, correct, 64, false);
            run.t += 1;
        }
    }
    run.acc.finish("A", code.name())
}

/// Mode B: cold tour of the initial position, then per ply: focus destination,
/// focus origin, full-coverage snake tour. Spotlight code is Spatial2x2.
pub fn run_mode_b() -> ModeReport {
    let mut run = Run::new();
    let mut spot = SpotRunner::new(PieceCode::Spatial2x2);
    let mut pos = Position::initial();
    let stops = tour_stops();
    for &(x, y) in &stops {
        spot.goto_view(&mut run, &pos, x, y, COLD_TOUR_DWELL);
    }
    for ply in game::OPERA.iter() {
        pos.apply_move(&ply.mv);
        run.acc.mark_position_change();
        spot.decay.seed_ripple(ply.mv.to as usize, MOVE_TO_STRENGTH);
        spot.decay
            .seed_ripple(ply.mv.from as usize, MOVE_FROM_STRENGTH);
        spot.goto_square(&mut run, &pos, ply.mv.to as usize, FOCUS_DWELL);
        spot.goto_square(&mut run, &pos, ply.mv.from as usize, FOCUS_DWELL);
        for &(x, y) in &stops {
            spot.goto_view(&mut run, &pos, x, y, TOUR_DWELL);
        }
    }
    run.acc.finish("B", PieceCode::Spatial2x2.name())
}

/// Mode C: idle on whole-board (IDLE_FRAMES, Binary4), spotlight during thinking
/// (focus destination, focus origin, coverage tour; Spatial2x2), then the move is
/// applied and the next idle block shows the new position.
pub fn run_mode_c(whole_code: PieceCode) -> ModeReport {
    let mut run = Run::new();
    let mut spot = SpotRunner::new(PieceCode::Spatial2x2);
    let mut pos = Position::initial();
    let stops = tour_stops();
    for k in 0..=game::OPERA.len() {
        let mut last: Option<Move> = None;
        if k > 0 {
            let ply = game::OPERA[k - 1];
            pos.apply_move(&ply.mv);
            last = Some(ply.mv);
            run.acc.mark_position_change();
        }
        let panel = panel_for(k, &pos, last.as_ref());
        for _ in 0..IDLE_FRAMES {
            let t = run.t;
            let frame = render_whole_board(&pos, whole_code, t, &panel);
            run.dec.observe_whole(whole_code, &frame, t);
            let correct = run.dec.correct_squares(&pos);
            run.acc.observe(&frame, correct, 64, false);
            run.t += 1;
        }
        if k < game::OPERA.len() {
            let next = game::OPERA[k];
            spot.goto_square(&mut run, &pos, next.mv.to as usize, FOCUS_DWELL);
            spot.goto_square(&mut run, &pos, next.mv.from as usize, FOCUS_DWELL);
            for &(x, y) in &stops {
                spot.goto_view(&mut run, &pos, x, y, TOUR_DWELL);
            }
        }
    }
    run.acc.finish("C", "binary4+spatial2x2")
}

// ---------------------------------------------------------------------------
// Fixture strips for human review (caller-provided frame slices, no allocation)
// ---------------------------------------------------------------------------

/// Mode A fixture strip: 4 consecutive frames (all 4 Binary4 phases) of the fixture.
pub fn mode_a_fixture_strip(out: &mut [Frame]) -> usize {
    let pos = game::fixture();
    let k = game::FIXTURE_PLIES;
    let last = game::OPERA[k - 1].mv;
    let panel = panel_for(k, &pos, Some(&last));
    let mut n = 0;
    for i in 0..4u32 {
        if n >= out.len() {
            break;
        }
        out[n] = render_whole_board(&pos, PieceCode::Binary4, i, &panel);
        n += 1;
    }
    n
}

fn push_spot_stop(
    spot: &mut SpotRunner,
    pos: &Position,
    t: &mut u32,
    out: &mut [Frame],
    n: &mut usize,
    target: usize,
) -> bool {
    spot.cam.point_at_square(target);
    while !spot.cam.at_target() {
        spot.cam.step();
        let frame = spot_frame(&mut spot.decay, &spot.cam, pos, spot.code, *t);
        *t += 1;
        if *n < out.len() {
            out[*n] = frame;
            *n += 1;
        } else {
            return false;
        }
    }
    spot.decay.seed_ring(target, RING_STRENGTH);
    for _ in 0..4 {
        let frame = spot_frame(&mut spot.decay, &spot.cam, pos, spot.code, *t);
        *t += 1;
        if *n < out.len() {
            out[*n] = frame;
            *n += 1;
        } else {
            return false;
        }
    }
    true
}

/// Mode B fixture strip: 12 frames. Ripples seeded at the fixture's last move
/// (a8-d8); the camera pans to d8 (destination), dwells 4 frames, pans to a8
/// (origin), dwells 4 frames.
pub fn mode_b_fixture_strip(out: &mut [Frame]) -> usize {
    let pos = game::fixture();
    let last = game::OPERA[game::FIXTURE_PLIES - 1].mv;
    let mut spot = SpotRunner::new(PieceCode::Spatial2x2);
    let mut t = 0u32;
    let mut n = 0usize;
    spot.decay.seed_ripple(last.to as usize, MOVE_TO_STRENGTH);
    spot.decay
        .seed_ripple(last.from as usize, MOVE_FROM_STRENGTH);
    if !push_spot_stop(&mut spot, &pos, &mut t, out, &mut n, last.to as usize) {
        return n;
    }
    push_spot_stop(&mut spot, &pos, &mut t, out, &mut n, last.from as usize);
    n
}

/// Mode C fixture strip. First 8 frames: 4 whole-board idle frames of the fixture,
/// then spotlight pan to the next move's destination (d7) + 2 dwell frames with a
/// ring ripple (4 spotlight frames). The move (13.Rxd7) is then applied and the
/// remaining slice frames are whole-board frames of the new position (8 with a
/// 16-frame slice, giving 16 frames total).
pub fn mode_c_fixture_strip(out: &mut [Frame]) -> usize {
    let pos = game::fixture();
    let k = game::FIXTURE_PLIES;
    let last = game::OPERA[k - 1].mv;
    let panel = panel_for(k, &pos, Some(&last));
    let mut spot = SpotRunner::new(PieceCode::Spatial2x2);
    let mut t = 0u32;
    let mut n = 0usize;
    for _ in 0..4 {
        if n >= out.len() {
            return n;
        }
        out[n] = render_whole_board(&pos, PieceCode::Binary4, t, &panel);
        n += 1;
        t += 1;
    }
    let next = game::OPERA[k].mv;
    let target = next.to as usize;
    spot.cam.point_at_square(target);
    while !spot.cam.at_target() {
        if n >= out.len() {
            return n;
        }
        spot.cam.step();
        out[n] = spot_frame(&mut spot.decay, &spot.cam, &pos, spot.code, t);
        n += 1;
        t += 1;
    }
    spot.decay.seed_ring(target, RING_STRENGTH);
    let mut dwell = 0;
    while dwell < 2 {
        if n >= out.len() {
            return n;
        }
        out[n] = spot_frame(&mut spot.decay, &spot.cam, &pos, spot.code, t);
        n += 1;
        t += 1;
        dwell += 1;
    }
    let mut next_pos = pos;
    next_pos.apply_move(&next);
    let next_panel = panel_for(k + 1, &next_pos, Some(&next));
    while n < out.len() {
        out[n] = render_whole_board(&next_pos, PieceCode::Binary4, t, &next_panel);
        n += 1;
        t += 1;
    }
    n
}

/// Code strip for human review. Temporal codes: up to 3 frames, row y = state
/// (0..=12), column x = time step (frame * 8 + x), pixel = code bit. Spatial2x2:
/// one frame, row y = state, columns 0..3 = the 4 cell pattern bits.
pub fn code_strip(code: PieceCode, out: &mut [Frame]) -> usize {
    if out.is_empty() {
        return 0;
    }
    if code.uses_spatial_cell() {
        let mut frame = Frame::EMPTY;
        for state in 0..13usize {
            let pat = code.cell_pattern(state as u8, 0);
            for k in 0..4usize {
                if (pat >> k) & 1 == 1 {
                    frame.set(k, state, true);
                }
            }
        }
        out[0] = frame;
        return 1;
    }
    let n = out.len().min(3);
    for (slice, slot) in out.iter_mut().take(n).enumerate() {
        let mut frame = Frame::EMPTY;
        for y in 0..13usize {
            for x in 0..8usize {
                let t = (slice * 8 + x) as u32;
                if code.temporal_bit(y as u8, t) {
                    frame.set(x, y, true);
                }
            }
        }
        *slot = frame;
    }
    n
}

/// Dither strip: up to 8 frames, column x shows grey level x of 8 levels (D = 7)
/// under ordered temporal dithering (2x2 Bayer offset).
pub fn dither_strip(out: &mut [Frame]) -> usize {
    let n = out.len().min(8);
    for (fi, slot) in out.iter_mut().take(n).enumerate() {
        let mut frame = Frame::EMPTY;
        for y in 0..13usize {
            for x in 0..8usize {
                if dither_pixel(x as u32, 8, fi as u32, x as u32, y as u32) {
                    frame.set(x, y, true);
                }
            }
        }
        *slot = frame;
    }
    n
}
