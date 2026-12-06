# AY-3-8500 Emulator

A Rust workspace for a deterministic, clock-driven model of the AY-3-8500 and
AY-3-8500-1 game ICs. The core library has no graphics, audio, windowing, UI,
or host-timing dependencies.

## Current status: Milestone 3 Squash architecture

Milestone 0 core bring-up and Milestone 1 video generation have been reviewed,
but are **not yet fully validated against hardware**. Sync generation and its
transition tests remain blocked pending approved timing and polarity details.
Milestone 2 Tennis bring-up (M2-P001 through M2-P015) is implemented and
reviewed with provisional geometry and hardware behavior. The scripted and
simulated tests pass, but a complete human-played two-player game has not yet
been verified. Milestone 3's ball-game selector and state dispatch are in
place. Practice gameplay and its desktop mode use provisional rules. Squash
has initial state and court fixtures; Squash and Soccer gameplay are not
implemented.

Implemented so far:

- The [Cargo workspace](ay3-emulator/Cargo.toml) and
  [ay3-core library](ay3-emulator/crates/ay3-core).
- Both chip variants, their raster dimensions, and clock-profile types.
- The 28-pin package mapping, digital control input drives and pull resolution.
  Paddle RC electrical behavior is separate and is not simulated.
- Pins 20–23 select Tennis, Soccer, Squash and Practice when driven low.
  Selection resolves separately from the preserved physical drives: no active
  input is `None`, and multiple active inputs are `Invalid`, with mask bits
  0–3 corresponding to pins 20–23. Only a uniquely selected Tennis or
  Practice game receives gameplay clocks, reset and manual-serve actions.
  Squash and Soccer are not playable.
  Live switching is `TODO(HARDWARE-VERIFY)`: provisionally, states and
  explicitly configured video fixtures are retained, and the raster and
  fixture video continue even without a valid ball-game selection. This is
  not a claim about hardware output during switching or conflicting inputs.
- Deterministic `clock()` and `run_clocks()` execution, including raster and frame
  rollover.
- Structured tracing of resolved digital **input** transitions and observed
  game contacts and events via `NoTrace` and `MemoryTrace`. Output transitions
  are not yet traced.
- Owned diagnostic snapshots of timing and resolved inputs. Output values are
  currently unavailable rather than assumed; external input drives and trace
  history are excluded from snapshots. Tennis ball state and the complete
  Practice and Squash state, including their ball fixtures, are included.
- A [video subsystem](ay3-emulator/crates/ay3-core/src/video.rs) with separate
  outputs. A field, independent small or large player bats, and a fixed or
  game-controlled ball can be generated from explicitly supplied provisional
  geometry; no default positions are assumed.
- A read-only `VideoSample` with separate logical signals. Unimplemented chip
  outputs, including sync, are represented as unavailable rather than inactive.
  A default sample describes inactive picture signals, not necessarily the
  state of a chip.
- Raster geometry types and nominal element dimensions, expressed in master
  clocks and internal lines. Element positions remain unverified.
- A score generator with independent values from 0 to 15 and support for
  caller-supplied provisional raster glyphs. No numeral shapes or score
  positions are claimed to be hardware-verified.
- Practice has its own provisional state and phase model, with the existing
  ball, normalized paddle and score-value types. Its initial reset phase and
  zero score are emulator conventions, not verified power-on behavior.
  `SquashCourtGeometry` validates a caller-supplied, connected left wall and
  top and bottom boundaries and exposes the same rectangles through the field
  generator. Coordinates and dimensions remain `TODO(GEOMETRY-VERIFY)`.
  Installing a Practice court replaces the field fixture and clears Tennis
  and Squash geometry; installing a Tennis or Squash court or independent
  field clears the Practice court. A separate caller-supplied right-bat fixture
  is required for Practice; it clears the left-player video fixture, and
  replacing the court clears the configured Practice bat. Its raster position
  is also unverified.
