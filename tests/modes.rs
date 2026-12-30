use matrix_sim::board::{Move, Position};
use matrix_sim::code::PieceCode;
use matrix_sim::experiment::{
    code_strip, dither_strip, mode_a_fixture_strip, mode_b_fixture_strip, mode_c_fixture_strip,
    run_mode_a, run_mode_b, run_mode_c, DecoderState, ModeReport, IDLE_FRAMES, PLY_FRAMES_WHOLE,
};
use matrix_sim::frame::Frame;
use matrix_sim::game;
use matrix_sim::mode::{
    compose_spotlight, render_canvas, render_panel, render_whole_board, PanelState,
};

fn panel_initial() -> PanelState {
    PanelState {
        turn_black: false,
        eval_cp: 0,
        has_last: false,
        last_from_file: 0,
        last_to_file: 0,
        occupied: 32,
    }
}

#[test]
fn mode_a_initial_frame_bits() {
    let pos = Position::initial();
    let panel = panel_initial();
    let f = render_whole_board(&pos, PieceCode::Binary4, 0, &panel);
    // Board rows (row 0 = rank 8, row 7 = rank 1): Binary4 phase 0 = LSB of state.
    // rank 8: R N B Q K B N R -> 10,8,9,11,12,9,8,10 -> bits 0,0,1,1,0,1,0,0 = 0x2C
    assert_eq!(f.rows[0], 0x2C);
    assert_eq!(f.rows[1], 0xFF); // black pawns 7 -> bit0 = 1
    assert_eq!(f.rows[2], 0);
    assert_eq!(f.rows[3], 0);
    assert_eq!(f.rows[4], 0);
    assert_eq!(f.rows[5], 0);
    assert_eq!(f.rows[6], 0xFF); // white pawns 1 -> bit0 = 1
    assert_eq!(f.rows[7], 0x2C); // rank 1: R N B Q K B N R -> 4,2,3,5,6,3,2,4
                                 // Panel rows 8..12
    assert_eq!(f.rows[8], 0x0F); // White to move: cols 0..3
    assert_eq!(f.rows[9], 0x01); // ticker dot at col 0 at frame 0
    assert_eq!(f.rows[10], 0x0F); // eval 0 -> 4 columns
    assert_eq!(f.rows[11], 0x00); // no last move yet
    assert_eq!(f.rows[12], 0xFF); // 32 occupied -> 8 columns
}

#[test]
fn mode_a_four_frames_encode_all_states() {
    // Take a position with every state except wN (fixture) and check the 4-frame
    // phase word equals the state on every square.
    let pos = game::fixture();
    let panel = panel_initial();
    for sq in 0..64u8 {
        let mut word = 0u8;
        for t in 0..4u32 {
            let f = render_whole_board(&pos, PieceCode::Binary4, t, &panel);
            if f.get((sq & 7) as usize, 7 - (sq >> 3) as usize) {
                word |= 1 << t;
            }
        }
        assert_eq!(word, pos.at(sq), "square {}", sq);
    }
}

#[test]
fn panel_rows_eval_turn_ticker_and_markers() {
    let mut panel = PanelState {
        turn_black: true,
        eval_cp: -100,
        has_last: true,
        last_from_file: 2,
        last_to_file: 5,
        occupied: 25,
    };
    assert_eq!(panel.eval_lit(), 3);
    let mut f = Frame::EMPTY;
    render_panel(&panel, 4, &mut f);
    assert_eq!(f.rows[8], 0xF0); // black to move
    assert_eq!(f.rows[9], 0x04); // (4 / 2) % 8 = 2
    assert_eq!(f.rows[10], 0x07); // 3 columns
    assert_eq!(f.rows[11], 0x24); // files 2 and 5
    assert_eq!(f.rows[12], 0x3F); // 25 / 4 = 6 columns

    panel.eval_cp = 400;
    assert_eq!(panel.eval_lit(), 8);
    panel.eval_cp = -400;
    assert_eq!(panel.eval_lit(), 0);
    panel.eval_cp = 10_000;
    assert_eq!(panel.eval_lit(), 8);
    panel.eval_cp = -10_000;
    assert_eq!(panel.eval_lit(), 0);
    panel.eval_cp = 0;
    assert_eq!(panel.eval_lit(), 4);
    panel.has_last = false;
    let mut g = Frame::EMPTY;
    render_panel(&panel, 16, &mut g);
    assert_eq!(g.rows[9], 0x01); // ticker wraps: (16 / 2) % 8 = 0
    assert_eq!(g.rows[11], 0x00); // no last-move markers
}

