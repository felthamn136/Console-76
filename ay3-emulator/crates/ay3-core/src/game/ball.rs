//! Tennis ball state in hardware raster coordinates.

use crate::config::ChipVariant;
use crate::game::geometry::TennisGeometry;
use crate::timing::RasterPosition;
use crate::video::geometry::{RasterPoint, RasterRect, BALL_SIZE};
use crate::video::player::PlayerSide;
use core::fmt;

// TODO(HARDWARE-VERIFY): The visible width, divider and angular stepping are
// provisional. 2,012,160 Hz * 1.3 s / 128 raster clocks = 20,436 clocks.
const SLOW_STEP_CLOCKS: u64 = 20_436;
const ANGLE_DENOMINATOR: u8 = 24;

pub(crate) struct BallInteractions {
    pub bat_hits: bool,
    pub scoring: bool,
}

/// Horizontal travel direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalDirection {
    Left,
    Right,
}

/// Vertical travel direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalDirection {
    Up,
    Down,
}

/// Discrete ball angle selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallAngle {
    Degrees20,
    Degrees40,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatSection {
    UpperOuter,
    UpperInner,
    LowerInner,
    LowerOuter,
}

impl BatSection {
    // The ball center is clamped to the bat for partial overlaps at its ends.
    // Doubled coordinates preserve equal sections for the 14-line bat.
    fn at_ball(bat: RasterRect, ball_top: u16) -> Self {
        let bat_top = u32::from(bat.top) * 2;
        let height = u32::from(bat.height_lines) * 2;
        let center = u32::from(ball_top) * 2 + u32::from(BALL_SIZE.height_lines);
        let offset = center.saturating_sub(bat_top).min(height - 1);
        match offset * 4 / height {
            0 => Self::UpperOuter,
            1 => Self::UpperInner,
            2 => Self::LowerInner,
            _ => Self::LowerOuter,
        }
    }

    // TODO(HARDWARE-VERIFY): Section-to-angle mapping is provisional.
    fn rebound(self, four_angles: bool) -> (VerticalDirection, BallAngle) {
        let (direction, outer) = match self {
            Self::UpperOuter => (VerticalDirection::Up, true),
            Self::UpperInner => (VerticalDirection::Up, false),
            Self::LowerInner => (VerticalDirection::Down, false),
            Self::LowerOuter => (VerticalDirection::Down, true),
        };
        let angle = if four_angles && outer {
            BallAngle::Degrees40
        } else {
            BallAngle::Degrees20
        };
        (direction, angle)
    }
}

/// Ball state including the integer phases needed to resume movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BallState {
    position: RasterPoint,
    horizontal_direction: HorizontalDirection,
    vertical_direction: VerticalDirection,
    angle: BallAngle,
    movement_counter: u64,
    vertical_phase: u8,
    visible: bool,
}

impl BallState {
    /// Creates a visible ball with a zero movement counter.
    ///
    /// The position is a validated raster origin; its full 2-by-5 rectangle
    /// may extend beyond the raster and is then clipped by video generation.
    pub fn new(
        position: RasterPosition,
        horizontal_direction: HorizontalDirection,
        vertical_direction: VerticalDirection,
        angle: BallAngle,
    ) -> Self {
        Self {
            position: position.into(),
            horizontal_direction,
            vertical_direction,
            angle,
            movement_counter: 0,
            vertical_phase: 0,
            visible: true,
        }
    }

    // Static video fixtures allow off-raster origins and do not model gameplay.
    pub(crate) const fn provisional_fixture(position: RasterPoint) -> Self {
        Self {
            position,
            horizontal_direction: HorizontalDirection::Right,
            vertical_direction: VerticalDirection::Down,
            angle: BallAngle::Degrees20,
            movement_counter: 0,
            vertical_phase: 0,
            visible: true,
        }
    }

    /// Returns the ball's raster origin.
    pub const fn position(self) -> RasterPoint {
        self.position
    }

