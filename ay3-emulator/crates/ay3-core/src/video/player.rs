//! Static, provisional player geometry in chip raster coordinates.
//!
//! TODO(GEOMETRY-VERIFY): Fixed player positions, including X coordinates, are
//! caller-supplied test geometry and are not verified hardware positions.

use super::geometry::{RasterPoint, RasterRect, RasterSize, LARGE_BAT_SIZE, SMALL_BAT_SIZE};
use crate::timing::RasterPosition;

/// The two independent player output pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerSide {
    Left,
    Right,
}

/// Documented nominal bat sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatSize {
    Small,
    Large,
}

impl BatSize {
    pub(crate) const fn dimensions(self) -> RasterSize {
        match self {
            Self::Small => SMALL_BAT_SIZE,
            Self::Large => LARGE_BAT_SIZE,
        }
    }
}

/// A fixed bat at a caller-supplied provisional raster position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerGenerator {
    bounds: RasterRect,
}

impl PlayerGenerator {
    /// Creates a test bat without asserting that its position matches hardware.
    ///
    /// Portions outside the device's raster are not visible and do not wrap.
    pub const fn new_provisional(position: RasterPoint, size: BatSize) -> Self {
        let dimensions = size.dimensions();
        Self {
            bounds: RasterRect {
                left: position.h_clock,
                top: position.v_line,
                width_clocks: dimensions.width_clocks,
                height_lines: dimensions.height_lines,
            },
        }
    }

    /// Returns the rectangle used to generate the player signal.
    pub const fn bounds(self) -> RasterRect {
        self.bounds
    }

    pub(crate) fn with_vertical_position(mut self, vertical_line: u16) -> Self {
        self.bounds.top = vertical_line;
        self
    }

    pub(crate) fn with_size(mut self, size: BatSize) -> Self {
        let dimensions = size.dimensions();
        self.bounds.width_clocks = dimensions.width_clocks;
        self.bounds.height_lines = dimensions.height_lines;
        self
    }

    /// Returns whether the bat is active at this raster position.
    pub fn output(&self, raster: RasterPosition) -> bool {
        self.bounds.contains(raster)
    }
}
