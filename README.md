# AY-3-8500 Emulator

A Rust workspace for a deterministic, clock-driven model of the AY-3-8500 and
AY-3-8500-1 game ICs. The core library has no graphics, audio, windowing, UI,
or host-timing dependencies.

## Current status: Milestones 0 and 1

Milestone 0 core bring-up and Milestone 1 video generation have been reviewed,
but are **not yet fully validated against hardware**. Sync generation and its
transition tests remain blocked pending approved timing and polarity details.
Milestone 2 has not been started.

Implemented so far:

- The [Cargo workspace](ay3-emulator/Cargo.toml) and
  [ay3-core library](ay3-emulator/crates/ay3-core).
- Both chip variants, their raster dimensions, and clock-profile types.
- The 28-pin package mapping, digital control input drives and pull resolution.
  Paddle RC inputs are separate and are not simulated.
- Deterministic `clock()` and `run_clocks()` execution, including raster and frame
  rollover.
- Structured tracing of resolved digital **input** transitions via `NoTrace`
  and `MemoryTrace`. Output transitions are not yet traced.
- Owned diagnostic snapshots of timing and resolved inputs. Output values are
  currently unavailable rather than assumed; external input drives and trace
  history are excluded from snapshots.
- A [video subsystem](ay3-emulator/crates/ay3-core/src/video.rs) with separate
  outputs. A static field, independent small or large player bats, and a fixed
  ball can be generated from explicitly supplied provisional geometry; no
  default positions are assumed.
- A read-only `VideoSample` with separate logical signals. Unimplemented chip
  outputs, including sync, are represented as unavailable rather than inactive.
  A default sample describes inactive picture signals, not necessarily the
  state of a chip.
- Raster geometry types and nominal element dimensions, expressed in master
  clocks and internal lines. Element positions remain unverified.
- A score generator with independent values from 0 to 15 and support for
  caller-supplied provisional raster glyphs. No numeral shapes or score
  positions are claimed to be hardware-verified.
- Headless logical frame capture starting at raster position (0, 0). Samples
  retain all separate logical signals, including unavailable values, in
  row-major order. Each position is sampled before advancing one master clock;
  capture ends at the next frame boundary.
- Logical golden-frame tests for score/field, each player, the ball, and a
  combined frame. Their reviewable raster regions are provisional fixtures,
  not manufacturer-confirmed reference screens.
- A separate headless PNG exporter for those provisional static fixtures; it
  does not add image dependencies to the core.
- A minimal Macroquad desktop viewer of the combined provisional fixture,
  using core-generated samples and the exporter's monochrome mapping.

| Variant | Clocks per line | Internal lines | Clocks per frame |
| --- | ---: | ---: | ---: |
| AY-3-8500 | 128 | 312 | 39,936 |
| AY-3-8500-1 | 128 | 262 | 33,536 |

The AY-3-8500 nominal profile is 2,012,160 Hz. The AY-3-8500-1 nominal
frequency and AY-3-8515 application frequency are not specified here; the
colour-converter and custom profiles take a supplied frequency. Chip
construction without a profile leaves it unspecified. Profiles describe the
clock and do not change the one-period-per-call stepping.

Rollover events describe the clock just completed; the returned timing state is
already at the next position. This ordering is an emulator convention, not a
verified hardware-edge ordering. The remaining sync verification is marked
`TODO(HARDWARE-VERIFY)` in [lib.rs](ay3-emulator/crates/ay3-core/src/lib.rs).
Unresolved positions are marked `TODO(GEOMETRY-VERIFY)` in
[geometry.rs](ay3-emulator/crates/ay3-core/src/video/geometry.rs).
The provisional field, score, player bats and ball produce logical output
signals, but their physical pin drives remain unavailable pending polarity
verification. Missing score glyphs remain unavailable unless another known
score or field contribution makes the shared output active.

