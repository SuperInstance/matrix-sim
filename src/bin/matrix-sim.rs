//! Host harness for matrix-sim: emits PNG + ASCII frame strips into ./frames
//! and prints measured tables. Deterministic: fixed seeds, no wall-clock.

use std::env;
use std::fs;
use std::path::Path;

use matrix_sim::ascii::frame_ascii;
use matrix_sim::board::Position;
use matrix_sim::code::{PieceCode, TEMPORAL_CODES};
use matrix_sim::dither::{dark_gap_frames, max_levels, spatial_cell_levels};
use matrix_sim::experiment::{
    code_strip, dither_strip, mode_a_fixture_strip, mode_b_fixture_strip, mode_c_fixture_strip,
    run_mode_a, run_mode_b, run_mode_c, ModeReport,
};
use matrix_sim::frame::Frame;
use matrix_sim::game;
use matrix_sim::hash::fnv64;
use matrix_sim::measure::recognise;
use matrix_sim::png::{encode_strip_png, DEFAULT_GAP, DEFAULT_SCALE};

const PNG_BUF: usize = 1 << 20;
const ALL_CODES: [PieceCode; 5] = [
    PieceCode::Binary4,
    PieceCode::Pulse12,
    PieceCode::Thermo13,
    PieceCode::HuffmanVar,
    PieceCode::Spatial2x2,
];

fn strip_ascii(frames: &[Frame]) -> String {
    let mut out = String::new();
    let mut buf = [0u8; matrix_sim::ascii::FRAME_ASCII_BYTES];
    for (i, frame) in frames.iter().enumerate() {
        out.push_str(&format!("--- frame {} ---\n", i));
        if let Some(n) = frame_ascii(frame, &mut buf) {
            if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                out.push_str(text);
            }
        }
    }
    out
}

fn emit_strip(dir: &Path, name: &str, frames: &[Frame]) -> std::io::Result<()> {
    let mut buf = vec![0u8; PNG_BUF];
    let n = encode_strip_png(frames, DEFAULT_SCALE, DEFAULT_GAP, &mut buf)
        .expect("PNG encode fits the 1 MiB buffer");
    buf.truncate(n);
    fs::write(dir.join(format!("{}.png", name)), &buf)?;
    fs::write(dir.join(format!("{}.txt", name)), strip_ascii(frames))?;
    println!(
        "strip {:<26} frames={:<2} png_bytes={:<7} png_fnv64={:016x} ascii_fnv64={:016x}",
        name,
        frames.len(),
        buf.len(),
        fnv64(&buf),
        fnv64(strip_ascii(frames).as_bytes())
    );
    Ok(())
}

fn emit_all() -> std::io::Result<()> {
    let dir = Path::new("frames");
    fs::create_dir_all(dir)?;
    let mut frames = [Frame::EMPTY; 16];

    let n = mode_a_fixture_strip(&mut frames);
    emit_strip(dir, "mode_a_fixture_strip", &frames[..n])?;

    let mut frames = [Frame::EMPTY; 16];
    let n = mode_b_fixture_strip(&mut frames);
    emit_strip(dir, "mode_b_fixture_strip", &frames[..n])?;

    let mut frames = [Frame::EMPTY; 16];
    let n = mode_c_fixture_strip(&mut frames);
    emit_strip(dir, "mode_c_fixture_strip", &frames[..n])?;

    for code in TEMPORAL_CODES {
        let mut frames = [Frame::EMPTY; 3];
        let n = code_strip(code, &mut frames);
        emit_strip(dir, &format!("codes_{}_strip", code.name()), &frames[..n])?;
    }
    let mut frames = [Frame::EMPTY; 1];
    let n = code_strip(PieceCode::Spatial2x2, &mut frames);
    emit_strip(dir, "codes_spatial2x2_strip", &frames[..n])?;

    let mut frames = [Frame::EMPTY; 8];
    let n = dither_strip(&mut frames);
    emit_strip(dir, "dither_strip", &frames[..n])?;
    Ok(())
}

fn print_report(r: &ModeReport) {
    println!(
        "mode {} code={} frames={} digest={:016x} whole_frames={} spot_frames={} mean_correct_permille={} steady_correct_permille={} min_correct_permille={} cold_convey_frames={} move_recovery_mean_x100={} move_recovery_max={} moves_measured={}/{} visible_all_permille={} spot_visible_mean_permille={} spot_visible_min_permille={} spot_visible_max_permille={}",
        r.mode,
        r.code,
        r.frames,
        r.digest,
        r.whole_board_frames,
        r.spotlight_frames,
        r.mean_correct_permille,
        r.steady_mean_correct_permille,
        r.min_correct_permille,
        r.cold_convey_frames,
        r.move_recovery_mean_x100,
        r.move_recovery_max,
        r.moves_measured,
        r.moves_total,
        r.visible_all_permille,
        r.spotlight_visible_mean_permille,
        r.spotlight_visible_min_permille,
        r.spotlight_visible_max_permille,
    );
}

fn measure_all() {
    let fixture = game::fixture();
    println!(
        "fixture plies={} occupied={} material_cp={} states_present={} position_digest={:016x}",
        game::FIXTURE_PLIES,
        fixture.occupancy(),
        fixture.material_cp(),
        fixture.counts().iter().filter(|&&c| c > 0).count(),
        fixture.digest()
    );
    println!("initial_counts={:?}", Position::initial().counts());

    for &code in &ALL_CODES {
        let rec = recognise(code);
        println!(
            "code {} bits_per_frame={} states={} period_frames={} mean_phase0_x100={} max_phase0={} mean_sweep_x100={} max_sweep={} unrecognised_pairs={} weighted_mean_x100={} within1={} within2={} within3={} within4={} within5={}",
            code.name(),
            code.bits_per_frame(),
            rec.states,
            rec.period_frames,
            rec.mean_phase0_x100,
            rec.max_phase0,
            rec.mean_sweep_x100,
            rec.max_sweep,
            rec.unrecognised_pairs,
            rec.weighted_mean_x100,
            rec.states_within[1],
            rec.states_within[2],
            rec.states_within[3],
            rec.states_within[4],
            rec.states_within[5],
        );
    }

    print_report(&run_mode_a(PieceCode::Binary4));
    print_report(&run_mode_b());
    print_report(&run_mode_c(PieceCode::Binary4));

    for &refresh in &[60u32, 120, 240, 480, 1000] {
        for &flicker in &[50u32, 60, 90] {
            let levels = max_levels(refresh, flicker);
            let gap = dark_gap_frames(levels);
            println!(
                "dither refresh_hz={} flicker_hz={} dither_period_frames={} levels={} dim_dark_gap_frames={} pattern_hz={}",
                refresh,
                flicker,
                levels - 1,
                levels,
                gap,
                refresh / (levels - 1).max(1)
            );
        }
    }
    println!(
        "dither spatial_cell_levels={} (2x2 cell area coverage, static) combined_2x2_x_time_levels_at_D2={}",
        spatial_cell_levels(),
        4 * 2 + 1
    );
}

fn main() -> std::io::Result<()> {
    let mode = env::args().nth(1).unwrap_or_else(|| "all".to_string());
    if mode == "emit" || mode == "all" {
        emit_all()?;
    }
    if mode == "measure" || mode == "all" {
        measure_all();
    }
    Ok(())
}
