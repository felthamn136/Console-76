#[path = "support/practice_scenarios.rs"]
mod practice_scenarios;
#[path = "support/squash_scenarios.rs"]
mod squash_scenarios;
#[path = "support/tennis_scenarios.rs"]
mod tennis_scenarios;
#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{SoccerGeometry, SquashCourtGeometry, TennisGeometry};
use ay3_core::game::{BallContact, Contact, EnabledPlayer, GameEvent, GameObservation, GameState};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive, PinLevel};
use ay3_core::timing::RasterPosition;
use ay3_core::video::frame::LogicalFrame;
use ay3_core::video::player::{PlayerGenerator, PlayerSide};
use tennis_script::{
    run, run_practice, run_soccer, run_squash, ExpectedState, Scenario, ScriptChip, ScriptGame,
    ScriptedExpectation,
};

fn context(chip: &ScriptChip, scenario: &str) -> String {
    format!(
        "scenario {scenario}; game {:?}; master clock {}; raster {:?}; observations {:?}; game state {:?}",
        chip.game_selection(),
        chip.timing().master_clock(),
        chip.timing().raster_position(),
        chip.game_observations(),
        chip.game_state()
    )
}

fn assert_shared_invariants(chip: &ScriptChip, scenario: &str) {
    let timing = chip.timing();
    let variant = timing.variant();
    let position = timing.raster_position();
    let frame_clocks = u64::from(variant.clocks_per_frame());
    let line_clocks = u64::from(variant.clocks_per_line());
    let within_frame = timing.master_clock() % frame_clocks;
    let ctx = context(chip, scenario);
    assert_eq!(
        timing.frame_counter(),
        timing.master_clock() / frame_clocks,
        "{ctx}"
    );
    assert_eq!(
        u64::from(position.horizontal_clock()),
        within_frame % line_clocks,
        "{ctx}"
    );
    assert_eq!(
        u64::from(position.vertical_line()),
        within_frame / line_clocks,
        "{ctx}"
    );

    for pin in DigitalInputPin::ALL {
        let expected = match chip.input_drive(pin) {
            PinDrive::Low => PinLevel::Low,
            PinDrive::High => PinLevel::High,
            PinDrive::Open if matches!(pin, DigitalInputPin::Shot | DigitalInputPin::Hit) => {
                PinLevel::Low
            }
            PinDrive::Open => PinLevel::High,
        };
        assert_eq!(chip.resolved_input(pin), expected, "{ctx}; pin {pin:?}");
    }

    let balls = [
        chip.tennis_state().ball(),
        chip.practice_state().ball(),
        chip.squash_state().ball(),
        chip.soccer_state().ball(),
    ];
    for ball in balls.into_iter().flatten() {
        let position = ball.position();
        assert!(
            RasterPosition::new(variant, position.h_clock, position.v_line).is_ok(),
            "{ctx}; invalid ball {ball:?}"
        );
        assert!(ball.movement_counter() < 20_436, "{ctx}; ball {ball:?}");
        assert!(ball.vertical_phase() < 24, "{ctx}; ball {ball:?}");
    }
    let scores = [
        chip.tennis_state().left_score(),
        chip.tennis_state().right_score(),
        chip.practice_state().score(),
        chip.practice_state().right_score(),
        chip.squash_state().score(PlayerSide::Left),
        chip.squash_state().score(PlayerSide::Right),
        chip.soccer_state().score(PlayerSide::Left),
        chip.soccer_state().score(PlayerSide::Right),
    ];
    assert!(
        scores.iter().all(|score| score.get() <= 15),
        "{ctx}; scores {scores:?}"
    );
}

fn run_game(game: ScriptGame, scenario: &Scenario) -> ScriptChip {
    match game {
        ScriptGame::Tennis => run(scenario),
        ScriptGame::Soccer => run_soccer(scenario),
        ScriptGame::Squash => run_squash(scenario),
        ScriptGame::Practice => run_practice(scenario),
    }
    .unwrap_or_else(|error| panic!("{error}"))
}

