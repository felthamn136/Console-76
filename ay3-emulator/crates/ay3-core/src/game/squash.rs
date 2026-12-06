//! Squash-specific state; gameplay and player sequencing are not implemented.

use super::ball::BallState;
use super::geometry::SquashCourtGeometry;
use crate::paddle::NormalisedPaddle;
use crate::video::player::PlayerSide;
use crate::video::score::ScoreValue;

/// Player eligible to make the next valid Squash hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnabledPlayer {
    Left,
    Right,
}

/// Squash state, independent of Practice and Tennis.
///
/// The zero scores are provisional emulator conventions. There are no
/// gameplay transitions or assumed initial player in this architecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquashState {
    court: Option<SquashCourtGeometry>,
    ball: Option<BallState>,
    left_paddle: Option<NormalisedPaddle>,
    right_paddle: Option<NormalisedPaddle>,
    left_score: ScoreValue,
    right_score: ScoreValue,
    enabled_player: Option<EnabledPlayer>,
}

impl SquashState {
    /// Creates an unconfigured Squash state without assuming the first player.
    pub const fn new() -> Self {
        Self {
            court: None,
            ball: None,
            left_paddle: None,
            right_paddle: None,
            left_score: ScoreValue::ZERO,
            right_score: ScoreValue::ZERO,
            // TODO(HARDWARE-VERIFY): The first enabled player is unspecified.
            enabled_player: None,
        }
    }

    /// Returns the supplied three-sided court, if configured.
    pub const fn court(&self) -> Option<&SquashCourtGeometry> {
        self.court.as_ref()
    }

    /// Returns the game ball fixture, if configured.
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

    /// Returns the next eligible player, or `None` when it is unknown.
    pub const fn enabled_player(&self) -> Option<EnabledPlayer> {
        self.enabled_player
    }

    pub(crate) fn set_court(&mut self, court: Option<SquashCourtGeometry>) {
        self.court = court;
    }

    pub(crate) fn set_ball(&mut self, ball: Option<BallState>) {
        self.ball = ball;
    }

    pub(crate) fn set_paddle(&mut self, side: PlayerSide, position: NormalisedPaddle) {
        match side {
            PlayerSide::Left => self.left_paddle = Some(position),
            PlayerSide::Right => self.right_paddle = Some(position),
        }
    }

    pub(crate) fn set_score(&mut self, side: PlayerSide, score: ScoreValue) {
        match side {
            PlayerSide::Left => self.left_score = score,
            PlayerSide::Right => self.right_score = score,
        }
    }
}

impl Default for SquashState {
    fn default() -> Self {
        Self::new()
    }
}
