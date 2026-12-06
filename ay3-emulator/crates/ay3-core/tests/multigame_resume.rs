#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::{EnabledPlayer, GameEvent, GameObservation, GameState};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::frame::LogicalFrame;
use ay3_core::video::player::PlayerSide;
use tennis_script::{
    run, run_practice, run_soccer, run_squash, Scenario, ScriptChip, ScriptGame,
    ScriptedInputEvent, TestInputAction,
};

fn scenario(variant: ChipVariant, game: ScriptGame) -> Scenario {
    let (x, counter, end_clock) = match game {
        ScriptGame::Tennis | ScriptGame::Practice => (97, 20_000, 100),
        ScriptGame::Squash => (97, 20_435, 1),
        ScriptGame::Soccer => (60, 20_435, 1),
    };
    let mut ball = BallState::new(
        RasterPosition::new(variant, x, 40).unwrap(),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(counter).unwrap();
    let position = NormalisedPaddle::new(0.0).unwrap();
    let events = if game == ScriptGame::Soccer {
        vec![
            ScriptedInputEvent {
                clock: 0,
                action: TestInputAction::SetLeftPaddle { position },
            },
            ScriptedInputEvent {
                clock: 0,
                action: TestInputAction::SetRightPaddle { position },
            },
        ]
    } else {
        vec![]
    };
    Scenario {
        name: "in_memory_resume",
        variant,
        initial_scores: (3, 4),
        initial_ball: Some(ball),
        events,
        expectations: vec![],
        end_clock,
    }
}

fn start(game: ScriptGame, scenario: &Scenario) -> ScriptChip {
    match game {
        ScriptGame::Tennis => run(scenario),
        ScriptGame::Practice => run_practice(scenario),
        ScriptGame::Squash => run_squash(scenario),
        ScriptGame::Soccer => run_soccer(scenario),
    }
    .unwrap()
}

#[test]
fn cloned_in_memory_states_continue_with_identical_observations_and_traces() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for game in [
            ScriptGame::Tennis,
            ScriptGame::Practice,
            ScriptGame::Squash,
            ScriptGame::Soccer,
        ] {
            let mut original = start(game, &scenario(variant, game));
            if game == ScriptGame::Squash {
                assert_eq!(
                    original.squash_state().enabled_player(),
                    Some(EnabledPlayer::Left)
                );
            }
            if game == ScriptGame::Soccer {
                assert_eq!(original.soccer_state().score(PlayerSide::Left).get(), 3);
                assert_eq!(original.soccer_state().score(PlayerSide::Right).get(), 4);
            }
            let previous_events = original.trace_sink().game_events().len();
            let mut resumed = original.clone();
            original.drive(DigitalInputPin::BallAngles, PinDrive::Low);
            original.run_clocks(if game == ScriptGame::Soccer {
                500_000
            } else if game == ScriptGame::Squash {
                300_000
            } else {
                50_000
            });
            resumed.drive(DigitalInputPin::BallAngles, PinDrive::Low);
            resumed.run_clocks(if game == ScriptGame::Soccer {
                500_000
            } else if game == ScriptGame::Squash {
                300_000
            } else {
                50_000
            });
            assert!(
                original.trace_sink().game_events().len() > previous_events,
                "{game:?} {variant:?}: no post-clone game observations"
            );
            assert_eq!(
                original.snapshot(),
                resumed.snapshot(),
                "{game:?} {variant:?}"
            );
            assert_eq!(
                original.video_sample(),
                resumed.video_sample(),
                "{game:?} {variant:?}"
            );
            assert_eq!(
                original.trace_sink().events(),
                resumed.trace_sink().events(),
                "{game:?} {variant:?}"
            );
            assert_eq!(
                original.trace_sink().game_events(),
                resumed.trace_sink().game_events(),
                "{game:?} {variant:?}"
            );
            assert_eq!(original, resumed, "{game:?} {variant:?}");
        }
    }
}

fn pending_serve(chip: &ScriptChip) -> bool {
    match chip.game_state().unwrap() {
        GameState::Tennis(state) => state.manual_serve_pending(),
        GameState::Practice(state) => state.manual_serve_pending(),
        GameState::Squash(state) => state.manual_serve_pending(),
        GameState::Soccer(state) => state.manual_serve_pending(),
        GameState::Rifle1(_) | GameState::Rifle2(_) => panic!("unexpected rifle selection"),
    }
}

