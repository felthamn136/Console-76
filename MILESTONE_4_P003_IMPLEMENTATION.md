# Milestone 4, Prompt 003: Shot and Hit Input Semantics Implementation

## Overview

This document describes the implementation of deterministic pulse/event handling for Shot (Pin 26) and Hit (Pin 27) inputs in the AY-3-8500 emulator core.

## Requirements Met

1. ✅ **Pin 26 (Shot) and Pin 27 (Hit) support**
   - Both inputs use the existing pull-down input model
   - Open inputs resolve to PinLevel::Low
   - Explicit High drive is supported

2. ✅ **Deterministic edge detection**
   - Previous/current level tracking in Ay38500 struct
   - `shot_previous_level` and `hit_previous_level` fields maintain state
   - Positive-pulse edges (Low→High transition) are detected reliably

3. ✅ **Exactly one event per pulse**
   - Edge detection logic ensures only the rising edge generates an event
   - Held-high state does not generate repeated events
   - Events are cleared each clock before edge detection

4. ✅ **Independent Shot and Hit**
   - Shot and Hit are entirely separate signals
   - No calculation of Hit from target coordinates inside ay3-core
   - Both can occur in the same clock (Shot event followed by Hit event in observations)

5. ✅ **Multiple operational modes**
   - Shot without Hit: valid
   - Shot with subsequent Hit: valid
   - Direct Hit without Shot: valid for diagnostic testing
   - Multiple sequential pulses: each pulse generates exactly one event

6. ✅ **Hardware verification markers**
   - Minimum physical pulse widths marked as `TODO(HARDWARE-VERIFY)`
   - Located in clock() method documentation

## Implementation Details

### Code Changes

#### 1. Game Event Types (src/game.rs)
Added two new event types to the GameEvent enum:
```rust
/// Pin 26 positive-pulse edge detected.
Shot,
/// Pin 27 positive-pulse edge detected.
Hit,
```

#### 2. Chip State (src/chip.rs)
Added pulse-state tracking to the Ay38500 struct:
```rust
/// Previous level of Shot (pin 26) for edge detection.
shot_previous_level: PinLevel,
/// Previous level of Hit (pin 27) for edge detection.
hit_previous_level: PinLevel,
```

Initialized in `with_trace()` constructor:
```rust
shot_previous_level: PinLevel::Low,
hit_previous_level: PinLevel::Low,
```

#### 3. Pulse Detection Logic (src/chip.rs)
In the `clock()` method, immediately after clearing observations:

```rust
// Detect Shot (pin 26) and Hit (pin 27) positive-pulse edges.
// TODO(HARDWARE-VERIFY): Minimum accepted pulse widths.
let shot_current = self.resolved_input(DigitalInputPin::Shot);
if self.shot_previous_level == PinLevel::Low && shot_current == PinLevel::High {
    self.game_observations
        .push(GameObservation::Event(GameEvent::Shot));
}
self.shot_previous_level = shot_current;

let hit_current = self.resolved_input(DigitalInputPin::Hit);
if self.hit_previous_level == PinLevel::Low && hit_current == PinLevel::High {
    self.game_observations
        .push(GameObservation::Event(GameEvent::Hit));
}
self.hit_previous_level = hit_current;
```

#### 4. Import Addition (src/chip.rs)
Added GameEvent to imports:
```rust
use crate::game::{
    GameEvent, GameObservation, GameState, PracticeState, ResolvedGameSelection, Rifle1State,
    Rifle2State, SoccerState, SquashState, TennisState,
};
```

### Key Design Decisions

1. **Timing of edge detection:** Edge detection occurs at the start of each clock, after timing is advanced but before game-specific logic. This ensures consistent ordering and that all observations from one clock are available together.

2. **Pull-down behavior:** Leverages existing `resolved_input()` method which correctly implements pull-down for Shot and Hit (they resolve Low when Open).

3. **State preservation on clone:** Since `shot_previous_level` and `hit_previous_level` are part of the chip struct, they are automatically preserved when the chip is cloned. This is essential for deterministic replay and testing.

4. **Observation ordering:** When both Shot and Hit edges occur in the same clock, Shot is added to observations first, then Hit, based on the sequential code execution. The test `shot_followed_by_hit_in_same_clock_generates_both_events` verifies this.

5. **No repeated events:** The state machine ensures that only the rising edge triggers an event. While High is held, no additional events are generated. The falling edge also generates no event.

## Test Coverage

Created `tests/shot_hit_input.rs` with 20 comprehensive tests:

### Input Behavior Tests
1. `open_pull_down_inputs_resolve_low` - Verifies pull-down behavior
2. `open_pull_down_maintains_low_on_clock` - Verifies stability
3. `driven_low_resolves_low` - Explicit Low drive
4. `driven_high_resolves_high` - Explicit High drive
5. `open_to_high_input_drive_change` - Drive transition

### Single Pulse Tests
6. `single_shot_pulse_generates_one_shot_event` - Core Shot functionality
7. `single_hit_pulse_generates_one_hit_event` - Core Hit functionality
8. `short_pulse_still_generates_one_event` - Minimum duration pulse