    /// Sets the raster origin without moving the ball automatically.
    pub fn set_position(&mut self, position: RasterPosition) {
        self.position = position.into();
    }

    /// Returns the horizontal direction.
    pub const fn horizontal_direction(self) -> HorizontalDirection {
        self.horizontal_direction
    }

    /// Sets the horizontal direction.
    pub fn set_horizontal_direction(&mut self, direction: HorizontalDirection) {
        self.horizontal_direction = direction;
    }

    /// Returns the vertical direction.
    pub const fn vertical_direction(self) -> VerticalDirection {
        self.vertical_direction
    }

    /// Sets the vertical direction.
    pub fn set_vertical_direction(&mut self, direction: VerticalDirection) {
        self.vertical_direction = direction;
    }

    /// Returns the selected angle.
    pub const fn angle(self) -> BallAngle {
        self.angle
    }

    /// Sets the selected angle, preserving the fractional vertical phase.
    pub fn set_angle(&mut self, angle: BallAngle) {
        self.angle = angle;
    }

    /// Returns the divider phase, in slow-clock units.
    pub const fn movement_counter(self) -> u64 {
        self.movement_counter
    }

    /// Sets the divider phase without advancing time.
    ///
    /// Valid phases are 0 through 20,435, irrespective of the selected speed.
    pub fn set_movement_counter(&mut self, counter: u64) -> Result<(), InvalidMovementCounter> {
        if counter >= SLOW_STEP_CLOCKS {
            return Err(InvalidMovementCounter(counter));
        }
        self.movement_counter = counter;
        Ok(())
    }

    /// Returns the fractional vertical step phase, in twenty-fourths of a line.
    pub const fn vertical_phase(self) -> u8 {
        self.vertical_phase
    }

    /// Returns whether the ball is visible.
    pub const fn visible(self) -> bool {
        self.visible
    }

