use matrix_sim::ascii::{frame_ascii, FRAME_ASCII_BYTES};
use matrix_sim::board::{
    black, sq, white, Position, BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK, STATES,
};
use matrix_sim::camera::{tour_stops, Camera, CAM_X_MAX, CAM_Y_MAX};
use matrix_sim::code::{
    build_huffman_table, huffman_entry, PieceCode, HUFFMAN, STATE_COUNT, TEMPORAL_CODES,
};
use matrix_sim::decay::{DecayLayer, DECAY_MAX, TRAIL_THRESHOLD};
use matrix_sim::dither::{
    bayer_offset_2x2, dark_gap_frames, dither_pixel, max_levels, spatial_cell_levels,
};
use matrix_sim::frame::{Frame, HEIGHT, PIXEL_COUNT, WIDTH};
use matrix_sim::game;
use matrix_sim::hash::{fnv32, fnv64};
use matrix_sim::measure::{recognise, recognition_frames, states_within};
use matrix_sim::mode::{full_visible_squares, touched_squares};

#[test]
fn frame_is_8x13_binary() {
    assert_eq!((WIDTH, HEIGHT, PIXEL_COUNT), (8, 13, 104));
    let mut f = Frame::EMPTY;
    assert_eq!(f.count_on(), 0);
    f.set(0, 0, true);
    f.set(7, 12, true);
    f.set(3, 5, true);
    assert_eq!(f.count_on(), 3);
    assert!(f.get(0, 0) && f.get(7, 12) && f.get(3, 5));
    assert!(!f.get(1, 0));
    assert_eq!(f.rows[0], 1);
    assert_eq!(f.rows[12], 0x80);
    f.set(3, 5, false);
    assert_eq!(f.count_on(), 2);
    assert_eq!(f.rows[5], 0);
    let g = Frame::from_rows([0xFF; HEIGHT]);
    assert_eq!(f.or_with(&g).count_on(), PIXEL_COUNT as u32);
    assert_eq!(g.xor_with(&f).count_on(), 102);
}

#[test]
fn hash_standard_vectors() {
    assert_eq!(fnv64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv32(b""), 0x811c_9dc5);
    assert_eq!(fnv32(b"a"), 0xe40c_292c);
}

#[test]
fn board_initial_position() {
    let pos = Position::initial();
    assert_eq!(pos.occupancy(), 32);
    assert_eq!(pos.material_cp(), 0);
    assert_eq!(pos.counts(), [32, 8, 2, 2, 2, 1, 1, 8, 2, 2, 2, 1, 1]);
    assert_eq!(pos.at(sq(0, 0)), white(ROOK));
    assert_eq!(pos.at(sq(4, 0)), white(KING));
    assert_eq!(pos.at(sq(3, 0)), white(QUEEN));
    assert_eq!(pos.at(sq(0, 1)), white(PAWN));
    assert_eq!(pos.at(sq(7, 7)), black(ROOK));
    assert_eq!(pos.at(sq(4, 7)), black(KING));
    assert_eq!(pos.at(sq(3, 7)), black(QUEEN));
    assert_eq!(pos.at(sq(4, 4)), 0);
    assert_eq!(pos.counts().iter().sum::<u16>(), 64);
}

#[test]
fn board_move_capture_and_promotion() {
    let mut pos = Position::empty();
    pos.set(sq(4, 1), white(PAWN));
    pos.apply_move(&matrix_sim::board::Move::normal(sq(4, 1), sq(4, 3)));
    assert_eq!(pos.at(sq(4, 1)), 0);
    assert_eq!(pos.at(sq(4, 3)), white(PAWN));
    // capture overwrites the target
    pos.set(sq(4, 4), black(PAWN));
    pos.apply_move(&matrix_sim::board::Move::normal(sq(4, 3), sq(4, 4)));
    assert_eq!(pos.at(sq(4, 4)), white(PAWN));
    assert_eq!(pos.occupancy(), 1);
    // white promotion to queen
    pos.set(sq(0, 6), white(PAWN));
    pos.apply_move(&matrix_sim::board::Move::promotion(
        sq(0, 6),
        sq(0, 7),
        QUEEN,
    ));
    assert_eq!(pos.at(sq(0, 7)), white(QUEEN));
    // black promotion to knight
    pos.set(sq(1, 1), black(PAWN));
    pos.apply_move(&matrix_sim::board::Move::promotion(
        sq(1, 1),
        sq(1, 0),
        KNIGHT,
    ));
    assert_eq!(pos.at(sq(1, 0)), black(KNIGHT));
    // material: white Q 900 + P 100 against black N 300
    assert_eq!(pos.material_cp(), 700);
}

