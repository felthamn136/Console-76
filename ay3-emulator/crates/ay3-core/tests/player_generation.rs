use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::OutputPin;
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};

fn position(variant: ChipVariant, horizontal: u8, vertical: u16) -> RasterPosition {
    RasterPosition::new(variant, horizontal, vertical).unwrap()
}

fn provisional_player(horizontal: u8, vertical: u16, size: BatSize) -> PlayerGenerator {
    // Test coordinates only; fixed player positions are not hardware-verified.
    PlayerGenerator::new_provisional(
        RasterPoint {
            h_clock: horizontal,
            v_line: vertical,
        },
        size,
    )
}

#[test]
fn bat_dimensions_and_edges_match_nominal_raster_geometry() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (size, height) in [(BatSize::Small, 14), (BatSize::Large, 28)] {
            let player = provisional_player(32, 10, size);
            let mut active_lines = 0;
            for line in 0..60 {
                let expected = line >= 10 && line < 10 + height;
                assert_eq!(player.output(position(variant, 32, line)), expected);
                assert!(!player.output(position(variant, 31, line)));
                assert!(!player.output(position(variant, 33, line)));
                active_lines += u16::from(player.output(position(variant, 32, line)));
            }
            assert_eq!(active_lines, height);
            assert!(!player.output(position(variant, 32, 9)));
            assert!(!player.output(position(variant, 32, 10 + height)));
        }
    }
}

#[test]
fn players_are_independent_and_do_not_change_field_or_sync() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let field = FieldGenerator::new_provisional(vec![RasterRect {
            left: 8,
            top: 2,
            width_clocks: 7,
            height_lines: 2,
        }]);
        let left = provisional_player(8, 2, BatSize::Small);
        let right = provisional_player(12, 4, BatSize::Large);
        let mut baseline = Ay38500::new(variant).with_provisional_field(field.clone());
        let mut chip = Ay38500::new(variant)
            .with_provisional_field(field)
            .with_provisional_player(PlayerSide::Left, left)
            .with_provisional_player(PlayerSide::Right, right);
        let mut saw_left_only = false;
        let mut saw_right_only = false;
        let mut saw_overlap_with_field = false;

        for _ in 0..(128 * 34) {
            chip.clock();
            baseline.clock();
            let raster = chip.timing().raster_position();
            let sample = chip.video_sample();
            assert_eq!(sample.left_player, Some(left.output(raster)));
            assert_eq!(sample.right_player, Some(right.output(raster)));
            assert_eq!(sample.score_field, baseline.video_sample().score_field);
            assert_eq!(sample.sync, baseline.video_sample().sync);
            assert_eq!(chip.timing(), baseline.timing());
            saw_left_only |= sample.left_player == Some(true) && sample.right_player == Some(false);
            saw_right_only |=
                sample.right_player == Some(true) && sample.left_player == Some(false);
            saw_overlap_with_field |=
                sample.left_player == Some(true) && sample.score_field == Some(true);
        }
        assert!(saw_left_only);
        assert!(saw_right_only);
        assert!(saw_overlap_with_field);
        assert!(chip
            .snapshot()
            .output_pins
            .contains(&(OutputPin::LeftPlayer, None)));
        assert!(chip
            .snapshot()
            .output_pins
            .contains(&(OutputPin::RightPlayer, None)));
    }
}

fn first_left_activation(horizontal: u8) -> u64 {
    let player = provisional_player(horizontal, 5, BatSize::Small);
    let mut chip =
        Ay38500::new(ChipVariant::Ay38500).with_provisional_player(PlayerSide::Left, player);
    for _ in 0..1_000 {
        chip.clock();
        if chip.video_sample().left_player == Some(true) {
            return chip.timing().master_clock();
        }
    }
    panic!("provisional player did not activate");
}

#[test]
fn moving_a_test_bat_changes_activation_clock_deterministically() {
    assert_eq!(first_left_activation(12), 652);
    assert_eq!(first_left_activation(29), 669);
    assert_eq!(first_left_activation(12), first_left_activation(12));
}

#[test]
fn simultaneous_player_transitions_update_both_outputs() {
    let bat = provisional_player(1, 0, BatSize::Small);
    let mut chip = Ay38500::new(ChipVariant::Ay38500)
        .with_provisional_player(PlayerSide::Left, bat)
        .with_provisional_player(PlayerSide::Right, bat);
    assert!(chip.clock().outputs_changed);
    let sample = chip.video_sample();
    assert_eq!(sample.left_player, Some(true));
    assert_eq!(sample.right_player, Some(true));
    assert!(chip.clock().outputs_changed);
    let sample = chip.video_sample();
    assert_eq!(sample.left_player, Some(false));
    assert_eq!(sample.right_player, Some(false));
}

#[test]
fn player_geometry_does_not_wrap_at_frame_edges() {
    let player = provisional_player(127, 260, BatSize::Large);
    let variant = ChipVariant::Ay38500_1;
    assert!(player.output(position(variant, 127, 260)));
    assert!(player.output(position(variant, 127, 261)));
    assert!(!player.output(position(variant, 0, 0)));
    assert!(!player.output(position(variant, 0, 261)));
}
