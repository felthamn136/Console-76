//! Soccer-specific state and read-only views of the two shared paddle inputs.

use super::ball::{BallAngle, BallInteractions, BallState, HorizontalDirection, VerticalDirection};
use super::geometry::SoccerGeometry;
use super::{BallContact, GameEvent, GameObservation};
use crate::config::ChipVariant;
use crate::paddle::NormalisedPaddle;
use crate::timing::RasterPosition;
use crate::video::geometry::{RasterPoint, BALL_SIZE, LARGE_BAT_SIZE};
use crate::video::player::{BatSize, PlayerGenerator, PlayerSide};
use crate::video::score::ScoreValue;
use core::fmt;

/// Provisional emulator phases, not manufacturer terminology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoccerPhase {
    Reset,
    WaitingForServe,
    Playing,
    GoalScored,
    GameOver,
}

/// Soccer state with provisional goal, serve and game-end transitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoccerState {
    phase: SoccerPhase,
    geometry: Option<SoccerGeometry>,
    ball: Option<BallState>,
    left_score: ScoreValue,
    right_score: ScoreValue,
    serve_target: Option<PlayerSide>,
    manual_serve_pending: bool,
}

impl SoccerState {
    /// Creates an unconfigured state with provisional phase and scores.
    pub const fn new() -> Self {
        Self {
            // TODO(HARDWARE-VERIFY): Soccer power-on state is not established.
            phase: SoccerPhase::Reset,
            geometry: None,
            ball: None,
            left_score: ScoreValue::ZERO,
            right_score: ScoreValue::ZERO,
            serve_target: None,
            manual_serve_pending: false,
        }
    }

    /// Returns the provisional phase.
    pub const fn phase(&self) -> SoccerPhase {
        self.phase
    }

    /// Returns the provisional Soccer geometry, if configured.
    pub const fn geometry(&self) -> Option<&SoccerGeometry> {
        self.geometry.as_ref()
    }

    /// Returns the game-ball fixture, if configured.
    pub const fn ball(&self) -> Option<&BallState> {
        self.ball.as_ref()
    }

    /// Returns the provisional score for a side.
    pub const fn score(&self, side: PlayerSide) -> ScoreValue {
        match side {
            PlayerSide::Left => self.left_score,
            PlayerSide::Right => self.right_score,
        }
    }

    /// Returns the side targeted by an outstanding serve.
    pub const fn serve_target(&self) -> Option<PlayerSide> {
        self.serve_target
    }

    /// Returns whether an eligible manual serve action is pending.
    pub const fn manual_serve_pending(&self) -> bool {
        self.manual_serve_pending
    }

    pub(crate) fn set_ball(&mut self, ball: Option<BallState>) {
        if ball.is_some() && self.phase != SoccerPhase::GameOver {
            self.phase = SoccerPhase::Playing;
        }
        self.ball = ball;
        self.serve_target = None;
        self.manual_serve_pending = false;
    }

    pub(crate) fn set_geometry(&mut self, geometry: Option<SoccerGeometry>) {
        self.geometry = geometry;
    }

    pub(crate) fn reset_for_new_game(&mut self) {
        self.phase = SoccerPhase::WaitingForServe;
        self.ball = None;
        self.left_score = ScoreValue::ZERO;
        self.right_score = ScoreValue::ZERO;
        // TODO(HARDWARE-VERIFY): The initial Soccer serve target is unknown.
        self.serve_target = Some(PlayerSide::Right);
        self.manual_serve_pending = false;
    }

    pub(crate) fn set_score(&mut self, side: PlayerSide, score: ScoreValue) {
        match side {
            PlayerSide::Left => self.left_score = score,
            PlayerSide::Right => self.right_score = score,
        }
        if score.get() == 15 {
            self.phase = SoccerPhase::GameOver;
            self.serve_target = None;
            self.manual_serve_pending = false;
        }
    }

    pub(crate) fn request_manual_serve(&mut self) {
        if matches!(
            self.phase,
            SoccerPhase::GoalScored | SoccerPhase::WaitingForServe
        ) && self.serve_target.is_some()
        {
            self.manual_serve_pending = true;
        }
    }