fn run_long_replay(game: ScriptGame, mut scenario: Scenario) {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        scenario.variant = variant;
        let mut expected = run_game(game, &scenario);
        let mut actual = run_game(game, &scenario);
        assert!(
            !expected.trace_sink().game_events().is_empty(),
            "{}: no scripted game event",
            scenario.name
        );
        for stage in 0..4 {
            for chip in [&mut expected, &mut actual] {
                match stage {
                    0 => chip.drive(DigitalInputPin::BallAngles, PinDrive::Low),
                    1 => chip.drive(DigitalInputPin::BallSpeed, PinDrive::Low),
                    2 => chip
                        .set_paddle_position(
                            PaddleInputPin::RightBat,
                            NormalisedPaddle::new(0.2).unwrap(),
                        )
                        .unwrap(),
                    3 => {
                        chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
                        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
                        chip.drive(DigitalInputPin::Reset, PinDrive::Open);
                    }
                    _ => unreachable!(),
                }
                chip.run_clocks(100_000);
                assert_shared_invariants(chip, scenario.name);
            }
            let ctx = context(&actual, scenario.name);
            assert_eq!(
                actual, expected,
                "{ctx}; stage {stage}: expected and actual machine state"
            );
            assert_eq!(
                actual.trace_sink().events(),
                expected.trace_sink().events(),
                "{ctx}; stage {stage}: expected and actual input traces"
            );
            assert_eq!(
                actual.trace_sink().game_events(),
                expected.trace_sink().game_events(),
                "{ctx}; stage {stage}: expected and actual game traces"
            );
            let mut expected_frame_chip = expected.clone();
            let mut actual_frame_chip = actual.clone();
            let frame_clocks = u64::from(variant.clocks_per_frame());
            let offset = actual.timing().master_clock() % frame_clocks;
            let clocks = (frame_clocks - offset) % frame_clocks;
            expected_frame_chip.run_clocks(clocks);
            actual_frame_chip.run_clocks(clocks);
            let expected_frame = LogicalFrame::capture(&mut expected_frame_chip).unwrap();
            let actual_frame = LogicalFrame::capture(&mut actual_frame_chip).unwrap();
            assert_eq!(
                actual_frame, expected_frame,
                "{ctx}; stage {stage}: expected and actual frames"
            );
            assert_eq!(
                actual_frame_chip, expected_frame_chip,
                "{ctx}; stage {stage}: state after frame"
            );
        }
    }
}

#[test]
fn tennis_shared_invariants_and_game_specific_long_replay() {
    let scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_right_bat_hit")
        .unwrap();
    run_long_replay(ScriptGame::Tennis, scenario);
}

#[test]
fn practice_shared_invariants_and_game_specific_long_replay() {
    let scenario = practice_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "practice_bat_hit")
        .unwrap();
    run_long_replay(ScriptGame::Practice, scenario);
}

#[test]
fn squash_shared_invariants_and_game_specific_long_replay() {
    let scenario = squash_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "squash_first_valid_hit")
        .unwrap();
    run_long_replay(ScriptGame::Squash, scenario);
}

