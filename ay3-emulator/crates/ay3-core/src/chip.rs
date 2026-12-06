//! The clock-driven game IC.

use crate::config::{ChipVariant, ClockProfile};
use crate::diagnostics::CoreSnapshot;
use crate::game::ball::BallState;
use crate::game::geometry::{
    InvalidSoccerGeometry, InvalidSquashCourtGeometry, InvalidTennisGeometry, SoccerGeometry,
    SquashCourtGeometry, TennisGeometry,
};
use crate::game::practice::InvalidPracticeBat;
use crate::game::soccer::{SoccerObjects, SoccerSide};
use crate::game::squash::InvalidSquashBats;
use crate::game::{
    GameEvent, GameObservation, GameState, PracticeState, ResolvedGameSelection, Rifle1State,
    Rifle2State, SoccerState, SquashState, TennisState,
};
use crate::paddle::{NormalisedPaddle, PaddlePositionError};
use crate::pins::{DigitalInputPin, OutputPin, PaddleInputPin, PinDrive, PinFunction, PinLevel};
use crate::timing::{InvalidRasterPosition, RasterPosition, TimingState};
use crate::trace::{GameTraceEvent, NoTrace, TraceEvent, TraceSink};
use crate::video::ball::BallGenerator;
use crate::video::field::FieldGenerator;
use crate::video::player::{BatSize, PlayerGenerator, PlayerSide};
use crate::video::score::{ScoreGenerator, ScoreNotConfigured, ScoreValue};
use crate::video::{VideoGenerators, VideoPin, VideoSample};

/// Events produced by one master-clock period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockResult {
    /// The clock completed a horizontal line.
    pub line_completed: bool,
    /// The clock completed a frame.
    pub frame_completed: bool,
    /// At least one known logical output changed during this clock.
    pub outputs_changed: bool,
}

/// Events accumulated over a batch of master-clock periods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunResult {
    /// Number of master clocks executed.
    pub clocks_executed: u64,
    /// Number of horizontal lines completed.
    pub lines_completed: u64,
    /// Number of frames completed.
    pub frames_completed: u64,
    /// Number of clocks reporting an output change.
    ///
    /// A clock can report only whether outputs changed, not how many
    /// individual signals changed.
    pub output_transitions: u64,
}

/// An AY-3-8500 or AY-3-8500-1 game IC.
///
/// Cloning captures the in-memory chip state, including input drives, video
/// generators and the trace sink. A captured clone can be restored by replacing
/// the chip with it. Trace restoration follows the sink's `Clone` semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ay38500<S = NoTrace> {
    timing: TimingState,
    clock_profile: Option<ClockProfile>,
    input_drives: [PinDrive; DigitalInputPin::ALL.len()],
    video: VideoGenerators,
    tennis: TennisState,
    practice: PracticeState,
    squash: SquashState,
    soccer: SoccerState,
    rifle1: Rifle1State,
    rifle2: Rifle2State,
    game_observations: Vec<GameObservation>,
    manual_serve_action: PinLevel,
    left_paddle: Option<NormalisedPaddle>,
    right_paddle: Option<NormalisedPaddle>,
    /// Previous level of Shot (pin 26) for edge detection.
    shot_previous_level: PinLevel,
    /// Previous level of Hit (pin 27) for edge detection.
    hit_previous_level: PinLevel,
    trace_sink: S,
}

impl Ay38500<NoTrace> {
    /// Creates a chip at the start of its first frame with all controls open.
    ///
    /// No clock profile is selected; each call to `clock` is one clock period.
    pub const fn new(variant: ChipVariant) -> Self {
        Self::with_trace(variant, NoTrace)
    }

    /// Creates a chip with a specified clock profile and no tracing.
    pub const fn with_clock_profile(variant: ChipVariant, profile: ClockProfile) -> Self {
        Self::with_trace_and_clock_profile(variant, profile, NoTrace)
    }
}

impl<S: TraceSink> Ay38500<S> {
    /// Creates a chip with a sink for logical signal transitions.
    pub const fn with_trace(variant: ChipVariant, trace_sink: S) -> Self {
        Self {
            timing: TimingState::new(variant),
            clock_profile: None,
            input_drives: [PinDrive::Open; DigitalInputPin::ALL.len()],
            video: VideoGenerators::new(),
            tennis: TennisState::new(),
            practice: PracticeState::new(),
            squash: SquashState::new(),
            soccer: SoccerState::new(),
            rifle1: Rifle1State,
            rifle2: Rifle2State,
            game_observations: Vec::new(),
            manual_serve_action: PinLevel::High,
            left_paddle: None,
            right_paddle: None,
            shot_previous_level: PinLevel::Low,
            hit_previous_level: PinLevel::Low,
            trace_sink,
        }
    }

    /// Creates a chip with a specified clock profile and trace sink.
    ///
    /// The profile describes the clock; it does not change how `clock` steps.
    pub const fn with_trace_and_clock_profile(
        variant: ChipVariant,
        profile: ClockProfile,
        trace_sink: S,
    ) -> Self {
        let mut chip = Self::with_trace(variant, trace_sink);
        chip.clock_profile = Some(profile);
        chip
    }

    /// Returns the configured trace sink.
    pub const fn trace_sink(&self) -> &S {
        &self.trace_sink
    }

    /// Returns the chip's current timing state.
    pub const fn timing(&self) -> &TimingState {
        &self.timing
    }

    /// Returns the Tennis state.
    pub const fn tennis_state(&self) -> &TennisState {
        &self.tennis
    }