#[test]
fn game_script_every_move_starts_from_occupied_square() {
    let mut pos = Position::initial();
    for (i, ply) in game::OPERA.iter().enumerate() {
        assert_ne!(
            pos.at(ply.mv.from),
            0,
            "ply {} moves from an empty square",
            i
        );
        pos.apply_move(&ply.mv);
    }
    // final position after 17.Rd8#: 20 pieces remain (verified by replay)
    assert_eq!(pos.occupancy(), 20);
}

#[test]
fn game_side_to_move_handles_split_castling() {
    assert!(!game::side_to_move_after(0));
    assert!(game::side_to_move_after(1));
    assert!(!game::side_to_move_after(22)); // after 12.Ke1-c1 the rook half-move is still White's
    assert!(!game::side_to_move_after(23)); // after Ra1-d1, 12...Rd8 is next (Black)
    assert!(game::side_to_move_after(24)); // after 12...Rd8 -> White to move
    assert!(!game::side_to_move_after(25)); // after 13.Rxd7 -> Black to move
    assert!(game::side_to_move_after(game::OPERA.len()));
}

#[test]
fn fixture_position_measurements() {
    let pos = game::fixture();
    assert_eq!(game::FIXTURE_PLIES, 25);
    assert_eq!(pos.occupancy(), 25);
    assert_eq!(pos.material_cp(), -100);
    let counts = pos.counts();
    assert_eq!(counts[0], 39);
    assert_eq!(counts.iter().filter(|&&c| c > 0).count(), 12); // every state except a white knight
    assert_eq!(counts[2], 0);
    assert_eq!(pos.digest(), 0x8a34_945c_94f2_0912);
    // fixture is after 12...Ra8-d8: black rook on d8, a8 now empty
    assert_eq!(pos.at(sq(3, 7)), black(ROOK));
    assert_eq!(pos.at(sq(0, 7)), 0);
    assert_eq!(pos.at(sq(6, 3)), white(BISHOP));
    assert_eq!(pos.at(sq(1, 4)), white(BISHOP));
}

#[test]
fn huffman_const_table_equals_deterministic_builder() {
    assert_eq!(build_huffman_table(), HUFFMAN);
    // prefix-free and complete (Kraft sum == 1 over 6-bit units)
    let mut kraft = 0u32;
    for s in 0..STATE_COUNT {
        let (len, code) = huffman_entry(s);
        assert!((1..=6).contains(&len));
        assert_eq!(code >> len, 0, "code bits must fit the length");
        kraft += 1 << (6 - len);
        for other in 0..STATE_COUNT {
            if other == s {
                continue;
            }
            let (olen, ocode) = huffman_entry(other);
            if olen >= len {
                assert_ne!(
                    ocode >> (olen - len),
                    code,
                    "{} is a prefix of {}",
                    s,
                    other
                );
            }
        }
    }
    assert_eq!(kraft, 64);
    assert_eq!(huffman_entry(0), (1, 0)); // empty = single 0 bit
    assert_eq!(huffman_entry(1), (3, 0b100));
    assert_eq!(huffman_entry(7), (3, 0b101));
}

#[test]
fn code_binary4_roundtrip_and_invalids() {
    let code = PieceCode::Binary4;
    for state in 0..STATE_COUNT {
        let mut word = 0u8;
        for phase in 0..4u32 {
            if code.temporal_bit(state, phase) {
                word |= 1 << phase;
            }
        }
        assert_eq!(word, state);
        assert_eq!(code.decode_4bit_word(word), Some(state));
    }
    assert_eq!(code.decode_4bit_word(13), None);
    assert_eq!(code.decode_4bit_word(15), None);
    // empty square is always off in every code
    for code in TEMPORAL_CODES {
        for t in 0..26u32 {
            assert!(
                !code.temporal_bit(0, t),
                "{} lights an empty square",
                code.name()
            );
        }
    }
}

