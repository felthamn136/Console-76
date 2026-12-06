# AY-3-8500 Emulator

A Rust workspace for deterministic, clock-driven models of the AY-3-8500 and
AY-3-8500-1 game ICs. The core library has no graphics, audio, windowing, UI
or host-timing dependencies.

## Status

Milestones 0 and 1 cover core bring-up and video generation; Milestone 2
implements Tennis. Milestone 3 adds Practice, Squash and Soccer, explicit
four-game selection, scripted diagnostics and a desktop viewer. All four
games run headlessly and in the viewer using provisional fixtures. Milestone 4
adds six-game selector resolution; the two rifle states are placeholders only.

Milestone 3 is **CLOSED**; its release gate is
**PASS WITH NON-BLOCKING OBSERVATIONS**. See the
[closure report](MILESTONE_3_CLOSURE_REPORT.md).
All games were reported to pass testing, including all three Soccer retests.
Geometry and several rules remain unverified; tests of provisional behaviour
do not establish hardware accuracy.

## Workspace

- [ay3-core](ay3-emulator/crates/ay3-core): clocked chip, pin model, game
  states, logical video, diagnostics and trace infrastructure.
- [ay3-desktop](ay3-emulator/crates/ay3-desktop): Macroquad ball-game viewer.
- [frame-export](ay3-emulator/tools/frame-export): headless PNG export of
  provisional video fixtures.

### Timing and pins

| Variant | Clocks per line | Internal lines | Clocks per frame |
| --- | ---: | ---: | ---: |
| AY-3-8500 | 128 | 312 | 39,936 |
| AY-3-8500-1 | 128 | 262 | 33,536 |

The nominal AY-3-8500 profile is 2,012,160 Hz. Other profiles require a
supplied frequency where it is not specified. Each `clock()` call advances
one master clock; `run_clocks()` repeats it. Rollover events describe the
clock just completed. This ordering is an emulator convention.

Pins 18, 19, 20, 21, 22 and 23 select Rifle 1, Rifle 2, Tennis, Soccer,
Squash and Practice, respectively, when driven low. Physical `PinDrive`
values are preserved separately from resolved selection: no selection yields
`None`; multiple selections yield `Invalid`, with mask bits 0–3 corresponding
to pins 20–23 and bits 4–5 to pins 18–19. The rifle states have no gameplay
yet. Only a uniquely selected ball game receives gameplay clocks, reset and
manual-serve actions. Core state and configured fixtures are provisionally
retained on selection changes; raster and fixture video continue even without
a valid game. Live-switch and conflicting-input behaviour is not verified.

The two functional paddle inputs accept normalized positions from 0.0 (top)
to 1.0 (bottom); analogue paddle RC behaviour is not simulated. Pin 7 selects
ball speed, pin 5 selects two or four rebound angles, and pin 13 selects
large or small bats. Pin 8 selects automatic or manual serve; the separate
manual-serve action accepts an eligible high-to-low edge. Pin 25 resets on a
high-to-low transition.

The provisional slow ball divider is 20,436 master clocks per horizontal
step; fast is twice as fast. Provisional 20- and 40-degree slopes are 9/24
and 20/24 raster lines per horizontal step. These values, rebound mapping,
contact ordering and serve timing are not hardware-verified.

### Games and geometry

Each game has explicit state and rules; shared mechanisms include ball state,
paddle inputs, score values, raster primitives, timing and video generators.
Collision detection uses the same visible geometry as video generation, in
hardware raster coordinates rather than desktop pixels. Geometry is
caller-supplied and provisional; unresolved values are marked
`TODO(GEOMETRY-VERIFY)`.

- **Tennis:** two bats, top and bottom reflections, scoring, manual and
  automatic serves, reset and game over at 15. Bat-section rebounds, scoring
  planes and serve origin, direction and timing are provisional.
- **Practice:** one right-side bat and a three-sided court shared geometrically
  with Squash, but a separate state machine. Provisionally, each miss
  increments the left score, the right score is display-only, and 15 misses
  ends the game. Miss plane, scoring, serves and end rules are unverified.
- **Squash:** two visible bats and an explicit enabled player. The documented
  right-hand player hits first and valid hits alternate. Contact with a
  disabled bat is reported and provisionally passes through. Scoring,
  post-point behaviour, serve details and disabled-bat response remain
  unverified.
- **Soccer:** each of the two physical paddle inputs controls its side's
  goalkeeper and forward; there are no independent forward controls. The
  geometry includes both goals, posts and openings. Goalkeeper, forward,
  boundary and goal contacts are distinct. A goal scores for the opposite
  side and updates the score video. Provisionally, the entire ball must fit
  in the opening at the goal plane. Non-goal post contact reflects the ball
  horizontally back into play. Player paths, rebound rules, goal edges,
  serves and the 15-point end rule remain unverified against hardware.

