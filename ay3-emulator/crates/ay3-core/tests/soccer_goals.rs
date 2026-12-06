#[allow(dead_code)]
#[path = "support/tennis_script.rs"]
mod tennis_script;

use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{
    BallAngle, BallState, HorizontalDirection as H, VerticalDirection as V,
};
use ay3_core::game::{BallContact, Contact, GameEvent, GameObservation, SoccerPhase as Phase};
use ay3_core::pins::{DigitalInputPin as Pin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::{RasterPoint, BALL_SIZE};
use ay3_core::video::player::PlayerSide as Side;
use ay3_core::video::score::ScoreValue;
use tennis_script::{
    run_soccer, ExpectedState as E, Scenario, ScriptedExpectation as Expect,
    ScriptedInputEvent as Event, TestInputAction as A, VideoSignal,
};

const VARIANT: ChipVariant = ChipVariant::Ay38500;

fn ball(side: Side, y: u16) -> BallState {
    let (x, direction) = match side {
        Side::Left => (12, H::Left),
        Side::Right => (107, H::Right),
    };
    let mut ball = BallState::new(
        RasterPosition::new(VARIANT, x, y).unwrap(),
        direction,
        V::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    ball
}

fn event(clock: u64, action: A) -> Event {
    Event { clock, action }
}

fn expect(clock: u64, states: Vec<E>) -> Expect {
    Expect { clock, states }
}

fn script(
    name: &'static str,
    initial_ball: BallState,
    scores: (u8, u8),
    events: Vec<Event>,
    expectations: Vec<Expect>,
) -> Scenario {
    let end_clock = events
        .last()
        .map_or(0, |event| event.clock)
        .max(expectations.last().map_or(0, |expect| expect.clock));
    Scenario {
        name,
        variant: VARIANT,
        initial_scores: scores,
        initial_ball: Some(initial_ball),
        events,
        expectations,
        end_clock,
    }
}

fn goal_states(goal: Side, score: u8) -> Vec<E> {
    let (kind, scorer, scores) = match goal {
        Side::Left => (BallContact::LeftGoal, Side::Right, (0, score)),
        Side::Right => (BallContact::RightGoal, Side::Left, (score, 0)),
    };
    vec![
        E::Contacts(vec![Contact {
            kind,
            bat_section: None,
        }]),
        E::GameEvents(vec![
            GameEvent::Goal { goal: kind, scorer },
            GameEvent::Score {
                scorer,
                score: ScoreValue::try_from(score).unwrap(),
            },
        ]),
        E::Scores(scores.0, scores.1),
        E::SoccerPhase(if score == 15 {
            Phase::GameOver
        } else {
            Phase::GoalScored
        }),
        E::SoccerServeTarget(if score == 15 { None } else { Some(goal) }),
    ]
}

fn goal_scenarios() -> Vec<Scenario> {
    let mut automatic = goal_states(Side::Left, 1);
    automatic.push(E::Video(VideoSignal::ScoreField, Some(false)));
    let goal_right = goal_states(Side::Right, 1);
    let served_left = vec![
        E::SoccerPhase(Phase::Playing),
        E::SoccerServeTarget(None),
        E::ServePending(false),
        E::BallPosition(Some(RasterPoint {
            h_clock: 59,
            v_line: 56,
        })),
        E::HorizontalDirection(H::Left),
        E::GameEvents(vec![GameEvent::ServeStarted { target: Side::Left }]),
        E::Contacts(vec![]),
    ];
    vec![
        script(
            "soccer_left_goal",
            ball(Side::Left, 40),
            (0, 0),
            vec![],
            vec![
                expect(1, automatic),
                expect(
                    33,
                    vec![
                        E::Scores(0, 1),
                        E::SoccerPhase(Phase::WaitingForServe),
                        E::Video(VideoSignal::ScoreField, Some(true)),
                    ],
                ),
            ],
        ),
        script(
            "soccer_right_goal",
            ball(Side::Right, 40),
            (0, 0),
            vec![],
            vec![expect(1, {
                let mut states = goal_right.clone();
                states.push(E::Video(VideoSignal::ScoreField, Some(true)));
                states
            })],
        ),
        script(
            "soccer_goal_upper_edge",
            ball(Side::Left, 30),
            (0, 0),
            vec![],
            vec![expect(1, goal_states(Side::Left, 1))],
        ),
        script(
            "soccer_goal_lower_edge",
            ball(Side::Right, 75),
            (0, 0),
            vec![],
            vec![expect(1, goal_states(Side::Right, 1))],
        ),
        script(
            "soccer_non_goal_end_contact",
            ball(Side::Left, 29),
            (0, 0),
            vec![],
            vec![
                expect(
                    1,
                    vec![
                        E::Contacts(vec![Contact {
                            kind: BallContact::LeftEndBoundary,
                            bat_section: None,
                        }]),
                        E::GameEvents(vec![GameEvent::BoundaryReflection {
                            contact: Contact {
                                kind: BallContact::LeftEndBoundary,
                                bat_section: None,
                            },
                        }]),
                        E::Scores(0, 0),
                        E::SoccerPhase(Phase::Playing),
                        E::SoccerServeTarget(None),
                        E::ServePending(false),
                        E::BallPosition(Some(RasterPoint {
                            h_clock: 11,
                            v_line: 29,
                        })),
                        E::HorizontalDirection(H::Right),
                        E::VerticalDirection(V::Down),
                    ],
                ),
                expect(
                    20_437,
                    vec![
                        E::Contacts(vec![]),
                        E::GameEvents(vec![]),
                        E::Scores(0, 0),
                        E::SoccerPhase(Phase::Playing),
                        E::BallPosition(Some(RasterPoint {
                            h_clock: 12,
                            v_line: 29,
                        })),
                        E::HorizontalDirection(H::Right),
                    ],
                ),
            ],
        ),
        script(
            "soccer_correct_score_recipient",
            ball(Side::Right, 40),
            (4, 7),
            vec![],
            vec![expect(
                1,
                vec![
                    E::Scores(5, 7),
                    E::GameEvents(vec![
                        GameEvent::Goal {
                            goal: BallContact::RightGoal,
                            scorer: Side::Left,
                        },
                        GameEvent::Score {
                            scorer: Side::Left,
                            score: ScoreValue::try_from(5).unwrap(),
                        },
                    ]),
                ],
            )],
        ),
        script(
            "soccer_automatic_serve",
            ball(Side::Left, 40),
            (0, 0),
            vec![event(
                0,
                A::DrivePin {
                    pin: Pin::ManualServe,
                    drive: PinDrive::Low,
                },
            )],
            vec![
                expect(1, goal_states(Side::Left, 1)),
                expect(2, served_left.clone()),
            ],
        ),
        script(
            "soccer_manual_serve",
            ball(Side::Left, 40),
            (0, 0),
            vec![
                event(0, A::AssertServe),
                event(2, A::AssertServe),
                event(3, A::ReleaseServe),
                event(4, A::AssertServe),
            ],
            vec![
                expect(1, goal_states(Side::Left, 1)),
                expect(
                    2,
                    vec![
                        E::SoccerPhase(Phase::WaitingForServe),
                        E::ServePending(false),
                        E::GameEvents(vec![]),
                    ],
                ),
                expect(4, vec![E::ServePending(true), E::Scores(0, 1)]),
                expect(5, served_left),
            ],
        ),
        script(
            "soccer_score_to_15",
            ball(Side::Left, 40),
            (0, 14),
            vec![],
            vec![expect(1, goal_states(Side::Left, 15))],
        ),
        script(
            "soccer_game_over",
            ball(Side::Right, 40),
            (15, 4),
            vec![
                event(
                    0,
                    A::DrivePin {
                        pin: Pin::ManualServe,
                        drive: PinDrive::Low,
                    },
                ),
                event(0, A::AssertServe),
            ],
            vec![expect(
                1,
                vec![
                    E::Scores(15, 4),
                    E::SoccerPhase(Phase::GameOver),
                    E::SoccerServeTarget(None),
                    E::ServePending(false),
                    E::Contacts(vec![]),
                    E::GameEvents(vec![]),
                ],
            )],
        ),
        script(
            "soccer_reset",
            ball(Side::Right, 40),
            (15, 4),
            vec![
                event(1, A::AssertReset),
                event(1, A::ReleaseReset),
                event(2, A::AssertServe),
            ],
            vec![
                expect(
                    1,
                    vec![
                        E::Scores(0, 0),
                        E::SoccerPhase(Phase::WaitingForServe),
                        E::SoccerServeTarget(Some(Side::Right)),
                        E::BallPosition(None),
                        E::Video(VideoSignal::Ball, Some(false)),
                    ],
                ),
                expect(2, vec![E::ServePending(true)]),
                expect(
                    3,
                    vec![
                        E::SoccerPhase(Phase::Playing),
                        E::HorizontalDirection(H::Right),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: Side::Right,
                        }]),
                    ],
                ),
            ],
        ),
    ]
}