#[test]
fn code_bit_semantics() {
    // Binary4 state 5 = 0101 -> bits LSB first: 1,0,1,0
    let b4 = PieceCode::Binary4;
    let bits: Vec<bool> = (0..4).map(|t| b4.temporal_bit(5, t)).collect();
    assert_eq!(bits, vec![true, false, true, false]);
    // Pulse12: state 3 pulses only at slot 2
    let p = PieceCode::Pulse12;
    for t in 0..12u32 {
        assert_eq!(p.temporal_bit(3, t), t == 2);
    }
    // Thermo13: state 12 on for 12 frames then off; state 1 on only at frame 0
    let th = PieceCode::Thermo13;
    assert!(th.temporal_bit(12, 11));
    assert!(!th.temporal_bit(12, 12));
    assert!(th.temporal_bit(1, 0));
    assert!(!th.temporal_bit(1, 1));
    // Huffman: pawn = 3-bit word repeated (100 / 101)
    let h = PieceCode::HuffmanVar;
    let wbits: Vec<bool> = (0..6).map(|t| h.temporal_bit(1, t)).collect();
    assert_eq!(wbits, vec![true, false, false, true, false, false]);
    let bbits: Vec<bool> = (0..3).map(|t| h.temporal_bit(7, t)).collect();
    assert_eq!(bbits, vec![true, false, true]);
    // Spatial2x2: cell pattern is the state itself
    let s = PieceCode::Spatial2x2;
    for state in 0..STATE_COUNT {
        assert_eq!(s.cell_pattern(state, 0), state);
        assert_eq!(s.decode_4bit_word(state), Some(state));
    }
    assert_eq!(b4.cell_pattern(1, 0), 0x0F); // state 1 bit0 = 1 -> whole cell lit
    assert_eq!(b4.cell_pattern(2, 0), 0); // state 2 bit0 = 0 -> cell dark
                                          // bits per frame: temporal 1, spatial 4
    assert_eq!(b4.bits_per_frame(), 1);
    assert_eq!(s.bits_per_frame(), 4);
    assert_eq!(s.period(), 1);
    assert_eq!(b4.period(), 4);
    assert_eq!(h.period(), 0);
}

#[test]
fn temporal_codes_cannot_exceed_two_states_per_frame() {
    // Sanity: one binary pixel per frame gives at most 2^n distinct prefixes in n
    // frames, so no temporal code can distinguish 13 states within 2 frames, and
    // within 4 frames at least 13 states need 13 <= 2^4 = 16 slots.
    for code in TEMPORAL_CODES {
        assert!(states_within(code, 1) <= 2, "{}", code.name());
        assert!(states_within(code, 2) <= 4, "{}", code.name());
        assert!(states_within(code, 4) >= 3, "{}", code.name());
        assert_eq!(states_within(code, 13), 13, "{}", code.name());
    }
    assert_eq!(states_within(PieceCode::Spatial2x2, 1), 13);
}

