//! Reusable scripts; all court coordinates and rebound mapping are provisional.

use super::tennis_script::{
    ExpectedState as E, Scenario, ScriptGame, ScriptedExpectation, ScriptedInputEvent,
    TestInputAction as A, VideoSignal,
};
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{
    BallAngle as Angle, BallState, BatSection, HorizontalDirection as H, VerticalDirection as V,
};
use ay3_core::game::{
    BallContact, Contact, GameEvent, ResolvedGameSelection as Selection, TennisPhase as Phase,
};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin as Pin, OutputPin, PinDrive, PinLevel};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::ScoreValue;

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
    initial_scores: (u8, u8),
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
        initial_scores,
        initial_ball,
        events,
        expectations,
        end_clock,
    }
}

fn miss_ball(side: PlayerSide) -> BallState {
    match side {
        PlayerSide::Left => ball(11, 20, H::Left, V::Down, Angle::Degrees20, 20_435),
        PlayerSide::Right => ball(107, 20, H::Right, V::Down, Angle::Degrees20, 20_435),
    }
}

fn bat_rect(side: PlayerSide, top: u16, height_lines: u16) -> RasterRect {
    RasterRect {
        left: match side {
            PlayerSide::Left => 25,
            PlayerSide::Right => 100,
        },
        top,
        width_clocks: 1,
        height_lines,
    }
}

