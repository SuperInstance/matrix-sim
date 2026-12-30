# RESULTS — matrix-sim measured numbers

All numbers below are **[measured]** on the host in the deterministic simulator
(`cargo run --release -- measure`, `cargo test`) unless marked otherwise.
**Nothing ran on the physical 8 x 13 LED matrix.** The panel is modelled as
**binary per pixel per frame**; per-pixel PWM is [unverified] and no grayscale
hardware claim is made. Geometry: 8 x 13 = 104 pixels [proved].

## Fixture and script (measured)

- Script: Opera Game, 17 moves, **34 plies** (castling split into two white
  half-moves).
- Fixture position: after **25 plies** (12...Rd8), **25 occupied** squares,
  material **-100 cp**, **12 of 13 states present** (all except a white knight),
  position digest `0x8a34945c94f20912`.
- Initial-position state counts: `[32, 8, 2, 2, 2, 1, 1, 8, 2, 2, 2, 1, 1]`
  (empty, wP,wN,wB,wR,wQ,wK, bP,bN,bB,bR,bQ,bK).

## Mode comparison [measured]

All three modes replay the same 34-ply script and are scored by a
protocol-aware decoder per emitted frame. "Reconstructability" is the mean
fraction of the 64 squares correctly recoverable per frame (permille of 64).
"Steady" excludes the first 4 warm-up frames. "Visible-board fraction" is the
mean fraction of squares whose full cell is inside the viewport (permille of 64).

| Metric | Mode A whole-board | Mode B roving spotlight | Mode C hybrid |
|---|---|---|---|
| Codes used | Binary4 | Spatial2x2 | Binary4 idle + Spatial2x2 spotlight |
| Pixels used per frame | 104 (64 board + 40 panel) | 104 viewport over 16x16 canvas | 104 (64+40 idle; 104 viewport spotlight) |
| Distinct states per square | 13 over 4 frames (1 bit/square/frame) | 13 in 1 frame (2x2 cell = 4 bits/square/frame) | 13 (both mechanisms) |
| Frames per code period | 4 | 1 | 4 (idle) / 1 (spotlight) |
| Frames per position (driver) | 48 per ply | tour-driven | 16 idle + spotlight blocks |
| Total frames | 1680 | 1389 | 1921 |
| Whole-board / spotlight frames | 1680 / 0 | 0 / 1389 | 560 / 1361 |
| Cold frames until all 64 squares correct | 4 | 25 | 4 |
| Move recovery, mean (frames) | 3.14 (x100 = 314) | 17.73 (x100 = 1773) | 3.17 (x100 = 317) |
| Move recovery, max (frames) | 4 | 36 | 4 |
| Moves measured / total | 34 / 34 | 34 / 34 | 34 / 34 |
| Mean correct per frame (permille) | 996 | 985 | 997 |
| Steady mean correct (permille) | 998 | 987 | 998 |
| Min correct (permille) | 0 | 375 | 0 |
| Visible-board fraction, mean (permille) | 1000 | 349 | 539 |
| Spotlight visible mean / min / max (permille) | 1000 (n/a) | 349 / 281 / 375 | 349 / 281 / 375 |
| Frame-stream FNV-64 digest | `0x3feef9633a05b30f` | `0x2f588d793e7f97b1` | `0x93b0aeb56bcf129c` |

Notes:
- Mode A and C recover a full position in 4 frames from cold and after each
  move (worst case 4; mean 3.14 / 3.17). Mode A's `min_correct_permille = 0` is
  frame 0, before the decoder has seen any bit; Mode C also starts at 0.
- Mode B sees at most **24 of 64 squares fully** (375 permille) at an aligned
  tour stop, 18 of 64 (281 permille) while panning, mean 349 permille. Its cold
  recovery takes 25 frames (one tour) and move recovery averages 17.73 frames
  (max 36) because a full coverage tour is required to re-see all squares.
- Mode C's mean visible-board fraction is 539 permille because 560 of its 1921
  frames are whole-board (100% visible); during spotlight blocks it matches B
  (349 mean, 281 min, 375 max).