#[test]
fn recognition_table_numbers() {
    let b4 = recognise(PieceCode::Binary4);
    assert_eq!(b4.states, 13);
    assert_eq!(b4.mean_phase0_x100, 376);
    assert_eq!(b4.max_phase0, 4);
    assert_eq!(b4.mean_sweep_x100, 382);
    assert_eq!(b4.max_sweep, 4);
    assert_eq!(b4.weighted_mean_x100, 384);
    assert_eq!(b4.unrecognised_pairs, 0);
    assert_eq!(b4.states_within, [0, 0, 0, 3, 13, 13]);

    let p = recognise(PieceCode::Pulse12);
    assert_eq!(p.mean_phase0_x100, 692);
    assert_eq!(p.max_phase0, 12);
    assert_eq!(p.mean_sweep_x100, 692);
    assert_eq!(p.max_sweep, 12);
    assert_eq!(p.weighted_mean_x100, 865);
    assert_eq!(p.unrecognised_pairs, 0);

    let th = recognise(PieceCode::Thermo13);
    assert_eq!(th.mean_phase0_x100, 692);
    assert_eq!(th.max_phase0, 12);
    assert_eq!(th.mean_sweep_x100, 778);
    assert_eq!(th.max_sweep, 13);
    assert_eq!(th.weighted_mean_x100, 364);

    let h = recognise(PieceCode::HuffmanVar);
    assert_eq!(h.mean_phase0_x100, 469);
    assert_eq!(h.max_phase0, 6);
    assert_eq!(h.mean_sweep_x100, 457);
    assert_eq!(h.max_sweep, 7);
    assert_eq!(h.weighted_mean_x100, 256);
    assert_eq!(h.unrecognised_pairs, 0);
    assert_eq!(h.states_within, [0, 1, 1, 3, 3, 9]);
    assert_eq!(h.period_frames, 0);

    let s = recognise(PieceCode::Spatial2x2);
    assert_eq!(s.mean_phase0_x100, 100);
    assert_eq!(s.max_phase0, 1);
    assert_eq!(s.weighted_mean_x100, 100);
    assert_eq!(s.states_within, [0, 13, 13, 13, 13, 13]);

    // Huffman is best on frequency-weighted average; Binary4 is best worst-case
    // among temporal codes at phase 0.
    assert!(h.weighted_mean_x100 < b4.weighted_mean_x100);
    assert!(b4.max_phase0 < h.max_phase0);
    assert_eq!(recognition_frames(PieceCode::Thermo13, 0, 0), Some(1));
    assert_eq!(recognition_frames(PieceCode::Binary4, 12, 0), Some(4));
}

#[test]
fn camera_clamps_and_reaches_targets() {
    let mut cam = Camera::home();
    assert_eq!((cam.x(), cam.y()), (0, 0));
    assert!(cam.at_target());
    cam.point_at(99, 99);
    for _ in 0..8 {
        cam.step();
    }
    assert!(cam.at_target());
    assert_eq!((cam.x(), cam.y()), (CAM_X_MAX, CAM_Y_MAX));
    cam.point_at(-5, -5);
    for _ in 0..8 {
        cam.step();
    }
    assert_eq!((cam.x(), cam.y()), (0, 0));
    // pointing at h8 (sq 63) clamps to the top-right viewport position
    cam.point_at_square(63);
    let mut steps = 0;
    while cam.step() {
        steps += 1;
        assert!(steps < 10);
    }
    assert_eq!((cam.x(), cam.y()), (8, 0));
    // pointing at a1 (sq 0) clamps to the bottom-left viewport position
    cam.point_at_square(0);
    let mut steps = 0;
    while cam.step() {
        steps += 1;
        assert!(steps < 10);
    }
    assert_eq!((cam.x(), cam.y()), (0, 3));
}

#[test]
fn camera_tour_covers_all_squares() {
    let stops = tour_stops();
    assert_eq!(stops.len(), 6);
    let mut union = 0u64;
    for &(x, y) in &stops {
        let mut cam = Camera::home();
        cam.point_at(x, y);
        while cam.step() {}
        assert_eq!((cam.x(), cam.y()), (x, y));
        let full = full_visible_squares(&cam);
        assert_eq!(full.count_ones(), 24, "stop ({},{})", x, y);
        // touched squares include partial cells at the viewport border
        assert!(touched_squares(&cam).count_ones() >= 24);
        union |= full;
    }
    assert_eq!(union, u64::MAX);
}

#[test]
fn decay_ripple_levels_and_threshold() {
    let mut d = DecayLayer::new();
    assert_eq!(d.lit_count(), 0);
    d.seed_ripple(28, 15); // e4 (file 4, rank 3) -> cell top-left (8, 8)
                           // cell pixels: ring 0 = 15
    assert_eq!(d.level[8 * 16 + 8], 15);
    assert_eq!(d.level[9 * 16 + 9], 15);
    // ring 1 = 10, ring 2 = 5, outside ring 2 = 0
    assert_eq!(d.level[8 * 16 + 10], 10); // ring 1: dx = +2
    assert_eq!(d.level[8 * 16 + 11], 5); // ring 2: dx = +3
    assert_eq!(d.level[8 * 16 + 12], 0); // outside ring 2
    assert_eq!(DECAY_MAX, 15);
    assert_eq!(TRAIL_THRESHOLD, 4);
    for _ in 0..7 {
        d.decay();
    }
    // after 7 decays: ring0 = 8, ring1 = 3 (dark), ring2 = 0
    assert_eq!(d.level[8 * 16 + 8], 8);
    assert!(!d.is_lit(10, 8));
    assert!(d.is_lit(8, 8));
    for _ in 0..4 {
        d.decay();
    }
    assert_eq!(d.level[8 * 16 + 8], 4);
    assert!(d.is_lit(8, 8));
    d.decay();
    assert_eq!(d.level[8 * 16 + 8], 3);
    assert!(!d.is_lit(8, 8));
    assert_eq!(d.lit_count(), 0);
}

