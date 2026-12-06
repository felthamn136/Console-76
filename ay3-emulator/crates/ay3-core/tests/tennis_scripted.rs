#[path = "support/tennis_scenarios.rs"]
mod tennis_scenarios;
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::BatSection;
use ay3_core::game::{BallContact, Contact, GameEvent, GameObservation, ResolvedGameSelection};
use ay3_core::pins::{DigitalInputPin, PinDrive, PinFunction, PinLevel};
use ay3_core::trace::{GameTraceEvent, TraceEvent};
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::ScoreValue;
use tennis_script::{run, ExpectedState, ScriptedExpectation, ScriptedInputEvent, TestInputAction};

#[test]
fn all_scripted_scenarios_match_and_replay_identically() {
    let scenarios = tennis_scenarios::scenarios();
    let names: std::collections::BTreeSet<_> =
        scenarios.iter().map(|scenario| scenario.name).collect();
    let required: std::collections::BTreeSet<_> = [
        "tennis_reset",
        "tennis_basic_serve",
        "tennis_top_boundary_reflection",
        "tennis_bottom_boundary_reflection",
        "tennis_left_bat_hit",
        "tennis_right_bat_hit",
        "tennis_left_miss",
        "tennis_right_miss",
        "tennis_manual_serve",
        "tennis_automatic_serve",
        "tennis_two_angle_mode",
        "tennis_four_angle_mode",
        "tennis_small_bat",
        "tennis_large_bat",
        "tennis_slow_ball",
        "tennis_fast_ball",
        "tennis_score_to_15",
        "tennis_game_over",
        "tennis_reset_after_game_over",
    ]
    .into_iter()
    .collect();
    assert!(
        required.is_subset(&names),
        "missing scenarios: {:?}",
        required.difference(&names)
    );
    assert_eq!(
        names.len(),
        scenarios.len(),
        "scenario names must be unique"
    );
    for mut scenario in scenarios {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            scenario.variant = variant;
            if scenario.name == "tennis_reset" && variant == ChipVariant::Ay38500_1 {
                let raster = scenario
                    .expectations
                    .last_mut()
                    .unwrap()
                    .states
                    .iter_mut()
                    .find(|state| matches!(state, ExpectedState::Raster { .. }))
                    .unwrap();
                *raster = ExpectedState::Raster {
                    frame: 1,
                    h: 0,
                    v: 50,
                };
            }
            let first = run(&scenario).unwrap_or_else(|error| panic!("{error}"));
            let second = run(&scenario).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{} {variant:?}: final state", scenario.name);
            assert_eq!(
                first.trace_sink().events(),
                second.trace_sink().events(),
                "{} {variant:?}: input trace",
                scenario.name
            );
        }
    }
}

#[test]
fn same_clock_events_run_in_order_before_expectations_and_clock_step() {
    let mut scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_basic_serve")
        .unwrap();
    scenario.events = vec![
        ScriptedInputEvent {
            clock: 0,
            action: TestInputAction::DrivePin {
                pin: DigitalInputPin::BallSpeed,
                drive: PinDrive::Low,
            },
        },
        ScriptedInputEvent {
            clock: 0,
            action: TestInputAction::DrivePin {
                pin: DigitalInputPin::BallSpeed,
                drive: PinDrive::High,
            },
        },
    ];
    scenario.expectations = vec![ScriptedExpectation {
        clock: 0,
        states: vec![
            ExpectedState::InputLevel(DigitalInputPin::BallSpeed, PinLevel::High),
            ExpectedState::Raster {
                frame: 0,
                h: 0,
                v: 0,
            },
        ],
    }];
    scenario.end_clock = 1;
    let chip = run(&scenario).unwrap();
    assert_eq!(
        chip.trace_sink().events(),
        &[
            TraceEvent {
                master_clock: 0,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Tennis),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
            TraceEvent {
                master_clock: 0,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::BallSpeed),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
            TraceEvent {
                master_clock: 0,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::BallSpeed),
                previous_state: PinLevel::Low,
                new_state: PinLevel::High,
            },
        ]
    );
    assert_eq!(chip.timing().master_clock(), 1);
}

#[test]
fn trace_records_scripted_edges_at_the_requested_nonzero_clocks() {
    let scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_reset_after_game_over")
        .unwrap();
    let chip = run(&scenario).unwrap();
    assert_eq!(
        chip.trace_sink().events(),
        &[
            TraceEvent {
                master_clock: 0,
                horizontal_position: 0,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Tennis),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
            TraceEvent {
                master_clock: 2,
                horizontal_position: 2,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Reset),
                previous_state: PinLevel::High,
                new_state: PinLevel::Low,
            },
            TraceEvent {
                master_clock: 3,
                horizontal_position: 3,
                vertical_position: 0,
                pin: PinFunction::DigitalInput(DigitalInputPin::Reset),
                previous_state: PinLevel::Low,
                new_state: PinLevel::High,
            },
        ]
    );
}

