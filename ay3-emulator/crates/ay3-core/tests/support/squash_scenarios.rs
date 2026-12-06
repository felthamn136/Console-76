//! Reusable Squash scripts using provisional fixture geometry.

use super::tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{
    BallAngle as Angle, BallState, BatSection, HorizontalDirection as H, VerticalDirection as V,
};
use ay3_core::game::{
    BallContact, Contact, EnabledPlayer as Player, GameEvent, ResolvedGameSelection,
    SquashPhase as Phase,
};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin as Pin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::RasterPoint;
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::ScoreValue;
use tennis_script::{
    ExpectedState as E, Scenario, ScriptedExpectation, ScriptedInputEvent, TestInputAction as A,
    VideoSignal,
};

const VARIANT: ChipVariant = ChipVariant::Ay38500;

fn ball(x: u8, y: u16, h: H, v: V, angle: Angle) -> BallState {
    let mut ball = BallState::new(RasterPosition::new(VARIANT, x, y).unwrap(), h, v, angle);
    ball.set_movement_counter(20_435).unwrap();
    ball
}

fn event(clock: u64, action: A) -> ScriptedInputEvent {
    ScriptedInputEvent { clock, action }
}

fn expect(clock: u64, states: Vec<E>) -> ScriptedExpectation {
    ScriptedExpectation { clock, states }
}

fn scenario(
    name: &'static str,
    scores: (u8, u8),
    ball: Option<BallState>,
    events: Vec<ScriptedInputEvent>,
    expectations: Vec<ScriptedExpectation>,
) -> Scenario {
    let end_clock = events.last().map_or(0, |event| event.clock).max(
        expectations
            .last()
            .map_or(0, |expectation| expectation.clock),
    );
    Scenario {
        name,
        variant: VARIANT,
        initial_scores: scores,
        initial_ball: ball,
        events,
        expectations,
        end_clock,
    }
}

fn contact(kind: BallContact, section: Option<BatSection>) -> Contact {
    Contact {
        kind,
        bat_section: section,
    }
}

fn drive(pin: Pin, drive: PinDrive) -> A {
    A::DrivePin { pin, drive }
}

fn scores(left: u8, right: u8) -> E {
    E::Scores(left, right)
}