#[test]
fn decay_ring_spares_own_cell_and_corners() {
    let mut d = DecayLayer::new();
    d.seed_ring(0, 12); // a1: cell (0, 14)
    for k in 0..4 {
        let px = k & 1;
        let py = 14 + (k >> 1);
        assert_eq!(d.level[py * 16 + px], 0, "own cell must stay dark");
    }
    // ring 1 inside bounds: (2, 14) = 12; ring 2 clipped at the canvas edge
    assert_eq!(d.level[14 * 16 + 2], 12);
    assert!(d.lit_count() > 0);
    // a corner-high square must not panic when the ring leaves the canvas
    d.seed_ring(63, 12); // h8: cell (14, 0); ring 1 at (13, 0..=2) and (14..=15, 2)
    assert_eq!(d.level[14], 0);
    assert_eq!(d.level[16 + 13], 12);
    assert_eq!(d.level[2 * 16 + 15], 12);
}

#[test]
fn dither_level_math() {
    assert_eq!(max_levels(60, 60), 2);
    assert_eq!(max_levels(60, 50), 2);
    assert_eq!(max_levels(60, 90), 2);
    assert_eq!(max_levels(120, 60), 3);
    assert_eq!(max_levels(240, 60), 5);
    assert_eq!(max_levels(480, 60), 9);
    assert_eq!(max_levels(480, 90), 6);
    assert!(max_levels(u32::MAX, 9000) >= 2);
    assert_eq!(spatial_cell_levels(), 5);
    assert_eq!(dark_gap_frames(5), 4);
    assert_eq!(dark_gap_frames(2), 1);
    // bayer offsets are a permutation of 0..4
    let mut seen = [false; 4];
    for y in 0..2u32 {
        for x in 0..2u32 {
            let o = bayer_offset_2x2(x, y);
            assert!(o < 4 && !seen[o as usize]);
            seen[o as usize] = true;
        }
    }
    // mean brightness over one period is exactly k / D (on-frame count == k)
    for levels in [2u32, 3, 4, 5, 8, 9, 16, 17] {
        for k in 0..levels {
            let mut on = 0u32;
            for f in 0..(levels - 1) {
                if dither_pixel(k, levels, f, 1, 2) {
                    on += 1;
                }
            }
            assert_eq!(on, k, "levels={} k={}", levels, k);
        }
    }
}

#[test]
fn ascii_frame_format() {
    let mut f = Frame::EMPTY;
    f.set(0, 0, true);
    f.set(7, 12, true);
    let mut buf = [b'?'; FRAME_ASCII_BYTES];
    let n = frame_ascii(&f, &mut buf).expect("buffer big enough");
    assert_eq!(n, 117);
    let text = std::str::from_utf8(&buf[..n]).unwrap();
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    assert_eq!(lines.len(), 13);
    assert!(lines.iter().all(|l| l.len() == 8));
    assert_eq!(lines[0], "#.......");
    assert_eq!(lines[1], "........");
    assert_eq!(lines[12], ".......#");
    let mut small = [0u8; 10];
    assert!(frame_ascii(&f, &mut small).is_none());
}

#[test]
fn state_constants_are_consistent() {
    assert_eq!(STATES, 13);
    assert_eq!(black(PAWN), 7);
    assert_eq!(black(KING), 12);
    assert_eq!(matrix_sim::board::kind_of(black(BISHOP)), BISHOP);
    assert!(matrix_sim::board::is_black(black(PAWN)));
    assert!(!matrix_sim::board::is_black(white(KING)));
    assert_eq!(matrix_sim::board::state_name(0), "empty");
    assert_eq!(matrix_sim::board::state_name(12), "bK");
}