- Practice uses the same visible wall, boundary and right-bat rectangles for
  video and collision, with the shared ball speed, angle, and rebound machinery.
  Right-paddle position and pin 13 control the bat. Reset, manual serve and
  automatic serve work headlessly. Its own phases and collision/scoring logic
  are separate from Tennis and Squash.
  **Practice scoring and end rules are not specified by the supplied
  datasheet.** `TODO(HARDWARE-VERIFY)`: provisionally, a miss at the visible bat
  face increments the left score, the right score is display-only, and 15
  misses ends the game. At game over bat hits and scoring stop but ball and
  boundary/wall movement continue until reset. Serve starts on the next clock
  at the center between wall and bat, directed toward the bat; origin,
  direction, timing and miss plane are provisional, not verified hardware
  behavior. The counter/display mapping must not be treated as a confirmed
  Practice scoring policy.
- Squash has its own state with the same `SquashCourtGeometry`, `BallState`,
  normalized paddle inputs and `ScoreValue` types used elsewhere. Its initial
  enabled player is unknown (`None`, `TODO(HARDWARE-VERIFY)`), not an assumed
  first player. Zero initial scores are provisional. A caller-supplied court
  uses the same field generator as Practice, and an optional Squash ball fixture
  uses the shared ball generator. Inputs can be stored but do not position bats:
  Squash player geometry, alternating hits, movement, scoring, serves and reset
  transitions are not implemented. Speed, angle and bat-size settings remain
  the existing shared pin controls rather than duplicated Squash state.
- Chip-owned Tennis state with explicit emulator phases and independent left
  and right scores. Its power-on phase and zero scores are provisional
  conventions. With Tennis geometry installed,
  scores drive any configured score generator; independent score fixtures
  retain their original manual behavior without Tennis geometry.
- Optional game-controlled ball state records raster position, discrete
  horizontal and vertical directions, angle, movement phases and visibility.
  The ball generator renders that state; a separate static ball
  fixture clears the game state. Positions are validated against the chip
  raster, not the playable area.
- Pin 7 controls provisional clock-driven ball movement: open/high is slow,
  low is twice as fast. The slow divider is 20,436 master clocks per horizontal
  raster-clock step: 2,012,160 Hz times 1.3 seconds divided by the full
  128-clock raster width. This is not a verified visible-screen width or
  hardware divider; other clock frequencies scale the elapsed seconds.
  Provisional 20- and 40-degree slopes are 9/24 and 20/24 raster lines per
  horizontal step; their actual display angles depend on raster aspect ratio.
  At raster edges without an applicable field boundary, motion saturates
  without wrapping or bouncing; visibility only controls drawing.
- Optional caller-supplied Tennis geometry shares its field boundaries and bats
  with the video generators. Scoring planes and the playable rectangle are
  provisional: the latter spans the half-open interval between the planes and
  the inner edges of the boundaries. Ball reflection uses those same boundary
  rectangles, accounting for the 2-by-5 ball, and reverses only vertical
  direction. On a movement tick, horizontal position advances first, then
  vertical contact is checked at the resulting horizontal position. This
  ordering and the edge-contact rule are provisional, not hardware-verified.
  Balls starting beyond a boundary are not teleported into the court.
  Paddle hits use the same resolved bat rectangles as player video: the ball
  must approach the inner bat face and overlap at least one vertical raster
  line. Vertical intervals are half-open, so edge-only contact is not overlap.
  A hit reverses horizontal direction and selects a rebound from four equal
  bat sections. Provisionally, upper sections aim up, lower sections aim down;
  outer sections select 40 degrees and inner sections 20 degrees in four-angle
  mode. Pin 5 open/high selects two-angle mode (20 degrees only), while low
  selects four-angle mode. Section selection uses the ball's vertical center,
  clamped to the bat for partial end overlaps, with half-open section intervals.
  Bat hits use the ball's pre-vertical-step position; the new angle and
  direction apply to the vertical step on that same movement tick, preserving
  its fractional phase. Boundary contact is then checked at the post-horizontal
  position. This ordering and the section mapping are not hardware-verified.
  A miss occurs when the outward-moving ball's leading edge reaches its side's
  scoring plane, or is already beyond it, after checking for a bat hit. The
  opposite score increments; below 15 the ball stops at that point in
  `PointScored`, with no vertical step on that tick. At 15 the game enters
  `GameOver`: further bat hits and scoring are disabled, while ball motion and
  field-boundary reflection remain enabled. With no applicable boundary, motion
  still saturates at the raster edge. The scoring-plane rule is provisional.
  Installing an independent field or bat fixture clears the game geometry.
