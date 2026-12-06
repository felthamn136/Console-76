//! Squash-specific sequencing on a provisional three-sided court.

use super::ball::{BallAngle, BallInteractions, BallState, HorizontalDirection, VerticalDirection};
use super::geometry::{CourtBatError, SquashCourtGeometry};
use super::{GameEvent, GameObservation};
use crate::config::ChipVariant;
use crate::paddle::NormalisedPaddle;
use crate::timing::RasterPosition;
use crate::video::geometry::BALL_SIZE;
use crate::video::player::{BatSize, PlayerGenerator, PlayerSide};
use crate::video::score::ScoreValue;
use core::fmt;

/// Player eligible to make the next valid Squash hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnabledPlayer {
    Left,
    Right,
}

impl EnabledPlayer {
    fn side(self) -> PlayerSide {
        match self {
            Self::Left => PlayerSide::Left,
            Self::Right => PlayerSide::Right,
        }
    }
}

/// Provisional Squash phases, not manufacturer terminology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SquashPhase {
    Reset,
    WaitingForServe,
    Playing,
    PointScored,
    GameOver,
}

/// Invalid or missing provisional Squash bat geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSquashBats {
    CourtNotConfigured,
    BatOutsideCourt,
    BatTravel,
    BatOrder,
}

impl fmt::Display for InvalidSquashBats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::CourtNotConfigured => "no Squash court configured",
            Self::BatOutsideCourt => "bats must lie within the court",
            Self::BatTravel => "court must fit a large bat and the ball",
            Self::BatOrder => "left player bat must be left of the right player bat",
        };
        write!(f, "invalid Squash bats: {reason}")
    }
}

impl std::error::Error for InvalidSquashBats {}

/// Squash state, independent of Practice and Tennis.
///
/// The manufacturer specifies that the right-hand player hits first. The
/// power-on phase, zero scores and point transitions remain provisional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquashState {
    phase: SquashPhase,
    court: Option<SquashCourtGeometry>,
    bats: Option<[PlayerGenerator; 2]>,
    ball: Option<BallState>,
    left_paddle: Option<NormalisedPaddle>,
    right_paddle: Option<NormalisedPaddle>,
    left_score: ScoreValue,
    right_score: ScoreValue,
    enabled_player: Option<EnabledPlayer>,
    manual_serve_pending: bool,
}

impl SquashState {
    /// Creates an unconfigured state with the documented first player.
    pub const fn new() -> Self {
        Self {
            phase: SquashPhase::Reset,
            court: None,
            bats: None,
            ball: None,
            left_paddle: None,
            right_paddle: None,
            left_score: ScoreValue::ZERO,
            right_score: ScoreValue::ZERO,
            enabled_player: Some(EnabledPlayer::Right),
            manual_serve_pending: false,
        }
    }

    /// Returns the provisional phase.
    pub const fn phase(&self) -> SquashPhase {
        self.phase
    }

    /// Returns the supplied three-sided court, if configured.
    pub const fn court(&self) -> Option<&SquashCourtGeometry> {
        self.court.as_ref()
    }

    /// Returns a visible and collision bat, if configured.
    pub fn bat(&self, side: PlayerSide) -> Option<PlayerGenerator> {
        self.bats.map(|bats| {
            bats[match side {
                PlayerSide::Left => 0,
                PlayerSide::Right => 1,
            }]
        })
    }

    /// Returns the game ball, if configured.
    pub const fn ball(&self) -> Option<&BallState> {
        self.ball.as_ref()
    }

    /// Returns a functional paddle input, if one has been supplied.
    pub const fn paddle(&self, side: PlayerSide) -> Option<NormalisedPaddle> {
        match side {
            PlayerSide::Left => self.left_paddle,
            PlayerSide::Right => self.right_paddle,
        }
    }

    /// Returns the provisional score for the corresponding display.
    pub const fn score(&self, side: PlayerSide) -> ScoreValue {
        match side {
            PlayerSide::Left => self.left_score,
            PlayerSide::Right => self.right_score,
        }
    }

    /// Returns the next eligible player.
    pub const fn enabled_player(&self) -> Option<EnabledPlayer> {
        self.enabled_player
    }

    /// Returns whether an eligible manual serve is pending.
    pub const fn manual_serve_pending(&self) -> bool {
        self.manual_serve_pending
    }

    pub(crate) fn set_court(&mut self, court: Option<SquashCourtGeometry>) {
        self.court = court;
        self.bats = None;
    }

    pub(crate) fn clear_bats(&mut self) {
        self.bats = None;
    }

    pub(crate) fn set_bats(
        &mut self,
        bats: [PlayerGenerator; 2],
        size: BatSize,
    ) -> Result<[PlayerGenerator; 2], InvalidSquashBats> {
        let court = self
            .court
            .as_ref()
            .ok_or(InvalidSquashBats::CourtNotConfigured)?;
        for bat in bats {
            court.validate_bat(bat).map_err(|error| match error {
                CourtBatError::Outside => InvalidSquashBats::BatOutsideCourt,
                CourtBatError::Travel => InvalidSquashBats::BatTravel,
            })?;
        }
        if bats[0].bounds().left >= bats[1].bounds().left {
            return Err(InvalidSquashBats::BatOrder);
        }
        let bats = [
            court.position_bat(bats[0].with_size(size), self.left_paddle),
            court.position_bat(bats[1].with_size(size), self.right_paddle),
        ];
        self.bats = Some(bats);
        Ok(bats)
    }