### Held State Tests
9. `held_high_does_not_generate_repeated_events` - No repeat events (100 clocks tested)
10. `multiple_sequential_pulses_generate_multiple_events` - Sequential pulses work correctly

### Independence Tests
11. `shot_and_hit_are_independent` - Shot and Hit don't affect each other
12. `shot_followed_by_hit_in_same_clock_generates_both_events` - Both in same clock
13. `shot_without_hit_is_valid` - Shot alone is valid
14. `shot_with_subsequent_hit_is_valid` - Shot then Hit is valid
15. `direct_hit_without_shot_is_valid` - Hit alone is valid for diagnostics

### Edge Case Tests
16. `deterministic_pulse_sequence_scenario` - Complex sequence: Shot→Hit→Shot
17. `cloning_preserves_pulse_state` - Clone preserves pulse history
18. `open_to_driven_low_does_not_trigger_edge` - Open→Low is not an edge
19. `driven_high_to_open_does_not_trigger_falling_edge` - Falling edge not generated
20. `both_inputs_independent_during_held_states` - Independence with held signals

### Test Results
All 20 tests pass. Each test is deterministic and can be run independently or as a suite.

## Regression Testing

All workspace tests continue to pass with zero failures:
- **Previous baseline:** 197 tests passed (Milestone 4-P002)
- **After M4-P003:** 217 tests passed (197 baseline + 20 new shot_hit_input tests)
- **Failures:** 0
- **Ignored:** 0

Existing test files verified to work unchanged:
- ay3-core library tests: 20 tests (unchanged)
- ball_generation, ball_timing, boundary_collision tests: continue to pass
- cross_game_regression, diagnostics, field_generation tests: continue to pass
- game_selection, golden_frames, logical_frame tests: continue to pass
- multigame_resume, paddle_collision, player_generation tests: continue to pass
- practice_geometry, practice_scripted, score_generation tests: continue to pass
- signal_tracing, soccer_geometry, soccer_goals tests: continue to pass
- tennis_scripted, tennis_state, timing_validation tests: continue to pass
- video_sample, ay3-desktop tests: continue to pass
- frame-export tests: continue to pass

## Limitations and TODOs

As specified in the requirements, the following remain unimplemented:

1. **Hardware-verified pulse widths:** Minimum accepted pulse widths are not defined. They are marked `TODO(HARDWARE-VERIFY)` in the code.

2. **Rifle gameplay:** Shot and Hit events are generated and available in observations, but rifle game logic is not implemented. This is deferred to future prompts (M4-P004 and beyond).

3. **Target coordinates:** Hit validity is not calculated from target coordinates. This separates the input pulse detection from the rifle game logic, allowing independent testing of both.

4. **Sound generation:** No sound output is generated from Shot or Hit events, as the core lacks a sound generator.

## Architecture Conformance

This implementation follows established patterns in the codebase:

1. **State tracking pattern:** Similar to how manual_serve_action tracks the previous manual-serve level for edge detection
2. **Input resolution pattern:** Uses existing resolved_input() method for pull-down behavior
3. **Observation pattern:** Uses GameObservation enum to report detected events, same as game events
4. **Cloning/restoration pattern:** State is part of the struct, automatically cloned and restored
5. **TODO marking pattern:** Unresolved hardware details marked with TODO(HARDWARE-VERIFY)

## Validation Approach

The implementation is validated through:

1. **Deterministic unit tests:** Each test is fully specified and reproducible
2. **State machine verification:** Tests verify edge-detection state machine invariants
3. **Cloning/replay:** Clone-based testing ensures state is preserved correctly
4. **Regression suite:** All 197 prior tests continue to pass
5. **Empty observations on steady state:** Tests verify no spurious events

## Example Usage

```rust
let mut chip = Ay38500::new(ChipVariant::Ay38500);

// Wait for initial state
chip.run_clocks(1);

// Drive Shot high to generate pulse
chip.drive(DigitalInputPin::Shot, PinDrive::High);
chip.run_clocks(1);

// Collect the generated event
let observations = chip.game_observations();
assert_eq!(observations.len(), 1);
assert!(matches!(observations[0], GameObservation::Event(GameEvent::Shot)));

// Hold high - no additional events
chip.run_clocks(10);
assert_eq!(chip.game_observations().len(), 0);

// Release
chip.drive(DigitalInputPin::Shot, PinDrive::Open);
chip.run_clocks(1);
// No event on falling edge
assert_eq!(chip.game_observations().len(), 0);
```

## Files Modified

1. `ay3-emulator/crates/ay3-core/src/game.rs` - Added GameEvent::Shot and GameEvent::Hit
2. `ay3-emulator/crates/ay3-core/src/chip.rs` - Added pulse state tracking and detection logic
3. `ay3-emulator/crates/ay3-core/tests/shot_hit_input.rs` - New test file (20 tests)

## Conclusion

The implementation provides deterministic, hardware-compatible Shot and Hit pulse detection that:
- Generates exactly one event per positive pulse
- Maintains independence between Shot and Hit
- Supports multiple operational scenarios (shot-only, hit-only, combined)
- Preserves state correctly through cloning and restoration
- Passes all regression tests
- Marks unresolved hardware details clearly for future verification

The foundation is ready for rifle game logic implementation in subsequent milestones.
