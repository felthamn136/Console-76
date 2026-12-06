use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::BatSection;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{ProvisionalTennisGeometry, TennisGeometry};
use ay3_core::game::{BallContact, Contact, GameEvent, GameObservation};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::{RasterPoint, RasterRect, BALL_SIZE};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};

fn configured_chip(variant: ChipVariant, size: BatSize) -> Ay38500 {
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 35,
            },
            size,
        )
    };
    let geometry = TennisGeometry::new_provisional(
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
    .unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.drive(
        DigitalInputPin::BatSize,
        match size {
            BatSize::Small => PinDrive::Low,
            BatSize::Large => PinDrive::High,
        },
    );
    chip.set_provisional_tennis_geometry(geometry).unwrap();
    for pin in [PaddleInputPin::LeftBat, PaddleInputPin::RightBat] {
        chip.set_paddle_position(pin, NormalisedPaddle::new(0.5).unwrap())
            .unwrap();
    }
    chip
}

fn setup_ball(chip: &mut Ay38500, x: u8, y: u16, side: PlayerSide, angle: BallAngle) {
    let variant = chip.timing().variant();
    let mut ball = BallState::new(
        RasterPosition::new(variant, x, y).unwrap(),
        match side {
            PlayerSide::Left => HorizontalDirection::Left,
            PlayerSide::Right => HorizontalDirection::Right,
        },
        VerticalDirection::Down,
        angle,
    );
    ball.set_movement_counter(20_435).unwrap();
    chip.set_tennis_ball_state(ball).unwrap();
}

#[test]
fn both_bats_hit_only_when_ball_overlaps_the_visible_rows() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for size in [BatSize::Small, BatSize::Large] {
            for side in [PlayerSide::Left, PlayerSide::Right] {
                let mut base = configured_chip(variant, size);
                let bat = base.tennis_state().geometry().unwrap().bat(side).bounds();
                let expected_height = match size {
                    BatSize::Small => 14,
                    BatSize::Large => 28,
                };
                assert_eq!(bat.height_lines, expected_height);

                let mut visible_rows = 0;
                for _ in 0..variant.clocks_per_frame() {
                    let raster = base.timing().raster_position();
                    if raster.horizontal_clock() == bat.left {
                        let signal = match side {
                            PlayerSide::Left => base.video_sample().left_player,
                            PlayerSide::Right => base.video_sample().right_player,
                        };
                        let expected =
                            (bat.top..bat.top + bat.height_lines).contains(&raster.vertical_line());
                        assert_eq!(signal, Some(expected));
                        visible_rows += u16::from(expected);
                    }
                    base.clock();
                }
                assert_eq!(visible_rows, expected_height);

                let (start_x, contact_x, incoming, outgoing) = match side {
                    PlayerSide::Left => (
                        bat.left + 2,
                        bat.left + 1,
                        HorizontalDirection::Left,
                        HorizontalDirection::Right,
                    ),
                    PlayerSide::Right => (
                        bat.left - 3,
                        bat.left - 2,
                        HorizontalDirection::Right,
                        HorizontalDirection::Left,
                    ),
                };
                for (y, hit) in [
                    (bat.top - BALL_SIZE.height_lines, false),
                    (bat.top - BALL_SIZE.height_lines + 1, true),
                    (bat.top + bat.height_lines / 2, true),
                    (bat.top + bat.height_lines - 1, true),
                    (bat.top + bat.height_lines, false),
                ] {
                    for angle in [BallAngle::Degrees20, BallAngle::Degrees40] {
                        let mut chip = base.clone();
                        setup_ball(&mut chip, start_x, y, side, angle);
                        let mut duplicate = chip.clone();
                        chip.clock();
                        duplicate.clock();
                        assert_eq!(chip, duplicate);
                        let ball = *chip.tennis_state().ball().unwrap();
                        assert_eq!(
                            ball.position(),
                            RasterPoint {
                                h_clock: contact_x,
                                v_line: y
                            }
                        );
                        assert_eq!(
                            ball.horizontal_direction(),
                            if hit { outgoing } else { incoming }
                        );
                        assert_eq!(
                            ball.vertical_direction(),
                            if hit && y < bat.top {
                                VerticalDirection::Up
                            } else {
                                VerticalDirection::Down
                            }
                        );
                        assert_eq!(ball.angle(), if hit { BallAngle::Degrees20 } else { angle });
                        assert!(ball.visible());

                        chip.run_clocks(20_436);
                        let next = chip.tennis_state().ball().unwrap();
                        let next_x = match (side, hit) {
                            (PlayerSide::Left, true) | (PlayerSide::Right, false) => contact_x + 1,
                            (PlayerSide::Left, false) | (PlayerSide::Right, true) => contact_x - 1,
                        };
                        assert_eq!(next.position().h_clock, next_x);
                    }
                }
            }
        }
    }
}