#[test]
fn mode_b_canvas_and_viewport_mapping() {
    let pos = game::fixture();
    let canvas = render_canvas(&pos, PieceCode::Spatial2x2, 0);
    // a2 white pawn (state 1 = 0001): cell at (0, 12): only top-left pixel lit
    assert_eq!(canvas[12 * 16], 1);
    assert_eq!(canvas[12 * 16 + 1], 0);
    assert_eq!(canvas[13 * 16], 0);
    assert_eq!(canvas[13 * 16 + 1], 0);
    // d8 black rook (state 10 = 1010): cell at (6, 0): top-right and bottom-right lit
    assert_eq!(canvas[6], 0);
    assert_eq!(canvas[7], 1);
    assert_eq!(canvas[16 + 6], 0);
    assert_eq!(canvas[16 + 7], 1);
    // empty square a8 (state 0): cell at (0, 0) all dark
    assert_eq!(canvas[0], 0);
    assert_eq!(canvas[1], 0);
    assert_eq!(canvas[16], 0);
    assert_eq!(canvas[17], 0);

    // Viewport at y = 3 shows canvas rows 3..15: a2 cell rows 12,13 map to 9,10
    let mut cam = matrix_sim::camera::Camera::home();
    cam.point_at(0, 3);
    while cam.step() {}
    let decay = matrix_sim::decay::DecayLayer::new();
    let frame = compose_spotlight(&canvas, &decay, &cam);
    assert!(frame.get(0, 9));
    assert!(!frame.get(1, 9));
    assert!(!frame.get(0, 10));
    assert!(!frame.get(1, 10));
    // Viewport at y = 0 does not include canvas rows 13 (cut off): a2 bottom half invisible
    cam.point_at(0, 0);
    while cam.step() {}
    let frame2 = compose_spotlight(&canvas, &decay, &cam);
    assert!(frame2.get(0, 12));
    assert!(!frame2.get(1, 12));
    // the cell's bottom half (canvas row 13) is cut off at cam y = 0, so the
    // top-left-of-cell case loses the bottom-left pixel when it would be lit
    let pos2 = Position::empty();
    let _ = pos2;
}

#[test]
fn spotlight_compose_or_combines_trail() {
    let pos = Position::empty();
    let canvas = render_canvas(&pos, PieceCode::Spatial2x2, 0);
    let mut decay = matrix_sim::decay::DecayLayer::new();
    assert_eq!(
        compose_spotlight(&canvas, &decay, &matrix_sim::camera::Camera::home()).count_on(),
        0
    );
    // a trail at canvas pixel (5, 5) lights viewport pixel (5, 5) at cam (0, 0)
    decay.level[5 * 16 + 5] = 4;
    let f = compose_spotlight(&canvas, &decay, &matrix_sim::camera::Camera::home());
    assert!(f.get(5, 5));
    assert_eq!(f.count_on(), 1);
    let mut cam = matrix_sim::camera::Camera::home();
    cam.point_at(3, 2);
    while cam.step() {}
    let g = compose_spotlight(&canvas, &decay, &cam);
    assert!(g.get(2, 3)); // (5 - 3, 5 - 2)
    assert_eq!(g.count_on(), 1);
}

#[test]
fn decoder_transient_then_recovers_within_four_frames() {
    let mut pos = Position::empty();
    pos.set(28, 5); // white queen on e4 (state 5)
    pos.set(0, 4); // white rook on a1 (state 4)
    let panel = panel_initial();
    let code = PieceCode::Binary4;
    let mut dec = DecoderState::new();
    for t in 0..4u32 {
        let f = render_whole_board(&pos, code, t, &panel);
        dec.observe_whole(code, &f, t);
    }
    assert_eq!(dec.correct_squares(&pos), 64);

    // move the queen e4 -> e5 (sq 28 -> 36); the clock continues at t = 4
    pos.apply_move(&Move::normal(28, 36));
    let mut seen_correct_64_at = None;
    for i in 0..4u32 {
        let t = 4 + i;
        let f = render_whole_board(&pos, code, t, &panel);
        dec.observe_whole(code, &f, t);
        if dec.correct_squares(&pos) == 64 && seen_correct_64_at.is_none() {
            seen_correct_64_at = Some(i + 1);
        }
        assert!(dec.correct_squares(&pos) <= 64);
    }
    // This move changes only Binary4 phases 0 and 2, so the third frame after
    // the change already completes the word (worst case is four frames).
    assert_eq!(seen_correct_64_at, Some(3));
}