- Mode C's `whole_board_frames = 35 x 16 = 560`; spotlight frames = 1361.
- Spotlights use an additive decay trail (max level 15, threshold 4, ring
  strength 12, move-to 15, move-from 10) that can mask cells from the decoder
  until it fades; decoder skips cells with a lit trail pixel. Trail pixels are
  OR-combined into the frame.
- Ordering checks in `tests/modes.rs::mode_comparison_ordering`: A and C beat B
  on steady reconstructability and cold convey time; B's max visibility is
  exactly 375 permille (24/64).

## Temporal-code table [measured]

13 states must be distinguished per square. For each code, `recognise()` sweeps
all 13 states and starting phases. "Mean phase 0" / "mean sweep" are mean frames
to unique recognition (x100 in the source; shown here in frames). Weighted mean
weights by the initial-position state frequencies. `unrecognised_pairs` counts
(state, phase) pairs with no unique prefix within 64 frames.

| Code | Bits/frame | Period (frames) | Mean phase 0 (frames) | Max phase 0 | Mean sweep (frames) | Max sweep | Weighted mean (frames) | Unrecognised pairs | States within 1/2/3/4/5 frames | Recommendation |
|---|---|---|---|---|---|---|---|---|---|---|
| `binary4` | 1 | 4 | 3.76 | 4 | 3.82 | 4 | 3.84 | 0 | 0/0/3/13/13 | **Recommended for whole-board (Mode A/C idle)**: fixed 4-frame period, best worst-case temporal code, all 13 states within 4 frames |
| `pulse12` | 1 | 12 | 6.92 | 12 | 6.92 | 12 | 8.65 | 0 | 1/2/3/4/5 | Not recommended: 1 pulse per 12 frames, slow worst case and poor weighted mean |
| `thermo13` | 1 | 13 | 6.92 | 12 | 7.78 | 13 | 3.64 | 0 | 1/2/3/4/5 | Not recommended: long 13-frame period; worse worst-case than binary4 |
| `huffman` | 1 | 0 (variable) | 4.69 | 6 | 4.57 | 7 | 2.56 | 0 | 1/1/3/3/9 | Best frequency-weighted mean (2.56 frames), but variable period and worse worst case (6-7 frames); optional optimization, not used in the drivers |
| `spatial2x2` | 4 | 1 | 1.00 | 1 | 1.00 | 1 | 1.00 | 0 | 13/13/13/13/13 | **Recommended for spotlight (Mode B/C)**: 1-frame recognition, 13 of 16 2x2 patterns valid |

Test `recognition_table_numbers` pins every value in this table and asserts
Huffman has the best weighted mean while Binary4 has the best worst case among
temporal codes. Test `temporal_codes_cannot_exceed_two_states_per_frame` asserts
the information bound: <=2 states within 1 frame and <=4 within 2 frames for any
1-bit/frame temporal code; all 13 states are distinguished by 13 frames; spatial
reaches 13 in 1 frame.

## Dithering feasibility [measured from level math, hardware unverified]

No grayscale claim: the panel is binary per pixel per frame. `max_levels(R,F) =
floor(R/F) + 1` for refresh rate R Hz and assumed flicker-free pattern rate F Hz.
**F is a design assumption, not a hardware measurement** [design]/[unverified].
`dither_period_frames = levels - 1`; `dark_gap_frames = levels - 1` is the
worst-case consecutive dark frames for the dimmest non-zero level; `pattern_hz =
R / (levels - 1)`.

