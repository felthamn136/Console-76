#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::EnabledPlayer;
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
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