#[test]
fn soccer_goal_scripts_replay_on_both_variants() {
    let scenarios = goal_scenarios();
    assert_eq!(scenarios.len(), 11);
    for mut scenario in scenarios {
        for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
            scenario.variant = variant;
            let first = run_soccer(&scenario).unwrap_or_else(|error| panic!("{error}"));
            let second = run_soccer(&scenario).unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(first, second, "{} {variant:?}", scenario.name);
            assert_eq!(
                first.trace_sink().game_events(),
                second.trace_sink().game_events()
            );
        }
    }
}

#[test]
fn soccer_opening_and_post_edges_are_distinct_on_both_ends() {
    for side in [Side::Left, Side::Right] {
        for (y, is_goal) in [
            (25, false),
            (29, false),
            (30, true),
            (75, true),
            (76, false),
            (80, false),
        ] {
            let states = if is_goal {
                goal_states(side, 1)
            } else {
                let contact = Contact {
                    kind: match side {
                        Side::Left => BallContact::LeftEndBoundary,
                        Side::Right => BallContact::RightEndBoundary,
                    },
                    bat_section: None,
                };
                vec![
                    E::Contacts(vec![contact]),
                    E::GameEvents(vec![GameEvent::BoundaryReflection { contact }]),
                    E::Scores(0, 0),
                    E::SoccerPhase(Phase::Playing),
                    E::HorizontalDirection(match side {
                        Side::Left => H::Right,
                        Side::Right => H::Left,
                    }),
                ]
            };
            let scenario = script(
                "soccer_post_edge",
                ball(side, y),
                (0, 0),
                vec![],
                vec![expect(1, states)],
            );
            run_soccer(&scenario).unwrap_or_else(|error| panic!("side={side:?} y={y}: {error}"));
        }
    }
}

