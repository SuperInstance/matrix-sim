# matrix-sim

Deterministic, zero-dependency, host-side simulator and A/B/C experiment for a
**8 x 13 monochrome blue LED matrix** (104 pixels, **binary on/off per pixel per
frame**). Pure Rust, `#![no_std]` core, no 128-bit integers, no unsafe, no
external crates, no network. Written for the UNO Q chess-display annex.

> **Nothing in this crate was run on hardware.** Every number here is a
> host-side simulation result. Per-pixel PWM is **UNVERIFIED** on the physical
> panel; this crate does **not** claim the matrix supports grayscale. It models
> only binary pixels with temporal coding. See [What this does NOT prove](#what-this-does-not-prove).

## Hardware constraint modelled

| Property | Value | Label |
|---|---|---|
| Matrix geometry | 8 columns x 13 rows = 104 pixels | [proved] by `tests/core.rs::frame_is_8x13_binary` |
| Pixel state per frame | 1 bit (on/off), 13 row bytes per frame | [proved] by `Frame` tests |
| Piece identity per square | 13 states: empty + 6 kinds x 2 colours | [proved] by `tests/core.rs` |
| Per-pixel PWM / grayscale | **not assumed, not verified** | [unverified] |
| Refresh rate, flicker threshold, ghosting, real LED OR/AND behaviour | **not measured** | [unverified] |

The 13 states are `empty`, `wP..wK`, `bP..bK` (`src/board.rs`, test
`state_constants_are_consistent`). Because each pixel is binary per frame, a
state is carried either **temporally** over consecutive frames or **spatially**
over a 2x2 cell of pixels (spotlight modes only). A 2x2 cell gives 4 bits per
square per frame, which is enough for all 13 states in one frame.

## The three display modes

All three modes emit the same 8 x 13 binary `Frame` and are driven by the same
scripted game (the Opera Game, 17 moves = 34 plies because castling is split
into two white half-moves; `src/game.rs`). A protocol-aware decoder scores each
emitted frame against the true position (`src/experiment.rs`).

### Mode A — whole-board (`render_whole_board`)
- Rows 0..7: the 8 x 8 board, **1 pixel per square** (64 px), row 0 = rank 8.
- Rows 8..12: an 8 x 5 side panel (40 px): turn indicator, ticker dot, eval bar,
  last-move file markers, occupancy meter.
- Piece identity: a **temporal** code per square. The experiment driver uses
  `Binary4` (4-frame binary word, LSB-first, state = 4-bit word); 48 frames
  are emitted per position = 12 code periods. Decoder accumulates four phases
  and decodes the word.
- Cost: 1 bit/square/frame; a position needs 4 frames to become fully decodable;
  all 64 squares are always on the board (whole board is "visible" = 64/64).

### Mode B — roving spotlight (`render_canvas` + `compose_spotlight`)
- A 16 x 16 virtual 1-bit canvas (2 x 2 pixels per square), viewed through a
  panning 8 x 13 viewport (camera x in 0..=8, y in 0..=3, pan speed <= 2 canvas
  px/frame).
- Piece identity: `Spatial2x2` — each square is a 4-bit 2x2 cell written in one
  frame (13 of 16 patterns used; patterns 13..=15 invalid). 4 bits/square/frame.
- An additive **decay layer** overlays move/focus ripples (threshold 4, max 15,
  ring seeded on focus squares; decay 1/frame) so trails persist for a few frames.
- Spotlight is driven as: cold-start tour of the initial position over the six
  tour stops, then per ply focus destination, focus origin, and a full-coverage
  snake tour of the six stops. Only squares whose 2x2 cell lies fully inside the
  viewport are considered visible: **24 of 64 squares at an aligned stop**, fewer
  while panning.

### Mode C — hybrid (`experiment::run_mode_c`)
- Idle blocks: Mode A whole-board rendering with `Binary4` (16 frames = 4 code
  periods per position, including the side panel).
- Thinking blocks: Mode B spotlight rendering with `Spatial2x2` (focus next
  move destination, focus origin, then the six-stop coverage tour).
- Shares both renderers and decoders; the next move is applied and the next idle
  block shows the new position.
- Cost: mixes the 100% visibility of A with the 1-frame spatial decode and
  24/64 visibility of B.

## How to run the harness

```sh
cargo test
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The host harness is `src/bin/matrix-sim.rs` (the only `std` consumer):

```sh
cargo run --release                 # = "all": emit strips + print measured tables
cargo run --release -- measure      # print measured tables only (no file writes)
cargo run --release -- emit         # regenerate all PNG + ASCII strips in ./frames
```

`measure` prints: fixture/initial-position stats, the temporal-code recognition
table for all 5 codes, the A/B/C mode reports, and the dither level/gap table at
refresh rates 60/120/240/480/1000 Hz and flicker thresholds 50/60/90 Hz.

## Regenerating the PNG strips

`cargo run --release -- emit` (or `all`) writes every strip into `frames/` as
`<name>.png` plus a human-readable `<name>.txt` ASCII rendering:

- `mode_a_fixture_strip` (4 frames, fixture position after 12...Rd8)
- `mode_b_fixture_strip` (12 frames: pan+dwell at d8 then a8 with ripple trail)
- `mode_c_fixture_strip` (16 frames: 4 idle whole-board, 4 spotlight, 8 next position)
- `codes_{binary4,pulse12,thermo13,huffman}_strip` (3 frames each)
- `codes_spatial2x2_strip` (1 frame)
- `dither_strip` (8 frames)

PNG encoding is zero-dependency (`src/png.rs`): 8-bit RGB, stored uncompressed
deflate blocks, CRC32/Adler32 implemented in-crate, default scale 12, gap 8.
Fixtures are deterministic (no clock, no RNG), so regenerated strips are
byte-identical; `tests/png.rs::mode_a_strip_png_known_digest` pins the Mode A
PNG length and FNV-64 digest.

## Source map

| File | Role |
|---|---|
| `src/frame.rs` | 8 x 13 binary frame, row bitmask ops |
| `src/board.rs` | 64-square position, 13 states, moves, material, counts |
| `src/game.rs` | Scripted Opera Game (34 plies) + fixture position |
| `src/code.rs` | Temporal codes + Spatial2x2 + Huffman table |
| `src/mode.rs` | Whole-board, panel, 2x2 canvas, spotlight compose, visibility masks |
| `src/camera.rs` | Q8.8 panning camera, six tour stops |
| `src/decay.rs` | Additive ripple/decay layer on the 16 x 16 canvas |
| `src/measure.rs` | Recognition-time sweep, states-within-N, weighted means |
| `src/dither.rs` | Ordered temporal dithering + level math |
| `src/experiment.rs` | A/B/C drivers, protocol-aware decoder, fixture/code/dither strips |
| `src/ascii.rs`, `src/png.rs`, `src/hash.rs` | ASCII dumps, PNG writer, FNV-1a |
| `src/bin/matrix-sim.rs` | Host harness (emit strips + print tables) |

## What this does NOT prove

- **No hardware execution.** No LED matrix was driven; nothing here is a
  hardware measurement. All results are [measured] only in the simulator.
- **No PWM/grayscale claim.** The model is binary per pixel per frame. Dithering
  results assume a chosen flicker threshold ([design]); whether the real panel
  can refresh or dither at those rates without visible flicker is [unverified].
- **No physical optics.** Ghosting, persistence, LED OR/AND behaviour, brightness
  uniformity, viewing angle, and real refresh rate are [unverified].
- **No human-factors result.** "Recognisable" means a protocol-aware decoder
  recovered the state; human legibility of 1-pixel or 2x2 temporal/spatial codes
  on a 104-pixel panel is not tested.
- **Decoder privilege.** The decoder knows the code, the camera path, and the
  decay seeds; it is not a blind observer. Mode B/C visibility and
  reconstructability are best-case protocol-aware readings.
- **Not a chess rules engine.** `game.rs` is a fixed display script; there is no
  legal-move generation, check detection, or AI.
- **No persistence, no network, no UNO Q code.** This crate only simulates
  frames and emits PNG/ASCII/measurements on the host.
