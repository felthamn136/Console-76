# Milestone 4: rifle architecture and evidence audit

**Scope:** M4-P001 only; architecture observations describe that audit's
pre-M4-P002 state. Milestones 0–3 are completed and validated; see the
[Milestone 3 closure report](MILESTONE_3_CLOSURE_REPORT.md). No rifle game
behaviour is implemented by this audit.

## Evidence and classification

The approved [hardware specification](<../Project Specifications/Download the complete AY-3-8500 _ AY-3-8515 Emulator Hardware Specification.docx>)
and [geometry specification](<../Project Specifications/Download the Game Screen Geometry Specification.docx>)
are the principal sources. The supplied manufacturer PDFs are scanned and
did not yield usable extracted text in this audit. `DatasheetExplicit` below
identifies facts expressly established by the current prompt or attributed to
the datasheet in those approved specifications; it does not claim independent
inspection or measurement of the physical device.
The standalone Milestone 4 prompt pack could not be read because access was
denied; this audit uses the supplied M4-P001 prompt and the accessible approved
specifications.

Classes used below:

- **DatasheetExplicit:** an explicitly stated project-approved datasheet fact.
- **DatasheetDerived:** a calculation from approved nominal datasheet facts.
- **HardwareVerified:** supported by an identified physical measurement.
- **SecondaryBehaviouralEvidence:** behaviour reported by a non-primary
  description without independent hardware verification.
- **ProvisionalModel:** an implementation or fixture used without hardware proof.
- **EmulatorPolicy:** an explicitly identified project or implementation choice.
- **Unknown:** not determined by the evidence reviewed.

No rifle-specific physical measurements or independently validated secondary
behavioural sources were identified. Consequently this audit makes no
`HardwareVerified` or `SecondaryBehaviouralEvidence` claims.

### Interface and video

| Requirement or question | Class | Evidence and qualification |
| --- | --- | --- |
| Rifle Game 1 selector: pin 18 | DatasheetExplicit | Current prompt; hardware specification sections 5 and 12. |
| Rifle Game 2 selector: pin 19 | DatasheetExplicit | Current prompt; hardware specification sections 5 and 12. |
| Game selectors are active low; unselected selectors can be open | DatasheetExplicit | Hardware specification sections 12 and 32.5. Conflicting selections are not specified. |
| Shot input: pin 26, positive pulse | DatasheetExplicit | Current prompt; hardware specification sections 5 and 17. |
| Hit input: pin 27, positive pulse | DatasheetExplicit | Current prompt; hardware specification sections 5 and 17. |
| Open Shot and Hit inputs pull down to VSS | DatasheetExplicit | Current prompt; hardware specification section 5. |
| Target nominal width approximately 2.5 µs; height 14 lines | DatasheetExplicit | Current prompt; hardware specification section 33.6 and geometry specification section 8. |
| Target width approximately 5 clocks at two clocks per microsecond | DatasheetDerived | Hardware specification sections 33.5–33.6; geometry specification section 2. This is a nominal digital translation, not a measured position. |
| External optical sampling and aim-coordinate processing are outside the chip core | EmulatorPolicy | Hardware specification sections 2 and 17. The core receives externally supplied Shot and Hit signals. |
| One event per positive Shot or Hit pulse | EmulatorPolicy | Hardware specification sections 33.7 and 35.7 specify a baseline emulator convention, not a measured pulse-width guarantee. It is not implemented for rifle gameplay yet. |
| Minimum accepted Shot pulse width | Unknown | Hardware specification sections 28 and 33.7 explicitly leave it open. |
| Minimum accepted Hit pulse width | Unknown | Same as above; do not infer a minimum from clock sampling or the one-event convention. |
| Precise pulse sampling, same-clock Shot/Hit ordering, and held or overlapping pulse interactions | Unknown | Positive polarity alone does not establish these behaviours; no measured ordering was identified. |
| Multiple or absent six-game selections and live switching | Unknown | Hardware specification section 28; the existing four-game resolution policy is not evidence of physical behaviour. |
| Which logical/physical video output carries each rifle element | Unknown | Separate video outputs exist, but the reviewed material does not unambiguously map every rifle target/ball element to one. Do not silently conflate target and ball. |
| Exact target and counter positions, glyphs, and variant-specific positional differences | Unknown | Geometry specification sections 8–9 and 16; current score and geometry fixtures are provisional. |
| Logical raster rectangles and score glyph fixtures | ProvisionalModel | Existing geometry and score generators use caller-supplied, unverified positions and glyphs; they are not rifle hardware measurements. |

### Game behaviour

The following broad requirements are stated in the approved hardware
specification sections 16.5–16.6 and 17. They describe the intended
observable behaviour, not a verified implementation of its exact timing.