The approved nominal digital dimensions are ball 2 clocks by 5 lines, small
bat 1 by 14, large bat 1 by 28, target 5 by 14, and field element 1 by 2.
Score elements are approximately 10 clocks wide; the score region is 30
lines high for the 625-line variant and 20 for the 525-line variant. These
are digital translations of approximate nominal dimensions, not independently
verified hardware measurements. Field fixtures accept arbitrary provisional
rectangles and do not establish a hardware-verified field layout.

## Diagnostic frame export

From `ay3-emulator`, for example:

```text
cargo run -p frame-export -- --variant 8500 --fixture combined --mode sources --scale 4 --output frame.png
cargo run -p frame-export -- --variant 8500-1 --fixture ball --mode monochrome --scale 2 --output ball.png
```

Variants are `8500` and `8500-1`; fixtures are `score-field`, `left-player`,
`right-player`, `ball`, and `combined`. The scale is an integer from 1 to 8;
each logical sample becomes a solid square with nearest-neighbour scaling.
The output path is required. Run `cargo run -p frame-export -- --help` for
defaults. These are diagnostic colours and provisional test geometry, **not**
authentic AY-3-8500 colours or confirmed reference screens.

`sources` stacks five full raster panels vertically, in this order: ball (red),
left player (green), right player (blue), score/field (yellow), and sync
(magenta). Active signals use the panel colour, inactive signals are black,
and unavailable signals are grey. Separate panels retain visible overlaps.
`monochrome` uses white if any signal is active, black if all are known
inactive, and grey if none is active but at least one is unavailable. Thus
white can hide an unavailable signal; use `sources` to inspect each one.
Sync is currently unavailable.

## Desktop diagnostic viewer

From `ay3-emulator`, run `cargo run -p ay3-desktop`. The viewer uses the
AY-3-8500 combined provisional fixture and displays its logical raster with
nearest-neighbour scaling and equal horizontal and vertical scale. White means
at least one active signal; grey means no known active signal but at least one
unavailable signal. Sync is currently unavailable.

- **Space** pauses or resumes.
- **C** advances one master clock.
- **L** advances 128 clocks (one scanline's duration).
- **F** advances 39,936 clocks (one frame's duration).
- **R** resets the chip and pauses.

Stepping is available while paused or running. A line or frame step advances
that many clocks even from the middle of a line or frame. The display is
updated from each current raster sample before its clock, matching logical
frame capture; after reset, unvisited positions are grey until sampled.
While running, one frame's worth of clocks executes per window refresh. This is
a developer convenience, not real-time hardware clock emulation.

Macroquad only presents the raster and diagnostics; geometry and timing remain
in the core. A completed viewer frame is checked against the headless
monochrome PNG for the same fixture.

## Validation

From the repository root:

```text
cd ay3-emulator
cargo fmt --check
cargo check --workspace
cargo test --workspace
```

The Milestone 1 review ran the three commands above successfully: **69 tests
passed, 0 failed, and no compiler warnings were reported**. This includes all
existing Milestone 0 tests and the provisional golden-frame tests. Timing tests
cover both variants and 1,000 frames per variant without simulated drift. The
viewer buffer is also compared pixel-for-pixel with the decoded headless PNG
for the same fixture; this is not a GPU screenshot comparison.

## Next steps

1. Obtain approved evidence for sync edges, initial level and polarity, then
   implement and test the confirmed waveform and output transition tracing.
2. Verify video output polarity, field and object positions, and score glyph
   geometry before treating the logical signals as hardware-accurate pin
   outputs or reference screens.
3. Add missing `TODO(HARDWARE-VERIFY)` markers for the documented unverified
   clock ordering and unspecified clock frequencies, and resolve them when
   evidence is available.
4. Define Milestone 2 gameplay scope against verified hardware behavior after
   these foundational gaps are addressed.

Gameplay, hardware-accurate video rendering, audio output, analogue paddle
simulation and the AY-3-8515 are not implemented.
