//! Explicit gameplay state, separate from provisional video generation.

use crate::config::ChipVariant;
use crate::timing::RasterPosition;
use crate::video::geometry::BALL_SIZE;
use crate::video::player::PlayerSide;
use crate::video::score::ScoreValue;

/// Shared ball state and movement mechanisms.
pub mod ball;

/// Provisional gameplay and video geometry.
pub mod geometry;

/// Independent Practice gameplay state.
pub mod practice;

/// Independent Soccer state and side views.
pub mod soccer;

/// Independent Squash state.
pub mod squash;

use ball::{
    BallAngle, BallInteractions, BallState, BatSection, HorizontalDirection, VerticalDirection,
};
use geometry::TennisGeometry;
pub use practice::{PracticePhase, PracticeState};
pub use soccer::{SoccerPhase, SoccerState};
pub use squash::{EnabledPlayer, SquashPhase, SquashState};

/// Resolution of the six active-low game selector inputs.
///
/// In an invalid mask, bits 0 through 3 represent pins 20 through 23
/// (Tennis, Soccer, Squash and Practice), and bits 4 and 5 represent
/// pins 18 and 19 (Rifle 1 and Rifle 2), respectively.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedGameSelection {
    Tennis,
    Soccer,
    Squash,
    Practice,
    Rifle1,
    Rifle2,
    None,
    Invalid { mask: u8 },
}

/// Placeholder for Rifle Game 1; gameplay is not implemented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rifle1State;

/// Placeholder for Rifle Game 2; gameplay is not implemented.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rifle2State;

/// A read-only view of the uniquely selected game's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameState<'a> {
    Tennis(&'a TennisState),
    Practice(&'a PracticeState),
    Squash(&'a SquashState),
    Soccer(&'a SoccerState),
    Rifle1(&'a Rifle1State),
    Rifle2(&'a Rifle2State),
}

/// Semantic surfaces and player elements a ball can contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallContact {
    TopBoundary,
    BottomBoundary,
    LeftWall,
    LeftBat,
    RightBat,
    LeftGoalkeeper,
    RightGoalkeeper,
    LeftForward,
    RightForward,
    LeftGoal,
    RightGoal,
    LeftEndBoundary,
    RightEndBoundary,
}

/// An actual ball contact, including the struck section when applicable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contact {
    pub kind: BallContact,
    pub bat_section: Option<BatSection>,
}

/// An observed result of game logic, not an instruction to perform it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameEvent {
    BoundaryReflection {
        contact: Contact,
    },
    WallReflection {
        contact: Contact,
    },
    BatHit {
        contact: Contact,
    },
    /// A visible Squash bat was touched while its player was not enabled.
    BatContactIgnored {
        contact: Contact,
        enabled_player: Option<EnabledPlayer>,
    },
    /// A valid Squash hit transferred eligibility to the other player.
    PlayerEnabled {
        player: EnabledPlayer,
    },
    GoalkeeperHit {
        contact: Contact,
    },
    ForwardHit {
        contact: Contact,
    },
    Score {
        scorer: PlayerSide,
        score: ScoreValue,
    },
    Goal {
        goal: BallContact,
        scorer: PlayerSide,
    },
    ServeStarted {
        target: PlayerSide,
    },
    /// Pin 26 positive-pulse edge detected.
    Shot,
    /// Pin 27 positive-pulse edge detected.
    Hit,
}

/// A contact or game event, ordered as it occurred during a clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameObservation {
    Contact(Contact),
    Event(GameEvent),
}

/// Emulator phases for Tennis, not manufacturer terminology.
///
/// Serve timing and initialization are provisional emulator conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TennisPhase {
    Reset,
    Serve,
    Playing,
    PointScored,
    WaitingForServe,
    GameOver,
}

/// Tennis state with miss, score, serve and game-end handling.
///
/// Power-on state is provisional. Pin 25 separately resets the scores and
/// prepares a new game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TennisState {
    phase: TennisPhase,
    left_score: ScoreValue,
    right_score: ScoreValue,
    geometry: Option<TennisGeometry>,
    ball: Option<BallState>,
    last_missed: Option<PlayerSide>,
    serve_target: Option<PlayerSide>,
    manual_serve_pending: bool,
}

impl TennisState {
    /// Creates a state in the provisional reset phase with zero scores.
    pub const fn new() -> Self {
        Self {
            phase: TennisPhase::Reset,
            left_score: ScoreValue::ZERO,
            right_score: ScoreValue::ZERO,
            geometry: None,
            ball: None,
            last_missed: None,
            serve_target: None,
            manual_serve_pending: false,
        }
    }

    /// Restores the provisional initial game state, preserving its geometry.
    pub fn reset(&mut self) {
        let geometry = self.geometry.take();
        *self = Self::new();
        self.geometry = geometry;
    }

    pub(crate) fn reset_for_new_game(&mut self) {
        self.reset();
        self.phase = TennisPhase::WaitingForServe;
        // TODO(HARDWARE-VERIFY): The first serve's target is not specified.
        self.serve_target = Some(PlayerSide::Right);
    }

    /// Returns the current phase.
    pub const fn phase(&self) -> TennisPhase {
        self.phase
    }

    /// Returns the left player's game score.
    pub const fn left_score(&self) -> ScoreValue {
        self.left_score
    }

    /// Returns the right player's game score.
    pub const fn right_score(&self) -> ScoreValue {
        self.right_score
    }

    /// Returns the configured geometry, if one has been supplied.
    pub const fn geometry(&self) -> Option<&TennisGeometry> {
        self.geometry.as_ref()
    }

    /// Returns the game-controlled ball, if one has been supplied.
    pub const fn ball(&self) -> Option<&BallState> {
        self.ball.as_ref()
    }

