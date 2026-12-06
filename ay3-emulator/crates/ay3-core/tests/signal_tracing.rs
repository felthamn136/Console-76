use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::{DigitalInputPin, PinDrive, PinFunction, PinLevel};
use ay3_core::trace::{MemoryTrace, NoTrace, TraceEvent, TraceSink};

fn exercise<S: TraceSink>(chip: &mut Ay38500<S>) {
    chip.drive(DigitalInputPin::Tennis, PinDrive::High);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.run_clocks(127);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    chip.clock();
    chip.drive(DigitalInputPin::Tennis, PinDrive::Open);
    chip.run_clocks(39_808);
    chip.drive(DigitalInputPin::Shot, PinDrive::Open);
}

#[test]
fn identical_executions_produce_identical_transition_traces() {
    let mut first = Ay38500::with_trace(ChipVariant::Ay38500, MemoryTrace::default());
    let mut second = Ay38500::with_trace(ChipVariant::Ay38500, MemoryTrace::default());
    exercise(&mut first);
    exercise(&mut second);

    assert_eq!(first.trace_sink().events(), second.trace_sink().events());
    assert_eq!(
        first.trace_sink().events(),
        &[
            TraceEvent {
                master_clock: 0,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Tennis),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
            TraceEvent {
                master_clock: 127,
                horizontal_position: 127,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Shot),
                previous_state: PinLevel::Low,
                new_state: PinLevel::High,
            },
            TraceEvent {
                master_clock: 128,
                horizontal_position: 0,
                vertical_position: 1,
                pin: PinFunction::DigitalInput(DigitalInputPin::Tennis),
                previous_state: PinLevel::Low,
                new_state: PinLevel::High,
            },
            TraceEvent {
                master_clock: 39_936,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Shot),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
        ]
    );
}

#[test]
fn no_trace_does_not_change_chip_behavior() {
    let mut untraced = Ay38500::with_trace(ChipVariant::Ay38500, NoTrace);
    let mut traced = Ay38500::with_trace(ChipVariant::Ay38500, MemoryTrace::default());
    exercise(&mut untraced);
    exercise(&mut traced);

    assert_eq!(untraced.timing(), traced.timing());
    for pin in [DigitalInputPin::Tennis, DigitalInputPin::Shot] {
        assert_eq!(untraced.input_drive(pin), traced.input_drive(pin));
        assert_eq!(untraced.resolved_input(pin), traced.resolved_input(pin));
    }
    assert_eq!(untraced.clock(), traced.clock());
    assert_eq!(untraced.run_clocks(1000), traced.run_clocks(1000));
    assert_eq!(untraced.timing(), traced.timing());
}
