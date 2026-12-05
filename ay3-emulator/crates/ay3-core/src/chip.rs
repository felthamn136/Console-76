//! The clock-driven game IC.

use crate::config::{ChipVariant, ClockProfile};
use crate::diagnostics::CoreSnapshot;
use crate::pins::{DigitalInputPin, OutputPin, PinDrive, PinFunction, PinLevel};
use crate::timing::TimingState;
use crate::trace::{NoTrace, TraceEvent, TraceSink};
use crate::video::ball::BallGenerator;
use crate::video::field::FieldGenerator;
use crate::video::player::{PlayerGenerator, PlayerSide};
use crate::video::score::{ScoreGenerator, ScoreNotConfigured, ScoreValue};
use crate::video::{VideoGenerators, VideoPin, VideoSample};

/// Events produced by one master-clock period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockResult {
    /// The clock completed a horizontal line.
    pub line_completed: bool,
    /// The clock completed a frame.
    pub frame_completed: bool,
    /// At least one known logical output changed during this clock.
    pub outputs_changed: bool,
}

/// Events accumulated over a batch of master-clock periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunResult {
    /// Number of master clocks executed.
    pub clocks_executed: u64,
    /// Number of horizontal lines completed.
    pub lines_completed: u64,
    /// Number of frames completed.
    pub frames_completed: u64,
    /// Number of clocks reporting an output change.
    ///
    /// A clock can report only whether outputs changed, not how many
    /// individual signals changed.
    pub output_transitions: u64,
}

/// An AY-3-8500 or AY-3-8500-1 game IC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ay38500<S = NoTrace> {
    timing: TimingState,
    clock_profile: Option<ClockProfile>,
    input_drives: [PinDrive; DigitalInputPin::ALL.len()],
    video: VideoGenerators,
    trace_sink: S,
}

impl Ay38500<NoTrace> {
    /// Creates a chip at the start of its first frame with all controls open.
    ///
    /// No clock profile is selected; each call to `clock` is one clock period.
    pub const fn new(variant: ChipVariant) -> Self {
        Self::with_trace(variant, NoTrace)
    }

    /// Creates a chip with a specified clock profile and no tracing.
    pub const fn with_clock_profile(variant: ChipVariant, profile: ClockProfile) -> Self {
        Self::with_trace_and_clock_profile(variant, profile, NoTrace)
    }
}

impl<S: TraceSink> Ay38500<S> {
    /// Creates a chip with a sink for logical signal transitions.
    pub const fn with_trace(variant: ChipVariant, trace_sink: S) -> Self {
        Self {
            timing: TimingState::new(variant),
            clock_profile: None,
            input_drives: [PinDrive::Open; DigitalInputPin::ALL.len()],
            video: VideoGenerators::new(),
            trace_sink,
        }
    }

    /// Creates a chip with a specified clock profile and trace sink.
    ///
    /// The profile describes the clock; it does not change how `clock` steps.
    pub const fn with_trace_and_clock_profile(
        variant: ChipVariant,
        profile: ClockProfile,
        trace_sink: S,
    ) -> Self {
        let mut chip = Self::with_trace(variant, trace_sink);
        chip.clock_profile = Some(profile);
        chip
    }

    /// Returns the configured trace sink.
    pub const fn trace_sink(&self) -> &S {
        &self.trace_sink
    }

    /// Returns the chip's current timing state.
    pub const fn timing(&self) -> &TimingState {
        &self.timing
    }

    /// Enables caller-supplied provisional field geometry at the current position.
    ///
    /// No default field positions or electrical output polarity are assumed.
    pub fn with_provisional_field(mut self, field: FieldGenerator) -> Self {
        self.video
            .set_provisional_field(field, self.timing.raster_position());
        self
    }