    pub(crate) fn clock_ball(
        &mut self,
        variant: ChipVariant,
        fast: bool,
        four_angles: bool,
        automatic_serve: bool,
        left: Option<SoccerObjects>,
        right: Option<SoccerObjects>,
        observations: &mut Vec<GameObservation>,
    ) -> Option<(BallState, bool)> {
        let geometry = self.geometry.as_ref()?;
        if matches!(
            self.phase,
            SoccerPhase::GoalScored | SoccerPhase::WaitingForServe
        ) {
            if let (true, Some(target)) = (
                automatic_serve || self.manual_serve_pending,
                self.serve_target,
            ) {
                // TODO(HARDWARE-VERIFY): Soccer serve origin, trajectory,
                // timing and target use the provisional Tennis conventions.
                let left_goal = geometry.goal(PlayerSide::Left).upper_post;
                let right_goal = geometry.goal(PlayerSide::Right).upper_post;
                let left_edge = u16::from(left_goal.left) + left_goal.width_clocks;
                let width = u16::from(right_goal.left) - left_edge;
                let top = geometry.top_boundary();
                let inner_top = top.top + top.height_lines;
                let height = geometry.bottom_boundary().top - inner_top;
                let position = RasterPosition::new(
                    variant,
                    u8::try_from(left_edge + (width - BALL_SIZE.width_clocks) / 2)
                        .expect("validated Soccer serve"),
                    inner_top + (height - BALL_SIZE.height_lines) / 2,
                )
                .expect("validated Soccer serve");
                let ball = BallState::new(
                    position,
                    match target {
                        PlayerSide::Left => HorizontalDirection::Left,
                        PlayerSide::Right => HorizontalDirection::Right,
                    },
                    VerticalDirection::Down,
                    BallAngle::Degrees20,
                );
                self.ball = Some(ball);
                self.phase = SoccerPhase::Playing;
                self.serve_target = None;
                self.manual_serve_pending = false;
                observations.push(GameObservation::Event(GameEvent::ServeStarted { target }));
                return Some((ball, false));
            }
            self.phase = SoccerPhase::WaitingForServe;
            return self.ball.map(|ball| (ball, false));
        }
        let ball = self.ball.as_mut()?;
        let game_over = self.phase == SoccerPhase::GameOver;
        let goal = ball.clock_soccer(
            variant,
            fast,
            four_angles,
            geometry,
            left,
            right,
            BallInteractions {
                bat_hits: !game_over,
                scoring: !game_over,
            },
            observations,
        );
        if let Some(conceding) = goal {
            let (scorer, score, kind) = match conceding {
                PlayerSide::Left => (
                    PlayerSide::Right,
                    &mut self.right_score,
                    BallContact::LeftGoal,
                ),
                PlayerSide::Right => (
                    PlayerSide::Left,
                    &mut self.left_score,
                    BallContact::RightGoal,
                ),
            };
            score.increment_saturating();
            observations.push(GameObservation::Event(GameEvent::Goal {
                goal: kind,
                scorer,
            }));
            observations.push(GameObservation::Event(GameEvent::Score {
                scorer,
                score: *score,
            }));
            // TODO(HARDWARE-VERIFY): Soccer's 15-point end rule and targeting
            // the conceding side after a goal follow the Tennis convention.
            self.phase = if score.get() == 15 {
                SoccerPhase::GameOver
            } else {
                SoccerPhase::GoalScored
            };
            self.serve_target = if self.phase == SoccerPhase::GoalScored {
                Some(conceding)
            } else {
                None
            };
            self.manual_serve_pending = false;
        }
        Some((*ball, goal.is_some()))
    }
}

impl Default for SoccerState {
    fn default() -> Self {
        Self::new()
    }
}

/// Caller-supplied movement endpoints for one Soccer object.
///
/// The two top coordinates correspond to paddle values 0 and 1. They need
/// not be ordered, so a fixture can describe either motion direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionalSoccerObject {
    pub h_clock: u8,
    pub top_at_zero: u16,
    pub top_at_one: u16,
}

/// Validated provisional object fixtures for one participant.
///
/// TODO(GEOMETRY-VERIFY): X positions, movement limits, goalkeeper/forward
/// relationship and the linear interpolation convention are not verified.
/// No fixtures or relationship are selected automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoccerSideGeometry {
    variant: ChipVariant,
    goalkeeper: ProvisionalSoccerObject,
    forward: ProvisionalSoccerObject,
}

