//! Internal clock and raster position state.

use crate::config::ChipVariant;
use core::fmt;

/// A position within a variant's internal raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterPosition {
    horizontal_clock: u8,
    vertical_line: u16,
}

impl RasterPosition {
    /// Validates a raster position against the selected chip variant.
    pub fn new(
        variant: ChipVariant,
        horizontal_clock: u8,
        vertical_line: u16,
    ) -> Result<Self, InvalidRasterPosition> {
        if u32::from(horizontal_clock) >= variant.clocks_per_line() {
            return Err(InvalidRasterPosition::HorizontalClock(horizontal_clock));
        }
        if u32::from(vertical_line) >= variant.lines_per_frame() {
            return Err(InvalidRasterPosition::VerticalLine {
                variant,
                vertical_line,
            });
        }
        Ok(Self {
            horizontal_clock,
            vertical_line,
        })
    }

    /// Returns the horizontal clock within the current line.
    pub const fn horizontal_clock(self) -> u8 {
        self.horizontal_clock
    }

    /// Returns the internal raster line within the current frame.
    pub const fn vertical_line(self) -> u16 {
        self.vertical_line
    }
}

/// A raster coordinate outside the selected variant's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidRasterPosition {
    HorizontalClock(u8),
    VerticalLine {
        variant: ChipVariant,
        vertical_line: u16,
    },
}

impl fmt::Display for InvalidRasterPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HorizontalClock(clock) => write!(f, "invalid horizontal clock: {clock}"),
            Self::VerticalLine {
                variant,
                vertical_line,
            } => write!(f, "invalid vertical line for {variant:?}: {vertical_line}"),
        }
    }
}

impl std::error::Error for InvalidRasterPosition {}

/// Master clock, raster position, and frame count for a chip variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingState {
    variant: ChipVariant,
    master_clock: u64,
    raster_position: RasterPosition,
    frame_counter: u64,
}

impl TimingState {
    /// Creates a timing state at clock zero and the start of the first frame.
    pub const fn new(variant: ChipVariant) -> Self {
        Self {
            variant,
            master_clock: 0,
            raster_position: RasterPosition {
                horizontal_clock: 0,
                vertical_line: 0,
            },
            frame_counter: 0,
        }
    }

    /// Returns the configured chip variant.
    pub const fn variant(self) -> ChipVariant {
        self.variant
    }

    /// Returns the number of master clocks elapsed.
    pub const fn master_clock(self) -> u64 {
        self.master_clock
    }

    /// Returns the current position in the internal raster.
    pub const fn raster_position(self) -> RasterPosition {
        self.raster_position
    }

    /// Returns the number of completed frames.
    pub const fn frame_counter(self) -> u64 {
        self.frame_counter
    }

    pub(crate) fn advance(&mut self) -> (bool, bool) {
        let line_completed =
            u32::from(self.raster_position.horizontal_clock) + 1 == self.variant.clocks_per_line();
        let frame_completed = line_completed
            && u32::from(self.raster_position.vertical_line) + 1 == self.variant.lines_per_frame();

        let next_master_clock = self
            .master_clock
            .checked_add(1)
            .expect("master clock counter overflow");
        let next_frame_counter = if frame_completed {
            self.frame_counter
                .checked_add(1)
                .expect("frame counter overflow")
        } else {
            self.frame_counter
        };

        self.master_clock = next_master_clock;
        if line_completed {
            self.raster_position.horizontal_clock = 0;
            if frame_completed {
                self.raster_position.vertical_line = 0;
            } else {
                self.raster_position.vertical_line += 1;
            }
        } else {
            self.raster_position.horizontal_clock += 1;
        }
        self.frame_counter = next_frame_counter;

        (line_completed, frame_completed)
    }
}

#[cfg(test)]
mod tests {
    use super::{InvalidRasterPosition, RasterPosition, TimingState};
    use crate::config::ChipVariant;

    #[test]
    fn timing_starts_at_zero_for_each_variant() {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let timing = TimingState::new(variant);
            assert_eq!(timing.variant(), variant);
            assert_eq!(timing.master_clock(), 0);
            assert_eq!(timing.frame_counter(), 0);
            assert_eq!(
                timing.raster_position(),
                RasterPosition::new(variant, 0, 0).unwrap()
            );
        }
    }

    #[test]
    fn raster_positions_obey_variant_ranges() {
        for (variant, last_line) in [(ChipVariant::Ay38500, 311), (ChipVariant::Ay38500_1, 261)] {
            for clock in 0..=127 {
                let position = RasterPosition::new(variant, clock, last_line).unwrap();
                assert_eq!(position.horizontal_clock(), clock);
                assert_eq!(position.vertical_line(), last_line);
            }
            for line in 0..=last_line {
                assert!(RasterPosition::new(variant, 127, line).is_ok());
            }
            assert_eq!(
                RasterPosition::new(variant, 128, 0),
                Err(InvalidRasterPosition::HorizontalClock(128))
            );
            assert_eq!(
                RasterPosition::new(variant, 0, last_line + 1),
                Err(InvalidRasterPosition::VerticalLine {
                    variant,
                    vertical_line: last_line + 1,
                })
            );
        }
    }

    #[test]
    #[should_panic(expected = "master clock counter overflow")]
    fn master_clock_overflow_is_explicit() {
        let mut timing = TimingState::new(ChipVariant::Ay38500);
        timing.master_clock = u64::MAX;
        timing.advance();
    }

    #[test]
    #[should_panic(expected = "frame counter overflow")]
    fn frame_counter_overflow_is_explicit() {
        let mut timing = TimingState::new(ChipVariant::Ay38500);
        timing.raster_position = RasterPosition::new(ChipVariant::Ay38500, 127, 311).unwrap();
        timing.frame_counter = u64::MAX;
        timing.advance();
    }
}