    /// Enables a player at a caller-supplied provisional raster position.
    ///
    /// Player positions and electrical output polarity are not yet verified.
    pub fn with_provisional_player(mut self, side: PlayerSide, player: PlayerGenerator) -> Self {
        self.video
            .set_provisional_player(side, player, self.timing.raster_position());
        self
    }

    /// Enables a fixed ball at a caller-supplied provisional raster position.
    ///
    /// Ball position and electrical output polarity are not yet verified.
    pub fn with_provisional_ball(mut self, ball: BallGenerator) -> Self {
        self.video
            .set_provisional_ball(ball, self.timing.raster_position());
        self
    }

    /// Enables caller-supplied provisional score glyphs and positions.
    pub fn with_provisional_score(mut self, score: ScoreGenerator) -> Self {
        self.video
            .set_provisional_score(score, self.timing.raster_position());
        self
    }

    /// Sets one score and updates the logical output at the current position.
    ///
    /// Returns an error if no score generator is configured. This does not
    /// execute a clock or implement automatic scoring.
    pub fn set_score(
        &mut self,
        side: PlayerSide,
        value: ScoreValue,
    ) -> Result<(), ScoreNotConfigured> {
        self.video
            .set_score(side, value, self.timing.raster_position())
    }

    /// Returns the logical video signals at the current raster position.
    ///
    /// Unimplemented signals, including sync, are reported as unavailable.
    pub fn video_sample(&self) -> VideoSample {
        self.video.sample()
    }

    /// Returns an owned, read-only view of the current diagnostic state.
    pub fn snapshot(&self) -> CoreSnapshot {
        let position = self.timing.raster_position();
        CoreSnapshot {
            variant: self.timing.variant(),
            clock_profile: self.clock_profile,
            master_clock: self.timing.master_clock(),
            horizontal_counter: position.horizontal_clock(),
            vertical_counter: position.vertical_line(),
            frame_counter: self.timing.frame_counter(),
            resolved_inputs: DigitalInputPin::ALL.map(|pin| (pin, self.resolved_input(pin))),
            output_pins: OutputPin::ALL.map(|pin| {
                let drive = match pin {
                    OutputPin::Ball => self.video.output(VideoPin::Ball),
                    OutputPin::RightPlayer => self.video.output(VideoPin::RightPlayer),
                    OutputPin::LeftPlayer => self.video.output(VideoPin::LeftPlayer),
                    OutputPin::ScoreAndField => self.video.output(VideoPin::ScoreAndField),
                    OutputPin::Sound | OutputPin::Sync => None,
                };
                (pin, drive)
            }),
        }
    }

    /// Sets the externally applied drive on an ordinary digital control input.
    ///
    /// The clock and paddle RC inputs are not controlled through this method.
    pub fn drive(&mut self, pin: DigitalInputPin, drive: PinDrive) {
        let previous_state = self.resolved_input(pin);
        self.input_drives[pin.index()] = drive;
        let new_state = self.resolved_input(pin);
        if previous_state != new_state {
            let position = self.timing.raster_position();
            self.trace_sink.record(TraceEvent {
                master_clock: self.timing.master_clock(),
                horizontal_position: position.horizontal_clock(),
                vertical_position: position.vertical_line(),
                pin: PinFunction::DigitalInput(pin),
                previous_state,
                new_state,
            });
        }
    }

    /// Returns the external drive, without applying the input's pull behavior.
    pub fn input_drive(&self, pin: DigitalInputPin) -> PinDrive {
        self.input_drives[pin.index()]
    }

    /// Returns the chip's logical input level after applying pull behavior.
    ///
    /// Open shot and hit inputs resolve low; other open controls resolve high.
    pub fn resolved_input(&self, pin: DigitalInputPin) -> PinLevel {
        match self.input_drive(pin) {
            PinDrive::Low => PinLevel::Low,
            PinDrive::High => PinLevel::High,
            PinDrive::Open => match pin {
                DigitalInputPin::Shot | DigitalInputPin::Hit => PinLevel::Low,
                _ => PinLevel::High,
            },
        }
    }

