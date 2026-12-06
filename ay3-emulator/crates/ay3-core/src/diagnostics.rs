//! Owned diagnostic snapshots of the core.

use crate::config::{ChipVariant, ClockProfile};
use crate::game::ball::BallState;
use crate::game::{
    GameObservation, PracticeState, ResolvedGameSelection, SquashState, TennisPhase,
};
use crate::pins::{DigitalInputPin, OutputPin, PinDrive, PinLevel};
use crate::video::player::PlayerSide;

/// A point-in-time view of available hardware state.
///
/// External input drives and trace history are not included. Electrical output
/// drives are unavailable until they have been established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreSnapshot {
    pub variant: ChipVariant,
    /// `None` means no clock profile was selected.
    pub clock_profile: Option<ClockProfile>,
    pub master_clock: u64,
    pub horizontal_counter: u8,
    pub vertical_counter: u16,
    pub frame_counter: u64,
    /// Resolution of the four ball-game selector inputs.
    pub game_selection: ResolvedGameSelection,
    /// Observations from the most recently completed clock, in occurrence order.
    pub game_observations: Vec<GameObservation>,
    /// Game-controlled ball and its movement phases, if configured.
    pub tennis_ball: Option<BallState>,
    /// Current Tennis phase and the side targeted by the next serve.
    pub tennis_phase: TennisPhase,
    pub tennis_last_missed: Option<PlayerSide>,
    pub tennis_serve_target: Option<PlayerSide>,
    /// Complete Practice state, including ball, phase, score and fixture.
    pub practice: PracticeState,
    /// Squash state, including its unresolved enabled player and fixtures.
    pub squash: SquashState,
    /// Functional serve-action level and any accepted, unprocessed edge.
    pub manual_serve_action: PinLevel,
    pub manual_serve_pending: bool,
    pub resolved_inputs: [(DigitalInputPin, PinLevel); DigitalInputPin::ALL.len()],
    /// `None` means the electrical drive is unavailable, not an open drive.
    pub output_pins: [(OutputPin, Option<PinDrive>); OutputPin::ALL.len()],
}
