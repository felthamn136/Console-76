use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{ProvisionalTennisGeometry, TennisGeometry};
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::{RasterPoint, RasterRect, BALL_SIZE};
use ay3_core::video::player::{BatSize, PlayerGenerator};

fn geometry(variant: ChipVariant) -> TennisGeometry {
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 25,
            },
            BatSize::Large,
        )
    };
    TennisGeometry::new_provisional(
        variant,
        ProvisionalTennisGeometry {
            top_boundary: RasterRect {
                left: 20,
                top: 12,
                width_clocks: 80,
                height_lines: 3,
            },
            bottom_boundary: RasterRect {
                left: 20,
                top: 85,
                width_clocks: 80,
                height_lines: 2,
            },
            other_field_elements: vec![],
            left_bat: bat(30),
            right_bat: bat(90),
            left_scoring_plane: 20,
            right_scoring_plane: 100,
        },
    )
    .unwrap()
}

fn chip_with_ball(
    variant: ChipVariant,
    horizontal: u8,
    vertical: u16,
    horizontal_direction: HorizontalDirection,
    vertical_direction: VerticalDirection,
    angle: BallAngle,
) -> Ay38500 {
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry(variant))
        .unwrap();
    let mut ball = BallState::new(
        RasterPosition::new(variant, horizontal, vertical).unwrap(),
        horizontal_direction,
        vertical_direction,
        angle,
    );
    ball.set_movement_counter(20_435).unwrap();
    chip.set_tennis_ball_state(ball).unwrap();
    chip
}

#[test]
fn top_and_bottom_reflect_at_shared_field_edges() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (incoming, outgoing, start_y, contact_y) in [
            (VerticalDirection::Up, VerticalDirection::Down, 16, 15),
            (VerticalDirection::Down, VerticalDirection::Up, 79, 80),
        ] {
            for horizontal in [HorizontalDirection::Left, HorizontalDirection::Right] {
                for (angle, steps, next_vertical_steps) in [
                    (BallAngle::Degrees20, 3_u64, 3_u64),
                    (BallAngle::Degrees40, 2, 1),
                ] {
                    for (drive, period) in [(PinDrive::Open, 20_436), (PinDrive::Low, 10_218)] {
                        let mut chip =
                            chip_with_ball(variant, 50, start_y, horizontal, incoming, angle);
                        chip.drive(DigitalInputPin::BallSpeed, drive);
                        let initial_phase = chip.tennis_state().phase();
                        let initial_scores = (
                            chip.tennis_state().left_score(),
                            chip.tennis_state().right_score(),
                        );
                        let mut duplicate = chip.clone();
                        let before_contact = 1 + (steps - 1) * period - 1;
                        chip.run_clocks(before_contact);
                        duplicate.run_clocks(before_contact);
                        let before = chip.tennis_state().ball().unwrap();
                        assert_eq!(before.position().v_line, start_y);
                        assert_eq!(before.vertical_direction(), incoming);

                        chip.clock();
                        duplicate.clock();
                        assert_eq!(chip, duplicate);
                        let state = *chip.tennis_state().ball().unwrap();
                        let expected_x = match horizontal {
                            HorizontalDirection::Left => 50 - steps as u8,
                            HorizontalDirection::Right => 50 + steps as u8,
                        };
                        assert_eq!(
                            state.position(),
                            RasterPoint {
                                h_clock: expected_x,
                                v_line: contact_y
                            }
                        );
                        assert_eq!(state.horizontal_direction(), horizontal);
                        assert_eq!(state.vertical_direction(), outgoing);
                        assert_eq!(state.angle(), angle);
                        assert!(state.visible());
                        assert_eq!(chip.tennis_state().phase(), initial_phase);
                        assert_eq!(
                            (
                                chip.tennis_state().left_score(),
                                chip.tennis_state().right_score()
                            ),
                            initial_scores
                        );

                        let shared = chip.tennis_state().geometry().unwrap();
                        let boundary = match incoming {
                            VerticalDirection::Up => shared.top_boundary(),
                            VerticalDirection::Down => shared.bottom_boundary(),
                        };
                        let line_position =
                            RasterPosition::new(variant, expected_x, boundary.top).unwrap();
                        assert!(shared.field().output(line_position));
                        let area = shared.playable_area();
                        assert!(state.position().v_line >= area.top);
                        assert!(
                            state.position().v_line + BALL_SIZE.height_lines
                                <= area.top + area.height_lines
                        );

                        chip.run_clocks(next_vertical_steps * period);
                        duplicate.run_clocks(next_vertical_steps * period);
                        assert_eq!(chip, duplicate);
                        let departed = chip.tennis_state().ball().unwrap();
                        let expected_y = match outgoing {
                            VerticalDirection::Up => contact_y - 1,
                            VerticalDirection::Down => contact_y + 1,
                        };
                        assert_eq!(departed.position().v_line, expected_y);
                        assert_eq!(departed.horizontal_direction(), horizontal);
                        assert_eq!(departed.vertical_direction(), outgoing);
                        assert_eq!(departed.angle(), angle);
                    }
                }
            }
        }
    }
}

#[test]
fn contact_uses_ball_width_and_post_horizontal_position() {
    let variant = ChipVariant::Ay38500;
    for (start_x, expected_x, horizontal, direction) in [
        (16, 18, HorizontalDirection::Right, VerticalDirection::Up),
        (17, 19, HorizontalDirection::Right, VerticalDirection::Down),
        (102, 100, HorizontalDirection::Left, VerticalDirection::Up),
    ] {
        let mut chip = chip_with_ball(
            variant,
            start_x,
            16,
            horizontal,
            VerticalDirection::Up,
            BallAngle::Degrees40,
        );
        chip.run_clocks(1 + 20_436);
        let ball = chip.tennis_state().ball().unwrap();
        assert_eq!(
            ball.position(),
            RasterPoint {
                h_clock: expected_x,
                v_line: 15
            }
        );
        assert_eq!(ball.vertical_direction(), direction);
    }
}

#[test]
fn ball_already_at_edge_reflects_only_when_moving_toward_it() {
    let variant = ChipVariant::Ay38500_1;
    for (incoming, expected_y) in [(VerticalDirection::Up, 15), (VerticalDirection::Down, 16)] {
        let mut chip = chip_with_ball(
            variant,
            50,
            15,
            HorizontalDirection::Right,
            incoming,
            BallAngle::Degrees40,
        );
        chip.run_clocks(1 + 20_436);
        let ball = chip.tennis_state().ball().unwrap();
        assert_eq!(ball.position().v_line, expected_y);
        assert_eq!(ball.vertical_direction(), VerticalDirection::Down);
    }

    let mut outside = chip_with_ball(
        variant,
        50,
        14,
        HorizontalDirection::Right,
        VerticalDirection::Up,
        BallAngle::Degrees40,
    );
    outside.run_clocks(1 + 20_436);
    let ball = outside.tennis_state().ball().unwrap();
    assert_eq!(ball.position().v_line, 13);
    assert_eq!(ball.vertical_direction(), VerticalDirection::Up);
}