- For Tennis, pin 8 low selects automatic serving; open/high selects manual
  serving. Automatic mode launches on the clock after a point; manual mode enters
  `WaitingForServe` and launches on an eligible action. The provisional serve
  starts centered in the playable area, with a downward 20-degree trajectory,
  aimed toward the last side to miss. Its movement begins on the next clock.
  Position, trajectory and timing remain unverified. A separate functional
  `drive_manual_serve_action` represents the momentary active-low action without
  changing the persistent pin 8 mode. Only a high-to-low edge while awaiting a
  serve is accepted; an early or held-low action cannot trigger a later serve
  until released and pressed again. If geometry is removed while awaiting a
  serve, launching waits for geometry to be installed again. Installing a ball
  state explicitly also resumes play without performing an automatic serve.
- Pin 25's high-to-low transition resets scores and game state once per low
  pulse, preserving the configured court and controls. The ball is cleared and
  a new game waits for a manual action or automatic serve; in the absence of a
  previous miss its initial serve targets the right side provisionally.
  Minimum reset pulse width and the initial serve direction are unverified.
- Functional left and right paddle inputs accept finite normalized positions
  from 0.0 (highest) to 1.0 (lowest). With Tennis geometry configured, they
  position each bat between the provisional boundary inner edges, accounting
  for bat height and rounding to the nearest raster line (ties downward).
  Inputs are independent of host timing and resolution; they do not simulate
  the electrical RC behavior of pins 11 and 12.
- Tennis pin 13 selects both bat sizes: open or high selects 28 lines, low
  selects 14. The same bat rectangles drive video and gameplay geometry.
  Configured courts must fit a large bat; size changes preserve normalized
  paddle inputs, or clamp the provisional fixture position if none was set.
- Headless logical frame capture starting at raster position (0, 0). Samples
  retain all separate logical signals, including unavailable values, in
  row-major order. Each position is sampled before advancing one master clock;
  capture ends at the next frame boundary.
- Logical golden-frame tests for score/field, each player, the ball, and a
  combined frame. Their reviewable raster regions are provisional fixtures,
  not manufacturer-confirmed reference screens.
- A test-only [script harness](ay3-emulator/crates/ay3-core/tests/support/tennis_script.rs),
  [Tennis scenarios](ay3-emulator/crates/ay3-core/tests/support/tennis_scenarios.rs),
  and [Practice scenarios](ay3-emulator/crates/ay3-core/tests/support/practice_scenarios.rs).
  Each starts from explicit provisional court, score and ball fixtures.
  Scripts can select any of the four games through their physical input pins.
  At clock T, ordered events run after T clocks and before expectations at T;
  the next clock runs afterward. Scripts can assert game, raster, logical video
  and physical output-drive state, plus the contacts and game events from the
  clock just completed at T. Physical output drives remain unavailable until
  polarity is verified. Replays compare final state and `MemoryTrace` input
  transitions and game observations; functional paddle and manual-serve
  actions are not digital-pin trace events. No text parser or host timing is
  involved.
- Tennis and Practice report actual bat and boundary contacts and the resulting hit or
  reflection, score and serve events. Contact and event records are
  observational; gameplay does not consume them. Bat contacts include the
  provisional bat section. Multiple same-clock observations remain ordered.
  The latest completed clock's observations are available in diagnostics and
  are cleared on the next clock; fixture setters and pin changes do not clear
  them or generate gameplay events. `MemoryTrace` additionally retains each
  observation with the completed master clock, resulting raster position and
  selected game. Practice additionally reports left-wall reflections. The other
  contact and event categories are reserved for later game implementations.
- A separate headless PNG exporter for those provisional static fixtures; it
  does not add image dependencies to the core.
- A Macroquad Tennis and Practice viewer using core-generated samples and the
  exporter's monochrome mapping, with functional paddle controls.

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

## Desktop Tennis and Practice viewer

From `ay3-emulator`, run `cargo run -p ay3-desktop`. The viewer starts a
two-player Tennis game with automatic serves and centered bats. Run
`cargo run -p ay3-desktop -- --practice` for single-player Practice, or pass
`--tennis` explicitly. Mode is chosen at startup by driving the corresponding
emulated selector pin; live switching is not implemented. Courts and
seven-segment hexadecimal score glyphs (0–F) are provisional fixtures, not a
hardware-verified screen. The raster is entirely generated by the core and
displayed with nearest-neighbour scaling. White means at least one active
signal; grey means no known active signal but at least one unavailable signal.
Sync is currently unavailable. The diagnostic panel also shows decimal scores.

