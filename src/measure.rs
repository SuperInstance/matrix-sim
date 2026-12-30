//! Objective measures: temporal code recognition time and distinct-state capacity.

use crate::board::Position;
use crate::code::{huffman_entry, PieceCode, STATE_COUNT};

/// Minimum number of consecutive frames, starting at `phase`, that uniquely identify
/// `state` among all 13 states. None if no prefix up to 64 frames is unique.
pub fn recognition_frames(code: PieceCode, state: u8, phase: u32) -> Option<u32> {
    if code.uses_spatial_cell() {
        return Some(1);
    }
    for n in 1..=64u32 {
        let mut unique = true;
        for other in 0..STATE_COUNT {
            if other == state {
                continue;
            }
            let mut same = true;
            for k in 0..n {
                if code.temporal_bit(state, phase + k) != code.temporal_bit(other, phase + k) {
                    same = false;
                    break;
                }
            }
            if same {
                unique = false;
                break;
            }
        }
        if unique {
            return Some(n);
        }
    }
    None
}

/// Stream period used to sweep starting phases for a state.
pub fn sweep_period(code: PieceCode, state: u8) -> u32 {
    match code {
        PieceCode::Binary4 => 4,
        PieceCode::Pulse12 => 12,
        PieceCode::Thermo13 => 13,
        PieceCode::HuffmanVar => u32::from(huffman_entry(state).0),
        PieceCode::Spatial2x2 => 1,
    }
}

/// Number of the 13 states uniquely recognisable within `frames` frames at phase 0.
pub fn states_within(code: PieceCode, frames: u32) -> u32 {
    let mut count = 0;
    for s in 0..STATE_COUNT {
        if let Some(n) = recognition_frames(code, s, 0) {
            if n <= frames {
                count += 1;
            }
        }
    }
    count
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CodeRecognition {
    pub code: PieceCode,
    pub states: u8,
    /// Mean recognition frames over the 13 states at phase 0, x100.
    pub mean_phase0_x100: u32,
    pub max_phase0: u32,
    /// Mean recognition frames over states x all starting phases, x100.
    pub mean_sweep_x100: u32,
    pub max_sweep: u32,
    /// (state, phase) pairs with no unique prefix within 64 frames.
    pub unrecognised_pairs: u32,
    /// Mean recognition frames weighted by initial-position state frequencies, x100.
    pub weighted_mean_x100: u32,
    /// states_within(n) for n = 1..=5; index 0 unused.
    pub states_within: [u32; 6],
    pub period_frames: u32,
}

pub fn recognise(code: PieceCode) -> CodeRecognition {
    let counts = Position::initial().counts();
    let mut sum0 = 0u32;
    let mut max0 = 0u32;
    let mut weighted = 0u32;
    let mut sweep_sum = 0u64;
    let mut sweep_n = 0u64;
    let mut sweep_max = 0u32;
    let mut unrecognised = 0u32;
    for s in 0..STATE_COUNT {
        match recognition_frames(code, s, 0) {
            Some(n) => {
                sum0 += n;
                max0 = max0.max(n);
                weighted += u32::from(counts[s as usize]) * n;
            }
            None => {
                unrecognised += 1;
                sum0 += 64;
                max0 = 64;
            }
        }
        let period = sweep_period(code, s);
        for phase in 0..period {
            sweep_n += 1;
            match recognition_frames(code, s, phase) {
                Some(n) => {
                    sweep_sum += u64::from(n);
                    sweep_max = sweep_max.max(n);
                }
                None => {
                    unrecognised += 1;
                    sweep_sum += 64;
                    sweep_max = 64;
                }
            }
        }
    }
    let mut within = [0u32; 6];
    for (n, slot) in within.iter_mut().enumerate().skip(1) {
        *slot = states_within(code, n as u32);
    }
    CodeRecognition {
        code,
        states: STATE_COUNT,
        mean_phase0_x100: sum0 * 100 / 13,
        max_phase0: max0,
        mean_sweep_x100: (sweep_sum * 100 / sweep_n) as u32,
        max_sweep: sweep_max,
        unrecognised_pairs: unrecognised,
        weighted_mean_x100: weighted * 100 / 64,
        states_within: within,
        period_frames: code.period(),
    }
}