    /// Advances one master-clock period and reports any completed line or frame.
    ///
    /// Events describe rollovers caused by this clock; the timing state is
    /// already at the next position when this returns. This ordering is an
    /// emulator convention and has not been verified against hardware.
    ///
    /// # Panics
    ///
    /// Panics before changing the state if a `u64` clock or frame count would
    /// overflow.
    pub fn clock(&mut self) -> ClockResult {
        let (line_completed, frame_completed) = self.timing.advance();
        let outputs_changed = self.video.clock(self.timing.raster_position());
        ClockResult {
            line_completed,
            frame_completed,
            outputs_changed,
        }
    }

    /// Advances a batch of master clocks by calling [`Self::clock`] for each.
    ///
    /// # Panics
    ///
    /// Panics if a clock or frame count would overflow, as with `clock`.
    /// Clocks already executed by the batch remain applied.
    pub fn run_clocks(&mut self, clocks: u64) -> RunResult {
        let mut result = RunResult::default();
        for _ in 0..clocks {
            let clock_result = self.clock();
            result.clocks_executed += 1;
            result.lines_completed += u64::from(clock_result.line_completed);
            result.frames_completed += u64::from(clock_result.frame_completed);
            result.output_transitions += u64::from(clock_result.outputs_changed);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{Ay38500, ClockResult, RunResult};
    use crate::config::ChipVariant;
    use crate::pins::{DigitalInputPin, PinDrive, PinLevel};

    const PULL_UP_INPUTS: [DigitalInputPin; 11] = [
        DigitalInputPin::BallAngles,
        DigitalInputPin::BallSpeed,
        DigitalInputPin::ManualServe,
        DigitalInputPin::BatSize,
        DigitalInputPin::RifleGame1,
        DigitalInputPin::RifleGame2,
        DigitalInputPin::Tennis,
        DigitalInputPin::Soccer,
        DigitalInputPin::Squash,
        DigitalInputPin::Practice,
        DigitalInputPin::Reset,
    ];

    #[test]
    fn open_inputs_resolve_according_to_their_pulls() {
        let chip = Ay38500::new(ChipVariant::Ay38500);
        for pin in PULL_UP_INPUTS {
            assert_eq!(chip.input_drive(pin), PinDrive::Open);
            assert_eq!(chip.resolved_input(pin), PinLevel::High, "{pin:?}");
        }
        for pin in [DigitalInputPin::Shot, DigitalInputPin::Hit] {
            assert_eq!(chip.input_drive(pin), PinDrive::Open);
            assert_eq!(chip.resolved_input(pin), PinLevel::Low, "{pin:?}");
        }
    }

    #[test]
    fn explicit_drives_override_pulls_and_remain_independent() {
        let mut chip = Ay38500::new(ChipVariant::Ay38500_1);
        for pin in PULL_UP_INPUTS
            .into_iter()
            .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
        {
            for (drive, level) in [
                (PinDrive::Low, PinLevel::Low),
                (PinDrive::High, PinLevel::High),
            ] {
                chip.drive(pin, drive);
                assert_eq!(chip.input_drive(pin), drive, "{pin:?}");
                assert_eq!(chip.resolved_input(pin), level, "{pin:?}");
            }
        }

        for pin in PULL_UP_INPUTS
            .into_iter()
            .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
        {
            chip.drive(pin, PinDrive::Low);
            for other in PULL_UP_INPUTS
                .into_iter()
                .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
                .filter(|other| *other != pin)
            {
                assert_eq!(
                    chip.input_drive(other),
                    PinDrive::High,
                    "{pin:?} changed {other:?}"
                );
            }
            chip.drive(pin, PinDrive::High);
        }
        chip.clock();
        assert_eq!(chip.input_drive(DigitalInputPin::Hit), PinDrive::High);

        chip.drive(DigitalInputPin::Shot, PinDrive::Open);
        assert_eq!(chip.input_drive(DigitalInputPin::Shot), PinDrive::Open);
        assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::Low);
        assert_eq!(chip.input_drive(DigitalInputPin::Hit), PinDrive::High);
        assert_eq!(chip.resolved_input(DigitalInputPin::Hit), PinLevel::High);
        chip.drive(DigitalInputPin::Tennis, PinDrive::Open);
        assert_eq!(chip.input_drive(DigitalInputPin::Tennis), PinDrive::Open);
        assert_eq!(chip.resolved_input(DigitalInputPin::Tennis), PinLevel::High);
        assert_eq!(chip.input_drive(DigitalInputPin::Soccer), PinDrive::High);
    }

    #[test]
    fn clocks_roll_over_at_line_and_frame_boundaries() {
        for (variant, lines, clocks_per_frame) in [
            (ChipVariant::Ay38500, 312_u16, 39_936_u32),
            (ChipVariant::Ay38500_1, 262_u16, 33_536_u32),
        ] {
            let mut chip = Ay38500::new(variant);
            for elapsed in 0..clocks_per_frame {
                let before = chip.timing().raster_position();
                assert_eq!(u32::from(before.horizontal_clock()), elapsed % 128);
                assert_eq!(u32::from(before.vertical_line()), elapsed / 128);
                assert_eq!(chip.timing().master_clock(), u64::from(elapsed));
                assert_eq!(chip.timing().frame_counter(), 0);

                let result = chip.clock();
                assert_eq!(
                    result,
                    ClockResult {
                        line_completed: elapsed % 128 == 127,
                        frame_completed: elapsed == clocks_per_frame - 1,
                        outputs_changed: false,
                    },
                    "{variant:?} clock {elapsed}"
                );
            }

            assert_eq!(chip.timing().master_clock(), u64::from(clocks_per_frame));
            assert_eq!(chip.timing().frame_counter(), 1);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
            assert_eq!(u32::from(lines) * 128, clocks_per_frame);

            let result = chip.clock();
            assert_eq!(
                result,
                ClockResult {
                    line_completed: false,
                    frame_completed: false,
                    outputs_changed: false,
                }
            );
            assert_eq!(
                chip.timing().master_clock(),
                u64::from(clocks_per_frame) + 1
            );
            assert_eq!(chip.timing().frame_counter(), 1);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 1);
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
        }
    }

