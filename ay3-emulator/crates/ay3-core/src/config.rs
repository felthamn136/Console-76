//! Chip variants, internal raster dimensions, and clock profiles.

use core::num::NonZeroU32;

/// Supported game IC variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipVariant {
    Ay38500,
    Ay38500_1,
}

impl ChipVariant {
    /// Number of chip clocks in one horizontal scan.
    pub const fn clocks_per_line(self) -> u32 {
        128
    }

    /// Number of internal raster lines in one generated frame.
    pub const fn lines_per_frame(self) -> u32 {
        match self {
            Self::Ay38500 => 312,
            Self::Ay38500_1 => 262,
        }
    }

    /// Number of chip clocks in one generated frame.
    pub const fn clocks_per_frame(self) -> u32 {
        self.clocks_per_line() * self.lines_per_frame()
    }
}

/// Source of the game IC's clock frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockProfile {
    /// Nominal game IC frequency, where specified.
    Nominal,
    /// Game IC clock used in a colour-converter application.
    ///
    /// The caller supplies the frequency because no AY-3-8515 application
    /// clock value is specified here.
    ColourConverter { clock_hz: NonZeroU32 },
    /// User-supplied game IC clock frequency.
    Custom { clock_hz: NonZeroU32 },
}

impl ClockProfile {
    /// Returns the game IC clock frequency in hertz.
    ///
    /// The nominal frequency for AY-3-8500-1 is not specified and returns
    /// `None`; use a supplied profile when its clock frequency is known.
    pub const fn clock_hz(self, variant: ChipVariant) -> Option<NonZeroU32> {
        match self {
            Self::Nominal => match variant {
                ChipVariant::Ay38500 => NonZeroU32::new(2_012_160),
                ChipVariant::Ay38500_1 => None,
            },
            Self::ColourConverter { clock_hz } | Self::Custom { clock_hz } => Some(clock_hz),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChipVariant, ClockProfile};
    use core::num::NonZeroU32;

    #[test]
    fn raster_dimensions_and_frame_clocks_match_variants() {
        for (variant, lines, clocks) in [
            (ChipVariant::Ay38500, 312, 39_936),
            (ChipVariant::Ay38500_1, 262, 33_536),
        ] {
            assert_eq!(variant.clocks_per_line(), 128);
            assert_eq!(variant.lines_per_frame(), lines);
            assert_eq!(variant.clocks_per_frame(), clocks);
        }
    }

    #[test]
    fn nominal_clock_is_only_defined_for_the_specified_variant() {
        assert_eq!(
            ClockProfile::Nominal.clock_hz(ChipVariant::Ay38500),
            NonZeroU32::new(2_012_160)
        );
        assert_eq!(ClockProfile::Nominal.clock_hz(ChipVariant::Ay38500_1), None);
    }

    #[test]
    fn supplied_clock_profiles_preserve_their_frequencies() {
        let converter_clock = NonZeroU32::new(2_000_000).unwrap();
        let custom_clock = NonZeroU32::new(1_500_000).unwrap();
        let converter = ClockProfile::ColourConverter {
            clock_hz: converter_clock,
        };
        let custom = ClockProfile::Custom {
            clock_hz: custom_clock,
        };

        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            assert_eq!(converter.clock_hz(variant), Some(converter_clock));
            assert_eq!(custom.clock_hz(variant), Some(custom_clock));
        }
    }
}