fn exercise_restore(game: ScriptGame, variant: ChipVariant) {
    let mut chip = start(game, &scenario(variant, game));
    chip.drive(DigitalInputPin::BallSpeed, PinDrive::High);
    chip.drive(DigitalInputPin::Shot, PinDrive::High);
    let saved = chip.clone();
    let before_events = chip.trace_sink().game_events().len();

    fn replay(
        chip: &mut ScriptChip,
        game: ScriptGame,
    ) -> (ay3_core::chip::RunResult, LogicalFrame) {
        chip.drive(DigitalInputPin::BallAngles, PinDrive::Low);
        let run = chip.run_clocks(500_000);
        let position = NormalisedPaddle::new(0.5).unwrap();
        if game != ScriptGame::Practice {
            chip.set_paddle_position(PaddleInputPin::LeftBat, position)
                .unwrap();
        }
        chip.set_paddle_position(PaddleInputPin::RightBat, position)
            .unwrap();
        chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
        chip.drive(DigitalInputPin::BallSpeed, PinDrive::Low);
        chip.run_clocks(8_191);
        chip.drive(DigitalInputPin::BallSpeed, PinDrive::High);
        let frame_clocks = u64::from(chip.timing().variant().clocks_per_frame());
        let offset = chip.timing().master_clock() % frame_clocks;
        chip.run_clocks((frame_clocks - offset) % frame_clocks);
        let frame = LogicalFrame::capture(chip).unwrap();
        (run, frame)
    }

    let expected = replay(&mut chip, game);
    let expected_chip = chip.clone();
    assert_ne!(saved, expected_chip, "{game:?} {variant:?}");
    let observations = &expected_chip.trace_sink().game_events()[before_events..];
    assert!(
        observations.iter().any(|entry| matches!(
            (game, entry.observation),
            (
                ScriptGame::Tennis | ScriptGame::Practice,
                GameObservation::Event(GameEvent::BatHit { .. })
            ) | (
                ScriptGame::Squash,
                GameObservation::Event(GameEvent::WallReflection { .. })
            ) | (
                ScriptGame::Soccer,
                GameObservation::Event(GameEvent::ForwardHit { .. })
            )
        )),
        "{game:?} {variant:?}: missing expected continuation event"
    );
    if game == ScriptGame::Squash {
        assert!(
            observations.iter().any(|entry| matches!(
                entry.observation,
                GameObservation::Event(GameEvent::PlayerEnabled {
                    player: EnabledPlayer::Right
                })
            )),
            "{variant:?}: restored Squash continuation must enable Right"
        );
    }

    chip = saved.clone();
    assert_eq!(chip, saved, "{game:?} {variant:?}: restored checkpoint");
    assert_eq!(chip.input_drive(DigitalInputPin::BallSpeed), PinDrive::High);
    assert_eq!(chip.input_drive(DigitalInputPin::Shot), PinDrive::High);
    if game == ScriptGame::Squash {
        assert_eq!(
            chip.squash_state().enabled_player(),
            Some(EnabledPlayer::Left)
        );
    }
    if game == ScriptGame::Soccer {
        assert_eq!(chip.soccer_state().score(PlayerSide::Left).get(), 3);
        assert_eq!(chip.soccer_state().score(PlayerSide::Right).get(), 4);
    }
    let actual = replay(&mut chip, game);
    assert_eq!(actual, expected, "{game:?} {variant:?}: clocks and frame");
    assert_eq!(
        chip.snapshot(),
        expected_chip.snapshot(),
        "{game:?} {variant:?}: diagnostic state"
    );
    assert_eq!(
        chip.trace_sink().events(),
        expected_chip.trace_sink().events(),
        "{game:?} {variant:?}: input trace"
    );
    assert_eq!(
        chip.trace_sink().game_events(),
        expected_chip.trace_sink().game_events(),
        "{game:?} {variant:?}: gameplay trace"
    );
    assert_eq!(chip, expected_chip, "{game:?} {variant:?}: complete chip");

    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Open);
    chip.drive_manual_serve_action(PinDrive::Low);
    assert!(pending_serve(&chip), "{game:?} {variant:?}: pending serve");
    let pending = chip.clone();
    chip.clock();
    assert!(
        chip.game_observations().iter().any(|observation| matches!(
            observation,
            GameObservation::Event(GameEvent::ServeStarted { .. })
        )),
        "{game:?} {variant:?}: expected manual serve"
    );
    let served = chip.clone();
    chip = pending;
    assert!(pending_serve(&chip), "{game:?} {variant:?}: restored serve");
    chip.clock();
    assert_eq!(chip, served, "{game:?} {variant:?}: replayed serve");
}

#[test]
fn tennis_restores_full_machine_and_pending_serve() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        exercise_restore(ScriptGame::Tennis, variant);
    }
}

#[test]
fn practice_restores_full_machine_and_pending_serve() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        exercise_restore(ScriptGame::Practice, variant);
    }
}

#[test]
fn squash_restores_enabled_player_and_pending_serve() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        exercise_restore(ScriptGame::Squash, variant);
    }
}

#[test]
fn soccer_restores_scores_midfield_and_pending_serve() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        exercise_restore(ScriptGame::Soccer, variant);
    }
}

#[test]
fn soccer_restores_nonzero_scores_before_a_goal() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut setup = scenario(variant, ScriptGame::Soccer);
        let mut ball = BallState::new(
            RasterPosition::new(variant, 107, 40).unwrap(),
            HorizontalDirection::Right,
            VerticalDirection::Down,
            BallAngle::Degrees20,
        );
        ball.set_movement_counter(20_435).unwrap();
        setup.initial_ball = Some(ball);
        setup.end_clock = 0;
        let mut chip = start(ScriptGame::Soccer, &setup);
        let saved = chip.clone();
        chip.clock();
        assert_eq!(chip.soccer_state().score(PlayerSide::Left).get(), 4);
        assert_eq!(chip.soccer_state().score(PlayerSide::Right).get(), 4);
        assert!(chip.game_observations().iter().any(|observation| matches!(
            observation,
            GameObservation::Event(GameEvent::Goal { .. })
        )));
        assert!(chip.game_observations().iter().any(|observation| matches!(
            observation,
            GameObservation::Event(GameEvent::Score { .. })
        )));
        let scored = chip.clone();
        chip = saved;
        assert_eq!(chip.soccer_state().score(PlayerSide::Left).get(), 3);
        assert_eq!(chip.soccer_state().score(PlayerSide::Right).get(), 4);
        chip.clock();
        assert_eq!(chip, scored, "{variant:?}: goal state and trace");
    }
}
