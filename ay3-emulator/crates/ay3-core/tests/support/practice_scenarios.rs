//! Reusable Practice scripts using provisional fixture geometry.

use super::tennis_script;

use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{
    BallAngle as Angle, BallState, BatSection, HorizontalDirection as H, VerticalDirection as V,
};
use ay3_core::game::{BallContact, Contact, GameEvent, PracticePhase as Phase};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin as Pin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::ScoreValue;
use tennis_script::{
    ExpectedState as E, Scenario, ScriptedExpectation, ScriptedInputEvent, TestInputAction as A,
    VideoSignal,
};

const VARIANT: ChipVariant = ChipVariant::Ay38500;

fn point(h_clock: u8, v_line: u16) -> RasterPoint {
    RasterPoint { h_clock, v_line }
}

fn ball(x: u8, y: u16, h: H, v: V, angle: Angle, counter: u64) -> BallState {
    let mut ball = BallState::new(RasterPosition::new(VARIANT, x, y).unwrap(), h, v, angle);
    ball.set_movement_counter(counter).unwrap();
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
    score: u8,
    initial_ball: Option<BallState>,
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
        initial_scores: (score, 0),
        initial_ball,
        events,
        expectations,
        end_clock,
    }
}

fn bat(top: u16, height_lines: u16) -> RasterRect {
    RasterRect {
        left: 100,
        top,
        width_clocks: 1,
        height_lines,
    }
}

fn drive(pin: Pin, drive: PinDrive) -> A {
    A::DrivePin { pin, drive }
}