#[test]
fn soccer_post_reflection_and_goal_opening_edges_replay_deterministically() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let geometry = tennis_script::fixture_soccer(variant).unwrap();
        for side in [Side::Left, Side::Right] {
            let goal = geometry.goal(side);
            let opening = goal.opening;
            let x = match side {
                Side::Left => {
                    u8::try_from(u16::from(goal.upper_post.left) + goal.upper_post.width_clocks + 1)
                        .unwrap()
                }
                Side::Right => {
                    u8::try_from(u16::from(goal.upper_post.left) - BALL_SIZE.width_clocks - 1)
                        .unwrap()
                }
            };
            let direction = match side {
                Side::Left => H::Left,
                Side::Right => H::Right,
            };
            for (y, is_goal) in [
                (opening.top - 1, false),
                (opening.top, true),
                (opening.bottom - BALL_SIZE.height_lines, true),
                (opening.bottom - BALL_SIZE.height_lines + 1, false),
            ] {
                let mut initial_ball = BallState::new(
                    RasterPosition::new(variant, x, y).unwrap(),
                    direction,
                    V::Down,
                    BallAngle::Degrees20,
                );
                initial_ball.set_movement_counter(20_435).unwrap();
                let states = if is_goal {
                    goal_states(side, 1)
                } else {
                    let contact = Contact {
                        kind: match side {
                            Side::Left => BallContact::LeftEndBoundary,
                            Side::Right => BallContact::RightEndBoundary,
                        },
                        bat_section: None,
                    };
                    vec![
                        E::Contacts(vec![contact]),
                        E::GameEvents(vec![GameEvent::BoundaryReflection { contact }]),
                        E::Scores(3, 4),
                        E::SoccerPhase(Phase::Playing),
                        E::SoccerServeTarget(None),
                        E::ServePending(false),
                        E::HorizontalDirection(match side {
                            Side::Left => H::Right,
                            Side::Right => H::Left,
                        }),
                        E::VerticalDirection(V::Down),
                    ]
                };
                let mut expectations = vec![expect(1, states)];
                if !is_goal {
                    expectations.push(expect(
                        20_437,
                        vec![
                            E::Contacts(vec![]),
                            E::GameEvents(vec![]),
                            E::Scores(3, 4),
                            E::SoccerPhase(Phase::Playing),
                            E::SoccerServeTarget(None),
                            E::ServePending(false),
                            E::BallPosition(Some(RasterPoint {
                                h_clock: x,
                                v_line: y,
                            })),
                        ],
                    ));
                }
                let mut scenario = script(
                    "soccer_boundary_aperture_replay",
                    initial_ball,
                    if is_goal { (0, 0) } else { (3, 4) },
                    vec![],
                    expectations,
                );
                scenario.variant = variant;
                let first =
                    run_soccer(&scenario).unwrap_or_else(|error| panic!("{side:?} y={y}: {error}"));
                let second =
                    run_soccer(&scenario).unwrap_or_else(|error| panic!("{side:?} y={y}: {error}"));
                assert_eq!(first, second, "{variant:?} {side:?} y={y}: state");
                assert_eq!(
                    first.trace_sink().game_events(),
                    second.trace_sink().game_events(),
                    "{variant:?} {side:?} y={y}: trace"
                );
                assert_eq!(first.video_sample(), second.video_sample());
            }
        }
    }
}

