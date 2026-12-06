use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::TennisState;
use ay3_core::pins::{DigitalInputPin, OutputPin, PinDrive};
use ay3_core::timing::{InvalidRasterPosition, RasterPosition};
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};

fn provisional_ball(horizontal: u8, vertical: u16) -> BallGenerator {
    BallGenerator::new_provisional(RasterPoint {
        h_clock: horizontal,
        v_line: vertical,
    })
}

fn position(variant: ChipVariant, horizontal: u8, vertical: u16) -> RasterPosition {
    RasterPosition::new(variant, horizontal, vertical).unwrap()
}

#[test]
fn ball_covers_exactly_two_clocks_by_five_lines() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let ball = provisional_ball(32, 10);
        let mut active_positions = 0;
        for line in 9..=15 {
            for horizontal in 31..=34 {
                let expected = (32..34).contains(&horizontal) && (10..15).contains(&line);
                let active = ball.output(position(variant, horizontal, line));
                assert_eq!(active, expected, "{variant:?} ({horizontal}, {line})");
                active_positions += u16::from(active);
            }
        }
        assert_eq!(active_positions, 10);
    }
}

#[test]
fn ball_does_not_wrap_at_raster_edges() {
    let ball = provisional_ball(127, 260);
    let variant = ChipVariant::Ay38500_1;
    assert!(ball.output(position(variant, 127, 260)));
    assert!(ball.output(position(variant, 127, 261)));
    assert!(!ball.output(position(variant, 0, 0)));
    assert!(!ball.output(position(variant, 0, 261)));
}

fn first_ball_activation(horizontal: u8, vertical: u16) -> u64 {
    let mut chip = Ay38500::new(ChipVariant::Ay38500)
        .with_provisional_ball(provisional_ball(horizontal, vertical));
    for _ in 0..1_000 {
        chip.clock();
        if chip.video_sample().ball == Some(true) {
            return chip.timing().master_clock();
        }
    }
    panic!("provisional ball did not activate");
}

#[test]
fn changing_the_test_position_changes_timing_deterministically() {
    assert_eq!(first_ball_activation(12, 5), 652);
    assert_eq!(first_ball_activation(29, 5), 669);
    assert_eq!(first_ball_activation(12, 6), 780);
    assert_eq!(first_ball_activation(12, 5), first_ball_activation(12, 5));
}

#[test]
fn ball_is_independent_of_players_field_and_sync() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let field = FieldGenerator::new_provisional(vec![RasterRect {
            left: 12,
            top: 2,
            width_clocks: 2,
            height_lines: 2,
        }]);
        let player = PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock: 12,
                v_line: 2,
            },
            BatSize::Small,
        );
        let mut baseline = Ay38500::new(variant)
            .with_provisional_field(field)
            .with_provisional_player(PlayerSide::Left, player)
            .with_provisional_player(PlayerSide::Right, player);
        let ball = provisional_ball(12, 2);
        let mut chip = baseline.clone().with_provisional_ball(ball);
        let mut overlap = false;

        for _ in 0..(128 * 10) {
            chip.clock();
            baseline.clock();
            let sample = chip.video_sample();
            let other = baseline.video_sample();
            assert_eq!(
                sample.ball,
                Some(ball.output(chip.timing().raster_position()))
            );
            assert_eq!(sample.left_player, other.left_player);
            assert_eq!(sample.right_player, other.right_player);
            assert_eq!(sample.score_field, other.score_field);
            assert_eq!(sample.sync, other.sync);
            assert_eq!(chip.timing(), baseline.timing());
            overlap |= sample.ball == Some(true)
                && sample.left_player == Some(true)
                && sample.right_player == Some(true)
                && sample.score_field == Some(true);
        }
        assert!(overlap);
        assert!(chip
            .snapshot()
            .output_pins
            .contains(&(OutputPin::Ball, None)));
    }
}

#[test]
fn ball_stays_fixed_over_multiple_frames() {
    for (variant, clocks_per_frame) in [
        (ChipVariant::Ay38500, 39_936),
        (ChipVariant::Ay38500_1, 33_536),
    ] {
        let mut chip = Ay38500::new(variant).with_provisional_ball(provisional_ball(0, 0));
        for frame in 0..3 {
            assert_eq!(chip.timing().frame_counter(), frame);
            assert_eq!(chip.video_sample().ball, Some(true));
            chip.clock();
            assert_eq!(chip.video_sample().ball, Some(true));
            assert!(chip.clock().outputs_changed);
            assert_eq!(chip.video_sample().ball, Some(false));
            chip.run_clocks(clocks_per_frame - 2);
            assert_eq!(chip.timing().raster_position(), position(variant, 0, 0));
            assert_eq!(chip.video_sample().ball, Some(true));
        }
    }
}