#[test]
fn only_approaches_from_playfield_side_hit_the_bat_plane() {
    let variant = ChipVariant::Ay38500;
    for side in [PlayerSide::Left, PlayerSide::Right] {
        let base = configured_chip(variant, BatSize::Large);
        let bat = base.tennis_state().geometry().unwrap().bat(side).bounds();
        let y = bat.top + 5;
        let (far_x, behind_x, contact_x, incoming, outgoing) = match side {
            PlayerSide::Left => (
                bat.left + 3,
                bat.left,
                bat.left + 1,
                HorizontalDirection::Left,
                HorizontalDirection::Right,
            ),
            PlayerSide::Right => (
                bat.left - 4,
                bat.left,
                bat.left - 2,
                HorizontalDirection::Right,
                HorizontalDirection::Left,
            ),
        };
        for x in [far_x, behind_x] {
            let mut chip = base.clone();
            setup_ball(&mut chip, x, y, side, BallAngle::Degrees20);
            chip.clock();
            assert_eq!(
                chip.tennis_state().ball().unwrap().horizontal_direction(),
                incoming
            );
        }
        let mut chip = base.clone();
        setup_ball(&mut chip, far_x, y, side, BallAngle::Degrees20);
        let mut state = *chip.tennis_state().ball().unwrap();
        state.set_horizontal_direction(match side {
            PlayerSide::Left => HorizontalDirection::Right,
            PlayerSide::Right => HorizontalDirection::Left,
        });
        chip.set_tennis_ball_state(state).unwrap();
        chip.clock();
        assert_eq!(
            chip.tennis_state().ball().unwrap().horizontal_direction(),
            state.horizontal_direction()
        );

        let mut chip = base.clone();
        setup_ball(&mut chip, contact_x, y, side, BallAngle::Degrees20);
        chip.clock();
        let after = chip.tennis_state().ball().unwrap();
        assert_eq!(after.position().h_clock, contact_x);
        assert_eq!(after.horizontal_direction(), outgoing);
    }
}

#[test]
fn bat_contact_uses_position_before_simultaneous_vertical_step() {
    let variant = ChipVariant::Ay38500;
    for side in [PlayerSide::Left, PlayerSide::Right] {
        let mut base = configured_chip(variant, BatSize::Small);
        let bat = base.tennis_state().geometry().unwrap().bat(side).bounds();
        setup_ball(&mut base, 50, 20, side, BallAngle::Degrees20);
        base.run_clocks(1 + 20_436);
        let mut state = *base.tennis_state().ball().unwrap();
        assert_eq!(state.vertical_phase(), 18);
        let x = match side {
            PlayerSide::Left => bat.left + 2,
            PlayerSide::Right => bat.left - 3,
        };
        for (y, vertical, hit, expected_y) in [
            (bat.top - 5, VerticalDirection::Down, false, bat.top - 4),
            (bat.top - 4, VerticalDirection::Up, true, bat.top - 5),
        ] {
            let mut chip = base.clone();
            state.set_position(RasterPosition::new(variant, x, y).unwrap());
            state.set_vertical_direction(vertical);
            state.set_movement_counter(20_435).unwrap();
            chip.set_tennis_ball_state(state).unwrap();
            chip.clock();
            let after = chip.tennis_state().ball().unwrap();
            assert_eq!(after.position().v_line, expected_y);
            assert_eq!(after.vertical_direction(), vertical);
            assert_eq!(after.angle(), BallAngle::Degrees20);
            assert_eq!(
                after.horizontal_direction() != state.horizontal_direction(),
                hit
            );
        }
    }
}

#[test]
fn simultaneous_bat_and_boundary_hits_reflect_both_axes() {
    let variant = ChipVariant::Ay38500;
    let mut chip = configured_chip(variant, BatSize::Large);
    chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(0.0).unwrap())
        .unwrap();
    let bat = chip
        .tennis_state()
        .geometry()
        .unwrap()
        .bat(PlayerSide::Left)
        .bounds();
    setup_ball(&mut chip, 50, 30, PlayerSide::Left, BallAngle::Degrees40);
    chip.clock();
    let mut state = *chip.tennis_state().ball().unwrap();
    assert_eq!(state.vertical_phase(), 20);
    state.set_position(RasterPosition::new(variant, bat.left + 2, bat.top).unwrap());
    state.set_vertical_direction(VerticalDirection::Up);
    state.set_movement_counter(20_435).unwrap();
    chip.set_tennis_ball_state(state).unwrap();
    chip.clock();
    let after = chip.tennis_state().ball().unwrap();
    assert_eq!(after.position().h_clock, bat.left + 1);
    assert_eq!(after.position().v_line, bat.top);
    assert_eq!(after.horizontal_direction(), HorizontalDirection::Right);
    assert_eq!(after.vertical_direction(), VerticalDirection::Down);
    assert_eq!(after.angle(), BallAngle::Degrees20);
    let bat_contact = Contact {
        kind: BallContact::LeftBat,
        bat_section: Some(BatSection::UpperOuter),
    };
    let boundary_contact = Contact {
        kind: BallContact::TopBoundary,
        bat_section: None,
    };
    assert_eq!(
        chip.game_observations(),
        &[
            GameObservation::Contact(bat_contact),
            GameObservation::Event(GameEvent::BatHit {
                contact: bat_contact
            }),
            GameObservation::Contact(boundary_contact),
            GameObservation::Event(GameEvent::BoundaryReflection {
                contact: boundary_contact,
            }),
        ]
    );
    assert_eq!(chip.snapshot().game_observations, chip.game_observations());
}

