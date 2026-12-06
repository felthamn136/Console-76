#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{
    BallAngle, BallState, BatSection, HorizontalDirection as H, VerticalDirection as V,
};
use ay3_core::game::{BallContact, Contact, GameEvent, GameObservation, ResolvedGameSelection};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::RasterPoint;
use tennis_script::{
    run_soccer, ExpectedState as E, Scenario, ScriptedExpectation, ScriptedInputEvent,
    TestInputAction as A,
};

fn ball(x: u8, y: u16, h: H, v: V) -> BallState {
    let mut ball = BallState::new(
        RasterPosition::new(ChipVariant::Ay38500, x, y).unwrap(),
        h,
        v,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    ball
}

fn scenario(name: &'static str, initial_ball: BallState, clock: u64, states: Vec<E>) -> Scenario {
    let position = NormalisedPaddle::new(0.0).unwrap();
    Scenario {
        name,
        variant: ChipVariant::Ay38500,
        initial_scores: (0, 0),
        initial_ball: Some(initial_ball),
        events: vec![
            ScriptedInputEvent {
                clock: 0,
                action: A::SetLeftPaddle { position },
            },
            ScriptedInputEvent {
                clock: 0,
                action: A::SetRightPaddle { position },
            },
        ],
        expectations: vec![ScriptedExpectation { clock, states }],
        end_clock: clock,
    }
}

fn hit(kind: BallContact, section: BatSection) -> (Contact, GameEvent) {
    let contact = Contact {
        kind,
        bat_section: Some(section),
    };
    let event = match kind {
        BallContact::LeftGoalkeeper | BallContact::RightGoalkeeper => {
            GameEvent::GoalkeeperHit { contact }
        }
        BallContact::LeftForward | BallContact::RightForward => GameEvent::ForwardHit { contact },
        _ => panic!("not a Soccer player"),
    };
    (contact, event)
}

fn player_cases() -> [(&'static str, BallContact, u8, H); 4] {
    [
        (
            "soccer_left_goalkeeper_hit",
            BallContact::LeftGoalkeeper,
            22,
            H::Left,
        ),
        (
            "soccer_right_goalkeeper_hit",
            BallContact::RightGoalkeeper,
            97,
            H::Right,
        ),
        (
            "soccer_left_forward_hit",
            BallContact::LeftForward,
            82,
            H::Right,
        ),
        (
            "soccer_right_forward_hit",
            BallContact::RightForward,
            42,
            H::Left,
        ),
    ]
}

#[test]
fn soccer_named_scripts_replay_on_both_variants() {
    let mut scripts = Vec::new();
    for (name, kind, x, direction) in player_cases() {
        let (contact, event) = hit(kind, BatSection::UpperInner);
        scripts.push(scenario(
            name,
            ball(x, 40, direction, V::Down),
            1,
            vec![
                E::GameSelection(ResolvedGameSelection::Soccer),
                E::HorizontalDirection(if direction == H::Left {
                    H::Right
                } else {
                    H::Left
                }),
                E::VerticalDirection(V::Up),
                E::Contacts(vec![contact]),
                E::GameEvents(vec![event]),
                E::Scores(0, 0),
            ],
        ));
    }
    for (name, kind, y, direction, result) in [
        (
            "soccer_top_reflection",
            BallContact::TopBoundary,
            7,
            V::Up,
            V::Down,
        ),
        (
            "soccer_bottom_reflection",
            BallContact::BottomBoundary,
            105,
            V::Down,
            V::Up,
        ),
    ] {
        let contact = Contact {
            kind,
            bat_section: None,
        };
        scripts.push(scenario(
            name,
            ball(50, y, H::Right, direction),
            40_873,
            vec![
                E::BallPosition(Some(RasterPoint {
                    h_clock: 53,
                    v_line: y,
                })),
                E::VerticalDirection(result),
                E::Contacts(vec![contact]),
                E::GameEvents(vec![GameEvent::BoundaryReflection { contact }]),
                E::Scores(0, 0),
            ],
        ));
    }
    for mut script in scripts {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            script.variant = variant;
            let first = run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
            let second = run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{} {variant:?}", script.name);
            assert_eq!(
                first.trace_sink().game_events(),
                second.trace_sink().game_events()
            );
        }
    }
}

#[test]
fn soccer_goalkeepers_intercept_without_goal_or_end_boundary_contact() {
    for (name, kind, x, direction) in player_cases().into_iter().filter(|(_, kind, _, _)| {
        matches!(
            kind,
            BallContact::LeftGoalkeeper | BallContact::RightGoalkeeper
        )
    }) {
        let (contact, event) = hit(kind, BatSection::UpperInner);
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            let mut script = scenario(
                name,
                ball(x, 40, direction, V::Down),
                1,
                vec![
                    E::Contacts(vec![contact]),
                    E::GameEvents(vec![event]),
                    E::Scores(3, 4),
                    E::HorizontalDirection(match direction {
                        H::Left => H::Right,
                        H::Right => H::Left,
                    }),
                    E::SoccerPhase(ay3_core::game::SoccerPhase::Playing),
                    E::SoccerServeTarget(None),
                ],
            );
            script.variant = variant;
            script.initial_scores = (3, 4);
            let first = run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
            let second = run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{name} {variant:?}");
            assert_eq!(
                first.trace_sink().game_events(),
                second.trace_sink().game_events(),
                "{name} {variant:?}: traces"
            );
        }
    }
}

