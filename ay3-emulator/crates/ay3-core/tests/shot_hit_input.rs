//! Shot (pin 26) and Hit (pin 27) positive-pulse edge detection tests.

use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::{GameEvent, GameObservation};
use ay3_core::pins::{DigitalInputPin, PinDrive, PinLevel};

#[test]
fn open_pull_down_inputs_resolve_low() {
    let chip = Ay38500::new(ChipVariant::Ay38500);
    assert_eq!(
        chip.resolved_input(DigitalInputPin::Shot),
        PinLevel::Low,
        "Open Shot pulls down to Low"
    );
    assert_eq!(
        chip.resolved_input(DigitalInputPin::Hit),
        PinLevel::Low,
        "Open Hit pulls down to Low"
    );
}

#[test]
fn open_pull_down_maintains_low_on_clock() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    chip.run_clocks(10);
    assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::Low);
    assert_eq!(chip.resolved_input(DigitalInputPin::Hit), PinLevel::Low);
}

#[test]
fn driven_low_resolves_low() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.drive(DigitalInputPin::Hit, PinDrive::Low);
    assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::Low);
    assert_eq!(chip.resolved_input(DigitalInputPin::Hit), PinLevel::Low);
}

#[test]
fn driven_high_resolves_high() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::High);
    assert_eq!(chip.resolved_input(DigitalInputPin::Hit), PinLevel::High);
}

#[test]
fn open_to_high_input_drive_change() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    assert_eq!(chip.input_drive(DigitalInputPin::Shot), PinDrive::Open);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    assert_eq!(chip.input_drive(DigitalInputPin::Shot), PinDrive::High);
    assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::High);
}

#[test]
fn single_shot_pulse_generates_one_shot_event() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    // Clock with open (pulled low) Shot.
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event when input is low");

    // Drive high to initiate pulse edge.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation on positive edge");
    match &observations[0] {
        GameObservation::Event(GameEvent::Shot) => {}
        other => panic!("Expected Shot event, got {other:?}"),
    }

    // Keep high for multiple clocks; no additional event.
    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No event while held high");

    // Release back to open/low.
    chip.drive(DigitalInputPin::Shot, PinDrive::Open);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on falling edge");

    // Reset to open and wait.
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No spontaneous event");
}

#[test]
fn single_hit_pulse_generates_one_hit_event() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    // Clock with open (pulled low) Hit.
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event when input is low");

    // Drive high to initiate pulse edge.
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);
    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation on positive edge");
    match &observations[0] {
        GameObservation::Event(GameEvent::Hit) => {}
        other => panic!("Expected Hit event, got {other:?}"),
    }

    // Keep high for multiple clocks; no additional event.
    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No event while held high");

    // Release back to open/low.
    chip.drive(DigitalInputPin::Hit, PinDrive::Open);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on falling edge");
}

#[test]
fn short_pulse_still_generates_one_event() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Event on rising edge");

    // Immediately drop back to low on the next clock.
    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on falling edge");

    // Wait and verify no additional events.
    chip.run_clocks(5);
    assert_eq!(chip.game_observations().len(), 0);
}

#[test]
fn multiple_sequential_pulses_generate_multiple_events() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    for pulse_number in 0..3 {
        chip.run_clocks(2);

        chip.drive(DigitalInputPin::Shot, PinDrive::High);
        chip.run_clocks(1);
        assert_eq!(
            chip.game_observations().len(),
            1,
            "Pulse {} generates one event",
            pulse_number + 1
        );

        chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    }
}

#[test]
fn held_high_does_not_generate_repeated_events() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Event on first rising edge");

    // Hold high for many clocks.
    for clock_number in 0..100 {
        chip.run_clocks(1);
        assert_eq!(
            chip.game_observations().len(),
            0,
            "No event on clock {} while held high",
            clock_number
        );
    }
}

#[test]
fn shot_and_hit_are_independent() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);

    // Drive only Shot high.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation");
    assert!(matches!(
        &observations[0],
        GameObservation::Event(GameEvent::Shot)
    ));

    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(1);

    // Now drive only Hit high.
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);
    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation");
    assert!(matches!(
        &observations[0],
        GameObservation::Event(GameEvent::Hit)
    ));
}

#[test]
fn shot_followed_by_hit_in_same_clock_generates_both_events() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);

    // Drive both high simultaneously.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);

    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 2, "Two observations in same clock");

    // Both should be events (order: Shot first, then Hit).
    assert!(matches!(
        &observations[0],
        GameObservation::Event(GameEvent::Shot)
    ));
    assert!(matches!(
        &observations[1],
        GameObservation::Event(GameEvent::Hit)
    ));
}