#[test]
fn strip_lengths_and_usage_boundaries() {
    let mut frames = [Frame::EMPTY; 16];
    assert_eq!(mode_a_fixture_strip(&mut frames), 4);
    assert_eq!(mode_b_fixture_strip(&mut frames), 12);
    assert_eq!(mode_c_fixture_strip(&mut frames), 16);
    // short slices are respected (no panic, no write past the slice)
    let mut short = [Frame::EMPTY; 3];
    assert!(mode_b_fixture_strip(&mut short) <= 3);
    let mut short2 = [Frame::EMPTY; 5];
    assert_eq!(mode_c_fixture_strip(&mut short2), 5);
    let mut short3 = [Frame::EMPTY; 2];
    assert_eq!(mode_a_fixture_strip(&mut short3), 2);

    let mut code_out = [Frame::EMPTY; 3];
    assert_eq!(code_strip(PieceCode::Binary4, &mut code_out), 3);
    assert_eq!(code_strip(PieceCode::Pulse12, &mut code_out), 3);
    assert_eq!(code_strip(PieceCode::Thermo13, &mut code_out), 3);
    assert_eq!(code_strip(PieceCode::HuffmanVar, &mut code_out), 3);
    let mut one = [Frame::EMPTY; 1];
    assert_eq!(code_strip(PieceCode::Spatial2x2, &mut one), 1);
    // spatial code strip: row y = state, columns 0..3 = pattern bits
    assert!(one[0].get(0, 1) && !one[0].get(1, 1)); // state 1 = 0001
    assert!(one[0].get(1, 3) && one[0].get(0, 3)); // state 3 = 0011
    assert!(!one[0].get(0, 0)); // empty = 0000

    let mut dither = [Frame::EMPTY; 8];
    assert_eq!(dither_strip(&mut dither), 8);
    // column 0 is level 0 -> never lit; column 7 at D=7 -> always lit
    for f in &dither {
        for y in 0..13usize {
            assert!(!f.get(0, y));
            assert!(f.get(7, y));
        }
    }
}

#[test]
fn mode_b_strip_shows_ripple_trail() {
    let pos = game::fixture();
    let mut frames = [Frame::EMPTY; 12];
    assert_eq!(mode_b_fixture_strip(&mut frames), 12);
    // Rolled to the move (a8 -> d8): camera target for d8 is (3, 0).
    // Frame 0 and 1 are the pan frames; ring is seeded after frame 1.
    let f2 = frames[2];
    let canvas = render_canvas(&pos, PieceCode::Spatial2x2, 2);
    let mut cam = matrix_sim::camera::Camera::home();
    cam.point_at(3, 0);
    while cam.step() {}
    let clean = compose_spotlight(&canvas, &matrix_sim::decay::DecayLayer::new(), &cam);
    assert!(
        f2.count_on() > clean.count_on(),
        "ring ripple must add lit pixels"
    );
    // The move-to ripple (strength 15) covers the destination's own 2x2 cell, so
    // d8's cell is fully lit at frame 2 and masked from the decoder until it fades.
    // d8 cell at canvas (6,0),(7,0),(6,1),(7,1) -> viewport (3,0),(4,0),(3,1),(4,1)
    assert!(f2.get(3, 0));
    assert!(f2.get(4, 0));
    assert!(f2.get(3, 1));
    assert!(f2.get(4, 1));
    // frame 5 (4th dwell frame) is still ringed: trail pixels remain beyond clean
    assert!(frames[5].count_on() > clean.count_on());
    // frame 8 reaches the a8 target
    // last frame: ring at a8 has faded but canvas still visible
    assert!(frames[11].count_on() > 0);
}

#[test]
fn mode_c_strip_phases() {
    let mut frames = [Frame::EMPTY; 16];
    assert_eq!(mode_c_fixture_strip(&mut frames), 16);
    // frame 0..3: whole board (panel row 12 non-zero), panel row 12 = occupancy meter
    for f in &frames[0..4] {
        assert!(f.rows[12] != 0);
    }
    // frames 4..7: spotlight (no panel rows: panel data not drawn; frames 4,5 pan)
    // after the move (frames 8..15) the whole board returns and shows the new position:
    // 13.Rxd7 moves the white rook d1->d7, so the panel changes (eval, last files)
    assert_ne!(frames[3], frames[8]);
    // ply count increases: occupancy stays 25 (capture on d7: knight on d7 captured)
    // fixture had 25 pieces; Rxd7 captures the d7 knight -> 24 then rook lands on d7 -> 24
    // occupied count is reflected only through the 5-row panel meter (floor(24/4)=6)
    assert_eq!(frames[8].rows[11] & (1 << 3), 1 << 3); // to-file d = 3
}

fn assert_report_sane(r: &ModeReport) {
    assert!(r.frames > 500);
    assert_ne!(r.digest, 0);
    assert!(r.cold_convey_frames >= 1);
    assert!(r.mean_correct_permille <= 1000);
    assert!(r.steady_mean_correct_permille <= 1000);
    assert_eq!(r.moves_total, 34);
}