| Refresh Hz | Flicker threshold Hz | Dither period (frames) | Levels (incl. off/on) | Worst dark gap (frames) | Pattern Hz |
|---|---|---|---|---|---|
| 60 | 50 | 1 | 2 | 1 | 60 |
| 60 | 60 | 1 | 2 | 1 | 60 |
| 60 | 90 | 1 | 2 | 1 | 60 |
| 120 | 50 | 2 | 3 | 2 | 60 |
| 120 | 60 | 2 | 3 | 2 | 60 |
| 120 | 90 | 1 | 2 | 1 | 120 |
| 240 | 50 | 4 | 5 | 4 | 60 |
| 240 | 60 | 4 | 5 | 4 | 60 |
| 240 | 90 | 2 | 3 | 2 | 120 |
| 480 | 50 | 9 | 10 | 9 | 53 |
| 480 | 60 | 8 | 9 | 8 | 60 |
| 480 | 90 | 5 | 6 | 5 | 96 |
| 1000 | 50 | 20 | 21 | 20 | 50 |
| 1000 | 60 | 16 | 17 | 16 | 62 |
| 1000 | 90 | 11 | 12 | 11 | 90 |

Additional measured dither facts:
- At 60 Hz refresh even F=50 Hz allows only **2 levels** (binary on/off), so
  temporal dithering buys nothing unless the measured hardware refresh is higher
  and the flicker threshold is lower [inferred from the table; hardware rates
  unverified].
- Static 2x2 cell area coverage gives **5 levels** (`spatial_cell_levels() = 5`,
  0..=4 lit pixels); combining a 2x2 cell with temporal dithering at D=2 gives
  **9 levels**.
- Ordered 2x2 Bayer temporal dither (`[0 2; 3 1]`, `dither_pixel`) is verified
  arithmetically: over one period of `levels - 1` frames the pixel is on exactly
  `level_index` times (tested for levels 2,3,4,5,8,9,16,17); mean brightness is
  exactly k/D.
- `tests/core.rs::dither_level_math` pins `max_levels(60,60)=2, (120,60)=3,
  (240,60)=5, (480,60)=9, (480,90)=6`, `dark_gap_frames(5)=4`,
  `dark_gap_frames(2)=1`.
- The `dither_strip` (8 frames, 8 grey levels across columns) is generated for
  visual inspection only; perceptual flicker on real LEDs is [unverified].

## Digests and deterministic artifacts [measured]

- Mode A frame stream: FNV-1a 64 = `0x3feef9633a05b30f` (1680 frames)
- Mode B frame stream: `0x2f588d793e7f97b1` (1389 frames)
- Mode C frame stream: `0x93b0aeb56bcf129c` (1921 frames)
- Fixture position digest: `0x8a34945c94f20912`
- Mode A fixture PNG strip: 4 frames, 408 x 156 px, 191,943 bytes, FNV-64
  `0x891543037014775d` (`tests/png.rs::mode_a_strip_png_known_digest`)
- `tests/modes.rs::experiment_is_deterministic` asserts A/B/C reports repeat
  identically.
- All strips are deterministic; no wall-clock or RNG is used.

## Test counts

`cargo test` and `cargo test --release`: **41 passed, 0 failed** in both
profiles. Test files: `tests/core.rs` (19 tests), `tests/modes.rs` (14 tests),
`tests/png.rs` (4 tests), `tests/hygiene.rs` (4 tests). The suite covers: frame geometry and
ops, FNV/CRC/Adler reference vectors, board/state constants, scripted-game replay,
Huffman prefix/table equivalence, code semantics, recognition table, camera
clamping/coverage, decay levels and thresholds, dither level math and mean
brightness, ASCII formatting, A/B/C mode reports and ordering, fixture strips,
PNG structure/checksum/digest, zero-dependency/no-std/no-unsafe/no-128-bit
hygiene, and deliverables presence.

## Evidence summary

- [proved]: geometry 8x13=104, 13 states, binary frames, zero deps/no_std/no
  unsafe/no 128-bit, deterministic output, code/recognition numbers, mode report
  numbers, PNG roundtrip math.
- [measured]: all simulator tables above (recognise(), run_mode_a/b/c, dither
  level math).
- [design]: flicker threshold values (50/60/90 Hz), dither assumptions, display
  drivers and frame dwell constants.
- [inferred]: practical advice such as "60 Hz gives only 2 levels".
- [unverified]: physical LED behaviour — per-pixel PWM, real refresh rate,
  flicker visibility, ghosting, brightness, human readability, panel behaviour
  under the modelled binary frames.
- Nothing in this crate ran on hardware.