#[test]
fn soccer_shared_invariants_and_game_specific_long_replay() {
    let variant = ChipVariant::Ay38500;
    let mut ball = BallState::new(
        RasterPosition::new(variant, 12, 40).unwrap(),
        HorizontalDirection::Left,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    let goal = BallContact::LeftGoal;
    let scenario = Scenario {
        name: "soccer_cross_game_goal",
        variant,
        initial_scores: (3, 4),
        initial_ball: Some(ball),
        events: vec![],
        expectations: vec![ScriptedExpectation {
            clock: 1,
            states: vec![
                ExpectedState::Contacts(vec![Contact {
                    kind: goal,
                    bat_section: None,
                }]),
                ExpectedState::GameEvents(vec![
                    GameEvent::Goal {
                        goal,
                        scorer: PlayerSide::Right,
                    },
                    GameEvent::Score {
                        scorer: PlayerSide::Right,
                        score: 5_u8.try_into().unwrap(),
                    },
                ]),
                ExpectedState::Scores(3, 5),
            ],
        }],
        end_clock: 1,
    };
    run_long_replay(ScriptGame::Soccer, scenario);
}

struct Fixtures {
    tennis: TennisGeometry,
    practice_court: SquashCourtGeometry,
    practice_bat: PlayerGenerator,
    squash_court: SquashCourtGeometry,
    squash_bats: [PlayerGenerator; 2],
    soccer: SoccerGeometry,
}

impl Fixtures {
    fn new(variant: ChipVariant) -> Self {
        let scenario = Scenario {
            name: "switch_fixtures",
            variant,
            initial_scores: (0, 0),
            initial_ball: None,
            events: vec![],
            expectations: vec![],
            end_clock: 0,
        };
        let tennis = run_game(ScriptGame::Tennis, &scenario);
        let practice = run_game(ScriptGame::Practice, &scenario);
        let squash = run_game(ScriptGame::Squash, &scenario);
        let soccer = run_game(ScriptGame::Soccer, &scenario);
        Self {
            tennis: tennis.tennis_state().geometry().unwrap().clone(),
            practice_court: practice.practice_state().court().unwrap().clone(),
            practice_bat: practice.practice_state().bat().unwrap(),
            squash_court: squash.squash_state().court().unwrap().clone(),
            squash_bats: [
                squash.squash_state().bat(PlayerSide::Left).unwrap(),
                squash.squash_state().bat(PlayerSide::Right).unwrap(),
            ],
            soccer: soccer.soccer_state().geometry().unwrap().clone(),
        }
    }

    fn select_with_reset(&self, chip: &mut ScriptChip, game: ScriptGame) {
        fn reset(chip: &mut ScriptChip) {
            chip.drive(DigitalInputPin::Reset, PinDrive::Open);
            chip.drive(DigitalInputPin::Reset, PinDrive::Low);
            chip.drive(DigitalInputPin::Reset, PinDrive::Open);
        }
        reset(chip);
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
        match game {
            ScriptGame::Tennis => chip
                .set_provisional_tennis_geometry(self.tennis.clone())
                .unwrap(),
            ScriptGame::Soccer => chip
                .set_provisional_soccer_geometry(self.soccer.clone())
                .unwrap(),
            ScriptGame::Squash => {
                chip.set_provisional_squash_court(self.squash_court.clone())
                    .unwrap();
                chip.set_provisional_squash_bats(self.squash_bats[0], self.squash_bats[1])
                    .unwrap();
            }
            ScriptGame::Practice => {
                chip.set_provisional_practice_court(self.practice_court.clone())
                    .unwrap();
                chip.set_provisional_practice_bat(self.practice_bat)
                    .unwrap();
            }
        }
        let position = NormalisedPaddle::new(0.5).unwrap();
        if game != ScriptGame::Practice {
            chip.set_paddle_position(PaddleInputPin::LeftBat, position)
                .unwrap();
        }
        chip.set_paddle_position(PaddleInputPin::RightBat, position)
            .unwrap();
        reset(chip);
    }
}

fn exercise_switched_game(chip: &mut ScriptChip, game: ScriptGame) {
    let ctx = context(chip, "repeated_switch");
    let (left, right, ball) = match chip.game_state().unwrap() {
        GameState::Tennis(state) => (state.left_score(), state.right_score(), state.ball()),
        GameState::Practice(state) => (state.score(), state.right_score(), state.ball()),
        GameState::Squash(state) => {
            assert_eq!(state.enabled_player(), Some(EnabledPlayer::Right), "{ctx}");
            (
                state.score(PlayerSide::Left),
                state.score(PlayerSide::Right),
                state.ball(),
            )
        }
        GameState::Soccer(state) => (
            state.score(PlayerSide::Left),
            state.score(PlayerSide::Right),
            state.ball(),
        ),
        GameState::Rifle1(_) | GameState::Rifle2(_) => panic!("unexpected rifle selection"),
    };
    assert_eq!((left.get(), right.get()), (0, 0), "{ctx}");
    assert!(ball.is_none(), "{ctx}");
    chip.drive_manual_serve_action(PinDrive::Low);
    chip.clock();
    assert!(
        chip.game_observations().iter().any(|observation| matches!(
            observation,
            GameObservation::Event(GameEvent::ServeStarted { .. })
        )),
        "{ctx}; expected a serve after reset"
    );
    chip.drive_manual_serve_action(PinDrive::Open);
    for (side, score) in [(PlayerSide::Left, 3_u8), (PlayerSide::Right, 4_u8)] {
        chip.set_score(side, score.try_into().unwrap()).unwrap();
    }
    let (x, y) = match chip.game_state().unwrap() {
        GameState::Tennis(state) => (
            97,
            state
                .geometry()
                .unwrap()
                .bat(PlayerSide::Right)
                .bounds()
                .top
                + 5,
        ),
        GameState::Practice(state) => (97, state.bat().unwrap().bounds().top + 5),
        GameState::Squash(state) => (97, state.bat(PlayerSide::Right).unwrap().bounds().top + 5),
        GameState::Soccer(_) => (107, 40),
        GameState::Rifle1(_) | GameState::Rifle2(_) => panic!("unexpected rifle selection"),
    };
    let mut ball = BallState::new(
        RasterPosition::new(chip.timing().variant(), x, y).unwrap(),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    match game {
        ScriptGame::Tennis => chip.set_tennis_ball_state(ball),
        ScriptGame::Soccer => chip.set_soccer_ball_state(ball),
        ScriptGame::Squash => chip.set_squash_ball_state(ball),
        ScriptGame::Practice => chip.set_practice_ball_state(ball),
    }
    .unwrap();
    chip.clock();
    let ctx = context(chip, "repeated_switch");
    assert!(
        chip.game_observations().iter().any(|observation| matches!(
            (game, observation),
            (
                ScriptGame::Tennis | ScriptGame::Practice | ScriptGame::Squash,
                GameObservation::Event(GameEvent::BatHit { .. })
            ) | (
                ScriptGame::Soccer,
                GameObservation::Event(GameEvent::Goal { .. })
            )
        )),
        "{ctx}; expected game-specific hit or goal"
    );
    for observation in chip.game_observations() {
        assert!(
            chip.trace_sink().game_events().iter().any(|entry| {
                entry.master_clock == chip.timing().master_clock()
                    && entry.game == chip.game_selection()
                    && entry.observation == *observation
            }),
            "{ctx}; missing current-game trace for {observation:?}"
        );
    }
    if game == ScriptGame::Squash {
        assert_eq!(
            chip.squash_state().enabled_player(),
            Some(EnabledPlayer::Left),
            "{ctx}"
        );
    }
    if game == ScriptGame::Soccer {
        assert_eq!(
            chip.soccer_state().score(PlayerSide::Left).get(),
            4,
            "{ctx}"
        );
        assert_eq!(
            chip.soccer_state().score(PlayerSide::Right).get(),
            4,
            "{ctx}"
        );
    }
    chip.run_clocks(80_000);
    assert_shared_invariants(chip, "repeated_switch");
}

#[test]
fn repeated_physical_selection_and_reset_replay_identical_traces() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let fixtures = Fixtures::new(variant);
        let make_chip = || {
            ay3_core::chip::Ay38500::with_trace(variant, ay3_core::trace::MemoryTrace::default())
                .with_provisional_score(tennis_script::fixture_score())
        };
        let mut expected = make_chip();
        let mut actual = make_chip();
        let sequence = [
            ScriptGame::Tennis,
            ScriptGame::Soccer,
            ScriptGame::Squash,
            ScriptGame::Practice,
        ];
        for game in sequence.into_iter().cycle().take(13) {
            for chip in [&mut expected, &mut actual] {
                fixtures.select_with_reset(chip, game);
                exercise_switched_game(chip, game);
            }
            let ctx = context(&actual, "repeated_switch");
            assert_eq!(
                actual, expected,
                "{ctx}; expected and actual machine states"
            );
            assert_eq!(
                actual.trace_sink().events(),
                expected.trace_sink().events(),
                "{ctx}; input traces"
            );
            assert_eq!(
                actual.trace_sink().game_events(),
                expected.trace_sink().game_events(),
                "{ctx}; gameplay traces"
            );
        }
    }
}