pub(crate) fn scenarios() -> Vec<Scenario> {
    let right_hit = contact(BallContact::RightBat, Some(BatSection::UpperInner));
    let left_wrong = contact(BallContact::LeftBat, Some(BatSection::UpperInner));
    let first = || ball(97, 40, H::Right, V::Down, Angle::Degrees20);
    let fast_and_left = |position| {
        vec![
            event(0, drive(Pin::BallSpeed, PinDrive::Low)),
            event(
                0,
                A::SetLeftPaddle {
                    position: NormalisedPaddle::new(position).unwrap(),
                },
            ),
        ]
    };
    let mut scripts = vec![
        scenario(
            "squash_initial_player",
            (0, 0),
            None,
            vec![],
            vec![expect(
                0,
                vec![
                    E::GameSelection(ResolvedGameSelection::Squash),
                    E::EnabledPlayer(Some(Player::Right)),
                    E::SquashPhase(Phase::Reset),
                    E::InputLevel(Pin::Squash, ay3_core::pins::PinLevel::Low),
                ],
            )],
        ),
        scenario(
            "squash_first_valid_hit",
            (0, 0),
            Some(first()),
            vec![],
            vec![expect(
                1,
                vec![
                    E::EnabledPlayer(Some(Player::Left)),
                    E::HorizontalDirection(H::Left),
                    E::Contacts(vec![right_hit]),
                    E::GameEvents(vec![
                        GameEvent::BatHit { contact: right_hit },
                        GameEvent::PlayerEnabled {
                            player: Player::Left,
                        },
                    ]),
                    scores(0, 0),
                ],
            )],
        ),
        scenario(
            "squash_second_valid_hit",
            (0, 0),
            Some(first()),
            fast_and_left(0.0),
            vec![
                expect(1, vec![E::EnabledPlayer(Some(Player::Left))]),
                expect(
                    194_143,
                    vec![
                        E::EnabledPlayer(Some(Player::Right)),
                        E::HorizontalDirection(H::Left),
                        E::Contacts(vec![contact(
                            BallContact::LeftBat,
                            Some(BatSection::LowerOuter),
                        )]),
                        E::GameEvents(vec![
                            GameEvent::BatHit {
                                contact: contact(
                                    BallContact::LeftBat,
                                    Some(BatSection::LowerOuter),
                                ),
                            },
                            GameEvent::PlayerEnabled {
                                player: Player::Right,
                            },
                        ]),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_wrong_player_contact",
            (0, 0),
            Some(ball(92, 40, H::Right, V::Down, Angle::Degrees20)),
            vec![event(0, drive(Pin::BallSpeed, PinDrive::Low))],
            vec![
                expect(
                    1,
                    vec![
                        E::EnabledPlayer(Some(Player::Right)),
                        E::HorizontalDirection(H::Right),
                        E::Contacts(vec![left_wrong]),
                        E::GameEvents(vec![GameEvent::BatContactIgnored {
                            contact: left_wrong,
                            enabled_player: Some(Player::Right),
                        }]),
                    ],
                ),
                expect(
                    51_091,
                    vec![
                        E::EnabledPlayer(Some(Player::Left)),
                        E::Contacts(vec![right_hit]),
                        E::GameEvents(vec![
                            GameEvent::BatHit { contact: right_hit },
                            GameEvent::PlayerEnabled {
                                player: Player::Left,
                            },
                        ]),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_turn_alternation",
            (0, 0),
            Some(first()),
            fast_and_left(0.0),
            vec![
                expect(1, vec![E::EnabledPlayer(Some(Player::Left))]),
                expect(194_143, vec![E::EnabledPlayer(Some(Player::Right))]),
                expect(
                    388_285,
                    vec![
                        E::EnabledPlayer(Some(Player::Left)),
                        E::HorizontalDirection(H::Left),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_wall_reflection",
            (0, 0),
            Some(ball(87, 40, H::Left, V::Down, Angle::Degrees20)),
            vec![],
            vec![expect(
                1,
                vec![
                    E::HorizontalDirection(H::Right),
                    E::Contacts(vec![contact(BallContact::LeftWall, None)]),
                    E::GameEvents(vec![GameEvent::WallReflection {
                        contact: contact(BallContact::LeftWall, None),
                    }]),
                ],
            )],
        ),
        scenario(
            "squash_miss",
            (0, 0),
            Some(ball(97, 20, H::Right, V::Down, Angle::Degrees20)),
            vec![],
            vec![expect(
                1,
                vec![
                    scores(1, 0),
                    E::EnabledPlayer(Some(Player::Right)),
                    E::SquashPhase(Phase::PointScored),
                    E::Contacts(vec![]),
                    E::GameEvents(vec![GameEvent::Score {
                        scorer: PlayerSide::Left,
                        score: ScoreValue::try_from(1).unwrap(),
                    }]),
                ],
            )],
        ),
        scenario(
            "squash_score",
            (0, 0),
            Some(first()),
            fast_and_left(1.0),
            vec![
                expect(1, vec![E::EnabledPlayer(Some(Player::Left))]),
                expect(
                    194_143,
                    vec![
                        E::SquashPhase(Phase::PointScored),
                        E::EnabledPlayer(Some(Player::Left)),
                        scores(0, 1),
                        E::GameEvents(vec![GameEvent::Score {
                            scorer: PlayerSide::Right,
                            score: ScoreValue::try_from(1).unwrap(),
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_automatic_serve",
            (0, 0),
            None,
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(0, A::AssertReset),
            ],
            vec![expect(
                1,
                vec![
                    E::SquashPhase(Phase::Playing),
                    E::EnabledPlayer(Some(Player::Right)),
                    E::BallPosition(Some(RasterPoint {
                        h_clock: 89,
                        v_line: 56,
                    })),
                    E::GameEvents(vec![GameEvent::ServeStarted {
                        target: PlayerSide::Right,
                    }]),
                ],
            )],
        ),
        scenario(
            "squash_manual_serve",
            (0, 0),
            None,
            vec![event(0, A::AssertReset), event(0, A::AssertServe)],
            vec![
                expect(0, vec![E::ServePending(true)]),
                expect(
                    1,
                    vec![
                        E::ServePending(false),
                        E::SquashPhase(Phase::Playing),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_game_end_provisional",
            (14, 0),
            Some(ball(97, 20, H::Right, V::Down, Angle::Degrees20)),
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(2, A::AssertReset),
            ],
            vec![
                expect(1, vec![scores(15, 0), E::SquashPhase(Phase::GameOver)]),
                expect(
                    2,
                    vec![
                        scores(0, 0),
                        E::SquashPhase(Phase::WaitingForServe),
                        E::EnabledPlayer(Some(Player::Right)),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_game_over_no_hits",
            (15, 0),
            Some(first()),
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(0, A::AssertServe),
            ],
            vec![
                expect(
                    1,
                    vec![
                        E::SquashPhase(Phase::GameOver),
                        scores(15, 0),
                        E::EnabledPlayer(Some(Player::Right)),
                        E::HorizontalDirection(H::Right),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![]),
                        E::ServePending(false),
                    ],
                ),
                expect(20_437, vec![scores(15, 0), E::GameEvents(vec![])]),
            ],
        ),
        scenario(
            "squash_selection_pause",
            (0, 0),
            Some(first()),
            vec![
                event(0, A::SelectGame(tennis_script::ScriptGame::Soccer)),
                event(2, A::SelectGame(tennis_script::ScriptGame::Squash)),
            ],
            vec![
                expect(
                    2,
                    vec![
                        E::EnabledPlayer(Some(Player::Right)),
                        E::MovementCounter(20_435),
                    ],
                ),
                expect(
                    3,
                    vec![
                        E::EnabledPlayer(Some(Player::Left)),
                        E::Contacts(vec![right_hit]),
                    ],
                ),
            ],
        ),
        scenario(
            "squash_bats_remain_visible",
            (0, 0),
            Some(first()),
            vec![],
            vec![
                expect(1, vec![E::EnabledPlayer(Some(Player::Left))]),
                expect(4_575, vec![E::Video(VideoSignal::LeftPlayer, Some(true))]),
                expect(4_580, vec![E::Video(VideoSignal::RightPlayer, Some(true))]),
            ],
        ),
    ];
    for (name, y, incoming, outgoing, kind) in [
        (
            "squash_top_reflection",
            8,
            V::Up,
            V::Down,
            BallContact::TopBoundary,
        ),
        (
            "squash_bottom_reflection",
            104,
            V::Down,
            V::Up,
            BallContact::BottomBoundary,
        ),
    ] {
        let boundary = contact(kind, None);
        scripts.push(scenario(
            name,
            (0, 0),
            Some(ball(88, y, H::Right, incoming, Angle::Degrees40)),
            vec![],
            vec![expect(
                20_437,
                vec![
                    E::VerticalDirection(outgoing),
                    E::Contacts(vec![boundary]),
                    E::GameEvents(vec![GameEvent::BoundaryReflection { contact: boundary }]),
                ],
            )],
        ));
    }
    scripts
}
