use ay3_core::chip::Ay38500;
use ay3_core::config::{ChipVariant, ClockProfile};
use ay3_core::pins::{DigitalInputPin, OutputPin, PinDrive, PinLevel};
use ay3_core::trace::MemoryTrace;

#[test]
fn snapshots_do_not_change_the_core_or_its_trace() {
    let mut chip = Ay38500::with_trace_and_clock_profile(
        ChipVariant::Ay38500,
        ClockProfile::Nominal,
        MemoryTrace::default(),
    );
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.run_clocks(129);
    let before = chip.clone();

    let mut snapshot = chip.snapshot();
    assert_eq!(snapshot, chip.snapshot());
    assert_eq!(chip, before);
    assert_eq!(snapshot.variant, ChipVariant::Ay38500);
    assert_eq!(snapshot.clock_profile, Some(ClockProfile::Nominal));
    assert!(snapshot
        .resolved_inputs
        .contains(&(DigitalInputPin::Tennis, PinLevel::Low)));
    assert!(snapshot
        .resolved_inputs
        .contains(&(DigitalInputPin::Shot, PinLevel::Low)));
    assert_eq!(snapshot.resolved_inputs.len(), DigitalInputPin::ALL.len());
    assert_eq!(
        snapshot.resolved_inputs,
        DigitalInputPin::ALL.map(|pin| (pin, chip.resolved_input(pin)))
    );
    assert_eq!(snapshot.output_pins, OutputPin::ALL.map(|pin| (pin, None)));
    snapshot.master_clock = 0;
    snapshot.resolved_inputs[0].1 = PinLevel::Low;
    assert_ne!(snapshot, chip.snapshot());
    assert_eq!(chip, before);
}

#[test]
fn identical_core_states_produce_equal_snapshots() {
    let mut first = Ay38500::with_clock_profile(ChipVariant::Ay38500_1, ClockProfile::Nominal);
    let mut second = Ay38500::with_clock_profile(ChipVariant::Ay38500_1, ClockProfile::Nominal);
    first.drive(DigitalInputPin::Hit, PinDrive::High);
    second.drive(DigitalInputPin::Hit, PinDrive::High);
    first.run_clocks(1234);
    second.run_clocks(1234);
    assert_eq!(first.snapshot(), second.snapshot());

    second.drive(DigitalInputPin::Tennis, PinDrive::High);
    assert_eq!(first.snapshot(), second.snapshot());
    assert_ne!(
        first.input_drive(DigitalInputPin::Tennis),
        second.input_drive(DigitalInputPin::Tennis)
    );
    let without_profile = Ay38500::new(ChipVariant::Ay38500_1);
    assert_eq!(without_profile.snapshot().clock_profile, None);
    assert_eq!(first.snapshot().clock_profile, Some(ClockProfile::Nominal));
}

#[test]
fn snapshot_reflects_clock_progression() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    let initial = chip.snapshot();
    assert_eq!(initial.clock_profile, None);
    chip.run_clocks(39_936 + 129);
    let later = chip.snapshot();

    assert_eq!(initial.master_clock, 0);
    assert_eq!(initial.horizontal_counter, 0);
    assert_eq!(initial.vertical_counter, 0);
    assert_eq!(initial.frame_counter, 0);
    assert_eq!(later.master_clock, 40_065);
    assert_eq!(later.horizontal_counter, 1);
    assert_eq!(later.vertical_counter, 1);
    assert_eq!(later.frame_counter, 1);
}

#[test]
fn unimplemented_video_and_sync_outputs_remain_unavailable() {
    for (variant, clocks_per_frame) in [
        (ChipVariant::Ay38500, 39_936),
        (ChipVariant::Ay38500_1, 33_536),
    ] {
        let mut chip = Ay38500::new(variant);
        for clocks in [0, 1, 127, clocks_per_frame] {
            assert_eq!(chip.run_clocks(clocks).output_transitions, 0);
            let snapshot = chip.snapshot();
            for pin in [
                OutputPin::Ball,
                OutputPin::RightPlayer,
                OutputPin::LeftPlayer,
                OutputPin::ScoreAndField,
                OutputPin::Sync,
            ] {
                assert!(
                    snapshot.output_pins.contains(&(pin, None)),
                    "{variant:?} {pin:?}"
                );
            }
        }
    }
}