- **W / S** move the left Tennis bat (unused in Practice); **Up / Down** move
  the right bat, including the sole Practice bat.
- **Space** sends a manual-serve action; release it before the next serve.
- **R** sends an active-low reset pulse.
- **B** toggles slow/fast ball speed.
- **N** toggles large/small bats.
- **T** toggles two/four rebound angles.
- **A** toggles automatic/manual serve mode.
- **P** pauses or resumes.
- **C** advances one master clock.
- **L** advances 128 clocks (one scanline's duration).
- **F** advances 39,936 clocks (one frame's duration).

Stepping is available while paused or running. A line or frame step advances
that many clocks even from the middle of a line or frame. The display is
updated from each current raster sample before its clock, matching logical
frame capture. Reset clears the displayed raster until it is sampled again,
so a paused reset does not leave an old score on screen. Bat motion scales
with emulated clocks and does not advance while paused without stepping.
While running, one frame's worth of clocks
executes per window refresh. This is a developer convenience, not real-time
hardware clock emulation.

The host changes only input pins and normalized paddle positions; game state,
collision geometry and raster signals remain in the core. A completed viewer
frame is checked against the headless monochrome PNG for the same fixture.
Desktop reset and automatic serve are also compared with equivalent scripts.
The desktop and scripted tests use different provisional court fixtures, so
their screen coordinates are not directly comparable. Practice reset and serve
are compared with the headless scripts at exact clocks; a simulated control
sequence also exercises a bat hit, wall return, miss and reset. Practice's
left score counts misses under the provisional convention above; the other
display is not a second player.

## Validation

From the repository root:

```text
cd ay3-emulator
cargo fmt --check
cargo check --workspace
cargo test --workspace
```

The Milestone 2 review ran all three commands successfully: **124 tests passed,
0 failed, and no compiler warnings were reported**. This includes the existing
Milestone 0 and 1 tests and provisional golden-frame tests. Timing tests cover
both variants and 1,000 frames per variant without simulated drift.

All 19 scripted Tennis scenarios passed for both variants and replayed with
identical final state and traces. They cover reset, basic serve, top and
bottom reflections, left and right bat hits and misses, manual and automatic
serve, two- and four-angle modes, small and large bats, slow and fast ball,
score to 15, game over, and reset after game over. Script events and
expectations use exact master-clock positions. Traces currently record digital
input transitions and game observations, not output transitions or functional
paddle and serve actions. An additional selector script covers all four modes,
conflicting inputs and no selection.

Practice scripts exercise both variants and deterministic replay, including
serve modes, wall and boundary reflections, bat hits and misses, paddle
sizes, speeds, provisional scoring and game over. These tests validate the
emulator conventions, not the undocumented hardware rules.

Desktop tests include a simulated two-player game and a pixel-for-pixel
comparison of the viewer buffer with a decoded headless PNG for the same
fixture, plus a headless raster comparison for Practice; these are not GPU
screenshot comparisons. Native-window Tennis controls were
exercised and an automated native run reached GameOver, but a complete
human-played game remains unverified. Practice native-window startup was
smoke-tested; physical keyboard play has not been verified.

## Next steps

1. Complete a human-played two-player Tennis game using the desktop controls.
2. Obtain approved evidence for sync edges, initial level and polarity, then
   implement and test the confirmed waveform and output transition tracing.
3. Verify video output polarity, court and object positions, score glyphs,
   ball divider and slopes, rebound mapping, collision ordering, serve
   initialization, and reset pulse requirements against hardware evidence.
4. Add missing `TODO(HARDWARE-VERIFY)` markers for documented unverified
   assumptions, including power-on state, clock ordering and unspecified clock
   frequencies, and resolve them when evidence is available.
5. Continue Milestone 3 with the remaining ball-game behavior and consider
   clock-driven audio events and output behavior with deterministic tests.

Hardware-accurate video rendering, audio output, analogue paddle simulation
and the AY-3-8515 are not implemented; Tennis and Practice use provisional
gameplay geometry and timing.