#[test]
fn malformed_scripts_and_failed_expectations_report_context() {
    let mut scenario = tennis_scenarios::scenarios().remove(0);
    scenario.events.swap(0, 1);
    assert!(run(&scenario)
        .unwrap_err()
        .contains("input events are not ordered"));
    scenario.events.swap(0, 1);
    scenario.expectations.swap(0, 1);
    assert!(run(&scenario)
        .unwrap_err()
        .contains("expectations are not ordered"));
    scenario.expectations.swap(0, 1);
    scenario.end_clock = 0;
    assert!(run(&scenario).unwrap_err().contains("exceeds end clock"));

    scenario.end_clock = 1;
    scenario.expectations = vec![ScriptedExpectation {
        clock: 0,
        states: vec![ExpectedState::Scores(9, 9)],
    }];
    let error = run(&scenario).unwrap_err();
    for text in [
        "tennis_reset",
        "master clock 0",
        "raster H=0 V=0",
        "WaitingForServe",
        "last scripted event",
        "AssertReset",
        "expected Scores(9, 9)",
        "actual (0, 0)",
    ] {
        assert!(error.contains(text), "missing {text:?} in {error:?}");
    }
}

#[test]
fn contacts_and_game_events_are_timestamped_and_expire_after_one_clock() {
    let mut scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_left_bat_hit")
        .unwrap();
    scenario.expectations.push(ScriptedExpectation {
        clock: 2,
        states: vec![
            ExpectedState::Contacts(vec![]),
            ExpectedState::GameEvents(vec![]),
        ],
    });
    scenario.end_clock = 2;
    let chip = run(&scenario).unwrap();
    let contact = Contact {
        kind: BallContact::LeftBat,
        bat_section: Some(BatSection::UpperInner),
    };
    let trace = |observation| GameTraceEvent {
        master_clock: 1,
        horizontal_position: 1,
        vertical_position: 0,
        game: ResolvedGameSelection::Tennis,
        observation,
    };
    assert_eq!(
        chip.trace_sink().game_events(),
        &[
            trace(GameObservation::Contact(contact)),
            trace(GameObservation::Event(GameEvent::BatHit { contact })),
        ]
    );
    assert!(chip.snapshot().game_observations.is_empty());
}

#[test]
fn scoring_and_serve_are_traced_at_the_completed_clocks() {
    let scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_automatic_serve")
        .unwrap();
    let chip = run(&scenario).unwrap();
    let trace = |master_clock, observation| GameTraceEvent {
        master_clock,
        horizontal_position: u8::try_from(master_clock).unwrap(),
        vertical_position: 0,
        game: ResolvedGameSelection::Tennis,
        observation: GameObservation::Event(observation),
    };
    assert_eq!(
        chip.trace_sink().game_events(),
        &[
            trace(
                1,
                GameEvent::Score {
                    scorer: PlayerSide::Left,
                    score: ScoreValue::try_from(1).unwrap(),
                },
            ),
            trace(
                2,
                GameEvent::ServeStarted {
                    target: PlayerSide::Right,
                },
            ),
        ]
    );
    assert_eq!(
        chip.snapshot().game_observations,
        vec![GameObservation::Event(GameEvent::ServeStarted {
            target: PlayerSide::Right,
        })]
    );
}

#[test]
fn contact_and_event_mismatches_include_full_script_context() {
    let mut scenario = tennis_scenarios::scenarios()
        .into_iter()
        .find(|scenario| scenario.name == "tennis_left_bat_hit")
        .unwrap();
    let wrong = Contact {
        kind: BallContact::RightBat,
        bat_section: Some(BatSection::LowerOuter),
    };
    for expected in [
        ExpectedState::Contacts(vec![wrong]),
        ExpectedState::GameEvents(vec![GameEvent::BatHit { contact: wrong }]),
    ] {
        scenario.expectations = vec![ScriptedExpectation {
            clock: 1,
            states: vec![expected],
        }];
        let error = run(&scenario).unwrap_err();
        for text in [
            "scenario tennis_left_bat_hit",
            "master clock 1",
            "raster H=1 V=0",
            "current game Tennis",
            "game state Some(Tennis",
            "expected ",
            "actual ",
            "RightBat",
            "LeftBat",
        ] {
            assert!(error.contains(text), "missing {text:?} in {error:?}");
        }
    }
}
