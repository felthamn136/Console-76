//! Practice gameplay using a provisional three-sided court.

use super::ball::{BallAngle, BallInteractions, BallState, HorizontalDirection, VerticalDirection};
use super::geometry::SquashCourtGeometry;
use super::{GameEvent, GameObservation};
use crate::config::ChipVariant;
use crate::paddle::NormalisedPaddle;
use crate::timing::RasterPosition;
use crate::video::geometry::{BALL_SIZE, LARGE_BAT_SIZE};
use crate::video::player::{BatSize, PlayerGenerator, PlayerSide};
use crate::video::score::ScoreValue;
use core::fmt;

/// Provisional Practice phases, not manufacturer terminology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PracticePhase {
    Reset,
    WaitingForServe,
    Playing,
    PointScored,
    GameOver,
}

/// Invalid or missing geometry for a provisional Practice bat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidPracticeBat {
    CourtNotConfigured,
    BatOutsideCourt,
    BatTravel,
}

impl fmt::Display for InvalidPracticeBat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::CourtNotConfigured => "no Practice court configured",
            Self::BatOutsideCourt => "bat must lie within the Practice court",
            Self::BatTravel => "Practice court must fit a large bat and the ball",
        };
        write!(f, "invalid Practice bat: {reason}")
    }
}

impl std::error::Error for InvalidPracticeBat {}

/// Practice state, independent of Squash and Tennis.
///
/// The reset phase, score and gameplay rules are provisional conventions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PracticeState {
    phase: PracticePhase,
    court: Option<SquashCourtGeometry>,
    bat: Option<PlayerGenerator>,
    ball: Option<BallState>,
    paddle: Option<NormalisedPaddle>,
    score: ScoreValue,
    right_score: ScoreValue,
    manual_serve_pending: bool,
}

impl PracticeState {
    /// Creates an unconfigured Practice state.
    pub const fn new() -> Self {
        Self {
            phase: PracticePhase::Reset,
            court: None,
            bat: None,
            ball: None,
            paddle: None,
            score: ScoreValue::ZERO,
            right_score: ScoreValue::ZERO,
            manual_serve_pending: false,
        }
    }

    /// Returns the current Practice phase.
    pub const fn phase(&self) -> PracticePhase {
        self.phase
    }

    /// Returns the supplied court, if configured.
    pub const fn court(&self) -> Option<&SquashCourtGeometry> {
        self.court.as_ref()
    }

    /// Returns the visible and collision bat, if configured.
    pub const fn bat(&self) -> Option<PlayerGenerator> {
        self.bat
    }

    /// Returns the game-controlled ball, if configured.
    pub const fn ball(&self) -> Option<&BallState> {
        self.ball.as_ref()
    }

    /// Returns the functional right paddle input, if configured.
    pub const fn paddle(&self) -> Option<NormalisedPaddle> {
        self.paddle
    }

    /// Returns the provisional missed-ball score.
    pub const fn score(&self) -> ScoreValue {
        self.score
    }

    /// Returns the manually configurable, otherwise unchanged right display score.
    pub const fn right_score(&self) -> ScoreValue {
        self.right_score
    }

    /// Returns whether an eligible manual serve is pending.
    pub const fn manual_serve_pending(&self) -> bool {
        self.manual_serve_pending
    }

    pub(crate) fn set_court(&mut self, court: Option<SquashCourtGeometry>) {
        self.court = court;
        self.bat = None;
    }

    pub(crate) fn clear_bat(&mut self) {
        self.bat = None;
    }

    pub(crate) fn set_bat(
        &mut self,
        bat: PlayerGenerator,
        size: BatSize,
    ) -> Result<PlayerGenerator, InvalidPracticeBat> {
        let court = self
            .court
            .as_ref()
            .ok_or(InvalidPracticeBat::CourtNotConfigured)?;
        let top = court.top_boundary();
        let bottom = court.bottom_boundary();
        let wall = court.left_wall();
        let inner_top = top.top + top.height_lines;
        let height = bottom.top - inner_top;
        let wall_right = u32::from(wall.left) + u32::from(wall.width_clocks);
        let bat_x = u32::from(bat.bounds().left);
        let boundary_right = [top, bottom]
            .into_iter()
            .map(|line| u32::from(line.left) + u32::from(line.width_clocks))
            .min()
            .expect("two boundaries");
        if height < LARGE_BAT_SIZE.height_lines
            || bat_x < wall_right + u32::from(BALL_SIZE.width_clocks)
        {
            return Err(InvalidPracticeBat::BatTravel);
        }
        if bat_x + u32::from(LARGE_BAT_SIZE.width_clocks) > boundary_right {
            return Err(InvalidPracticeBat::BatOutsideCourt);
        }
        let travel = height - size.dimensions().height_lines;
        let top = match self.paddle {
            Some(position) => inner_top + position.raster_offset(travel),
            None => bat.bounds().top.clamp(inner_top, inner_top + travel),
        };
        let bat = bat.with_size(size).with_vertical_position(top);
        self.bat = Some(bat);
        Ok(bat)
    }

