#![no_std]
#![forbid(unsafe_code)]
//! matrix-sim — deterministic, zero-dependency host-side simulator for the UNO Q
//! 8 x 13 monochrome blue LED matrix (104 pixels, binary on/off per frame).
//!
//! The core is `#![no_std]` and uses no 128-bit integer types. The host harness
//! (`src/bin/matrix-sim.rs`) uses `std` for file emission only.
//!
//! Nothing in this crate proves how the physical matrix behaves: per-pixel PWM,
//! refresh rate, ghosting, flicker visibility and the OR/AND behaviour of real LEDs
//! are all `[unverified]` on hardware. See README.md and RESULTS.md.

pub mod ascii;
pub mod board;
pub mod camera;
pub mod code;
pub mod decay;
pub mod dither;
pub mod experiment;
pub mod frame;
pub mod game;
pub mod hash;
pub mod measure;
pub mod mode;
pub mod png;