pub(crate) fn scenarios() -> Vec<Scenario> {
    let wall = Contact {
        kind: BallContact::LeftWall,
        bat_section: None,
    };
    let hit = Contact {
        kind: BallContact::RightBat,
        bat_section: Some(BatSection::UpperInner),
    };
    let miss = || ball(97, 20, H::Right, V::Down, Angle::Degrees20, 20_435);
    let mut scripts = vec![
        scenario(
            "practice_reset",
            4,
            Some(ball(50, 50, H::Right, V::Down, Angle::Degrees20, 0)),
            vec![event(0, A::AssertReset), event(1, A::ReleaseReset)],
            vec![
                expect(
                    0,
                    vec![
                        E::Scores(0, 0),
                        E::PracticePhase(Phase::WaitingForServe),
                        E::BallPosition(None),
                        E::BatBounds(PlayerSide::Right, bat(35, 28)),
                        E::Video(VideoSignal::Ball, Some(false)),
                    ],
                ),
                expect(1, vec![E::PracticePhase(Phase::WaitingForServe)]),
            ],
        ),
        scenario(
            "practice_basic_serve",
            0,
            None,
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(0, A::AssertReset),
            ],
            vec![
                expect(
                    1,
                    vec![
                        E::PracticePhase(Phase::Playing),
                        E::BallPosition(Some(point(54, 56))),
                        E::HorizontalDirection(H::Right),
                        E::MovementCounter(0),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
                expect(2, vec![E::MovementCounter(1), E::GameEvents(vec![])]),
            ],
        ),
        scenario(
            "practice_wall_reflection",
            0,
            Some(ball(12, 40, H::Left, V::Down, Angle::Degrees20, 20_435)),
            vec![],
            vec![expect(
                1,
                vec![
                    E::BallPosition(Some(point(11, 40))),
                    E::HorizontalDirection(H::Right),
                    E::Contacts(vec![wall]),
                    E::GameEvents(vec![GameEvent::WallReflection { contact: wall }]),
                ],
            )],
        ),
        scenario(
            "practice_bat_hit",
            0,
            Some(ball(97, 40, H::Right, V::Down, Angle::Degrees20, 20_435)),
            vec![],
            vec![expect(
                1,
                vec![
                    E::BallPosition(Some(point(98, 40))),
                    E::HorizontalDirection(H::Left),
                    E::VerticalDirection(V::Up),
                    E::Contacts(vec![hit]),
                    E::GameEvents(vec![GameEvent::BatHit { contact: hit }]),
                    E::Scores(0, 0),
                    E::PracticePhase(Phase::Playing),
                ],
            )],
        ),
        scenario(
            "practice_miss",
            0,
            Some(miss()),
            vec![],
            vec![
                expect(
                    1,
                    vec![
                        E::BallPosition(Some(point(98, 20))),
                        E::PracticePhase(Phase::PointScored),
                        E::Scores(1, 0),
                        E::Video(VideoSignal::ScoreField, Some(true)),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![GameEvent::Score {
                            scorer: PlayerSide::Left,
                            score: ScoreValue::try_from(1).unwrap(),
                        }]),
                    ],
                ),
                expect(
                    2,
                    vec![
                        E::PracticePhase(Phase::WaitingForServe),
                        E::BallPosition(Some(point(98, 20))),
                        E::GameEvents(vec![]),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_small_bat",
            0,
            Some(ball(97, 50, H::Right, V::Down, Angle::Degrees20, 20_435)),
            vec![event(0, drive(Pin::BatSize, PinDrive::Low))],
            vec![
                expect(0, vec![E::BatBounds(PlayerSide::Right, bat(35, 14))]),
                expect(
                    1,
                    vec![
                        E::Scores(1, 0),
                        E::Contacts(vec![]),
                        E::PracticePhase(Phase::PointScored),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_large_bat",
            0,
            Some(ball(97, 50, H::Right, V::Down, Angle::Degrees20, 20_435)),
            vec![
                event(0, drive(Pin::BatSize, PinDrive::Low)),
                event(0, drive(Pin::BatSize, PinDrive::Open)),
            ],
            vec![
                expect(0, vec![E::BatBounds(PlayerSide::Right, bat(35, 28))]),
                expect(
                    1,
                    vec![
                        E::Scores(0, 0),
                        E::HorizontalDirection(H::Left),
                        E::Contacts(vec![Contact {
                            kind: BallContact::RightBat,
                            bat_section: Some(BatSection::LowerInner),
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_slow_ball",
            0,
            Some(ball(50, 50, H::Right, V::Down, Angle::Degrees20, 20_434)),
            vec![],
            vec![
                expect(
                    1,
                    vec![
                        E::BallPosition(Some(point(50, 50))),
                        E::MovementCounter(20_435),
                    ],
                ),
                expect(
                    2,
                    vec![E::BallPosition(Some(point(51, 50))), E::MovementCounter(0)],
                ),
            ],
        ),
        scenario(
            "practice_fast_ball",
            0,
            Some(ball(50, 50, H::Right, V::Down, Angle::Degrees20, 20_434)),
            vec![event(0, drive(Pin::BallSpeed, PinDrive::Low))],
            vec![expect(
                1,
                vec![E::BallPosition(Some(point(51, 50))), E::MovementCounter(0)],
            )],
        ),
        scenario(
            "practice_manual_serve",
            0,
            Some(miss()),
            vec![
                event(0, A::AssertServe),
                event(2, A::ReleaseServe),
                event(2, A::AssertServe),
            ],
            vec![
                expect(
                    1,
                    vec![E::Scores(1, 0), E::PracticePhase(Phase::PointScored)],
                ),
                expect(
                    2,
                    vec![
                        E::PracticePhase(Phase::WaitingForServe),
                        E::ServePending(true),
                    ],
                ),
                expect(
                    3,
                    vec![
                        E::PracticePhase(Phase::Playing),
                        E::ServePending(false),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_automatic_serve_after_miss",
            0,
            Some(miss()),
            vec![event(0, drive(Pin::ManualServe, PinDrive::Low))],
            vec![
                expect(
                    1,
                    vec![E::Scores(1, 0), E::PracticePhase(Phase::PointScored)],
                ),
                expect(
                    2,
                    vec![
                        E::PracticePhase(Phase::Playing),
                        E::BallPosition(Some(point(54, 56))),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_game_end_provisional",
            14,
            Some(miss()),
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(2, A::AssertServe),
                event(3, A::AssertReset),
            ],
            vec![
                expect(
                    1,
                    vec![
                        E::Scores(15, 0),
                        E::PracticePhase(Phase::GameOver),
                        E::GameEvents(vec![GameEvent::Score {
                            scorer: PlayerSide::Left,
                            score: ScoreValue::try_from(15).unwrap(),
                        }]),
                    ],
                ),
                expect(
                    2,
                    vec![E::PracticePhase(Phase::GameOver), E::ServePending(false)],
                ),
                expect(
                    3,
                    vec![E::Scores(0, 0), E::PracticePhase(Phase::WaitingForServe)],
                ),
                expect(4, vec![E::PracticePhase(Phase::Playing)]),
            ],
        ),
        scenario(
            "practice_game_over_disables_bat",
            15,
            Some(ball(97, 40, H::Right, V::Down, Angle::Degrees20, 20_435)),
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(0, A::AssertServe),
            ],
            vec![
                expect(
                    1,
                    vec![
                        E::PracticePhase(Phase::GameOver),
                        E::Scores(15, 0),
                        E::BallPosition(Some(point(98, 40))),
                        E::HorizontalDirection(H::Right),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![]),
                    ],
                ),
                expect(
                    20_437,
                    vec![
                        E::PracticePhase(Phase::GameOver),
                        E::Scores(15, 0),
                        E::BallPosition(Some(point(99, 40))),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![]),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_four_angles_and_video",
            0,
            Some(ball(97, 35, H::Right, V::Down, Angle::Degrees20, 20_435)),
            vec![event(0, drive(Pin::BallAngles, PinDrive::Low))],
            vec![
                expect(
                    1,
                    vec![
                        E::Angle(Angle::Degrees40),
                        E::VerticalDirection(V::Up),
                        E::Contacts(vec![Contact {
                            kind: BallContact::RightBat,
                            bat_section: Some(BatSection::UpperOuter),
                        }]),
                    ],
                ),
                expect(
                    4_580,
                    vec![
                        E::Video(VideoSignal::RightPlayer, Some(true)),
                        E::Video(VideoSignal::LeftPlayer, Some(false)),
                    ],
                ),
            ],
        ),
        scenario(
            "practice_selection_pause",
            0,
            Some(miss()),
            vec![
                event(0, A::SelectGame(tennis_script::ScriptGame::Soccer)),
                event(2, A::SelectGame(tennis_script::ScriptGame::Practice)),
            ],
            vec![
                expect(
                    2,
                    vec![E::BallPosition(Some(point(97, 20))), E::Scores(0, 0)],
                ),
                expect(
                    3,
                    vec![E::Scores(1, 0), E::PracticePhase(Phase::PointScored)],
                ),
            ],
        ),
        scenario(
            "practice_paddle",
            0,
            None,
            vec![
                event(
                    0,
                    A::SetRightPaddle {
                        position: NormalisedPaddle::new(0.0).unwrap(),
                    },
                ),
                event(
                    1,
                    A::SetRightPaddle {
                        position: NormalisedPaddle::new(1.0).unwrap(),
                    },
                ),
                event(2, drive(Pin::BatSize, PinDrive::Low)),
            ],
            vec![
                expect(0, vec![E::BatBounds(PlayerSide::Right, bat(7, 28))]),
                expect(1, vec![E::BatBounds(PlayerSide::Right, bat(82, 28))]),
                expect(2, vec![E::BatBounds(PlayerSide::Right, bat(96, 14))]),
            ],
        ),
    ];
    for (name, y, incoming, contact_y, outgoing, kind) in [
        (
            "practice_top_reflection",
            8,
            V::Up,
            7,
            V::Down,
            BallContact::TopBoundary,
        ),
        (
            "practice_bottom_reflection",
            104,
            V::Down,
            105,
            V::Up,
            BallContact::BottomBoundary,
        ),
    ] {
        let contact = Contact {
            kind,
            bat_section: None,
        };
        scripts.push(scenario(
            name,
            0,
            Some(ball(50, y, H::Right, incoming, Angle::Degrees40, 20_435)),
            vec![],
            vec![
                expect(
                    1,
                    vec![E::BallPosition(Some(point(51, y))), E::Contacts(vec![])],
                ),
                expect(
                    20_437,
                    vec![
                        E::BallPosition(Some(point(52, contact_y))),
                        E::VerticalDirection(outgoing),
                        E::Contacts(vec![contact]),
                        E::GameEvents(vec![GameEvent::BoundaryReflection { contact }]),
                    ],
                ),
            ],
        ));
    }
    scripts
}