pub fn scenarios() -> Vec<Scenario> {
    let center = NormalisedPaddle::new(0.5).unwrap();
    let left_paddle = A::SetLeftPaddle { position: center };
    let right_paddle = A::SetRightPaddle { position: center };
    let drive = |pin, drive| A::DrivePin { pin, drive };
    let mut scripts = vec![
        scenario(
            "tennis_reset",
            (3, 4),
            Some(ball(50, 50, H::Right, V::Down, Angle::Degrees20, 0)),
            vec![event(0, A::AssertReset), event(1, A::ReleaseReset)],
            vec![
                expect(
                    0,
                    vec![
                        E::Scores(0, 0),
                        E::Phase(Phase::WaitingForServe),
                        E::BallPosition(None),
                        E::InputLevel(Pin::Reset, PinLevel::Low),
                        E::Video(VideoSignal::Ball, Some(false)),
                        E::Video(VideoSignal::LeftPlayer, Some(false)),
                        E::Video(VideoSignal::RightPlayer, Some(false)),
                        E::Video(VideoSignal::ScoreField, Some(true)),
                        E::Video(VideoSignal::Sync, None),
                        E::OutputDrive(OutputPin::Ball, None),
                        E::OutputDrive(OutputPin::ScoreAndField, None),
                        E::Raster {
                            frame: 0,
                            h: 0,
                            v: 0,
                        },
                    ],
                ),
                expect(1, vec![E::InputLevel(Pin::Reset, PinLevel::High)]),
                expect(
                    39_936,
                    vec![
                        E::Scores(0, 0),
                        E::Phase(Phase::WaitingForServe),
                        E::Raster {
                            frame: 1,
                            h: 0,
                            v: 0,
                        },
                    ],
                ),
            ],
        ),
        scenario(
            "tennis_basic_serve",
            (0, 0),
            None,
            vec![
                event(0, drive(Pin::ManualServe, PinDrive::Low)),
                event(0, A::AssertReset),
                event(1, A::ReleaseReset),
            ],
            vec![
                expect(0, vec![E::Phase(Phase::WaitingForServe)]),
                expect(
                    1,
                    vec![
                        E::Phase(Phase::Playing),
                        E::BallPosition(Some(point(59, 56))),
                        E::HorizontalDirection(H::Right),
                        E::MovementCounter(0),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
                expect(
                    7_227,
                    vec![
                        E::BallPosition(Some(point(59, 56))),
                        E::Video(VideoSignal::Ball, Some(true)),
                        E::Raster {
                            frame: 0,
                            h: 59,
                            v: 56,
                        },
                    ],
                ),
            ],
        ),
    ];

    for (name, y, incoming, contact, outgoing, kind) in [
        (
            "tennis_top_boundary_reflection",
            8,
            V::Up,
            7,
            V::Down,
            BallContact::TopBoundary,
        ),
        (
            "tennis_bottom_boundary_reflection",
            104,
            V::Down,
            105,
            V::Up,
            BallContact::BottomBoundary,
        ),
    ] {
        let observed = Contact {
            kind,
            bat_section: None,
        };
        scripts.push(scenario(
            name,
            (0, 0),
            Some(ball(50, y, H::Right, incoming, Angle::Degrees40, 20_435)),
            vec![],
            vec![
                expect(
                    1,
                    vec![
                        E::BallPosition(Some(point(51, y))),
                        E::VerticalDirection(incoming),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![]),
                    ],
                ),
                expect(
                    20_437,
                    vec![
                        E::BallPosition(Some(point(52, contact))),
                        E::HorizontalDirection(H::Right),
                        E::VerticalDirection(outgoing),
                        E::Angle(Angle::Degrees40),
                        E::Contacts(vec![observed]),
                        E::GameEvents(vec![GameEvent::BoundaryReflection { contact: observed }]),
                    ],
                ),
            ],
        ));
    }

    for (name, x, y, incoming, outgoing, resulting_v, kind, section) in [
        (
            "tennis_left_bat_hit",
            27,
            40,
            H::Left,
            H::Right,
            V::Up,
            BallContact::LeftBat,
            BatSection::UpperInner,
        ),
        (
            "tennis_right_bat_hit",
            97,
            55,
            H::Right,
            H::Left,
            V::Down,
            BallContact::RightBat,
            BatSection::LowerOuter,
        ),
    ] {
        let observed = Contact {
            kind,
            bat_section: Some(section),
        };
        scripts.push(scenario(
            name,
            (0, 0),
            Some(ball(x, y, incoming, V::Down, Angle::Degrees20, 20_435)),
            vec![],
            vec![expect(
                1,
                vec![
                    E::BallPosition(Some(point(if incoming == H::Left { 26 } else { 98 }, y))),
                    E::HorizontalDirection(outgoing),
                    E::VerticalDirection(resulting_v),
                    E::Angle(Angle::Degrees20),
                    E::Scores(0, 0),
                    E::Contacts(vec![observed]),
                    E::GameEvents(vec![GameEvent::BatHit { contact: observed }]),
                ],
            )],
        ));
    }

    for (name, side, expected_scores, x) in [
        ("tennis_left_miss", PlayerSide::Left, (0, 1), 10),
        ("tennis_right_miss", PlayerSide::Right, (1, 0), 108),
    ] {
        let scorer = match side {
            PlayerSide::Left => PlayerSide::Right,
            PlayerSide::Right => PlayerSide::Left,
        };
        scripts.push(scenario(
            name,
            (0, 0),
            Some(miss_ball(side)),
            vec![],
            vec![
                expect(
                    1,
                    vec![
                        E::BallPosition(Some(point(x, 20))),
                        E::Scores(expected_scores.0, expected_scores.1),
                        E::Phase(Phase::PointScored),
                        E::Contacts(vec![]),
                        E::GameEvents(vec![GameEvent::Score {
                            scorer,
                            score: ScoreValue::try_from(1).unwrap(),
                        }]),
                    ],
                ),
                expect(
                    2,
                    vec![
                        E::Phase(Phase::WaitingForServe),
                        E::Scores(expected_scores.0, expected_scores.1),
                        E::GameEvents(vec![]),
                    ],
                ),
            ],
        ));
    }

    scripts.extend([
        scenario(
            "tennis_manual_serve",
            (0, 0),
            Some(miss_ball(PlayerSide::Left)),
            vec![event(3, A::AssertServe), event(4, A::ReleaseServe)],
            vec![
                expect(2, vec![E::Phase(Phase::WaitingForServe), E::Scores(0, 1)]),
                expect(
                    3,
                    vec![E::Phase(Phase::WaitingForServe), E::ServePending(true)],
                ),
                expect(
                    4,
                    vec![
                        E::Phase(Phase::Playing),
                        E::ServePending(false),
                        E::BallPosition(Some(point(59, 56))),
                        E::HorizontalDirection(H::Left),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Left,
                        }]),
                    ],
                ),
            ],
        ),
        scenario(
            "tennis_automatic_serve",
            (0, 0),
            Some(miss_ball(PlayerSide::Right)),
            vec![event(0, drive(Pin::ManualServe, PinDrive::Low))],
            vec![
                expect(1, vec![E::Phase(Phase::PointScored), E::Scores(1, 0)]),
                expect(
                    2,
                    vec![
                        E::Phase(Phase::Playing),
                        E::BallPosition(Some(point(59, 56))),
                        E::HorizontalDirection(H::Right),
                        E::GameEvents(vec![GameEvent::ServeStarted {
                            target: PlayerSide::Right,
                        }]),
                    ],
                ),
            ],
        ),
    ]);

    // TODO(HARDWARE-VERIFY): Outer-section rebound mapping is provisional.
    for (name, drive_value, angle) in [
        ("tennis_two_angle_mode", PinDrive::High, Angle::Degrees20),
        ("tennis_four_angle_mode", PinDrive::Low, Angle::Degrees40),
    ] {
        scripts.push(scenario(
            name,
            (0, 0),
            Some(ball(27, 36, H::Left, V::Down, Angle::Degrees40, 20_435)),
            vec![event(0, drive(Pin::BallAngles, drive_value))],
            vec![expect(
                1,
                vec![
                    E::HorizontalDirection(H::Right),
                    E::VerticalDirection(V::Up),
                    E::Angle(angle),
                    E::Scores(0, 0),
                ],
            )],
        ));
    }

    for (name, size, top, height, time, signal) in [
        (
            "tennis_small_bat",
            PinDrive::Low,
            52,
            14,
            6_681,
            VideoSignal::LeftPlayer,
        ),
        (
            "tennis_large_bat",
            PinDrive::High,
            45,
            28,
            5_860,
            VideoSignal::RightPlayer,
        ),
    ] {
        scripts.push(scenario(
            name,
            (0, 0),
            None,
            vec![
                event(0, drive(Pin::BatSize, size)),
                event(0, left_paddle),
                event(0, right_paddle),
            ],
            vec![
                expect(
                    0,
                    vec![
                        E::BatBounds(PlayerSide::Left, bat_rect(PlayerSide::Left, top, height)),
                        E::BatBounds(PlayerSide::Right, bat_rect(PlayerSide::Right, top, height)),
                    ],
                ),
                expect(time, vec![E::Video(signal, Some(true))]),
            ],
        ));
    }

    for (name, drive_value, before, step, counter) in [
        ("tennis_slow_ball", PinDrive::High, 20_435, 20_436, 20_435),
        ("tennis_fast_ball", PinDrive::Low, 10_217, 10_218, 20_434),
    ] {
        scripts.push(scenario(
            name,
            (0, 0),
            Some(ball(50, 50, H::Right, V::Down, Angle::Degrees20, 0)),
            vec![event(0, drive(Pin::BallSpeed, drive_value))],
            vec![
                expect(
                    before,
                    vec![
                        E::BallPosition(Some(point(50, 50))),
                        E::MovementCounter(counter),
                    ],
                ),
                expect(
                    step,
                    vec![E::BallPosition(Some(point(51, 50))), E::MovementCounter(0)],
                ),
            ],
        ));
    }

    scripts.extend([
        scenario(
            "tennis_score_to_15",
            (14, 3),
            Some(miss_ball(PlayerSide::Right)),
            vec![],
            vec![
                expect(0, vec![E::Scores(14, 3)]),
                expect(1, vec![E::Scores(15, 3), E::Phase(Phase::GameOver)]),
                expect(
                    20_437,
                    vec![
                        E::Scores(15, 3),
                        E::Phase(Phase::GameOver),
                        E::BallPosition(Some(point(109, 20))),
                    ],
                ),
            ],
        ),
        scenario(
            "tennis_game_over",
            (15, 0),
            Some(ball(27, 40, H::Left, V::Down, Angle::Degrees20, 20_435)),
            vec![event(2, drive(Pin::ManualServe, PinDrive::Low))],
            vec![
                expect(
                    1,
                    vec![
                        E::Phase(Phase::GameOver),
                        E::Scores(15, 0),
                        E::BallPosition(Some(point(26, 40))),
                        E::HorizontalDirection(H::Left),
                    ],
                ),
                expect(
                    20_437,
                    vec![
                        E::Phase(Phase::GameOver),
                        E::Scores(15, 0),
                        E::BallPosition(Some(point(25, 40))),
                        E::HorizontalDirection(H::Left),
                    ],
                ),
            ],
        ),
        scenario(
            "tennis_reset_after_game_over",
            (14, 0),
            Some(miss_ball(PlayerSide::Right)),
            vec![
                event(2, A::AssertReset),
                event(3, A::ReleaseReset),
                event(4, A::AssertServe),
                event(5, A::ReleaseServe),
            ],
            vec![
                expect(1, vec![E::Scores(15, 0), E::Phase(Phase::GameOver)]),
                expect(
                    2,
                    vec![
                        E::Scores(0, 0),
                        E::Phase(Phase::WaitingForServe),
                        E::BallPosition(None),
                    ],
                ),
                expect(
                    5,
                    vec![
                        E::Phase(Phase::Playing),
                        E::BallPosition(Some(point(59, 56))),
                        E::HorizontalDirection(H::Right),
                    ],
                ),
            ],
        ),
    ]);
    scripts.push(scenario(
        "selector_dispatch",
        (0, 0),
        None,
        vec![
            event(1, A::SelectGame(ScriptGame::Soccer)),
            event(2, A::SelectGame(ScriptGame::Squash)),
            event(3, A::SelectGame(ScriptGame::Practice)),
            event(4, A::SelectGame(ScriptGame::Tennis)),
            event(5, drive(Pin::Soccer, PinDrive::Low)),
            event(6, drive(Pin::Tennis, PinDrive::Open)),
            event(7, drive(Pin::Soccer, PinDrive::Open)),
        ],
        vec![
            expect(
                1,
                vec![
                    E::GameSelection(Selection::Soccer),
                    E::InputLevel(Pin::Tennis, PinLevel::High),
                    E::InputLevel(Pin::Soccer, PinLevel::Low),
                ],
            ),
            expect(
                2,
                vec![
                    E::GameSelection(Selection::Squash),
                    E::InputLevel(Pin::Squash, PinLevel::Low),
                ],
            ),
            expect(
                3,
                vec![
                    E::GameSelection(Selection::Practice),
                    E::InputLevel(Pin::Practice, PinLevel::Low),
                ],
            ),
            expect(
                4,
                vec![
                    E::GameSelection(Selection::Tennis),
                    E::InputLevel(Pin::Tennis, PinLevel::Low),
                ],
            ),
            expect(5, vec![E::GameSelection(Selection::Invalid { mask: 3 })]),
            expect(6, vec![E::GameSelection(Selection::Soccer)]),
            expect(
                7,
                vec![
                    E::GameSelection(Selection::None),
                    E::Contacts(vec![]),
                    E::GameEvents(vec![]),
                ],
            ),
        ],
    ));
    scripts
}