    /// Returns the side that most recently missed, if any.
    pub const fn last_missed(&self) -> Option<PlayerSide> {
        self.last_missed
    }

    /// Returns the target of an outstanding serve, if any.
    pub const fn serve_target(&self) -> Option<PlayerSide> {
        self.serve_target
    }

    /// Returns whether an eligible manual serve action is awaiting a clock.
    pub const fn manual_serve_pending(&self) -> bool {
        self.manual_serve_pending
    }

    pub(crate) fn set_ball(&mut self, ball: Option<BallState>) {
        if ball.is_some()
            && matches!(
                self.phase,
                TennisPhase::PointScored | TennisPhase::WaitingForServe
            )
        {
            self.phase = TennisPhase::Playing;
        }
        self.serve_target = None;
        self.manual_serve_pending = false;
        self.ball = ball;
    }

    pub(crate) fn request_manual_serve(&mut self) {
        if matches!(
            self.phase,
            TennisPhase::PointScored | TennisPhase::WaitingForServe
        ) && self.serve_target.is_some()
        {
            self.manual_serve_pending = true;
        }
    }

    pub(crate) fn set_score(&mut self, side: PlayerSide, value: ScoreValue) {
        match side {
            PlayerSide::Left => self.left_score = value,
            PlayerSide::Right => self.right_score = value,
        }
        if value.get() == 15 {
            self.phase = TennisPhase::GameOver;
            self.serve_target = None;
            self.manual_serve_pending = false;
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
        if matches!(
            self.phase,
            TennisPhase::PointScored | TennisPhase::WaitingForServe
        ) {
            if let (true, Some(geometry), Some(side)) = (
                automatic_serve || self.manual_serve_pending,
                &self.geometry,
                self.serve_target,
            ) {
                // TODO(HARDWARE-VERIFY): Centered position, downward 20-degree
                // trajectory and next-clock launch timing are provisional.
                let area = geometry.playable_area();
                let horizontal =
                    u16::from(area.left) + (area.width_clocks - BALL_SIZE.width_clocks) / 2;
                let vertical = area.top + (area.height_lines - BALL_SIZE.height_lines) / 2;
                let position = RasterPosition::new(
                    variant,
                    u8::try_from(horizontal).expect("validated serve position"),
                    vertical,
                )
                .expect("validated serve position");
                let ball = BallState::new(
                    position,
                    match side {
                        PlayerSide::Left => HorizontalDirection::Left,
                        PlayerSide::Right => HorizontalDirection::Right,
                    },
                    VerticalDirection::Down,
                    BallAngle::Degrees20,
                );
                self.ball = Some(ball);
                self.serve_target = None;
                self.manual_serve_pending = false;
                self.phase = TennisPhase::Playing;
                observations.push(GameObservation::Event(GameEvent::ServeStarted {
                    target: side,
                }));
                return Some((ball, false));
            }
            self.phase = TennisPhase::WaitingForServe;
            return self.ball.map(|ball| (ball, false));
        }
        let ball = self.ball.as_mut()?;
        let game_over = self.phase == TennisPhase::GameOver;
        let missed = ball.clock(
            variant,
            fast,
            four_angles,
            self.geometry.as_ref(),
            BallInteractions {
                bat_hits: !game_over,
                scoring: !game_over,
            },
            observations,
        );
        if let Some(side) = missed {
            let score = match side {
                PlayerSide::Left => &mut self.right_score,
                PlayerSide::Right => &mut self.left_score,
            };
            score.increment_saturating();
            let scorer = match side {
                PlayerSide::Left => PlayerSide::Right,
                PlayerSide::Right => PlayerSide::Left,
            };
            observations.push(GameObservation::Event(GameEvent::Score {
                scorer,
                score: *score,
            }));
            self.phase = if score.get() == 15 {
                TennisPhase::GameOver
            } else {
                TennisPhase::PointScored
            };
            self.last_missed = Some(side);
            self.serve_target = if self.phase == TennisPhase::PointScored {
                Some(side)
            } else {
                None
            };
            self.manual_serve_pending = false;
        }
        Some((*ball, missed.is_some()))
    }

    pub(crate) fn geometry_mut(&mut self) -> Option<&mut TennisGeometry> {
        self.geometry.as_mut()
    }

    pub(crate) fn set_geometry(&mut self, geometry: Option<TennisGeometry>) {
        self.geometry = geometry;
    }
}

impl Default for TennisState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{TennisPhase, TennisState};
    use crate::video::score::ScoreValue;

    #[test]
    fn initial_and_reset_states_are_equal() {
        let initial = TennisState::new();
        assert_eq!(initial, TennisState::default());
        assert_eq!(initial.phase(), TennisPhase::Reset);
        assert_eq!(initial.left_score().get(), 0);
        assert_eq!(initial.right_score().get(), 0);

        let mut state = TennisState {
            phase: TennisPhase::GameOver,
            left_score: ScoreValue::try_from(15).unwrap(),
            right_score: ScoreValue::try_from(7).unwrap(),
            geometry: None,
            ball: None,
            last_missed: None,
            serve_target: None,
            manual_serve_pending: false,
        };
        state.reset();
        assert_eq!(state, initial);
    }

    #[test]
    fn phases_are_distinct_and_can_be_represented() {
        let phases = [
            TennisPhase::Reset,
            TennisPhase::Serve,
            TennisPhase::Playing,
            TennisPhase::PointScored,
            TennisPhase::WaitingForServe,
            TennisPhase::GameOver,
        ];
        let mut state = TennisState::new();
        for (index, phase) in phases.iter().copied().enumerate() {
            state.phase = phase;
            assert_eq!(state.phase(), phase);
            assert!(phases[..index].iter().all(|other| *other != phase));
        }
    }
}