    pub(crate) fn set_paddle(&mut self, position: NormalisedPaddle) -> Option<PlayerGenerator> {
        let court = self.court.as_ref()?;
        let bat = self.bat?;
        let top = court.top_boundary();
        let inner_top = top.top + top.height_lines;
        let travel = court.bottom_boundary().top - inner_top - bat.bounds().height_lines;
        let bat = bat.with_vertical_position(inner_top + position.raster_offset(travel));
        self.paddle = Some(position);
        self.bat = Some(bat);
        Some(bat)
    }

    pub(crate) fn resize_bat(&mut self, size: BatSize) -> Option<PlayerGenerator> {
        let bat = self.bat?;
        // The court was checked for the large bat when the fixture was installed.
        Some(
            self.set_bat(bat, size)
                .expect("validated Practice geometry"),
        )
    }

    pub(crate) fn set_ball(&mut self, ball: Option<BallState>) {
        if ball.is_some() && self.phase != PracticePhase::GameOver {
            self.phase = PracticePhase::Playing;
        }
        self.ball = ball;
        self.manual_serve_pending = false;
    }

    pub(crate) fn reset_for_new_game(&mut self) {
        self.phase = PracticePhase::WaitingForServe;
        self.ball = None;
        self.score = ScoreValue::ZERO;
        self.right_score = ScoreValue::ZERO;
        self.manual_serve_pending = false;
    }

    pub(crate) fn set_score(&mut self, side: PlayerSide, value: ScoreValue) {
        match side {
            PlayerSide::Left => self.score = value,
            PlayerSide::Right => self.right_score = value,
        }
        if side == PlayerSide::Left && value.get() == 15 {
            self.phase = PracticePhase::GameOver;
            self.manual_serve_pending = false;
        }
    }

    pub(crate) fn request_manual_serve(&mut self) {
        if matches!(
            self.phase,
            PracticePhase::PointScored | PracticePhase::WaitingForServe
        ) {
            self.manual_serve_pending = true;
        }
    }

    pub(crate) fn clock_ball(
        &mut self,
        variant: ChipVariant,
        fast: bool,
        four_angles: bool,
        automatic_serve: bool,
        observations: &mut Vec<GameObservation>,
    ) -> Option<(BallState, bool)> {
        let (court, bat) = match (&self.court, self.bat) {
            (Some(court), Some(bat)) => (court, bat),
            _ => return None,
        };
        if matches!(
            self.phase,
            PracticePhase::PointScored | PracticePhase::WaitingForServe
        ) {
            if automatic_serve || self.manual_serve_pending {
                // TODO(HARDWARE-VERIFY): Practice serve origin, direction and
                // timing are provisional; this mirrors the Tennis convention.
                let wall = court.left_wall();
                let top = court.top_boundary();
                let left = u16::from(wall.left) + wall.width_clocks;
                let width = u16::from(bat.bounds().left) - left;
                let inner_top = top.top + top.height_lines;
                let height = court.bottom_boundary().top - inner_top;
                let position = RasterPosition::new(
                    variant,
                    u8::try_from(left + (width - BALL_SIZE.width_clocks) / 2)
                        .expect("validated Practice serve"),
                    inner_top + (height - BALL_SIZE.height_lines) / 2,
                )
                .expect("validated Practice serve");
                let ball = BallState::new(
                    position,
                    HorizontalDirection::Right,
                    VerticalDirection::Down,
                    BallAngle::Degrees20,
                );
                self.ball = Some(ball);
                self.manual_serve_pending = false;
                self.phase = PracticePhase::Playing;
                observations.push(GameObservation::Event(GameEvent::ServeStarted {
                    target: PlayerSide::Right,
                }));
                return Some((ball, false));
            }
            self.phase = PracticePhase::WaitingForServe;
            return self.ball.map(|ball| (ball, false));
        }
        let ball = self.ball.as_mut()?;
        let game_over = self.phase == PracticePhase::GameOver;
        let missed = ball.clock_practice(
            variant,
            fast,
            four_angles,
            court,
            bat,
            BallInteractions {
                bat_hits: !game_over,
                scoring: !game_over,
            },
            observations,
        );
        if missed {
            // TODO(HARDWARE-VERIFY): Practice score ownership and the end rule
            // are undocumented. Provisionally count misses on the left score
            // and stop hits/scoring at 15, as a diagnostic game convention.
            self.score.increment_saturating();
            observations.push(GameObservation::Event(GameEvent::Score {
                scorer: PlayerSide::Left,
                score: self.score,
            }));
            self.phase = if self.score.get() == 15 {
                PracticePhase::GameOver
            } else {
                PracticePhase::PointScored
            };
            self.manual_serve_pending = false;
        }
        Some((*ball, missed))
    }
}

impl Default for PracticeState {
    fn default() -> Self {
        Self::new()
    }
}
