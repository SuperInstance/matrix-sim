//! FNV-1a 32/64 digests (64-bit arithmetic only).

use crate::frame::Frame;

pub const FNV64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV64_PRIME: u64 = 0x0000_0100_0000_01b3;
pub const FNV32_OFFSET: u32 = 0x811c_9dc5;
pub const FNV32_PRIME: u32 = 0x0100_0193;

pub fn fnv64_update(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(FNV64_PRIME);
    }
    state
}

pub fn fnv64(bytes: &[u8]) -> u64 {
    fnv64_update(FNV64_OFFSET, bytes)
}

pub fn fnv32(bytes: &[u8]) -> u32 {
    let mut state = FNV32_OFFSET;
    for &b in bytes {
        state ^= u32::from(b);
        state = state.wrapping_mul(FNV32_PRIME);
    }
    state
}

pub fn frame_digest_update(state: u64, frame: &Frame) -> u64 {
    fnv64_update(state, &frame.rows)
}

pub fn frames_digest(frames: &[Frame]) -> u64 {
    let mut state = FNV64_OFFSET;
    for frame in frames {
        state = frame_digest_update(state, frame);
    }
    state
}