    pub(crate) fn set_ball(&mut self, ball: Option<BallState>) {
        if ball.is_some() && self.phase != SquashPhase::GameOver {
            self.phase = SquashPhase::Playing;
        }
        self.ball = ball;
        self.manual_serve_pending = false;
    }

    pub(crate) fn set_paddle(
        &mut self,
        side: PlayerSide,
        position: NormalisedPaddle,
    ) -> Option<PlayerGenerator> {
        match side {
            PlayerSide::Left => self.left_paddle = Some(position),
            PlayerSide::Right => self.right_paddle = Some(position),
        }
        let court = self.court.as_ref()?;
        let bats = self.bats.as_mut()?;
        let index = match side {
            PlayerSide::Left => 0,
            PlayerSide::Right => 1,
        };
        bats[index] = court.position_bat(bats[index], Some(position));
        Some(bats[index])
    }

    pub(crate) fn resize_bats(&mut self, size: BatSize) -> Option<[PlayerGenerator; 2]> {
        let bats = self.bats?;
        Some(
            self.set_bats(bats, size)
                .expect("validated Squash geometry"),
        )
    }

    pub(crate) fn reset_for_new_game(&mut self) {
        self.phase = SquashPhase::WaitingForServe;
        self.ball = None;
        self.left_score = ScoreValue::ZERO;
        self.right_score = ScoreValue::ZERO;
        self.enabled_player = Some(EnabledPlayer::Right);
        self.manual_serve_pending = false;
    }

    pub(crate) fn set_score(&mut self, side: PlayerSide, score: ScoreValue) {
        match side {
            PlayerSide::Left => self.left_score = score,
            PlayerSide::Right => self.right_score = score,
        }
        if score.get() == 15 {
            self.phase = SquashPhase::GameOver;
            self.manual_serve_pending = false;
        }
    }

    pub(crate) fn request_manual_serve(&mut self) {
        if matches!(
            self.phase,
            SquashPhase::PointScored | SquashPhase::WaitingForServe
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
        let (court, bats) = match (&self.court, self.bats) {
            (Some(court), Some(bats)) => (court, bats),
            _ => return None,
        };
        if matches!(
            self.phase,
            SquashPhase::PointScored | SquashPhase::WaitingForServe
        ) {
            if (automatic_serve || self.manual_serve_pending) && self.enabled_player.is_some() {
                // TODO(HARDWARE-VERIFY): Serve timing, origin, trajectory and
                // keeping the missed player's turn are provisional.
                let wall = court.left_wall();
                let top = court.top_boundary();
                let left = u16::from(wall.left) + wall.width_clocks;
                let width = u16::from(bats[0].bounds().left) - left;
                let inner_top = top.top + top.height_lines;
                let height = court.bottom_boundary().top - inner_top;
                let position = RasterPosition::new(
                    variant,
                    u8::try_from(left + (width - BALL_SIZE.width_clocks) / 2)
                        .expect("validated Squash serve"),
                    inner_top + (height - BALL_SIZE.height_lines) / 2,
                )
                .expect("validated Squash serve");
                let ball = BallState::new(
                    position,
                    HorizontalDirection::Right,
                    VerticalDirection::Down,
                    BallAngle::Degrees20,
                );
                self.ball = Some(ball);
                self.manual_serve_pending = false;
                self.phase = SquashPhase::Playing;
                observations.push(GameObservation::Event(GameEvent::ServeStarted {
                    target: self
                        .enabled_player
                        .expect("serve requires an enabled player")
                        .side(),
                }));
                return Some((ball, false));
            }
            self.phase = SquashPhase::WaitingForServe;
            return self.ball.map(|ball| (ball, false));
        }
        let ball = self.ball.as_mut()?;
        let game_over = self.phase == SquashPhase::GameOver;
        let missed = ball.clock_squash(
            variant,
            fast,
            four_angles,
            court,
            bats,
            &mut self.enabled_player,
            BallInteractions {
                bat_hits: !game_over,
                scoring: !game_over,
            },
            observations,
        );
        if let Some(player) = missed {
            // TODO(HARDWARE-VERIFY): Score ownership, end at 15, and point
            // transitions are provisional, not specified by the datasheet.
            let (scorer, score) = match player {
                EnabledPlayer::Left => (PlayerSide::Right, &mut self.right_score),
                EnabledPlayer::Right => (PlayerSide::Left, &mut self.left_score),
            };
            score.increment_saturating();
            observations.push(GameObservation::Event(GameEvent::Score {
                scorer,
                score: *score,
            }));
            self.phase = if score.get() == 15 {
                SquashPhase::GameOver
            } else {
                SquashPhase::PointScored
            };
            self.manual_serve_pending = false;
        }
        Some((*ball, missed.is_some()))
    }
}

impl Default for SquashState {
    fn default() -> Self {
        Self::new()
    }
}