/// Invalid provisional Soccer geometry or a chip variant mismatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSoccerSideGeometry {
    OutOfRaster,
    VariantMismatch,
}

impl fmt::Display for InvalidSoccerSideGeometry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRaster => write!(
                f,
                "Soccer object travel must fit the largest bat within the raster"
            ),
            Self::VariantMismatch => write!(f, "Soccer geometry variant does not match the chip"),
        }
    }
}

impl std::error::Error for InvalidSoccerSideGeometry {}

impl SoccerSideGeometry {
    /// Validates caller-supplied object paths without asserting hardware positions.
    pub fn new_provisional(
        variant: ChipVariant,
        goalkeeper: ProvisionalSoccerObject,
        forward: ProvisionalSoccerObject,
    ) -> Result<Self, InvalidSoccerSideGeometry> {
        for object in [goalkeeper, forward] {
            if u32::from(object.h_clock) + u32::from(LARGE_BAT_SIZE.width_clocks)
                > variant.clocks_per_line()
                || u32::from(object.top_at_zero.max(object.top_at_one))
                    + u32::from(LARGE_BAT_SIZE.height_lines)
                    > variant.lines_per_frame()
            {
                return Err(InvalidSoccerSideGeometry::OutOfRaster);
            }
        }
        Ok(Self {
            variant,
            goalkeeper,
            forward,
        })
    }

    /// Returns the raster variant used to validate both paths.
    pub const fn variant(&self) -> ChipVariant {
        self.variant
    }

    /// Returns the goalkeeper's caller-supplied path.
    pub const fn goalkeeper(&self) -> ProvisionalSoccerObject {
        self.goalkeeper
    }

    /// Returns the forward's caller-supplied path.
    pub const fn forward(&self) -> ProvisionalSoccerObject {
        self.forward
    }
}

/// A participant's goalkeeper and forward, generated from one input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoccerObjects {
    pub goalkeeper: PlayerGenerator,
    pub forward: PlayerGenerator,
}

/// Read-only view of one of the chip's two authoritative paddle inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoccerSide<'a> {
    side: PlayerSide,
    paddle: &'a Option<NormalisedPaddle>,
    bat_size: BatSize,
    variant: ChipVariant,
}

impl<'a> SoccerSide<'a> {
    pub(crate) const fn new(
        side: PlayerSide,
        paddle: &'a Option<NormalisedPaddle>,
        bat_size: BatSize,
        variant: ChipVariant,
    ) -> Self {
        Self {
            side,
            paddle,
            bat_size,
            variant,
        }
    }

    /// Identifies the participant, not the half occupied by its forward.
    pub const fn side(&self) -> PlayerSide {
        self.side
    }

    /// Returns the corresponding physical paddle's functional input.
    pub const fn paddle(&self) -> Option<NormalisedPaddle> {
        *self.paddle
    }

    /// Derives both objects from the same paddle and explicit fixture.
    ///
    /// Returns `None` until the corresponding paddle input has been supplied.
    /// The fixture's interpolation and positions are provisional.
    pub fn objects(
        &self,
        geometry: &SoccerSideGeometry,
    ) -> Result<Option<SoccerObjects>, InvalidSoccerSideGeometry> {
        if geometry.variant != self.variant {
            return Err(InvalidSoccerSideGeometry::VariantMismatch);
        }
        let Some(paddle) = self.paddle() else {
            return Ok(None);
        };
        let player = |object: ProvisionalSoccerObject| {
            let distance = object.top_at_zero.abs_diff(object.top_at_one);
            let offset = paddle.raster_offset(distance);
            let top = if object.top_at_zero <= object.top_at_one {
                object.top_at_zero + offset
            } else {
                object.top_at_zero - offset
            };
            PlayerGenerator::new_provisional(
                RasterPoint {
                    h_clock: object.h_clock,
                    v_line: top,
                },
                self.bat_size,
            )
        };
        Ok(Some(SoccerObjects {
            goalkeeper: player(geometry.goalkeeper),
            forward: player(geometry.forward),
        }))
    }
}