#[test]
fn soccer_scores_all_the_way_to_fifteen_without_video_driving_goals() {
    let mut chip = Ay38500::new(VARIANT);
    chip.drive(Pin::Soccer, PinDrive::Low);
    chip.set_provisional_soccer_geometry(tennis_script::fixture_soccer(VARIANT).unwrap())
        .unwrap();
    for score in 1..=15 {
        chip.set_soccer_ball_state(ball(Side::Left, 40)).unwrap();
        chip.clock();
        assert_eq!(chip.soccer_state().score(Side::Right).get(), score);
        assert_eq!(
            chip.soccer_state().phase(),
            if score == 15 {
                Phase::GameOver
            } else {
                Phase::GoalScored
            }
        );
        assert!(chip
            .game_observations()
            .contains(&GameObservation::Event(GameEvent::Score {
                scorer: Side::Right,
                score: ScoreValue::try_from(score).unwrap(),
            })));
    }
    chip.set_soccer_ball_state(ball(Side::Left, 40)).unwrap();
    chip.clock();
    assert_eq!(chip.soccer_state().score(Side::Right).get(), 15);
    assert!(chip.game_observations().is_empty());
}

#[test]
fn soccer_goal_scoring_works_without_a_score_generator_and_syncs_one_later() {
    let mut chip = Ay38500::new(VARIANT);
    chip.drive(Pin::Soccer, PinDrive::Low);
    chip.set_provisional_soccer_geometry(tennis_script::fixture_soccer(VARIANT).unwrap())
        .unwrap();
    chip.set_soccer_ball_state(ball(Side::Left, 40)).unwrap();
    chip.clock();
    assert_eq!(chip.soccer_state().score(Side::Right).get(), 1);
    let mut chip = chip.with_provisional_score(tennis_script::fixture_score());
    chip.run_clocks(32);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.drive(Pin::Reset, PinDrive::Low);
    assert_eq!(chip.soccer_state().score(Side::Right).get(), 0);
    assert_eq!(chip.video_sample().score_field, Some(false));
}

#[test]
fn soccer_goal_is_traced_in_contact_goal_score_order() {
    let scenario = script(
        "soccer_trace_goal",
        ball(Side::Right, 40),
        (0, 0),
        vec![],
        vec![expect(1, goal_states(Side::Right, 1))],
    );
    let chip = run_soccer(&scenario).unwrap();
    let events = chip.trace_sink().game_events();
    let contact = Contact {
        kind: BallContact::RightGoal,
        bat_section: None,
    };
    assert_eq!(
        events
            .iter()
            .map(|event| event.observation)
            .collect::<Vec<_>>(),
        vec![
            GameObservation::Contact(contact),
            GameObservation::Event(GameEvent::Goal {
                goal: BallContact::RightGoal,
                scorer: Side::Left
            }),
            GameObservation::Event(GameEvent::Score {
                scorer: Side::Left,
                score: ScoreValue::try_from(1).unwrap()
            }),
        ]
    );
    assert!(events.iter().all(|event| event.master_clock == 1));
}

#[test]
fn soccer_left_score_also_ends_game_at_fifteen() {
    let scenario = script(
        "soccer_left_score_to_15",
        ball(Side::Right, 40),
        (14, 0),
        vec![],
        vec![expect(1, goal_states(Side::Right, 15))],
    );
    run_soccer(&scenario).unwrap_or_else(|error| panic!("{error}"));
}
