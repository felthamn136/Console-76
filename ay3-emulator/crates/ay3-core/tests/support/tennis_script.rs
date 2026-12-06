//! Deterministic multi-game scripts using provisional fixture geometry.

use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{
    GoalGeometry, ProvisionalSoccerGeometry, ProvisionalSquashCourtGeometry,
    ProvisionalTennisGeometry, SoccerGeometry, SquashCourtGeometry, TennisGeometry, VerticalSpan,
};
use ay3_core::game::soccer::{ProvisionalSoccerObject, SoccerSideGeometry};
use ay3_core::game::{
    Contact, EnabledPlayer, GameEvent, GameObservation, PracticePhase, ResolvedGameSelection,
    SoccerPhase, SquashPhase, TennisPhase,
};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, OutputPin, PaddleInputPin, PinDrive, PinLevel};
use ay3_core::trace::MemoryTrace;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};

pub type ScriptChip = Ay38500<MemoryTrace>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptGame {
    Tennis,
    Soccer,
    Squash,
    Practice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestInputAction {
    DrivePin {
        pin: DigitalInputPin,
        drive: PinDrive,
    },
    SetLeftPaddle {
        position: NormalisedPaddle,
    },
    SetRightPaddle {
        position: NormalisedPaddle,
    },
    AssertReset,
    ReleaseReset,
    AssertServe,
    ReleaseServe,
    SelectGame(ScriptGame),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptedInputEvent {
    pub clock: u64,
    pub action: TestInputAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoSignal {
    Ball,
    LeftPlayer,
    RightPlayer,
    ScoreField,
    Sync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpectedState {
    Scores(u8, u8),
    Phase(TennisPhase),
    #[allow(dead_code)]
    PracticePhase(PracticePhase),
    #[allow(dead_code)]
    SquashPhase(SquashPhase),
    #[allow(dead_code)]
    SoccerPhase(SoccerPhase),
    #[allow(dead_code)]
    SoccerServeTarget(Option<PlayerSide>),
    #[allow(dead_code)]
    EnabledPlayer(Option<EnabledPlayer>),
    BallPosition(Option<RasterPoint>),
    HorizontalDirection(HorizontalDirection),
    VerticalDirection(VerticalDirection),
    Angle(BallAngle),
    MovementCounter(u64),
    ServePending(bool),
    BatBounds(PlayerSide, RasterRect),
    InputLevel(DigitalInputPin, PinLevel),
    GameSelection(ResolvedGameSelection),
    Contacts(Vec<Contact>),
    GameEvents(Vec<GameEvent>),
    OutputDrive(OutputPin, Option<PinDrive>),
    Video(VideoSignal, Option<bool>),
    Raster {
        frame: u64,
        h: u8,
        v: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptedExpectation {
    pub clock: u64,
    pub states: Vec<ExpectedState>,
}

#[derive(Debug, Clone)]
pub struct Scenario {
    pub name: &'static str,
    pub variant: ChipVariant,
    pub initial_scores: (u8, u8),
    pub initial_ball: Option<BallState>,
    pub events: Vec<ScriptedInputEvent>,
    pub expectations: Vec<ScriptedExpectation>,
    pub end_clock: u64,
}

fn fixture_geometry(variant: ChipVariant) -> Result<TennisGeometry, String> {
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 35,
            },
            BatSize::Large,
        )
    };
    TennisGeometry::new_provisional(
        variant,
        ProvisionalTennisGeometry {
            top_boundary: RasterRect {
                left: 10,
                top: 5,
                width_clocks: 100,
                height_lines: 2,
            },
            bottom_boundary: RasterRect {
                left: 10,
                top: 110,
                width_clocks: 100,
                height_lines: 2,
            },
            other_field_elements: vec![],
            left_bat: bat(25),
            right_bat: bat(100),
            left_scoring_plane: 10,
            right_scoring_plane: 110,
        },
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn fixture_score() -> ScoreGenerator {
    let glyphs = std::array::from_fn(|value| {
        Some(ScoreGlyph::new_provisional(vec![RasterRect {
            left: u8::try_from(value).expect("score glyph index fits in a raster clock"),
            top: 0,
            width_clocks: 1,
            height_lines: 1,
        }]))
    });
    ScoreGenerator::new_provisional(
        ScoreGeometry {
            left_origin: RasterPoint {
                h_clock: 0,
                v_line: 0,
            },
            right_origin: RasterPoint {
                h_clock: 32,
                v_line: 0,
            },
        },
        glyphs,
        ScoreValue::ZERO,
        ScoreValue::ZERO,
    )
}

pub(crate) fn fixture_soccer(variant: ChipVariant) -> Result<SoccerGeometry, String> {
    let object = |h_clock, top_at_zero, top_at_one| ProvisionalSoccerObject {
        h_clock,
        top_at_zero,
        top_at_one,
    };
    let rect = |left, top, width_clocks, height_lines| RasterRect {
        left,
        top,
        width_clocks,
        height_lines,
    };
    let goal = |x| GoalGeometry {
        upper_post: rect(x, 5, 1, 25),
        lower_post: rect(x, 80, 1, 32),
        opening: VerticalSpan {
            top: 30,
            bottom: 80,
        },
    };
    SoccerGeometry::new_provisional(
        variant,
        ProvisionalSoccerGeometry {
            top_boundary: rect(10, 5, 101, 2),
            bottom_boundary: rect(10, 110, 101, 2),
            centre_line: rect(60, 7, 1, 103),
            left_goal: goal(10),
            right_goal: goal(110),
            left_side: SoccerSideGeometry::new_provisional(
                variant,
                object(20, 35, 75),
                object(85, 35, 75),
            )
            .map_err(|error| error.to_string())?,
            right_side: SoccerSideGeometry::new_provisional(
                variant,
                object(100, 35, 75),
                object(40, 35, 75),
            )
            .map_err(|error| error.to_string())?,
        },
    )
    .map_err(|error| error.to_string())
}

fn initial_chip(scenario: &Scenario, fixture: ScriptGame) -> Result<ScriptChip, String> {
    let mut chip = Ay38500::with_trace(scenario.variant, MemoryTrace::default())
        .with_provisional_score(fixture_score());
    if matches!(fixture, ScriptGame::Practice | ScriptGame::Squash) {
        chip.drive(
            if fixture == ScriptGame::Practice {
                DigitalInputPin::Practice
            } else {
                DigitalInputPin::Squash
            },
            PinDrive::Low,
        );
        let court = SquashCourtGeometry::new_provisional(
            scenario.variant,
            ProvisionalSquashCourtGeometry {
                left_wall: RasterRect {
                    left: if fixture == ScriptGame::Squash {
                        85
                    } else {
                        10
                    },
                    top: 5,
                    width_clocks: 1,
                    height_lines: 107,
                },
                top_boundary: RasterRect {
                    left: if fixture == ScriptGame::Squash {
                        85
                    } else {
                        10
                    },
                    top: 5,
                    width_clocks: if fixture == ScriptGame::Squash {
                        25
                    } else {
                        100
                    },
                    height_lines: 2,
                },
                bottom_boundary: RasterRect {
                    left: if fixture == ScriptGame::Squash {
                        85
                    } else {
                        10
                    },
                    top: 110,
                    width_clocks: if fixture == ScriptGame::Squash {
                        25
                    } else {
                        100
                    },
                    height_lines: 2,
                },
            },
        )
        .map_err(|error| error.to_string())?;
        let bat = |h_clock| {
            PlayerGenerator::new_provisional(
                RasterPoint {
                    h_clock,
                    v_line: 35,
                },
                BatSize::Large,
            )
        };
        if fixture == ScriptGame::Practice {
            chip.set_provisional_practice_court(court)
                .map_err(|error| error.to_string())?;
            chip.set_provisional_practice_bat(bat(100))
                .map_err(|error| error.to_string())?;
        } else {
            chip.set_provisional_squash_court(court)
                .map_err(|error| error.to_string())?;
            chip.set_provisional_squash_bats(bat(95), bat(100))
                .map_err(|error| error.to_string())?;
        }
    } else if fixture == ScriptGame::Soccer {
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        chip.set_provisional_soccer_geometry(fixture_soccer(scenario.variant)?)
            .map_err(|error| error.to_string())?;
    } else {
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.set_provisional_tennis_geometry(fixture_geometry(scenario.variant)?)
            .map_err(|error| error.to_string())?;
    }
    for (side, value) in [
        (PlayerSide::Left, scenario.initial_scores.0),
        (PlayerSide::Right, scenario.initial_scores.1),
    ] {
        chip.set_score(
            side,
            ScoreValue::try_from(value).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    }
    if let Some(ball) = scenario.initial_ball {
        match fixture {
            ScriptGame::Practice => chip.set_practice_ball_state(ball),
            ScriptGame::Squash => chip.set_squash_ball_state(ball),
            ScriptGame::Soccer => chip.set_soccer_ball_state(ball),
            _ => chip.set_tennis_ball_state(ball),
        }
        .map_err(|error| error.to_string())?;
    }
    Ok(chip)
}

fn context(scenario: &Scenario, chip: &ScriptChip, last: Option<ScriptedInputEvent>) -> String {
    let timing = chip.timing();
    let raster = timing.raster_position();
    format!(
        "scenario {}; master clock {}; raster H={} V={}; current game {:?}; game state {:?}; enabled-player {:?}; Tennis phase {:?}; last scripted event {:?}",
        scenario.name,
        timing.master_clock(),
        raster.horizontal_clock(),
        raster.vertical_line(),
        chip.game_selection(),
        chip.game_state(),
        chip.squash_state().enabled_player(),
        chip.tennis_state().phase(),
        last
    )
}

fn apply(chip: &mut ScriptChip, action: TestInputAction) -> Result<(), String> {
    match action {
        TestInputAction::DrivePin { pin, drive } => chip.drive(pin, drive),
        TestInputAction::SetLeftPaddle { position } => chip
            .set_paddle_position(PaddleInputPin::LeftBat, position)
            .map_err(|error| error.to_string())?,
        TestInputAction::SetRightPaddle { position } => chip
            .set_paddle_position(PaddleInputPin::RightBat, position)
            .map_err(|error| error.to_string())?,
        TestInputAction::AssertReset => chip.drive(DigitalInputPin::Reset, PinDrive::Low),
        TestInputAction::ReleaseReset => chip.drive(DigitalInputPin::Reset, PinDrive::Open),
        TestInputAction::AssertServe => chip.drive_manual_serve_action(PinDrive::Low),
        TestInputAction::ReleaseServe => chip.drive_manual_serve_action(PinDrive::Open),
        TestInputAction::SelectGame(game) => {
            for pin in [
                DigitalInputPin::Tennis,
                DigitalInputPin::Soccer,
                DigitalInputPin::Squash,
                DigitalInputPin::Practice,
            ] {
                chip.drive(pin, PinDrive::Open);
            }
            chip.drive(
                match game {
                    ScriptGame::Tennis => DigitalInputPin::Tennis,
                    ScriptGame::Soccer => DigitalInputPin::Soccer,
                    ScriptGame::Squash => DigitalInputPin::Squash,
                    ScriptGame::Practice => DigitalInputPin::Practice,
                },
                PinDrive::Low,
            );
        }
    }
    Ok(())
}

fn check(chip: &ScriptChip, state: &ExpectedState, fixture: ScriptGame) -> Result<(), String> {
    let game = chip.tennis_state();
    let practice_game = chip.practice_state();
    let squash_game = chip.squash_state();
    let ball = match fixture {
        ScriptGame::Practice => practice_game.ball(),
        ScriptGame::Squash => squash_game.ball(),
        ScriptGame::Soccer => chip.soccer_state().ball(),
        _ => game.ball(),
    };
    macro_rules! compare {
        ($expected:expr, $actual:expr) => {{
            let expected = $expected;
            let actual = $actual;
            if expected != actual {
                return Err(format!("expected {state:?}; actual {actual:?}"));
            }
        }};
    }
    match state {
        ExpectedState::Scores(left, right) => {
            let actual = match fixture {
                ScriptGame::Practice => (
                    practice_game.score().get(),
                    practice_game.right_score().get(),
                ),
                ScriptGame::Squash => (
                    squash_game.score(PlayerSide::Left).get(),
                    squash_game.score(PlayerSide::Right).get(),
                ),
                ScriptGame::Soccer => (
                    chip.soccer_state().score(PlayerSide::Left).get(),
                    chip.soccer_state().score(PlayerSide::Right).get(),
                ),
                _ => (game.left_score().get(), game.right_score().get()),
            };
            compare!((*left, *right), actual);
        }
        ExpectedState::Phase(phase) => compare!(*phase, game.phase()),
        ExpectedState::PracticePhase(phase) => compare!(*phase, practice_game.phase()),
        ExpectedState::SquashPhase(phase) => compare!(*phase, squash_game.phase()),
        ExpectedState::SoccerPhase(phase) => compare!(*phase, chip.soccer_state().phase()),
        ExpectedState::SoccerServeTarget(side) => {
            compare!(*side, chip.soccer_state().serve_target())
        }
        ExpectedState::EnabledPlayer(player) => compare!(*player, squash_game.enabled_player()),
        ExpectedState::BallPosition(position) => {
            compare!(*position, ball.map(|ball| ball.position()))
        }
        ExpectedState::HorizontalDirection(direction) => compare!(
            Some(*direction),
            ball.map(|ball| ball.horizontal_direction())
        ),
        ExpectedState::VerticalDirection(direction) => {
            compare!(Some(*direction), ball.map(|ball| ball.vertical_direction()))
        }
        ExpectedState::Angle(angle) => compare!(Some(*angle), ball.map(|ball| ball.angle())),
        ExpectedState::MovementCounter(counter) => {
            compare!(Some(*counter), ball.map(|ball| ball.movement_counter()))
        }
        ExpectedState::ServePending(pending) => compare!(
            *pending,
            match fixture {
                ScriptGame::Practice => practice_game.manual_serve_pending(),
                ScriptGame::Squash => squash_game.manual_serve_pending(),
                ScriptGame::Soccer => chip.soccer_state().manual_serve_pending(),
                _ => game.manual_serve_pending(),
            }
        ),
        ExpectedState::BatBounds(side, bounds) => {
            let actual = match fixture {
                ScriptGame::Practice if *side == PlayerSide::Right => {
                    practice_game.bat().map(|bat| bat.bounds())
                }
                ScriptGame::Squash => squash_game.bat(*side).map(|bat| bat.bounds()),
                _ => game.geometry().map(|geometry| geometry.bat(*side).bounds()),
            };
            compare!(Some(*bounds), actual);
        }
        ExpectedState::InputLevel(pin, level) => compare!(*level, chip.resolved_input(*pin)),
        ExpectedState::GameSelection(selection) => compare!(*selection, chip.game_selection()),
        ExpectedState::Contacts(expected) => {
            let actual: Vec<_> = chip
                .game_observations()
                .iter()
                .filter_map(|observation| match observation {
                    GameObservation::Contact(contact) => Some(*contact),
                    GameObservation::Event(_) => None,
                })
                .collect();
            compare!(expected, &actual);
        }
        ExpectedState::GameEvents(expected) => {
            let actual: Vec<_> = chip
                .game_observations()
                .iter()
                .filter_map(|observation| match observation {
                    GameObservation::Event(event) => Some(*event),
                    GameObservation::Contact(_) => None,
                })
                .collect();
            compare!(expected, &actual);
        }
        ExpectedState::OutputDrive(pin, drive) => compare!(
            Some(*drive),
            chip.snapshot()
                .output_pins
                .iter()
                .find(|(output, _)| output == pin)
                .map(|(_, drive)| *drive)
        ),
        ExpectedState::Video(signal, expected) => {
            let sample = chip.video_sample();
            let actual = match signal {
                VideoSignal::Ball => sample.ball,
                VideoSignal::LeftPlayer => sample.left_player,
                VideoSignal::RightPlayer => sample.right_player,
                VideoSignal::ScoreField => sample.score_field,
                VideoSignal::Sync => sample.sync,
            };
            compare!(*expected, actual);
        }
        ExpectedState::Raster { frame, h, v } => {
            let timing = chip.timing();
            let raster = timing.raster_position();
            compare!(
                (*frame, *h, *v),
                (
                    timing.frame_counter(),
                    raster.horizontal_clock(),
                    raster.vertical_line()
                )
            );
        }
    }
    Ok(())
}

/// Events at clock T run in declaration order after T clocks and before the
/// expectations at T; the next chip clock runs only after those checks.
/// Contact and game-event expectations inspect the clock just completed at T;
/// they are empty at T=0 and after any clock with no such observations.
pub fn run(scenario: &Scenario) -> Result<ScriptChip, String> {
    run_with_fixture(scenario, ScriptGame::Tennis)
}

#[allow(dead_code)]
pub fn run_practice(scenario: &Scenario) -> Result<ScriptChip, String> {
    run_with_fixture(scenario, ScriptGame::Practice)
}

#[allow(dead_code)]
pub fn run_squash(scenario: &Scenario) -> Result<ScriptChip, String> {
    run_with_fixture(scenario, ScriptGame::Squash)
}

#[allow(dead_code)]
pub fn run_soccer(scenario: &Scenario) -> Result<ScriptChip, String> {
    run_with_fixture(scenario, ScriptGame::Soccer)
}

fn run_with_fixture(scenario: &Scenario, fixture: ScriptGame) -> Result<ScriptChip, String> {
    if scenario
        .events
        .windows(2)
        .any(|pair| pair[0].clock > pair[1].clock)
    {
        return Err(format!(
            "scenario {}: input events are not ordered",
            scenario.name
        ));
    }
    if scenario
        .expectations
        .windows(2)
        .any(|pair| pair[0].clock > pair[1].clock)
    {
        return Err(format!(
            "scenario {}: expectations are not ordered",
            scenario.name
        ));
    }
    if scenario
        .events
        .last()
        .is_some_and(|event| event.clock > scenario.end_clock)
        || scenario
            .expectations
            .last()
            .is_some_and(|expectation| expectation.clock > scenario.end_clock)
    {
        return Err(format!(
            "scenario {}: event or expectation exceeds end clock {}",
            scenario.name, scenario.end_clock
        ));
    }
    let mut chip = initial_chip(scenario, fixture)
        .map_err(|error| format!("scenario {}: initial state: {error}", scenario.name))?;
    let (mut event_index, mut expectation_index) = (0, 0);
    let mut last = None;
    loop {
        let next_event = scenario.events.get(event_index).map(|event| event.clock);
        let next_expectation = scenario
            .expectations
            .get(expectation_index)
            .map(|expectation| expectation.clock);
        let next = next_event
            .into_iter()
            .chain(next_expectation)
            .min()
            .unwrap_or(scenario.end_clock);
        chip.run_clocks(next - chip.timing().master_clock());
        while let Some(event) = scenario
            .events
            .get(event_index)
            .filter(|event| event.clock == next)
        {
            last = Some(*event);
            apply(&mut chip, event.action).map_err(|error| {
                format!("{}; action failed: {error}", context(scenario, &chip, last))
            })?;
            event_index += 1;
        }
        while let Some(expectation) = scenario
            .expectations
            .get(expectation_index)
            .filter(|expectation| expectation.clock == next)
        {
            for state in &expectation.states {
                check(&chip, state, fixture)
                    .map_err(|error| format!("{}; {error}", context(scenario, &chip, last)))?;
            }
            expectation_index += 1;
        }
        if next == scenario.end_clock {
            return Ok(chip);
        }
    }
}
