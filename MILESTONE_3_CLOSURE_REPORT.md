# Milestone 3 closure report

**Closed:** 2026-12-06

**Final release gate:** PASS WITH NON-BLOCKING OBSERVATIONS

Milestone 3 is closed for its defined scope. This is not a certification of
hardware accuracy.

## Delivered scope

- Explicit physical-pin selection and separate game state and rules for Tennis,
  Soccer, Squash and Practice.
- Provisional game geometry and gameplay, shared clocked mechanisms, logical
  video, deterministic scripted inputs, contacts and observational events.
- Four-mode desktop viewer, diagnostics, tracing and cross-game regression
  coverage.

## Acceptance evidence

| Review | Result | Evidence |
| --- | --- | --- |
| M3-R01: in-memory restoration | PASS | All four games and both variants; deterministic continuation, including Squash enabled player and Soccer scores and traces. |
| M3-R02: cross-game regression | PASS | Shared invariants, game-specific long replays and repeated switching passed. |
| M3-R03: interactive validation | PASS | The tester reported all games passing, including Tennis completion and restart, Squash player alternation, Practice wall return and miss, and Soccer goal and continuation. |
| M3-R04: final release review | PASS WITH NON-BLOCKING OBSERVATIONS | Final workspace checks and suite passed after Soccer retesting. |

Manual serve and reset were also reported as passing; the game modes for those
two observations were not specified. See the [README](README.md#manual-interactive-validation)
for the recorded per-game results.

### Soccer boundary remediation

Manual testing initially found that a ball reaching a Soccer end boundary
outside the goal opening did not reflect. The non-goal post-contact branch
reported contact without reversing horizontal direction. The correction
reflects that contact and records an observational boundary-reflection event;
goal detection and goalkeeper interception remain separate.

Automated regression and deterministic replay passed on both chip variants.
The tester subsequently reported all three corrected-build retests passing:

| Retest | Result |
| --- | --- |
| A: outside goal opening, reflect without scoring and continue play | PASS |
| B: through goal opening, goal and correct scoring | PASS |
| C: goalkeeper interception without an incorrect goal | PASS |

## Final automated validation

The final release-gate rerun from [ay3-emulator](ay3-emulator/) used:

| Command | Result |
| --- | --- |
| `cargo fmt --check` | PASS |
| `cargo check --workspace` | PASS |
| `cargo build --workspace` | PASS |
| `cargo test --workspace` | PASS: 197 passed, 0 failed, 0 ignored, 0 filtered out |

The suite includes [cross-game regression](ay3-emulator/crates/ay3-core/tests/cross_game_regression.rs),
[in-memory restoration](ay3-emulator/crates/ay3-core/tests/multigame_resume.rs)
and Soccer collision and goal regressions. Build and test compilation emitted
incremental-cache cleanup warnings (`Directory not empty`); checks completed
successfully. No existing formal performance benchmark was found.

## Non-blocking observations

- Geometry and hardware-dependent timing, collision, rebound, scoring, serve,
  reset and selector behaviour remain provisional where documented by
  `TODO(GEOMETRY-VERIFY)` and `TODO(HARDWARE-VERIFY)`.
- Desktop game switching is a console policy, not verified chip behaviour.
- Save/restore validation covers in-memory clones; persistent save files were
  not required and are not implemented. `CoreSnapshot` is diagnostic only.
- Sync and physical output polarity remain unverified. Hardware-accurate
  video, audio output, analogue paddle simulation and AY-3-8515 are not
  implemented.

## Next milestone

Begin Milestone 4 with a rifle-game architecture and evidence audit. No
Milestone 4 implementation is included in this closure.