#[test]
fn pin_five_selects_rebound_for_every_bat_section() {
    let variant = ChipVariant::Ay38500;
    for (size, section_starts) in [(BatSize::Small, [1, 5, 8]), (BatSize::Large, [5, 12, 19])] {
        for side in [PlayerSide::Left, PlayerSide::Right] {
            for drive in [PinDrive::Open, PinDrive::High, PinDrive::Low] {
                let mut base = configured_chip(variant, size);
                base.drive(DigitalInputPin::BallAngles, drive);
                let bat = base.tennis_state().geometry().unwrap().bat(side).bounds();
                let start_x = match side {
                    PlayerSide::Left => bat.left + 2,
                    PlayerSide::Right => bat.left - 3,
                };
                for offset in -4..i32::from(bat.height_lines) {
                    let (direction, outer) = if offset < section_starts[0] {
                        (VerticalDirection::Up, true)
                    } else if offset < section_starts[1] {
                        (VerticalDirection::Up, false)
                    } else if offset < section_starts[2] {
                        (VerticalDirection::Down, false)
                    } else {
                        (VerticalDirection::Down, true)
                    };
                    let angle = if drive == PinDrive::Low && outer {
                        BallAngle::Degrees40
                    } else {
                        BallAngle::Degrees20
                    };
                    let mut chip = base.clone();
                    let y = u16::try_from(i32::from(bat.top) + offset).unwrap();
                    setup_ball(&mut chip, start_x, y, side, BallAngle::Degrees40);
                    let mut state = *chip.tennis_state().ball().unwrap();
                    state.set_vertical_direction(match direction {
                        VerticalDirection::Up => VerticalDirection::Down,
                        VerticalDirection::Down => VerticalDirection::Up,
                    });
                    chip.set_tennis_ball_state(state).unwrap();
                    let mut duplicate = chip.clone();
                    chip.clock();
                    duplicate.clock();
                    assert_eq!(chip, duplicate, "{size:?} {side:?} {drive:?} {offset}");
                    let after = chip.tennis_state().ball().unwrap();
                    assert_eq!(
                        after.vertical_direction(),
                        direction,
                        "{size:?} {side:?} {drive:?} {offset}"
                    );
                    assert_eq!(after.angle(), angle, "{size:?} {side:?} {drive:?} {offset}");
                    assert_eq!(
                        after.horizontal_direction(),
                        match side {
                            PlayerSide::Left => HorizontalDirection::Right,
                            PlayerSide::Right => HorizontalDirection::Left,
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn changing_angle_pin_takes_effect_on_the_next_hit() {
    let mut chip = configured_chip(ChipVariant::Ay38500, BatSize::Large);
    let bat = chip
        .tennis_state()
        .geometry()
        .unwrap()
        .bat(PlayerSide::Left)
        .bounds();
    setup_ball(
        &mut chip,
        bat.left + 2,
        bat.top,
        PlayerSide::Left,
        BallAngle::Degrees20,
    );
    chip.drive(DigitalInputPin::BallAngles, PinDrive::Low);
    assert_eq!(
        chip.tennis_state().ball().unwrap().angle(),
        BallAngle::Degrees20
    );
    chip.clock();
    assert_eq!(
        chip.tennis_state().ball().unwrap().angle(),
        BallAngle::Degrees40
    );
}

#[test]
fn rebound_angle_applies_to_vertical_step_on_the_hit_tick() {
    let variant = ChipVariant::Ay38500;
    let mut chip = configured_chip(variant, BatSize::Large);
    chip.drive(DigitalInputPin::BallAngles, PinDrive::Low);
    let bat = chip
        .tennis_state()
        .geometry()
        .unwrap()
        .bat(PlayerSide::Left)
        .bounds();
    setup_ball(&mut chip, 50, 30, PlayerSide::Left, BallAngle::Degrees20);
    chip.clock();
    let mut state = *chip.tennis_state().ball().unwrap();
    assert_eq!(state.vertical_phase(), 9);
    state.set_position(RasterPosition::new(variant, bat.left + 2, bat.top + 2).unwrap());
    state.set_movement_counter(20_435).unwrap();
    chip.set_tennis_ball_state(state).unwrap();
    chip.clock();
    let after = chip.tennis_state().ball().unwrap();
    assert_eq!(after.angle(), BallAngle::Degrees40);
    assert_eq!(after.vertical_direction(), VerticalDirection::Up);
    assert_eq!(after.position().v_line, bat.top + 1);
    assert_eq!(after.vertical_phase(), 5);
}