At game over, hits and scoring stop; ball and applicable boundary movement
continue until reset. Power-on phases, scores and other hardware-dependent
assumptions remain provisional and are marked `TODO(HARDWARE-VERIFY)` in
the source.

The nominal digital dimensions are ball 2 clocks by 5 lines, small bat
1 by 14, large bat 1 by 28, target 5 by 14 and field element 1 by 2.
Score elements are approximately 10 clocks wide; the score region is 30
lines high for the 625-line variant and 20 for the 525-line variant. These
are translations of approximate nominal dimensions, not verified positions.

### Video and diagnostics

The core generates separate logical ball, player and score/field signals from
explicit fixtures. Score values range from 0 to 15; numeral glyphs and
positions are provisional. Sync and physical output drives remain unavailable
pending timing and polarity evidence, rather than being assumed inactive.
Logical frame capture samples each raster position before advancing its clock.

Contacts and game events are observations, not inputs to gameplay. They include
boundaries, bats, walls, Soccer objects and goals, scoring and serves. The
most recently completed clock's observations are cleared on the next clock;
changing pins or fixtures does not clear them. `NoTrace` discards trace events;
`MemoryTrace` records input transitions and game observations in unbounded
vectors. Output transitions and functional paddle/serve actions are not
currently traced.

`CoreSnapshot` is a read-only diagnostic view, not a save state: it omits
external input drives and trace history. Clone the chip to capture its complete
in-memory state and replace it with that clone to restore it; trace history
follows the sink's clone semantics. There is no persistent save/restore API.

## Desktop viewer

From `ay3-emulator`, run:

```text
cargo run -p ay3-desktop                  # Tennis
cargo run -p ay3-desktop -- --practice
cargo run -p ay3-desktop -- --squash
cargo run -p ay3-desktop -- --soccer
```

`--tennis` also selects Tennis explicitly. Startup and in-window selection
drive the emulated selector pins. The viewer displays core-generated samples
with nearest-neighbour scaling and provisional courts and hexadecimal score
glyphs; grey indicates an unavailable signal when no known signal is active.

| Control | Action |
| --- | --- |
| W / S | Move left paddle (unused in Practice) |
| Up / Down | Move right paddle, including the Practice bat |
| 1 / 2 / 3 / 4 | Select Tennis / Soccer / Squash / Practice |
| Space / R | Manual serve / reset |
| B / N / T / A | Toggle ball speed / bat size / angles / serve mode |
| P | Pause or resume |
| C / L / F | Advance one clock / 128 clocks / 39,936 clocks |

Release Space before the next manual serve. Steps work while paused or
running. While running, the viewer advances one frame's worth of clocks per
window refresh; this is a developer convenience, not real-time emulation.
Paddle movement depends on emulated clocks, and reset clears the displayed
raster until it is sampled again.

As an explicit **console policy**, changing games resets the outgoing game,
releases the selectors, selects the incoming game, installs its fixture and
resets it. It also clears the displayed raster while preserving the master
clock, paddle settings and configuration inputs. Reselecting the current game
does not reset it. This is not a claim about actual chip switching behaviour.
The host changes inputs and fixture configuration, not game state or collision
results.

### Manual interactive validation

Native window startup has been smoke-tested for all four modes. This confirms
only that a window appeared; it does not validate physical controls or play.
The following checks require a human observer. `Awaiting` means not yet
verified, not a pass or failure.

| Mode | Launch smoke | Controls | Gameplay | Scoring/state | Special check |
| --- | --- | --- | --- | --- | --- |
| Tennis | PASS | PASS | PASS | PASS | Complete game and restart: PASS |
| Soccer | PASS | PASS | PASS | PASS | Goal and continuation: PASS |
| Squash | PASS | PASS | PASS | PASS | Enabled-player alternation: PASS |
| Practice | PASS | PASS | PASS | PASS | Wall return and miss: PASS |

Manual observations reported: manual serve **PASS**, reset **PASS** (game
modes not specified). Soccer was initially reported **FAIL** due to an
end-boundary reflection failure. The tester subsequently reported that the
boundary defect was remediated and that **all games now pass testing**. Soccer
retests A, B and C are **PASS**; M3-R03 interactive validation is **PASS**.

The identified cause was that Soccer's non-goal post-contact branch reported
a contact without reversing horizontal direction. Goal detection and
goalkeeper interception are separate paths. The original manual baseline
was A: FAIL, B: PASS, C: PASS; retests on the corrected desktop build:

| Soccer retest | Expected | Result |
| --- | --- | --- |
| A: outside goal opening | Reflect, no goal or score change, play continues | PASS |
| B: through goal opening | Goal and correct scoring | PASS |
| C: goalkeeper interception | Ball returns or remains in play; no incorrect goal | PASS |