| Requirement or question | Class | Evidence and qualification |
| --- | --- | --- |
| Rifle Game 1 has a large target moving around the screen | DatasheetExplicit | Hardware specification section 16.5; geometry specification section 8. |
| A trigger action increments the shot counter | DatasheetExplicit | Hardware specification section 16.5; exact acceptance conditions and timing remain unresolved. |
| A valid hit increments the hit counter, produces a hit sound, and temporarily blanks the target | DatasheetExplicit | Hardware specification section 16.5. The meaning and timing of a valid hit are not fully specified. |
| After 15 shots the score appears; play may continue without additional scoring | DatasheetExplicit | Hardware specification section 16.5. The exact transition clock, display layout and counter gating details remain unknown. |
| Rifle Game 2 ball traverses left to right under manual-serve control; other behaviour follows Game 1 | DatasheetExplicit | Hardware specification section 16.6; geometry specification section 9. Precise path, speed and object/video representation are not established. |
| Nominal hit tone: 976 Hz for 32 ms | DatasheetExplicit | Hardware specification sections 18 and 35.5; sound generation is not yet implemented. |
| Rifle Game 1 internal movement algorithm | Unknown | The broad moving-target description does not specify the algorithm. |
| Rifle Game 1 motion sequence, initialization and seed behaviour | Unknown | No sequence, randomness, seed or reset reproducibility has been established. |
| Exact Game 1 movement boundaries | Unknown | Geometry specification sections 8 and 16 explicitly leave the movement rectangle unresolved. |
| Exact Game 2 path, start/end coordinates and travel line | Unknown | Geometry specification sections 9 and 16 explicitly leave these unresolved. |
| Exact Game 2 speed and movement phase | Unknown | No rifle-specific speed or divider was established; ball-game speed is not proof. |
| Target blanking duration | Unknown | Hardware specification section 28 explicitly leaves it open. |
| Target movement while blanked | Unknown | No evidence establishes whether motion continues, pauses or resets. |
| Hit validity, shot/hit association, repeat hits during blanking, counter placement and reset details | Unknown | The broad description does not resolve these edge cases or their timing. |
| Sound overlap priority and exact output waveform/polarity | Unknown | Hardware specification section 18 leaves overlap priority open; current core has no implemented sound output. |

## Existing architecture

- [Physical pins](ay3-emulator/crates/ay3-core/src/pins.rs) already represent
  pins 18, 19, 26 and 27. `PinDrive` preserves Low, High and Open separately;
  [input resolution](ay3-emulator/crates/ay3-core/src/chip.rs) pulls open
  Shot and Hit low and other digital controls high. Input transitions are traced.
- The current `game_selection()` considers **only pins 20–23**. Rifle pins
  alone resolve as no ball-game selection; a rifle pin asserted alongside a
  ball selector is currently ignored by that resolution and the ball game can
  still run. The existing invalid mask and tests cover only the four ball-game
  selectors. This is a current implementation limitation, not rifle or
  conflicting-selector hardware behaviour.
- [GameState](ay3-emulator/crates/ay3-core/src/game.rs) and chip clock,
  reset and functional manual-serve dispatch contain only the four ball games.
  Shot and Hit transitions are preserved and traced but do not perform rifle
  gameplay. There is no rifle state, target generator, rifle counter logic or
  sound generator.
- [TimingState](ay3-emulator/crates/ay3-core/src/timing.rs), raster geometry,
  [logical video and frame capture](ay3-emulator/crates/ay3-core/src/video.rs),
  [trace sinks](ay3-emulator/crates/ay3-core/src/trace.rs), and the
  [script harness](ay3-emulator/crates/ay3-core/tests/support/tennis_script.rs)
  provide useful infrastructure. The harness can already drive physical pins,
  but its game choices, assertions and game observations are ball-game-specific.
- [ScoreValue and raster glyphs](ay3-emulator/crates/ay3-core/src/video/score.rs)
  may be useful for bounded values and rendering, but rifle shots and hits
  require their own semantics and display gating. Clone-based machine
  continuation and deterministic traces are existing regression patterns,
  not persistent save-state support.

## Reuse boundaries

Reuse the pin/drive abstraction, raster timing and rectangle primitives,
nominal target size, logical signal infrastructure, and deterministic testing
and tracing patterns where their invariants actually apply. Extend explicit
selection and state dispatch only in a later prompt; do not infer conflicting
selection behaviour or alter physical pin drives.

Do **not** blindly reuse ball movement dividers, trajectories, collision and
bat topology, ball-sized rendering, Tennis score/serve/end phases, player-side
score meanings, or game-over transitions as rifle rules. In particular,
[BallGenerator](ay3-emulator/crates/ay3-core/src/video/ball.rs) is tied to
`BallState` and the nominal ball size, not the larger Game 1 target. Existing
ball contacts and events cannot substitute for independent external Shot and
Hit input semantics. The functional manual-serve action and pin 8's serve-mode
input must not be conflated. The optical model belongs outside the core.

Any later provisional rule must be labelled as such and remain replaceable
when evidence is obtained. No speculative state, motion, scoring or cleanup is
introduced here; existing ball-game code and behaviour are unchanged.

## Validation

`cargo test --workspace` passed both before and after this documentation-only
audit: **197 passed, 0 failed, 0 ignored, 0 filtered out** in each run. Both
runs reported incremental-cache cleanup warnings (`Directory not empty`).
No architecture cleanup was warranted or performed.
