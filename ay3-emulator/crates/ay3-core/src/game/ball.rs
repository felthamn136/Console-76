//! Shared ball state and game-specific contacts in hardware raster coordinates.

use crate::config::ChipVariant;
use crate::game::geometry::{SquashCourtGeometry, TennisGeometry};
use crate::game::{BallContact, Contact, GameEvent, GameObservation};
use crate::timing::RasterPosition;
use crate::video::geometry::{RasterPoint, RasterRect, BALL_SIZE};
use crate::video::player::{PlayerGenerator, PlayerSide};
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

/// Provisional equal sections of a bat, ordered from top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatSection {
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
        observations: &mut Vec<GameObservation>,
    ) -> Option<PlayerSide> {
        if !self.advance_movement(fast) {
            return None;
        }
        if let Some(missed_side) =
            self.step_horizontal(variant, four_angles, geometry, interactions, observations)
        {
            return Some(missed_side);
        }

        self.advance_vertical(
            variant,
            geometry.map(|court| (court.top_boundary(), court.bottom_boundary())),
            observations,
        );
        None
    }

    fn advance_movement(&mut self, fast: bool) -> bool {
        self.movement_counter += if fast { 2 } else { 1 };
        if self.movement_counter < SLOW_STEP_CLOCKS {
            return false;
        }
        self.movement_counter -= SLOW_STEP_CLOCKS;
        true
    }

    fn advance_vertical(
        &mut self,
        variant: ChipVariant,
        boundaries: Option<(RasterRect, RasterRect)>,
        observations: &mut Vec<GameObservation>,
    ) {
        self.vertical_phase += match self.angle {
            BallAngle::Degrees20 => 9,
            BallAngle::Degrees40 => 20,
        };
        if self.vertical_phase >= ANGLE_DENOMINATOR {
            self.vertical_phase -= ANGLE_DENOMINATOR;
            self.step_vertical(variant, boundaries, observations);
        }
    }

    fn advance_horizontal(&mut self, variant: ChipVariant) -> (u8, u8) {
        let previous = self.position.h_clock;
        let next = match self.horizontal_direction {
            HorizontalDirection::Left => previous.saturating_sub(1),
            HorizontalDirection::Right if u32::from(previous) + 1 < variant.clocks_per_line() => {
                previous + 1
            }
            HorizontalDirection::Right => previous,
        };
        self.position.h_clock = next;
        (previous, next)
    }

    /// Returns whether a right-moving ball missed the Practice bat.
    pub(crate) fn clock_practice(
        &mut self,
        variant: ChipVariant,
        fast: bool,
        four_angles: bool,
        court: &SquashCourtGeometry,
        bat: PlayerGenerator,
        interactions: BallInteractions,
        observations: &mut Vec<GameObservation>,
    ) -> bool {
        if !self.advance_movement(fast) {
            return false;
        }
        let (previous, next) = self.advance_horizontal(variant);
        match self.horizontal_direction {
            HorizontalDirection::Left => {
                let wall = court.left_wall();
                let face = u32::from(wall.left) + u32::from(wall.width_clocks);
                let ball_top = u32::from(self.position.v_line);
                let overlaps = ball_top < u32::from(wall.top) + u32::from(wall.height_lines)
                    && ball_top + u32::from(BALL_SIZE.height_lines) > u32::from(wall.top);
                if overlaps && u32::from(previous) >= face && u32::from(next) <= face {
                    if u32::from(next) < face {
                        self.position.h_clock = previous;
                    }
                    self.horizontal_direction = HorizontalDirection::Right;
                    let contact = Contact {
                        kind: BallContact::LeftWall,
                        bat_section: None,
                    };
                    observations.push(GameObservation::Contact(contact));
                    observations.push(GameObservation::Event(GameEvent::WallReflection {
                        contact,
                    }));
                }
            }
            HorizontalDirection::Right => {
                let bounds = bat.bounds();
                if interactions.bat_hits
                    && self.try_bat_hit(
                        bounds,
                        PlayerSide::Right,
                        previous,
                        next,
                        four_angles,
                        observations,
                    )
                {
                    // The rebound is applied before the same tick's vertical step.
                } else if interactions.scoring
                    && u32::from(next) + u32::from(BALL_SIZE.width_clocks) >= u32::from(bounds.left)
                {
                    // TODO(HARDWARE-VERIFY): Practice's miss plane is not documented;
                    // provisionally use the visible bat face.
                    return true;
                }
            }
        }
        self.advance_vertical(
            variant,
            Some((court.top_boundary(), court.bottom_boundary())),
            observations,
        );
        false
    }

    fn step_horizontal(
        &mut self,
        variant: ChipVariant,
        four_angles: bool,
        geometry: Option<&TennisGeometry>,
        interactions: BallInteractions,
        observations: &mut Vec<GameObservation>,
    ) -> Option<PlayerSide> {
        let (previous, next) = self.advance_horizontal(variant);
        if let Some(geometry) = geometry {
            let side = match self.horizontal_direction {
                HorizontalDirection::Left => PlayerSide::Left,
                HorizontalDirection::Right => PlayerSide::Right,
            };
            let bat = geometry.bat(side).bounds();
            if interactions.bat_hits
                && self.try_bat_hit(bat, side, previous, next, four_angles, observations)
            {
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

    fn try_bat_hit(
        &mut self,
        bat: RasterRect,
        side: PlayerSide,
        previous: u8,
        next: u8,
        four_angles: bool,
        observations: &mut Vec<GameObservation>,
    ) -> bool {
        let ball_top = u32::from(self.position.v_line);
        let bat_top = u32::from(bat.top);
        let overlaps_vertically = ball_top < bat_top + u32::from(bat.height_lines)
            && ball_top + u32::from(BALL_SIZE.height_lines) > bat_top;
        // TODO(HARDWARE-VERIFY): Rebound uses the pre-vertical-step rectangle.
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
        if !overlaps_vertically || !reached_face {
            return false;
        }
        if next_penetrates {
            self.position.h_clock = previous;
        }
        self.horizontal_direction = match self.horizontal_direction {
            HorizontalDirection::Left => HorizontalDirection::Right,
            HorizontalDirection::Right => HorizontalDirection::Left,
        };
        let section = BatSection::at_ball(bat, self.position.v_line);
        (self.vertical_direction, self.angle) = section.rebound(four_angles);
        let contact = Contact {
            kind: match side {
                PlayerSide::Left => BallContact::LeftBat,
                PlayerSide::Right => BallContact::RightBat,
            },
            bat_section: Some(section),
        };
        observations.push(GameObservation::Contact(contact));
        observations.push(GameObservation::Event(GameEvent::BatHit { contact }));
        true
    }

    fn step_vertical(
        &mut self,
        variant: ChipVariant,
        boundaries: Option<(RasterRect, RasterRect)>,
        observations: &mut Vec<GameObservation>,
    ) {
        let previous = self.position.v_line;
        let next = match self.vertical_direction {
            VerticalDirection::Up => previous.saturating_sub(1),
            VerticalDirection::Down if u32::from(previous) + 1 < variant.lines_per_frame() => {
                previous + 1
            }
            VerticalDirection::Down => previous,
        };
        self.position.v_line = next;
        if let Some((top, bottom)) = boundaries {
            // TODO(HARDWARE-VERIFY): On a movement tick, advance X first, then
            // test the resulting ball rectangle against the field's inner edge.
            let boundary = match self.vertical_direction {
                VerticalDirection::Up => top,
                VerticalDirection::Down => bottom,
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
                            let contact = Contact {
                                kind: BallContact::TopBoundary,
                                bat_section: None,
                            };
                            observations.push(GameObservation::Contact(contact));
                            observations.push(GameObservation::Event(
                                GameEvent::BoundaryReflection { contact },
                            ));
                        }
                    }
                    VerticalDirection::Down => {
                        let max_top = boundary.top - BALL_SIZE.height_lines;
                        if previous <= max_top && next >= max_top {
                            self.position.v_line = max_top;
                            self.vertical_direction = VerticalDirection::Up;
                            let contact = Contact {
                                kind: BallContact::BottomBoundary,
                                bat_section: None,
                            };
                            observations.push(GameObservation::Contact(contact));
                            observations.push(GameObservation::Event(
                                GameEvent::BoundaryReflection { contact },
                            ));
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