Run the viewer using the commands above. For each mode, record PASS or FAIL
for every check, including the mode, controls used, observed result and steps
to reproduce any failure. The raster score uses hexadecimal 0–F; the panel
also shows decimal scores. Geometry and point rules remain provisional.

- **Tennis:** use both paddles, return and miss balls, and check scoring and
  boundary rebounds. Play until a score reaches 15 and the game ends; press
  R and verify scores reset and a new game can be served.
- **Soccer:** move each side's goalkeeper and forward with its single paddle
  control. Play until a goal, confirm the opposite side's score changes once,
  and observe the next serve and continuation. Check all three Soccer retests
  above, including the non-goal post rebound.
- **Squash:** observe both bats and the enabled-player panel. Check that Right
  hits first, a valid hit enables the other player, and a disabled bat does
  not make a normal hit. Check the wall, a miss, score and subsequent serve.
- **Practice:** use the right paddle to return the ball and observe wall and
  boundary rebounds. Miss a ball, check the provisional left miss counter,
  then verify the next serve and R reset.

Also check automatic and manual serve (A and Space) and switch modes with
1–4. Switching to a different game resets both games under the viewer's
console policy. Record any failure with exact mode, controls, score/phase and
visible behaviour; retain `Awaiting` for anything not actually observed.

## Diagnostic frame export

From `ay3-emulator`, for example:

```text
cargo run -p frame-export -- --variant 8500 --fixture combined --mode sources --scale 4 --output frame.png
cargo run -p frame-export -- --variant 8500-1 --fixture ball --mode monochrome --scale 2 --output ball.png
```

Variants are `8500` and `8500-1`; fixtures are `score-field`, `left-player`,
`right-player`, `ball` and `combined`. Scale is an integer from 1 to 8, and
an output path is required. Run `cargo run -p frame-export -- --help` for
defaults. The images use diagnostic colours and provisional geometry, not
authentic reference screens.

`sources` stacks ball, left player, right player, score/field and sync panels
in red, green, blue, yellow and magenta. Active signals use the panel colour,
inactive signals are black and unavailable signals are grey. `monochrome`
shows white for any active signal, black when all are known inactive and grey
otherwise; use `sources` to see unavailable signals hidden by active ones.
Sync is currently unavailable.

## Validation

From the repository root:

```text
cd ay3-emulator
cargo fmt --check
cargo check --workspace
cargo test --workspace
```

The Milestone 3 review passed all three commands: **184 tests passed, none
failed or ignored**. Test compilation reported incremental-cache cleanup
warnings (`Directory not empty`); `cargo check` reported no source warnings.
The suite includes the earlier core, video, golden-frame and Tennis regressions.
The in-memory restoration follow-up passed the same checks with 189 tests.
The cross-game regression follow-up passed them with 195 tests.
The final release-gate rerun passed formatting, workspace check and build,
and all **197 tests**, with none failed, ignored or filtered out. Compilation
reported incremental-cache cleanup warnings (`Directory not empty`).
After M4-P002 selector dispatch, the workspace suite passed **199 tests**,
with none failed, ignored or filtered out.

The deterministic harness selects games through physical pins and schedules
inputs and expectations at exact master clocks. It checks state, logical
signals, contacts and events, with replayed state and traces. Both variants
are exercised by the main script suites:

- Tennis: 19 scenarios, including hits, misses, serves, settings and game over.
- Practice: 18 scenarios, including wall/bat contacts, serves and scoring.
- Squash: 16 scenarios, including alternating and wrong-player contacts.
- Soccer: six named collision and 11 goal/flow scenarios, plus edge tests.

Desktop controls and game transitions are tested headlessly, including
comparisons with core scripts and logical frame output. Native-window startup
has been smoke-tested in all four modes; all games were subsequently reported
to pass testing after a Soccer end-boundary correction. Soccer retests A, B
and C were all reported as passing.
The desktop and scripts may use different provisional fixtures.

In-memory restore tests pass for all four games and both variants, including
pending serves, Practice mid-motion, Squash enabled-player transitions and
Soccer non-zero scores and goals. Replayed state, complete logical frames and
traces match. Persistent save/restore is not implemented or required for this
in-memory validation. Cross-game regression checks shared invariants, long
per-game replays and repeated Tennis → Soccer → Squash → Practice → Tennis
switching, including state, logical frames and available traces. The desktop
reset policy is tested separately from provisional core selector retention.
No formal performance benchmark has been established.

## Next steps

- Verify sync and output polarity, geometry, ball timing, collision and
  rebound behaviour, scoring, serves and reset details against approved
  hardware evidence.
- Milestone 4's [M4-P001 evidence audit](MILESTONE_4_RIFLE_EVIDENCE_AUDIT.md)
  records the pre-selector architecture and unresolved rifle behaviour;
  M4-P002 adds selector dispatch, but rifle gameplay is not yet implemented.

Hardware-accurate video, audio output, analogue paddle simulation and the
AY-3-8515 are not implemented.