#[test]
fn ball_state_construction_and_explicit_changes_are_deterministic() {
    let variant = ChipVariant::Ay38500_1;
    let initial = BallState::new(
        position(variant, 32, 10),
        HorizontalDirection::Right,
        VerticalDirection::Up,
        BallAngle::Degrees20,
    );
    assert_eq!(
        initial.position(),
        RasterPoint {
            h_clock: 32,
            v_line: 10,
        }
    );
    assert_eq!(initial.horizontal_direction(), HorizontalDirection::Right);
    assert_eq!(initial.vertical_direction(), VerticalDirection::Up);
    assert_eq!(initial.angle(), BallAngle::Degrees20);
    assert_eq!(initial.movement_counter(), 0);
    assert!(initial.visible());

    let change = |state: &mut BallState| {
        state.set_position(position(variant, 44, 80));
        state.set_horizontal_direction(HorizontalDirection::Left);
        state.set_vertical_direction(VerticalDirection::Down);
        state.set_angle(BallAngle::Degrees40);
        state.set_movement_counter(17).unwrap();
        state.set_visible(false);
    };
    let mut first = initial;
    let mut second = initial;
    change(&mut first);
    change(&mut second);
    assert_eq!(first, second);
    assert_ne!(first, initial);
    assert_eq!(
        first.position(),
        RasterPoint {
            h_clock: 44,
            v_line: 80
        }
    );
    assert_eq!(first.horizontal_direction(), HorizontalDirection::Left);
    assert_eq!(first.vertical_direction(), VerticalDirection::Down);
    assert_eq!(first.angle(), BallAngle::Degrees40);
    assert_eq!(first.movement_counter(), 17);
    assert!(!first.visible());
}

#[test]
fn game_ball_video_follows_current_state() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant);
        assert_eq!(chip.tennis_state(), &TennisState::new());
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        assert_eq!(chip.video_sample().ball, None);
        let mut state = BallState::new(
            position(variant, 0, 0),
            HorizontalDirection::Left,
            VerticalDirection::Down,
            BallAngle::Degrees40,
        );
        chip.set_tennis_ball_state(state).unwrap();
        assert_eq!(chip.tennis_state().ball(), Some(&state));
        assert_eq!(chip.video_sample().ball, Some(true));
        let before = *chip.timing();
        state.set_visible(false);
        chip.set_tennis_ball_state(state).unwrap();
        assert_eq!(chip.video_sample().ball, Some(false));
        assert_eq!(*chip.timing(), before);
        state.set_position(position(variant, 32, 10));
        state.set_visible(true);
        state.set_movement_counter(123).unwrap();
        chip.set_tennis_ball_state(state).unwrap();
        assert_eq!(chip.video_sample().ball, Some(false));

        let mut active_count = 0;
        for _ in 0..variant.clocks_per_frame() {
            let raster = chip.timing().raster_position();
            let active = chip.video_sample().ball;
            let current = *chip.tennis_state().ball().unwrap();
            let origin = current.position();
            let expected = (u16::from(origin.h_clock)..u16::from(origin.h_clock) + 2)
                .contains(&u16::from(raster.horizontal_clock()))
                && (origin.v_line..origin.v_line + 5).contains(&raster.vertical_line());
            assert_eq!(active, Some(expected));
            assert_eq!(
                active,
                Some(BallGenerator::from_state(current).output(raster))
            );
            active_count += u16::from(active == Some(true));
            chip.clock();
        }
        assert_eq!(active_count, 10);
        assert_ne!(chip.tennis_state().ball(), Some(&state));

        let mut reset = chip.tennis_state().clone();
        reset.reset();
        assert!(reset.ball().is_none());
        chip = chip.with_provisional_ball(provisional_ball(0, 0));
        assert!(chip.tennis_state().ball().is_none());
        assert_eq!(chip.video_sample().ball, Some(true));
    }
}

#[test]
fn ball_origin_validation_and_edge_clipping_follow_chip_variant() {
    assert_eq!(
        RasterPosition::new(ChipVariant::Ay38500, 128, 0),
        Err(InvalidRasterPosition::HorizontalClock(128))
    );
    assert_eq!(
        RasterPosition::new(ChipVariant::Ay38500_1, 0, 262),
        Err(InvalidRasterPosition::VerticalLine {
            variant: ChipVariant::Ay38500_1,
            vertical_line: 262,
        })
    );

    let mut chip = Ay38500::new(ChipVariant::Ay38500_1);
    let edge = BallState::new(
        position(ChipVariant::Ay38500_1, 127, 261),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    chip.set_tennis_ball_state(edge).unwrap();
    chip.run_clocks(261 * 128 + 127);
    assert_eq!(chip.video_sample().ball, Some(true));
    chip.clock();
    assert_eq!(chip.video_sample().ball, Some(false));

    let wrong_variant = BallState::new(
        position(ChipVariant::Ay38500, 1, 300),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    let before = chip.clone();
    assert_eq!(
        chip.set_tennis_ball_state(wrong_variant),
        Err(InvalidRasterPosition::VerticalLine {
            variant: ChipVariant::Ay38500_1,
            vertical_line: 300,
        })
    );
    assert_eq!(chip, before);
}