    /// Sets visibility without changing position or advancing time.
    /// Visibility does not pause subsequent movement.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub(crate) fn clock(
        &mut self,
        variant: ChipVariant,
        fast: bool,
        four_angles: bool,
        geometry: Option<&TennisGeometry>,
        interactions: BallInteractions,
    ) -> Option<PlayerSide> {
        self.movement_counter += if fast { 2 } else { 1 };
        if self.movement_counter < SLOW_STEP_CLOCKS {
            return None;
        }
        self.movement_counter -= SLOW_STEP_CLOCKS;
        if let Some(missed_side) =
            self.step_horizontal(variant, four_angles, geometry, interactions)
        {
            return Some(missed_side);
        }

        self.vertical_phase += match self.angle {
            BallAngle::Degrees20 => 9,
            BallAngle::Degrees40 => 20,
        };
        if self.vertical_phase >= ANGLE_DENOMINATOR {
            self.vertical_phase -= ANGLE_DENOMINATOR;
            self.step_vertical(variant, geometry);
        }
        None
    }

    fn step_horizontal(
        &mut self,
        variant: ChipVariant,
        four_angles: bool,
        geometry: Option<&TennisGeometry>,
        interactions: BallInteractions,
    ) -> Option<PlayerSide> {
        let previous = self.position.h_clock;
        let next = match self.horizontal_direction {
            HorizontalDirection::Left => previous.saturating_sub(1),
            HorizontalDirection::Right if u32::from(previous) + 1 < variant.clocks_per_line() => {
                previous + 1
            }
            HorizontalDirection::Right => previous,
        };
        self.position.h_clock = next;
        if let Some(geometry) = geometry {
            let side = match self.horizontal_direction {
                HorizontalDirection::Left => PlayerSide::Left,
                HorizontalDirection::Right => PlayerSide::Right,
            };
            let bat = geometry.bat(side).bounds();
            let ball_top = u32::from(self.position.v_line);
            let bat_top = u32::from(bat.top);
            let overlaps_vertically = ball_top < bat_top + u32::from(bat.height_lines)
                && ball_top + u32::from(BALL_SIZE.height_lines) > bat_top;
            // TODO(HARDWARE-VERIFY): Select the rebound from the pre-vertical
            // rectangle before advancing the vertical phase on this tick.
            let (reached_face, next_penetrates) = match self.horizontal_direction {
                HorizontalDirection::Left => {
                    let face = u32::from(bat.left) + u32::from(bat.width_clocks);
                    (
                        u32::from(previous) >= face && u32::from(next) <= face,
                        u32::from(next) < face,
                    )
                }
                HorizontalDirection::Right => {
                    let face = u32::from(bat.left);
                    (
                        u32::from(previous) + u32::from(BALL_SIZE.width_clocks) <= face
                            && u32::from(next) + u32::from(BALL_SIZE.width_clocks) >= face,
                        u32::from(next) + u32::from(BALL_SIZE.width_clocks) > face,
                    )
                }
            };
            if interactions.bat_hits && overlaps_vertically && reached_face {
                if next_penetrates {
                    self.position.h_clock = previous;
                }
                self.horizontal_direction = match self.horizontal_direction {
                    HorizontalDirection::Left => HorizontalDirection::Right,
                    HorizontalDirection::Right => HorizontalDirection::Left,
                };
                (self.vertical_direction, self.angle) =
                    BatSection::at_ball(bat, self.position.v_line).rebound(four_angles);
                return None;
            }

            // TODO(HARDWARE-VERIFY): Check the leading edge against the scoring
            // plane after bat contact; an outward ball already beyond it also misses.
            let plane = u32::from(geometry.scoring_plane(side));
            let missed = match side {
                PlayerSide::Left => u32::from(next) <= plane,
                PlayerSide::Right => u32::from(next) + u32::from(BALL_SIZE.width_clocks) >= plane,
            };
            if interactions.scoring && missed {
                return Some(side);
            }
        }
        None
    }

    fn step_vertical(&mut self, variant: ChipVariant, geometry: Option<&TennisGeometry>) {
        let previous = self.position.v_line;
        let next = match self.vertical_direction {
            VerticalDirection::Up => previous.saturating_sub(1),
            VerticalDirection::Down if u32::from(previous) + 1 < variant.lines_per_frame() => {
                previous + 1
            }
            VerticalDirection::Down => previous,
        };
        self.position.v_line = next;
        if let Some(geometry) = geometry {
            // TODO(HARDWARE-VERIFY): On a movement tick, advance X first, then
            // test the resulting ball rectangle against the field's inner edge.
            let boundary = match self.vertical_direction {
                VerticalDirection::Up => geometry.top_boundary(),
                VerticalDirection::Down => geometry.bottom_boundary(),
            };
            let ball_left = u32::from(self.position.h_clock);
            let line_left = u32::from(boundary.left);
            let overlaps_horizontally = ball_left < line_left + u32::from(boundary.width_clocks)
                && ball_left + u32::from(BALL_SIZE.width_clocks) > line_left;
            if overlaps_horizontally {
                match self.vertical_direction {
                    VerticalDirection::Up => {
                        let inner_edge = boundary.top + boundary.height_lines;
                        if previous >= inner_edge && next <= inner_edge {
                            self.position.v_line = inner_edge;
                            self.vertical_direction = VerticalDirection::Down;
                        }
                    }
                    VerticalDirection::Down => {
                        let max_top = boundary.top - BALL_SIZE.height_lines;
                        if previous <= max_top && next >= max_top {
                            self.position.v_line = max_top;
                            self.vertical_direction = VerticalDirection::Up;
                        }
                    }
                }
            }
        }
    }
}

/// A divider phase outside its supported range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidMovementCounter(pub u64);

impl fmt::Display for InvalidMovementCounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid ball movement counter: {}", self.0)
    }
}

impl std::error::Error for InvalidMovementCounter {}
