use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::OutputPin;
use ay3_core::timing::RasterPosition;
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
