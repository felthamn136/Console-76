//! Geometry expressed in master-clock positions and internal raster lines.
//!
//! Clock widths are the project's digital translations of the manufacturer's
//! approximate nominal timing dimensions, not exact pixel measurements.
//!
//! TODO(GEOMETRY-VERIFY): Positions of bats, ball, targets, field elements,
//! score elements, and score regions remain unresolved.

use crate::config::ChipVariant;
use crate::timing::RasterPosition;

/// A point in raster coordinates; bounds depend on the chip variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterPoint {
    pub h_clock: u8,
    pub v_line: u16,
}

impl From<RasterPosition> for RasterPoint {
    fn from(position: RasterPosition) -> Self {
        Self {
            h_clock: position.horizontal_clock(),
            v_line: position.vertical_line(),
        }
    }
}

/// Dimensions in master-clock positions and internal raster lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterSize {
    pub width_clocks: u16,
    pub height_lines: u16,
}

/// A raster-coordinate rectangle, without variant-specific bounds checking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterRect {
    pub left: u8,
    pub top: u16,
    pub width_clocks: u16,
    pub height_lines: u16,
}

impl RasterRect {
    /// Returns whether a raster position lies within the half-open rectangle.
    pub fn contains(self, raster: RasterPosition) -> bool {
        self.contains_at_origin(
            raster,
            RasterPoint {
                h_clock: 0,
                v_line: 0,
            },
        )
    }

    pub(crate) fn contains_at_origin(self, raster: RasterPosition, origin: RasterPoint) -> bool {
        let horizontal = u32::from(raster.horizontal_clock());
        let vertical = u32::from(raster.vertical_line());
        let left = u32::from(origin.h_clock) + u32::from(self.left);
        let top = u32::from(origin.v_line) + u32::from(self.top);
        horizontal >= left
            && horizontal < left + u32::from(self.width_clocks)
            && vertical >= top
            && vertical < top + u32::from(self.height_lines)
    }
}

/// Approximate nominal dimensions of a small bat.
pub const SMALL_BAT_SIZE: RasterSize = RasterSize {
    width_clocks: 1,
    height_lines: 14,
};

/// Approximate nominal dimensions of a large bat.
pub const LARGE_BAT_SIZE: RasterSize = RasterSize {
    width_clocks: 1,
    height_lines: 28,
};

/// Approximate nominal dimensions of the ball.
pub const BALL_SIZE: RasterSize = RasterSize {
    width_clocks: 2,
    height_lines: 5,
};

/// Approximate nominal dimensions of a target.
pub const TARGET_SIZE: RasterSize = RasterSize {
    width_clocks: 5,
    height_lines: 14,
};

/// Approximate nominal dimensions of a field element.
pub const FIELD_ELEMENT_SIZE: RasterSize = RasterSize {
    width_clocks: 1,
    height_lines: 2,
};

/// Approximate nominal width of a score element.
pub const SCORE_ELEMENT_WIDTH_CLOCKS: u16 = 10;

/// Nominal height of the score region for a chip variant.
pub const fn score_region_height_lines(variant: ChipVariant) -> u16 {
    match variant {
        ChipVariant::Ay38500 => 30,
        ChipVariant::Ay38500_1 => 20,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        score_region_height_lines, RasterPoint, RasterSize, BALL_SIZE, FIELD_ELEMENT_SIZE,
        LARGE_BAT_SIZE, SCORE_ELEMENT_WIDTH_CLOCKS, SMALL_BAT_SIZE, TARGET_SIZE,
    };
    use crate::config::ChipVariant;
    use crate::timing::RasterPosition;

    #[test]
    fn nominal_element_dimensions_match_the_specification() {
        for (size, width, height) in [
            (SMALL_BAT_SIZE, 1, 14),
            (LARGE_BAT_SIZE, 1, 28),
            (BALL_SIZE, 2, 5),
            (TARGET_SIZE, 5, 14),
            (FIELD_ELEMENT_SIZE, 1, 2),
        ] {
            assert_eq!(
                size,
                RasterSize {
                    width_clocks: width,
                    height_lines: height,
                }
            );
        }
        assert_eq!(SCORE_ELEMENT_WIDTH_CLOCKS, 10);
    }

    #[test]
    fn score_region_height_depends_on_variant() {
        assert_eq!(score_region_height_lines(ChipVariant::Ay38500), 30);
        assert_eq!(score_region_height_lines(ChipVariant::Ay38500_1), 20);
    }

    #[test]
    fn raster_position_converts_without_changing_coordinates() {
        for (variant, last_line) in [(ChipVariant::Ay38500, 311), (ChipVariant::Ay38500_1, 261)] {
            let position = RasterPosition::new(variant, 127, last_line).unwrap();
            assert_eq!(
                RasterPoint::from(position),
                RasterPoint {
                    h_clock: 127,
                    v_line: last_line,
                }
            );
        }
    }
}
