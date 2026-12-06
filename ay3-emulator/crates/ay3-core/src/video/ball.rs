//! Static ball geometry in chip raster coordinates.
//!
//! TODO(GEOMETRY-VERIFY): Ball positions are caller-supplied test geometry and
//! are not verified hardware positions.

use super::geometry::{RasterPoint, RasterRect, BALL_SIZE};
use crate::game::ball::BallState;
use crate::timing::RasterPosition;

/// A fixed ball at a caller-supplied provisional raster position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BallGenerator {
    state: BallState,
}

impl BallGenerator {
    /// Creates a test ball without asserting that its position matches hardware.
    ///
    /// Portions outside the device's raster are not visible and do not wrap.
    pub const fn new_provisional(position: RasterPoint) -> Self {
        Self {
            state: BallState::provisional_fixture(position),
        }
    }

    /// Creates a generator from game-controlled ball state.
    pub const fn from_state(state: BallState) -> Self {
        Self { state }
    }

    /// Returns whether the ball is active at this raster position.
    pub fn output(&self, raster: RasterPosition) -> bool {
        let position = self.state.position();
        self.state.visible()
            && RasterRect {
                left: position.h_clock,
                top: position.v_line,
                width_clocks: BALL_SIZE.width_clocks,
                height_lines: BALL_SIZE.height_lines,
            }
            .contains(raster)
    }
}