    #[test]
    fn batch_matches_individual_clocks_for_both_variants() {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let mut chip_a = Ay38500::new(variant);
            let mut chip_b = Ay38500::new(variant);
            for _ in 0..100_000 {
                chip_a.clock();
            }
            let result = chip_b.run_clocks(100_000);

            assert_eq!(chip_a.timing(), chip_b.timing(), "{variant:?}");
            assert_eq!(
                result,
                RunResult {
                    clocks_executed: 100_000,
                    lines_completed: 781,
                    frames_completed: 2,
                    output_transitions: 0,
                },
                "{variant:?}"
            );
        }
    }

    #[test]
    fn batch_counts_events_from_the_current_position() {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let mut chip = Ay38500::new(variant);
            let initial = chip.clone();
            assert_eq!(chip.run_clocks(0), RunResult::default());
            assert_eq!(chip, initial);

            chip.run_clocks(127);
            assert_eq!(
                chip.run_clocks(1),
                RunResult {
                    clocks_executed: 1,
                    lines_completed: 1,
                    frames_completed: 0,
                    output_transitions: 0,
                }
            );
            let remaining = u64::from(variant.clocks_per_frame()) - 128;
            assert_eq!(
                chip.run_clocks(remaining),
                RunResult {
                    clocks_executed: remaining,
                    lines_completed: u64::from(variant.lines_per_frame()) - 1,
                    frames_completed: 1,
                    output_transitions: 0,
                }
            );
        }
    }
}