#[test]
fn soccer_player_edges_use_visible_ball_and_bat_rectangles() {
    for (name, kind, x, direction) in player_cases() {
        for (size, bottom) in [(PinDrive::Low, 49), (PinDrive::High, 63)] {
            for (y, section) in [
                (30, None),
                (31, Some(BatSection::UpperOuter)),
                (bottom - 1, Some(BatSection::LowerOuter)),
                (bottom, None),
            ] {
                let expected = section.map(|section| hit(kind, section));
                let mut script = scenario(
                    name,
                    ball(x, y, direction, V::Down),
                    1,
                    vec![
                        E::Contacts(expected.iter().map(|(contact, _)| *contact).collect()),
                        E::GameEvents(expected.iter().map(|(_, event)| *event).collect()),
                        E::HorizontalDirection(if expected.is_some() {
                            if direction == H::Left {
                                H::Right
                            } else {
                                H::Left
                            }
                        } else {
                            direction
                        }),
                    ],
                );
                script.events.push(ScriptedInputEvent {
                    clock: 0,
                    action: A::DrivePin {
                        pin: DigitalInputPin::BatSize,
                        drive: size,
                    },
                });
                run_soccer(&script).unwrap_or_else(|error| panic!("y={y} size={size:?}: {error}"));
            }
        }
    }
}

#[test]
fn soccer_forwards_intercept_from_both_directions() {
    for (kind, x, direction) in [
        (BallContact::LeftForward, 87, H::Left),
        (BallContact::RightForward, 37, H::Right),
    ] {
        let (contact, event) = hit(kind, BatSection::UpperInner);
        let script = scenario(
            "soccer_forward_return",
            ball(x, 40, direction, V::Down),
            1,
            vec![
                E::Contacts(vec![contact]),
                E::GameEvents(vec![event]),
                E::HorizontalDirection(if direction == H::Left {
                    H::Right
                } else {
                    H::Left
                }),
            ],
        );
        run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
    }
}

#[test]
fn soccer_diagnostics_record_exact_clock_and_report_failure_context() {
    let (contact, event) = hit(BallContact::LeftGoalkeeper, BatSection::UpperInner);
    let mut script = scenario(
        "soccer_diagnostics",
        ball(22, 40, H::Left, V::Down),
        1,
        vec![E::Contacts(vec![contact]), E::GameEvents(vec![event])],
    );
    let chip = run_soccer(&script).unwrap();
    let trace = chip.trace_sink().game_events();
    assert_eq!(trace[0].master_clock, 1);
    assert_eq!(trace[0].game, ResolvedGameSelection::Soccer);
    assert_eq!(trace[0].observation, GameObservation::Contact(contact));
    script.expectations[0].states = vec![E::Contacts(vec![])];
    let error = run_soccer(&script).unwrap_err();
    for text in [
        "soccer_diagnostics",
        "master clock 1",
        "raster H=1 V=0",
        "current game Soccer",
        "game state Some(Soccer",
        "expected",
        "actual",
        "LeftGoalkeeper",
    ] {
        assert!(error.contains(text), "missing {text:?} in {error:?}");
    }
}

#[test]
fn soccer_unconfigured_paddle_and_conflicting_selection_do_not_create_hits() {
    let mut script = scenario(
        "soccer_missing_paddle",
        ball(22, 40, H::Left, V::Down),
        1,
        vec![
            E::HorizontalDirection(H::Left),
            E::Contacts(vec![]),
            E::GameEvents(vec![]),
        ],
    );
    script.events.remove(0);
    run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));

    script.name = "soccer_conflicting_selectors";
    script.events.push(ScriptedInputEvent {
        clock: 0,
        action: A::DrivePin {
            pin: DigitalInputPin::Tennis,
            drive: PinDrive::Low,
        },
    });
    script.expectations[0]
        .states
        .push(E::BallPosition(Some(RasterPoint {
            h_clock: 22,
            v_line: 40,
        })));
    script.expectations[0]
        .states
        .push(E::GameSelection(ResolvedGameSelection::Invalid { mask: 3 }));
    run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
}

#[test]
fn soccer_goalkeepers_do_not_rebound_balls_leaving_the_goal() {
    for (x, direction) in [(17, H::Right), (102, H::Left)] {
        let script = scenario(
            "soccer_goalkeeper_rear",
            ball(x, 40, direction, V::Down),
            1,
            vec![
                E::HorizontalDirection(direction),
                E::Contacts(vec![]),
                E::GameEvents(vec![]),
            ],
        );
        run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
    }
}

#[test]
fn soccer_physical_inputs_move_players_and_control_rebound_angles() {
    let (contact, event) = hit(BallContact::LeftGoalkeeper, BatSection::UpperOuter);
    for (y, expected_contact) in [(31, false), (71, true)] {
        let mut script = scenario(
            "soccer_paddle_movement",
            ball(22, y, H::Left, V::Down),
            1,
            vec![
                E::Contacts(if expected_contact {
                    vec![contact]
                } else {
                    vec![]
                }),
                E::GameEvents(if expected_contact {
                    vec![event]
                } else {
                    vec![]
                }),
                E::HorizontalDirection(if expected_contact { H::Right } else { H::Left }),
                E::Angle(if expected_contact {
                    BallAngle::Degrees40
                } else {
                    BallAngle::Degrees20
                }),
            ],
        );
        script.events.push(ScriptedInputEvent {
            clock: 0,
            action: A::SetLeftPaddle {
                position: NormalisedPaddle::new(1.0).unwrap(),
            },
        });
        script.events.push(ScriptedInputEvent {
            clock: 0,
            action: A::DrivePin {
                pin: DigitalInputPin::BallAngles,
                drive: PinDrive::Low,
            },
        });
        run_soccer(&script).unwrap_or_else(|error| panic!("{error}"));
    }
}