    /// Returns the Practice state, regardless of the current selection.
    pub const fn practice_state(&self) -> &PracticeState {
        &self.practice
    }

    /// Returns the Squash state, regardless of the current selection.
    pub const fn squash_state(&self) -> &SquashState {
        &self.squash
    }

    /// Returns the Soccer state, regardless of the current selection.
    pub const fn soccer_state(&self) -> &SoccerState {
        &self.soccer
    }

    /// Views one shared paddle as a Soccer participant's single input.
    pub fn soccer_side(&self, side: PlayerSide) -> SoccerSide<'_> {
        let paddle = match side {
            PlayerSide::Left => &self.left_paddle,
            PlayerSide::Right => &self.right_paddle,
        };
        SoccerSide::new(side, paddle, self.bat_size(), self.timing.variant())
    }

    /// Resolves active-low pins 18 through 23 without changing their drives.
    pub fn game_selection(&self) -> ResolvedGameSelection {
        let pins = [
            DigitalInputPin::Tennis,
            DigitalInputPin::Soccer,
            DigitalInputPin::Squash,
            DigitalInputPin::Practice,
            DigitalInputPin::RifleGame1,
            DigitalInputPin::RifleGame2,
        ];
        let mask = pins.iter().enumerate().fold(0_u8, |mask, (bit, pin)| {
            mask | (u8::from(self.resolved_input(*pin) == PinLevel::Low) << bit)
        });
        match mask {
            0 => ResolvedGameSelection::None,
            1 => ResolvedGameSelection::Tennis,
            2 => ResolvedGameSelection::Soccer,
            4 => ResolvedGameSelection::Squash,
            8 => ResolvedGameSelection::Practice,
            16 => ResolvedGameSelection::Rifle1,
            32 => ResolvedGameSelection::Rifle2,
            mask => ResolvedGameSelection::Invalid { mask },
        }
    }

    /// Returns the uniquely selected state, or `None` for no or conflicting selections.
    pub fn game_state(&self) -> Option<GameState<'_>> {
        match self.game_selection() {
            ResolvedGameSelection::Tennis => Some(GameState::Tennis(&self.tennis)),
            ResolvedGameSelection::Soccer => Some(GameState::Soccer(&self.soccer)),
            ResolvedGameSelection::Squash => Some(GameState::Squash(&self.squash)),
            ResolvedGameSelection::Practice => Some(GameState::Practice(&self.practice)),
            ResolvedGameSelection::Rifle1 => Some(GameState::Rifle1(&self.rifle1)),
            ResolvedGameSelection::Rifle2 => Some(GameState::Rifle2(&self.rifle2)),
            ResolvedGameSelection::None | ResolvedGameSelection::Invalid { .. } => None,
        }
    }

    /// Returns observations from the most recently completed master clock.
    ///
    /// They are cleared on the next clock, not by input or fixture changes.
    pub fn game_observations(&self) -> &[GameObservation] {
        &self.game_observations
    }

    /// Enables caller-supplied provisional field geometry at the current position.
    ///
    /// No default field positions or electrical output polarity are assumed.
    pub fn with_provisional_field(mut self, field: FieldGenerator) -> Self {
        if self.squash.bat(PlayerSide::Left).is_some() || self.soccer.geometry().is_some() {
            self.video.clear_game_player(PlayerSide::Left);
            self.video.clear_game_player(PlayerSide::Right);
        }
        self.tennis.set_geometry(None);
        self.practice.set_court(None);
        self.squash.set_court(None);
        self.soccer.set_geometry(None);
        self.video
            .set_provisional_field(field, self.timing.raster_position());
        self
    }

    /// Enables a player at a caller-supplied provisional raster position.
    ///
    /// Player positions and electrical output polarity are not yet verified.
    pub fn with_provisional_player(mut self, side: PlayerSide, player: PlayerGenerator) -> Self {
        if self.soccer.geometry().is_some() {
            self.soccer.set_geometry(None);
            self.video.clear_game_player(PlayerSide::Left);
            self.video.clear_game_player(PlayerSide::Right);
        }
        self.tennis.set_geometry(None);
        self.squash.clear_bats();
        if side == PlayerSide::Right {
            self.practice.clear_bat();
        }
        self.video
            .set_provisional_player(side, player, self.timing.raster_position());
        self
    }

    /// Installs the same provisional field and bats for Tennis and video.
    ///
    /// Pin 13 selects the size of both bats. Existing functional paddle inputs
    /// are reapplied; without an input the fixture position is kept if legal,
    /// or clamped to the legal range. Replacing the field or a player with an
    /// independent fixture clears the Tennis geometry. No clock, gameplay
    /// transition, or collision is executed.
    pub fn set_provisional_tennis_geometry(
        &mut self,
        mut geometry: TennisGeometry,
    ) -> Result<(), InvalidTennisGeometry> {
        if geometry.variant() != self.timing.variant() {
            return Err(InvalidTennisGeometry::VariantMismatch);
        }
        geometry.set_bat_size(self.bat_size(), self.left_paddle, self.right_paddle);
        let raster = self.timing.raster_position();
        self.video
            .set_provisional_field(geometry.field().clone(), raster);
        for side in [PlayerSide::Left, PlayerSide::Right] {
            self.video
                .set_provisional_player(side, geometry.bat(side), raster);
        }
        self.practice.set_court(None);
        self.squash.set_court(None);
        self.soccer.set_geometry(None);
        self.tennis.set_geometry(Some(geometry));
        self.video
            .set_game_scores(self.tennis.left_score(), self.tennis.right_score(), raster);
        Ok(())
    }

    /// Installs a provisional Practice court and its field video fixture.
    ///
    /// Replacing the field clears Tennis, Soccer and Squash geometry and any
    /// prior Practice bat. A later independent field, Tennis, Soccer or Squash fixture
    /// clears this court.
    pub fn set_provisional_practice_court(
        &mut self,
        court: SquashCourtGeometry,
    ) -> Result<(), InvalidSquashCourtGeometry> {
        if court.variant() != self.timing.variant() {
            return Err(InvalidSquashCourtGeometry::VariantMismatch);
        }
        if self.squash.bat(PlayerSide::Left).is_some() || self.soccer.geometry().is_some() {
            self.video.clear_game_player(PlayerSide::Left);
            self.video.clear_game_player(PlayerSide::Right);
        } else if self.practice.bat().is_some() || self.tennis.geometry().is_some() {
            self.video.clear_game_player(PlayerSide::Right);
        }
        self.video
            .set_provisional_field(court.field().clone(), self.timing.raster_position());
        self.tennis.set_geometry(None);
        self.practice.set_court(Some(court));
        self.squash.set_court(None);
        self.soccer.set_geometry(None);
        self.video.set_game_scores(
            self.practice.score(),
            self.practice.right_score(),
            self.timing.raster_position(),
        );
        Ok(())
    }

    /// Installs a provisional Squash court and the same field video fixture.
    ///
    /// Replacing the field clears Tennis, Soccer and Practice geometry and any
    /// prior Squash bats. A later independent field, Tennis, Soccer or Practice fixture
    /// clears this court.
    pub fn set_provisional_squash_court(
        &mut self,
        court: SquashCourtGeometry,
    ) -> Result<(), InvalidSquashCourtGeometry> {
        if court.variant() != self.timing.variant() {
            return Err(InvalidSquashCourtGeometry::VariantMismatch);
        }
        if self.squash.bat(PlayerSide::Left).is_some() || self.soccer.geometry().is_some() {
            self.video.clear_game_player(PlayerSide::Left);
            self.video.clear_game_player(PlayerSide::Right);
        } else if self.practice.bat().is_some() || self.tennis.geometry().is_some() {
            self.video.clear_game_player(PlayerSide::Right);
        }
        self.video
            .set_provisional_field(court.field().clone(), self.timing.raster_position());
        self.tennis.set_geometry(None);
        self.practice.set_court(None);
        self.squash.set_court(Some(court));
        self.soccer.set_geometry(None);
        if let Some(position) = self.left_paddle {
            self.squash.set_paddle(PlayerSide::Left, position);
        }
        if let Some(position) = self.right_paddle {
            self.squash.set_paddle(PlayerSide::Right, position);
        }
        self.video.set_game_scores(
            self.squash.score(PlayerSide::Left),
            self.squash.score(PlayerSide::Right),
            self.timing.raster_position(),
        );
        Ok(())
    }

    /// Installs provisional Soccer field and goal geometry.
    ///
    /// The field generator uses the same post rectangles as the geometry.
    /// Previous game geometry and player video fixtures are cleared. Available
    /// paddle inputs generate the same objects for video and collisions.
    pub fn set_provisional_soccer_geometry(
        &mut self,
        geometry: SoccerGeometry,
    ) -> Result<(), InvalidSoccerGeometry> {
        if geometry.variant() != self.timing.variant() {
            return Err(InvalidSoccerGeometry::VariantMismatch);
        }
        self.video.clear_game_player(PlayerSide::Left);
        self.video.clear_game_player(PlayerSide::Right);
        self.video
            .set_provisional_field(geometry.field().clone(), self.timing.raster_position());
        self.tennis.set_geometry(None);
        self.practice.set_court(None);
        self.squash.set_court(None);
        self.soccer.set_geometry(Some(geometry));
        self.update_soccer_players();
        self.video.set_game_scores(
            self.soccer.score(PlayerSide::Left),
            self.soccer.score(PlayerSide::Right),
            self.timing.raster_position(),
        );
        Ok(())
    }

    fn soccer_objects(&self, side: PlayerSide) -> Option<SoccerObjects> {
        self.soccer.geometry().and_then(|geometry| {
            geometry
                .side_objects(self.soccer_side(side))
                .expect("installed Soccer geometry matches the chip variant")
        })
    }

    fn update_soccer_players(&mut self) {
        if self.soccer.geometry().is_none() {
            return;
        }
        for side in [PlayerSide::Left, PlayerSide::Right] {
            if let Some(objects) = self.soccer_objects(side) {
                self.video.set_soccer_players(
                    side,
                    objects.goalkeeper,
                    objects.forward,
                    self.timing.raster_position(),
                );
            } else {
                self.video.clear_game_player(side);
            }
        }
    }

    /// Installs both provisional Squash bats for video and collision.
    ///
    /// The left player's bat must be left of the right player's bat. The
    /// supplied positions are fixtures, not verified hardware geometry.
    pub fn set_provisional_squash_bats(
        &mut self,
        left: PlayerGenerator,
        right: PlayerGenerator,
    ) -> Result<(), InvalidSquashBats> {
        let bats = self.squash.set_bats([left, right], self.bat_size())?;
        for (side, bat) in [PlayerSide::Left, PlayerSide::Right].into_iter().zip(bats) {
            self.video
                .set_provisional_player(side, bat, self.timing.raster_position());
        }
        Ok(())
    }

    /// Installs the Practice right bat, shared by video and collision logic.
    ///
    /// The position is a caller-supplied fixture, not verified hardware geometry.
    /// The configured court must fit the largest bat and the ball.
    pub fn set_provisional_practice_bat(
        &mut self,
        bat: PlayerGenerator,
    ) -> Result<(), InvalidPracticeBat> {
        let mut bat = self.practice.set_bat(bat, self.bat_size())?;
        if let Some(position) = self.right_paddle {
            bat = self
                .practice
                .set_paddle(position)
                .expect("bat just installed");
        }
        self.video.clear_game_player(PlayerSide::Left);
        self.video
            .set_provisional_player(PlayerSide::Right, bat, self.timing.raster_position());
        Ok(())
    }

    /// Applies a functional paddle input to a configured game.
    ///
    /// The bat is kept between the provisional boundary inner edges, with
    /// nearest-line rounding (halfway values round downward on the screen).
    /// This updates video at the current raster position without a clock; it
    /// does not model voltage or RC timing on the corresponding physical pin.
    /// For a configured Squash court, inputs are stored even before bats are
    /// supplied and position the corresponding bat once configured. Soccer
    /// accepts the same two inputs when uniquely selected even without any
    /// configured game geometry. Existing configured fixtures still respond.
    pub fn set_paddle_position(
        &mut self,
        pin: PaddleInputPin,
        position: NormalisedPaddle,
    ) -> Result<(), PaddlePositionError> {
        let side = match pin {
            PaddleInputPin::LeftBat => PlayerSide::Left,
            PaddleInputPin::RightBat => PlayerSide::Right,
        };
        let player = if let Some(geometry) = self.tennis.geometry_mut() {
            Some(geometry.position_bat(side, position)?)
        } else if self.practice.court().is_some() && side == PlayerSide::Right {
            Some(
                self.practice
                    .set_paddle(position)
                    .ok_or(PaddlePositionError::GeometryNotConfigured)?,
            )
        } else if self.squash.court().is_some() {
            self.squash.set_paddle(side, position)
        } else if self.soccer.geometry().is_some()
            || self.game_selection() == ResolvedGameSelection::Soccer
        {
            None
        } else {
            return Err(PaddlePositionError::GeometryNotConfigured);
        };
        match pin {
            PaddleInputPin::LeftBat => self.left_paddle = Some(position),
            PaddleInputPin::RightBat => self.right_paddle = Some(position),
        }
        if let Some(player) = player {
            self.video
                .set_provisional_player(side, player, self.timing.raster_position());
        }
        self.update_soccer_players();
        Ok(())
    }

    /// Enables a fixed ball at a caller-supplied provisional raster position.
    ///
    /// Ball position and electrical output polarity are not yet verified.
    pub fn with_provisional_ball(mut self, ball: BallGenerator) -> Self {
        self.tennis.set_ball(None);
        self.practice.set_ball(None);
        self.squash.set_ball(None);
        self.soccer.set_ball(None);
        self.video
            .set_provisional_ball(ball, self.timing.raster_position());
        self
    }

    /// Installs game-controlled ball state and updates video immediately.
    ///
    /// The origin is checked against this chip's raster, but not against the
    /// provisional playable area. No clock is executed. After a point or while
    /// waiting for serve, this explicitly resumes movement in `Playing`.
    /// Installing an independent provisional ball clears the game ball state.
    pub fn set_tennis_ball_state(&mut self, state: BallState) -> Result<(), InvalidRasterPosition> {
        let position = state.position();
        RasterPosition::new(self.timing.variant(), position.h_clock, position.v_line)?;
        self.video.set_provisional_ball(
            BallGenerator::from_state(state),
            self.timing.raster_position(),
        );
        self.tennis.set_ball(Some(state));
        Ok(())
    }

    /// Installs a game-controlled Practice ball, checked against the raster.
    pub fn set_practice_ball_state(
        &mut self,
        state: BallState,
    ) -> Result<(), InvalidRasterPosition> {
        let position = state.position();
        RasterPosition::new(self.timing.variant(), position.h_clock, position.v_line)?;
        self.video.set_provisional_ball(
            BallGenerator::from_state(state),
            self.timing.raster_position(),
        );
        self.practice.set_ball(Some(state));
        Ok(())
    }

    /// Installs a game-controlled Squash ball checked against the raster.
    pub fn set_squash_ball_state(&mut self, state: BallState) -> Result<(), InvalidRasterPosition> {
        let position = state.position();
        RasterPosition::new(self.timing.variant(), position.h_clock, position.v_line)?;
        self.video.set_provisional_ball(
            BallGenerator::from_state(state),
            self.timing.raster_position(),
        );
        self.squash.set_ball(Some(state));
        Ok(())
    }

    /// Installs a Soccer ball fixture checked against the raster.
    /// Movement and contacts require installed Soccer geometry.
    pub fn set_soccer_ball_state(&mut self, state: BallState) -> Result<(), InvalidRasterPosition> {
        let position = state.position();
        RasterPosition::new(self.timing.variant(), position.h_clock, position.v_line)?;
        self.video.set_provisional_ball(
            BallGenerator::from_state(state),
            self.timing.raster_position(),
        );
        self.soccer.set_ball(Some(state));
        Ok(())
    }

    /// Enables caller-supplied provisional score glyphs and positions.
    pub fn with_provisional_score(mut self, score: ScoreGenerator) -> Self {
        self.video
            .set_provisional_score(score, self.timing.raster_position());
        if self.tennis.geometry().is_some() {
            self.video.set_game_scores(
                self.tennis.left_score(),
                self.tennis.right_score(),
                self.timing.raster_position(),
            );
        } else if self.practice.court().is_some() {
            self.video.set_game_scores(
                self.practice.score(),
                self.practice.right_score(),
                self.timing.raster_position(),
            );
        } else if self.squash.court().is_some() {
            self.video.set_game_scores(
                self.squash.score(PlayerSide::Left),
                self.squash.score(PlayerSide::Right),
                self.timing.raster_position(),
            );
        } else if self.soccer.geometry().is_some() {
            self.video.set_game_scores(
                self.soccer.score(PlayerSide::Left),
                self.soccer.score(PlayerSide::Right),
                self.timing.raster_position(),
            );
        }
        self
    }

    /// Sets one score and updates the logical output at the current position.
    ///
    /// Returns an error if no score generator is configured. With game
    /// geometry installed, this also sets the corresponding game score.
    /// Practice provisionally counts misses on the left score only; its right
    /// score can be set for display but does not affect gameplay. Squash
    /// scoring and game-end rules are provisional.
    pub fn set_score(
        &mut self,
        side: PlayerSide,
        value: ScoreValue,
    ) -> Result<(), ScoreNotConfigured> {
        self.video
            .set_score(side, value, self.timing.raster_position())?;
        if self.tennis.geometry().is_some() {
            self.tennis.set_score(side, value);
        } else if self.practice.court().is_some() {
            self.practice.set_score(side, value);
        } else if self.squash.court().is_some() {
            self.squash.set_score(side, value);
        } else if self.soccer.geometry().is_some() {
            self.soccer.set_score(side, value);
        }
        Ok(())
    }

    /// Drives the separate functional manual-serve action, not the pin 8 mode.
    ///
    /// Open and high are released; a high-to-low edge requests one serve only
    /// while manual mode is selected and a point is awaiting a serve. Edges at
    /// other times are discarded. A held low must be released before another
    /// request. An accepted request is processed on the next master clock.
    pub fn drive_manual_serve_action(&mut self, drive: PinDrive) {
        let level = match drive {
            PinDrive::Low => PinLevel::Low,
            PinDrive::High | PinDrive::Open => PinLevel::High,
        };
        if self.manual_serve_action == PinLevel::High
            && level == PinLevel::Low
            && self.resolved_input(DigitalInputPin::ManualServe) == PinLevel::High
        {
            match self.game_selection() {
                ResolvedGameSelection::Tennis => self.tennis.request_manual_serve(),
                ResolvedGameSelection::Practice => self.practice.request_manual_serve(),
                ResolvedGameSelection::Squash => self.squash.request_manual_serve(),
                ResolvedGameSelection::Soccer => self.soccer.request_manual_serve(),
                ResolvedGameSelection::Rifle1
                | ResolvedGameSelection::Rifle2
                | ResolvedGameSelection::None
                | ResolvedGameSelection::Invalid { .. } => {}
            }
        }
        self.manual_serve_action = level;
    }

    /// Returns the logical video signals at the current raster position.
    ///
    /// Unimplemented signals, including sync, are reported as unavailable.
    pub fn video_sample(&self) -> VideoSample {
        self.video.sample()
    }

    /// Returns an owned, read-only view of the current diagnostic state.
    pub fn snapshot(&self) -> CoreSnapshot {
        let position = self.timing.raster_position();
        CoreSnapshot {
            variant: self.timing.variant(),
            clock_profile: self.clock_profile,
            master_clock: self.timing.master_clock(),
            horizontal_counter: position.horizontal_clock(),
            vertical_counter: position.vertical_line(),
            frame_counter: self.timing.frame_counter(),
            game_selection: self.game_selection(),
            game_observations: self.game_observations.clone(),
            tennis_ball: self.tennis.ball().copied(),
            tennis_phase: self.tennis.phase(),
            tennis_last_missed: self.tennis.last_missed(),
            tennis_serve_target: self.tennis.serve_target(),
            practice: self.practice.clone(),
            squash: self.squash.clone(),
            soccer: self.soccer.clone(),
            paddle_inputs: [
                (PaddleInputPin::LeftBat, self.left_paddle),
                (PaddleInputPin::RightBat, self.right_paddle),
            ],
            manual_serve_action: self.manual_serve_action,
            manual_serve_pending: self.tennis.manual_serve_pending(),
            resolved_inputs: DigitalInputPin::ALL.map(|pin| (pin, self.resolved_input(pin))),
            output_pins: OutputPin::ALL.map(|pin| {
                let drive = match pin {
                    OutputPin::Ball => self.video.output(VideoPin::Ball),
                    OutputPin::RightPlayer => self.video.output(VideoPin::RightPlayer),
                    OutputPin::LeftPlayer => self.video.output(VideoPin::LeftPlayer),
                    OutputPin::ScoreAndField => self.video.output(VideoPin::ScoreAndField),
                    OutputPin::Sound | OutputPin::Sync => None,
                };
                (pin, drive)
            }),
        }
    }

    /// Sets the externally applied drive on an ordinary digital control input.
    ///
    /// The clock and paddle RC inputs are not controlled through this method.
    /// A Bat Size level change updates configured game bats immediately.
    /// Ball Speed changes retain the current movement phase.
    /// Ball Angles changes apply on the next bat hit.
    /// Pin 8 selects automatic (low) or manual (open/high) serving.
    /// A falling edge on pin 25 resets the selected ball game once per pulse.
    pub fn drive(&mut self, pin: DigitalInputPin, drive: PinDrive) {
        let previous_state = self.resolved_input(pin);
        self.input_drives[pin.index()] = drive;
        let new_state = self.resolved_input(pin);
        if previous_state != new_state {
            if pin == DigitalInputPin::BatSize {
                self.update_tennis_bat_size();
                if let Some(bat) = self.practice.resize_bat(self.bat_size()) {
                    self.video.set_provisional_player(
                        PlayerSide::Right,
                        bat,
                        self.timing.raster_position(),
                    );
                }
                if let Some(bats) = self.squash.resize_bats(self.bat_size()) {
                    for (side, bat) in [PlayerSide::Left, PlayerSide::Right].into_iter().zip(bats) {
                        self.video
                            .set_provisional_player(side, bat, self.timing.raster_position());
                    }
                }
                self.update_soccer_players();
            }
            if pin == DigitalInputPin::Reset && new_state == PinLevel::Low {
                match self.game_selection() {
                    ResolvedGameSelection::Tennis => {
                        let had_game_ball = self.tennis.ball().is_some();
                        self.tennis.reset_for_new_game();
                        if had_game_ball {
                            self.video.clear_game_ball();
                        }
                        if self.tennis.geometry().is_some() {
                            self.video.set_game_scores(
                                self.tennis.left_score(),
                                self.tennis.right_score(),
                                self.timing.raster_position(),
                            );
                        }
                    }
                    ResolvedGameSelection::Practice => {
                        let had_game_ball = self.practice.ball().is_some();
                        self.practice.reset_for_new_game();
                        if had_game_ball {
                            self.video.clear_game_ball();
                        }
                        if self.practice.court().is_some() {
                            self.video.set_game_scores(
                                self.practice.score(),
                                self.practice.right_score(),
                                self.timing.raster_position(),
                            );
                        }
                    }
                    ResolvedGameSelection::Squash => {
                        let had_game_ball = self.squash.ball().is_some();
                        self.squash.reset_for_new_game();
                        if had_game_ball {
                            self.video.clear_game_ball();
                        }
                        if self.squash.court().is_some() {
                            self.video.set_game_scores(
                                self.squash.score(PlayerSide::Left),
                                self.squash.score(PlayerSide::Right),
                                self.timing.raster_position(),
                            );
                        }
                    }
                    ResolvedGameSelection::Soccer => {
                        let had_game_ball = self.soccer.ball().is_some();
                        self.soccer.reset_for_new_game();
                        if had_game_ball {
                            self.video.clear_game_ball();
                        }
                        if self.soccer.geometry().is_some() {
                            self.video.set_game_scores(
                                self.soccer.score(PlayerSide::Left),
                                self.soccer.score(PlayerSide::Right),
                                self.timing.raster_position(),
                            );
                        }
                    }
                    ResolvedGameSelection::Rifle1
                    | ResolvedGameSelection::Rifle2
                    | ResolvedGameSelection::None
                    | ResolvedGameSelection::Invalid { .. } => {}
                }
            }
            let position = self.timing.raster_position();
            self.trace_sink.record(TraceEvent {
                master_clock: self.timing.master_clock(),
                horizontal_position: position.horizontal_clock(),
                vertical_position: position.vertical_line(),
                pin: PinFunction::DigitalInput(pin),
                previous_state,
                new_state,
            });
        }
    }

    fn bat_size(&self) -> BatSize {
        match self.resolved_input(DigitalInputPin::BatSize) {
            PinLevel::Low => BatSize::Small,
            PinLevel::High => BatSize::Large,
        }
    }

    fn update_tennis_bat_size(&mut self) {
        let size = self.bat_size();
        if let Some(geometry) = self.tennis.geometry_mut() {
            geometry.set_bat_size(size, self.left_paddle, self.right_paddle);
            let raster = self.timing.raster_position();
            for side in [PlayerSide::Left, PlayerSide::Right] {
                self.video
                    .set_provisional_player(side, geometry.bat(side), raster);
            }
        }
    }

    /// Returns the external drive, without applying the input's pull behavior.
    pub fn input_drive(&self, pin: DigitalInputPin) -> PinDrive {
        self.input_drives[pin.index()]
    }

    /// Returns the chip's logical input level after applying pull behavior.
    ///
    /// Open shot and hit inputs resolve low; other open controls resolve high.
    pub fn resolved_input(&self, pin: DigitalInputPin) -> PinLevel {
        match self.input_drive(pin) {
            PinDrive::Low => PinLevel::Low,
            PinDrive::High => PinLevel::High,
            PinDrive::Open => match pin {
                DigitalInputPin::Shot | DigitalInputPin::Hit => PinLevel::Low,
                _ => PinLevel::High,
            },
        }
    }

    /// Advances one master-clock period and reports any completed line or frame.
    ///
    /// Events describe rollovers caused by this clock; the timing state is
    /// already at the next position when this returns. This ordering is an
    /// emulator convention and has not been verified against hardware.
    ///
    /// # Panics
    ///
    /// Panics before changing the state if a `u64` clock or frame count would
    /// overflow.
    pub fn clock(&mut self) -> ClockResult {
        let (line_completed, frame_completed) = self.timing.advance();
        self.game_observations.clear();

        // Detect Shot (pin 26) and Hit (pin 27) positive-pulse edges.
        // TODO(HARDWARE-VERIFY): Minimum accepted pulse widths.
        let shot_current = self.resolved_input(DigitalInputPin::Shot);
        if self.shot_previous_level == PinLevel::Low && shot_current == PinLevel::High {
            self.game_observations
                .push(GameObservation::Event(GameEvent::Shot));
        }
        self.shot_previous_level = shot_current;

        let hit_current = self.resolved_input(DigitalInputPin::Hit);
        if self.hit_previous_level == PinLevel::Low && hit_current == PinLevel::High {
            self.game_observations
                .push(GameObservation::Event(GameEvent::Hit));
        }
        self.hit_previous_level = hit_current;

        let fast = self.resolved_input(DigitalInputPin::BallSpeed) == PinLevel::Low;
        let four_angles = self.resolved_input(DigitalInputPin::BallAngles) == PinLevel::Low;
        let automatic_serve = self.resolved_input(DigitalInputPin::ManualServe) == PinLevel::Low;
        let mut outputs_changed = false;
        // TODO(HARDWARE-VERIFY): Live switching and state retention are unknown.
        // Provisionally, only the uniquely selected game advances; stored state
        // and caller-supplied video fixtures are retained across selection changes.
        let selection = self.game_selection();
        match selection {
            ResolvedGameSelection::Tennis => {
                if let Some((ball, scored)) = self.tennis.clock_ball(
                    self.timing.variant(),
                    fast,
                    four_angles,
                    automatic_serve,
                    &mut self.game_observations,
                ) {
                    self.video.update_ball(BallGenerator::from_state(ball));
                    if scored {
                        outputs_changed |= self.video.set_game_scores(
                            self.tennis.left_score(),
                            self.tennis.right_score(),
                            self.timing.raster_position(),
                        );
                    }
                }
            }
            ResolvedGameSelection::Practice => {
                if let Some((ball, scored)) = self.practice.clock_ball(
                    self.timing.variant(),
                    fast,
                    four_angles,
                    automatic_serve,
                    &mut self.game_observations,
                ) {
                    self.video.update_ball(BallGenerator::from_state(ball));
                    if scored {
                        outputs_changed |= self.video.set_game_scores(
                            self.practice.score(),
                            self.practice.right_score(),
                            self.timing.raster_position(),
                        );
                    }
                }
            }
            ResolvedGameSelection::Squash => {
                if let Some((ball, scored)) = self.squash.clock_ball(
                    self.timing.variant(),
                    fast,
                    four_angles,
                    automatic_serve,
                    &mut self.game_observations,
                ) {
                    self.video.update_ball(BallGenerator::from_state(ball));
                    if scored {
                        outputs_changed |= self.video.set_game_scores(
                            self.squash.score(PlayerSide::Left),
                            self.squash.score(PlayerSide::Right),
                            self.timing.raster_position(),
                        );
                    }
                }
            }
            ResolvedGameSelection::Soccer => {
                let left = self.soccer_objects(PlayerSide::Left);
                let right = self.soccer_objects(PlayerSide::Right);
                if let Some((ball, scored)) = self.soccer.clock_ball(
                    self.timing.variant(),
                    fast,
                    four_angles,
                    automatic_serve,
                    left,
                    right,
                    &mut self.game_observations,
                ) {
                    self.video.update_ball(BallGenerator::from_state(ball));
                    if scored {
                        outputs_changed |= self.video.set_game_scores(
                            self.soccer.score(PlayerSide::Left),
                            self.soccer.score(PlayerSide::Right),
                            self.timing.raster_position(),
                        );
                    }
                }
            }
            ResolvedGameSelection::Rifle1
            | ResolvedGameSelection::Rifle2
            | ResolvedGameSelection::None
            | ResolvedGameSelection::Invalid { .. } => {}
        }
        let position = self.timing.raster_position();
        for &observation in &self.game_observations {
            self.trace_sink.record_game_observation(GameTraceEvent {
                master_clock: self.timing.master_clock(),
                horizontal_position: position.horizontal_clock(),
                vertical_position: position.vertical_line(),
                game: selection,
                observation,
            });
        }
        outputs_changed |= self.video.clock(self.timing.raster_position());
        ClockResult {
            line_completed,
            frame_completed,
            outputs_changed,
        }
    }

    /// Advances a batch of master clocks by calling [`Self::clock`] for each.
    ///
    /// # Panics
    ///
    /// Panics if a clock or frame count would overflow, as with `clock`.
    /// Clocks already executed by the batch remain applied.
    pub fn run_clocks(&mut self, clocks: u64) -> RunResult {
        let mut result = RunResult::default();
        for _ in 0..clocks {
            let clock_result = self.clock();
            result.clocks_executed += 1;
            result.lines_completed += u64::from(clock_result.line_completed);
            result.frames_completed += u64::from(clock_result.frame_completed);
            result.output_transitions += u64::from(clock_result.outputs_changed);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{Ay38500, ClockResult, RunResult};
    use crate::config::ChipVariant;
    use crate::pins::{DigitalInputPin, PinDrive, PinLevel};

    const PULL_UP_INPUTS: [DigitalInputPin; 11] = [
        DigitalInputPin::BallAngles,
        DigitalInputPin::BallSpeed,
        DigitalInputPin::ManualServe,
        DigitalInputPin::BatSize,
        DigitalInputPin::RifleGame1,
        DigitalInputPin::RifleGame2,
        DigitalInputPin::Tennis,
        DigitalInputPin::Soccer,
        DigitalInputPin::Squash,
        DigitalInputPin::Practice,
        DigitalInputPin::Reset,
    ];

    #[test]
    fn open_inputs_resolve_according_to_their_pulls() {
        let chip = Ay38500::new(ChipVariant::Ay38500);
        for pin in PULL_UP_INPUTS {
            assert_eq!(chip.input_drive(pin), PinDrive::Open);
            assert_eq!(chip.resolved_input(pin), PinLevel::High, "{pin:?}");
        }
        for pin in [DigitalInputPin::Shot, DigitalInputPin::Hit] {
            assert_eq!(chip.input_drive(pin), PinDrive::Open);
            assert_eq!(chip.resolved_input(pin), PinLevel::Low, "{pin:?}");
        }
    }

    #[test]
    fn explicit_drives_override_pulls_and_remain_independent() {
        let mut chip = Ay38500::new(ChipVariant::Ay38500_1);
        for pin in PULL_UP_INPUTS
            .into_iter()
            .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
        {
            for (drive, level) in [
                (PinDrive::Low, PinLevel::Low),
                (PinDrive::High, PinLevel::High),
            ] {
                chip.drive(pin, drive);
                assert_eq!(chip.input_drive(pin), drive, "{pin:?}");
                assert_eq!(chip.resolved_input(pin), level, "{pin:?}");
            }
        }

        for pin in PULL_UP_INPUTS
            .into_iter()
            .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
        {
            chip.drive(pin, PinDrive::Low);
            for other in PULL_UP_INPUTS
                .into_iter()
                .chain([DigitalInputPin::Shot, DigitalInputPin::Hit])
                .filter(|other| *other != pin)
            {
                assert_eq!(
                    chip.input_drive(other),
                    PinDrive::High,
                    "{pin:?} changed {other:?}"
                );
            }
            chip.drive(pin, PinDrive::High);
        }
        chip.clock();
        assert_eq!(chip.input_drive(DigitalInputPin::Hit), PinDrive::High);

        chip.drive(DigitalInputPin::Shot, PinDrive::Open);
        assert_eq!(chip.input_drive(DigitalInputPin::Shot), PinDrive::Open);
        assert_eq!(chip.resolved_input(DigitalInputPin::Shot), PinLevel::Low);
        assert_eq!(chip.input_drive(DigitalInputPin::Hit), PinDrive::High);
        assert_eq!(chip.resolved_input(DigitalInputPin::Hit), PinLevel::High);
        chip.drive(DigitalInputPin::Tennis, PinDrive::Open);
        assert_eq!(chip.input_drive(DigitalInputPin::Tennis), PinDrive::Open);
        assert_eq!(chip.resolved_input(DigitalInputPin::Tennis), PinLevel::High);
        assert_eq!(chip.input_drive(DigitalInputPin::Soccer), PinDrive::High);
    }

    #[test]
    fn clocks_roll_over_at_line_and_frame_boundaries() {
        for (variant, lines, clocks_per_frame) in [
            (ChipVariant::Ay38500, 312_u16, 39_936_u32),
            (ChipVariant::Ay38500_1, 262_u16, 33_536_u32),
        ] {
            let mut chip = Ay38500::new(variant);
            for elapsed in 0..clocks_per_frame {
                let before = chip.timing().raster_position();
                assert_eq!(u32::from(before.horizontal_clock()), elapsed % 128);
                assert_eq!(u32::from(before.vertical_line()), elapsed / 128);
                assert_eq!(chip.timing().master_clock(), u64::from(elapsed));
                assert_eq!(chip.timing().frame_counter(), 0);

                let result = chip.clock();
                assert_eq!(
                    result,
                    ClockResult {
                        line_completed: elapsed % 128 == 127,
                        frame_completed: elapsed == clocks_per_frame - 1,
                        outputs_changed: false,
                    },
                    "{variant:?} clock {elapsed}"
                );
            }

            assert_eq!(chip.timing().master_clock(), u64::from(clocks_per_frame));
            assert_eq!(chip.timing().frame_counter(), 1);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
            assert_eq!(u32::from(lines) * 128, clocks_per_frame);

            let result = chip.clock();
            assert_eq!(
                result,
                ClockResult {
                    line_completed: false,
                    frame_completed: false,
                    outputs_changed: false,
                }
            );
            assert_eq!(
                chip.timing().master_clock(),
                u64::from(clocks_per_frame) + 1
            );
            assert_eq!(chip.timing().frame_counter(), 1);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 1);
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
        }
    }

    #[test]
    fn batch_matches_individual_clocks_for_both_variants() {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let mut chip_a = Ay38500::new(variant);
            let mut chip_b = Ay38500::new(variant);
            for _ in 0..100_000 {
                chip_a.clock();
            }
            let result = chip_b.run_clocks(100_000);

            assert_eq!(chip_a.timing(), chip_b.timing(), "{variant:?}");
            assert_eq!(
                result,
                RunResult {
                    clocks_executed: 100_000,
                    lines_completed: 781,
                    frames_completed: 2,
                    output_transitions: 0,
                },
                "{variant:?}"
            );
        }
    }

    #[test]
    fn batch_counts_events_from_the_current_position() {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let mut chip = Ay38500::new(variant);
            let initial = chip.clone();
            assert_eq!(chip.run_clocks(0), RunResult::default());
            assert_eq!(chip, initial);

            chip.run_clocks(127);
            assert_eq!(
                chip.run_clocks(1),
                RunResult {
                    clocks_executed: 1,
                    lines_completed: 1,
                    frames_completed: 0,
                    output_transitions: 0,
                }
            );
            let remaining = u64::from(variant.clocks_per_frame()) - 128;
            assert_eq!(
                chip.run_clocks(remaining),
                RunResult {
                    clocks_executed: remaining,
                    lines_completed: u64::from(variant.lines_per_frame()) - 1,
                    frames_completed: 1,
                    output_transitions: 0,
                }
            );
        }
    }
}