#[test]
fn experiment_mode_a_report() {
    let a = run_mode_a(PieceCode::Binary4);
    assert_report_sane(&a);
    assert_eq!(a.mode, "A");
    assert_eq!(a.code, "binary4");
    assert_eq!(a.frames, 35 * PLY_FRAMES_WHOLE); // initial position + 34 plies
    assert_eq!(a.frames, 1680);
    assert_eq!(a.digest, 0x3fee_f963_3a05_b30f);
    assert_eq!(a.whole_board_frames, 1680);
    assert_eq!(a.spotlight_frames, 0);
    assert_eq!(a.cold_convey_frames, 4);
    assert_eq!(a.moves_measured, 34);
    assert_eq!(a.move_recovery_max, 4);
    assert_eq!(a.move_recovery_mean_x100, 314);
    assert_eq!(a.min_correct_permille, 0); // frame 0: decoder has no bit yet
    assert_eq!(a.mean_correct_permille, 996);
    assert_eq!(a.steady_mean_correct_permille, 998);
    assert_eq!(a.visible_all_permille, 1000);
    assert_eq!(a.spotlight_visible_mean_permille, 1000);
}

#[test]
fn experiment_mode_b_report() {
    let b = run_mode_b();
    assert_report_sane(&b);
    assert_eq!(b.mode, "B");
    assert_eq!(b.code, "spatial2x2");
    assert_eq!(b.frames, 1389);
    assert_eq!(b.digest, 0x2f58_8d79_3e7f_97b1);
    assert_eq!(b.whole_board_frames, 0);
    assert_eq!(b.spotlight_frames, 1389);
    assert_eq!(b.cold_convey_frames, 25);
    assert_eq!(b.moves_measured, 34);
    assert_eq!(b.move_recovery_mean_x100, 1773);
    assert_eq!(b.move_recovery_max, 36);
    assert_eq!(b.mean_correct_permille, 985);
    assert_eq!(b.steady_mean_correct_permille, 987);
    assert_eq!(b.min_correct_permille, 375); // 24 of 64 squares fully visible at an aligned stop
    assert_eq!(b.visible_all_permille, 349);
    assert_eq!(b.spotlight_visible_mean_permille, 349);
    assert_eq!(b.spotlight_visible_min_permille, 281); // 18 of 64 while panning
    assert_eq!(b.spotlight_visible_max_permille, 375); // 24 of 64
}

#[test]
fn experiment_mode_c_report() {
    let c = run_mode_c(PieceCode::Binary4);
    assert_report_sane(&c);
    assert_eq!(c.mode, "C");
    assert_eq!(c.code, "binary4+spatial2x2");
    assert_eq!(c.frames, 1921);
    assert_eq!(c.digest, 0x93b0_aeb5_6bcf_129c);
    assert_eq!(c.whole_board_frames, 35 * IDLE_FRAMES);
    assert_eq!(c.spotlight_frames, 1361);
    assert_eq!(c.cold_convey_frames, 4);
    assert_eq!(c.moves_measured, 34);
    assert_eq!(c.move_recovery_max, 4);
    assert_eq!(c.move_recovery_mean_x100, 317);
    assert_eq!(c.mean_correct_permille, 997);
    assert_eq!(c.steady_mean_correct_permille, 998);
    assert_eq!(c.visible_all_permille, 539);
    assert_eq!(c.spotlight_visible_mean_permille, 349);
    assert_eq!(c.spotlight_visible_min_permille, 281);
    assert_eq!(c.spotlight_visible_max_permille, 375);
}

#[test]
fn experiment_is_deterministic() {
    let a1 = run_mode_a(PieceCode::Binary4);
    let a2 = run_mode_a(PieceCode::Binary4);
    assert_eq!(a1, a2);
    let b1 = run_mode_b();
    let b2 = run_mode_b();
    assert_eq!(b1, b2);
    let c1 = run_mode_c(PieceCode::Binary4);
    let c2 = run_mode_c(PieceCode::Binary4);
    assert_eq!(c1, c2);
}

#[test]
fn mode_comparison_ordering() {
    let a = run_mode_a(PieceCode::Binary4);
    let b = run_mode_b();
    let c = run_mode_c(PieceCode::Binary4);
    // Whole-board recovers a full position fastest from cold.
    assert!(a.cold_convey_frames < b.cold_convey_frames);
    assert_eq!(a.cold_convey_frames, c.cold_convey_frames);
    // By-frame reconstructability: A and C beat B.
    assert!(a.steady_mean_correct_permille > b.steady_mean_correct_permille);
    assert!(c.steady_mean_correct_permille > b.steady_mean_correct_permille);
    // B never sees more than the aligned-stop maximum (24 of 64 = 375 permille).
    assert!(b.spotlight_visible_max_permille == 375);
    assert!(b.visible_all_permille < 400);
    // C spends part of its time on the whole board, so its mean visible fraction is between.
    assert!(c.visible_all_permille > b.visible_all_permille);
    assert!(c.visible_all_permille < a.visible_all_permille);
}