#[test]
fn shot_without_hit_is_valid() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);

    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation");
    assert!(matches!(
        &observations[0],
        GameObservation::Event(GameEvent::Shot)
    ));

    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No spontaneous Hit event");
}

#[test]
fn shot_with_subsequent_hit_is_valid() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    // Shoot.
    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    let shot_obs = chip.game_observations().to_vec();
    assert!(matches!(
        &shot_obs[0],
        GameObservation::Event(GameEvent::Shot)
    ));

    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(5);

    // Then hit (later).
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);
    let hit_obs = chip.game_observations().to_vec();
    assert_eq!(hit_obs.len(), 1, "One Hit observation");
    assert!(matches!(
        &hit_obs[0],
        GameObservation::Event(GameEvent::Hit)
    ));
}

#[test]
fn direct_hit_without_shot_is_valid() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);

    let observations = chip.game_observations().to_vec();
    assert_eq!(observations.len(), 1, "One observation");
    assert!(matches!(
        &observations[0],
        GameObservation::Event(GameEvent::Hit)
    ));

    chip.drive(DigitalInputPin::Hit, PinDrive::Low);
    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No spontaneous Shot event");
}

#[test]
fn deterministic_pulse_sequence_scenario() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    // Scenario: Shot, then wait, then Hit, then another Shot.
    // Verify exactly the expected events in order.

    let mut all_events = Vec::new();

    // First shot pulse.
    chip.run_clocks(5);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    all_events.extend_from_slice(chip.game_observations());
    chip.run_clocks(1); // Hold high without additional event

    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(10);

    // First hit pulse.
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);
    all_events.extend_from_slice(chip.game_observations());
    chip.run_clocks(1); // Hold high without additional event

    chip.drive(DigitalInputPin::Hit, PinDrive::Low);
    chip.run_clocks(10);

    // Second shot pulse.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    all_events.extend_from_slice(chip.game_observations());
    chip.run_clocks(1); // Hold high without additional event

    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(5);

    // Verify exactly 3 events in the correct order.
    assert_eq!(all_events.len(), 3, "Three events total");
    assert!(matches!(
        &all_events[0],
        GameObservation::Event(GameEvent::Shot)
    ));
    assert!(matches!(
        &all_events[1],
        GameObservation::Event(GameEvent::Hit)
    ));
    assert!(matches!(
        &all_events[2],
        GameObservation::Event(GameEvent::Shot)
    ));
}

#[test]
fn cloning_preserves_pulse_state() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Event on first chip");

    // Clone the chip mid-pulse.
    let mut cloned = chip.clone();

    // Both should stay held high without generating another event.
    chip.run_clocks(1);
    cloned.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on original");
    assert_eq!(cloned.game_observations().len(), 0, "No event on clone");

    // Both should recognize the falling edge.
    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    cloned.drive(DigitalInputPin::Shot, PinDrive::Low);

    chip.run_clocks(1);
    cloned.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on falling edge");
    assert_eq!(cloned.game_observations().len(), 0, "No event on falling edge");

    // Both should recognize the next rising edge.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    cloned.drive(DigitalInputPin::Shot, PinDrive::High);

    chip.run_clocks(1);
    cloned.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Event on second pulse");
    assert_eq!(cloned.game_observations().len(), 1, "Event on second pulse");
}

#[test]
fn open_to_driven_low_does_not_trigger_edge() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::Low);

    // Explicitly drive to Low (no edge, since it's already Low).
    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event: open->Low is not a pulse");
}

#[test]
fn driven_high_to_open_does_not_trigger_falling_edge() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Rising edge event");

    // Drive to Open (which pulls low, same resolved value as before the pulse).
    chip.drive(DigitalInputPin::Shot, PinDrive::Open);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No falling edge event");
}

#[test]
fn both_inputs_independent_during_held_states() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);

    chip.run_clocks(1);

    // Hold Shot high, Hit low.
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Shot event");

    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No events while held");

    // Now pulse Hit while Shot is still high.
    chip.drive(DigitalInputPin::Hit, PinDrive::High);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 1, "Hit event while Shot held high");
    assert!(matches!(
        &chip.game_observations()[0],
        GameObservation::Event(GameEvent::Hit)
    ));

    chip.run_clocks(10);
    assert_eq!(chip.game_observations().len(), 0, "No events while both held");

    // Release Shot.
    chip.drive(DigitalInputPin::Shot, PinDrive::Low);
    chip.run_clocks(1);
    assert_eq!(chip.game_observations().len(), 0, "No event on Shot falling edge");

    // Hit still high should not trigger.
    chip.run_clocks(5);
    assert_eq!(chip.game_observations().len(), 0, "No events while Hit held");
}
