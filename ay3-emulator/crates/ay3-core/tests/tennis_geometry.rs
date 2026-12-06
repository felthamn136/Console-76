use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::geometry::{InvalidTennisGeometry, ProvisionalTennisGeometry, TennisGeometry};
use ay3_core::paddle::{NormalisedPaddle, PaddlePositionError};
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive, PinLevel};
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};

fn fixture() -> ProvisionalTennisGeometry {
    ProvisionalTennisGeometry {
        top_boundary: RasterRect {
            left: 8,
            top: 4,
            width_clocks: 92,
            height_lines: 2,
        },
        bottom_boundary: RasterRect {
            left: 8,
            top: 60,
            width_clocks: 92,
            height_lines: 2,
        },
        other_field_elements: vec![RasterRect {
            left: 50,
            top: 6,
            width_clocks: 1,
            height_lines: 54,
        }],
        left_bat: PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock: 15,
                v_line: 20,
            },
            BatSize::Small,
        ),
        right_bat: PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock: 90,
                v_line: 15,
            },
            BatSize::Large,
        ),
        left_scoring_plane: 8,
        right_scoring_plane: 100,
    }
}

#[test]
fn shared_geometry_drives_field_and_bats_for_both_variants() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
        let mut chip = Ay38500::new(variant);
        assert!(chip.tennis_state().geometry().is_none());
        chip.set_provisional_tennis_geometry(geometry.clone())
            .unwrap();
        let shared = chip.tennis_state().geometry().unwrap();
        let resolved_geometry = shared.clone();
        assert_eq!(shared.top_boundary(), shared.field().elements()[0]);
        assert_eq!(shared.bottom_boundary(), shared.field().elements()[1]);
        assert_eq!(shared.bat_x(PlayerSide::Left), 15);
        assert_eq!(shared.bat_x(PlayerSide::Right), 90);
        assert_eq!(shared.scoring_plane(PlayerSide::Left), 8);
        assert_eq!(shared.scoring_plane(PlayerSide::Right), 100);
        assert_eq!(
            shared.playable_area(),
            RasterRect {
                left: 8,
                top: 6,
                width_clocks: 92,
                height_lines: 54,
            }
        );

        for _ in 0..variant.clocks_per_frame() {
            let raster = chip.timing().raster_position();
            let shared = chip.tennis_state().geometry().unwrap();
            let sample = chip.video_sample();
            assert_eq!(sample.score_field, Some(shared.field().output(raster)));
            assert_eq!(
                sample.left_player,
                Some(shared.bat(PlayerSide::Left).bounds().contains(raster))
            );
            assert_eq!(
                sample.right_player,
                Some(shared.bat(PlayerSide::Right).bounds().contains(raster))
            );
            chip.clock();
        }
        assert_eq!(chip.tennis_state().geometry(), Some(&resolved_geometry));
        let mut state = chip.tennis_state().clone();
        state.reset();
        assert_eq!(state.geometry(), Some(&resolved_geometry));
    }
}

#[test]
fn independent_field_or_player_replacement_clears_game_geometry() {
    let variant = ChipVariant::Ay38500;
    let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.set_provisional_tennis_geometry(geometry.clone())
        .unwrap();
    let resolved_geometry = chip.tennis_state().geometry().unwrap().clone();
    let ball = BallGenerator::new_provisional(RasterPoint {
        h_clock: 25,
        v_line: 25,
    });
    chip = chip.with_provisional_ball(ball);
    assert_eq!(chip.tennis_state().geometry(), Some(&resolved_geometry));

    let field_replaced = chip
        .clone()
        .with_provisional_field(FieldGenerator::new_provisional(vec![]));
    assert!(field_replaced.tennis_state().geometry().is_none());
    for side in [PlayerSide::Left, PlayerSide::Right] {
        let player_replaced = chip
            .clone()
            .with_provisional_player(side, fixture().left_bat);
        assert!(player_replaced.tennis_state().geometry().is_none());
    }
}

#[test]
fn rejects_invalid_geometry_and_variant_mismatch_without_changing_chip() {
    let variant = ChipVariant::Ay38500_1;
    let mut invalid = fixture();
    invalid.bottom_boundary.top = 5;
    assert_eq!(
        TennisGeometry::new_provisional(variant, invalid),
        Err(InvalidTennisGeometry::Boundaries)
    );
    let mut invalid = fixture();
    invalid.right_scoring_plane = 7;
    assert_eq!(
        TennisGeometry::new_provisional(variant, invalid),
        Err(InvalidTennisGeometry::ScoringPlanes)
    );
    let mut invalid = fixture();
    invalid.right_bat = PlayerGenerator::new_provisional(
        RasterPoint {
            h_clock: 90,
            v_line: 260,
        },
        BatSize::Large,
    );
    assert_eq!(
        TennisGeometry::new_provisional(variant, invalid),
        Err(InvalidTennisGeometry::Bats)
    );
    let mut invalid = fixture();
    invalid.bottom_boundary.top = 10;
    assert_eq!(
        TennisGeometry::new_provisional(variant, invalid),
        Err(InvalidTennisGeometry::PlayableArea)
    );

    let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    let before = chip.clone();
    assert_eq!(
        chip.set_provisional_tennis_geometry(geometry),
        Err(InvalidTennisGeometry::VariantMismatch)
    );
    assert_eq!(chip, before);
}

fn paddle(value: f64) -> NormalisedPaddle {
    NormalisedPaddle::new(value).unwrap()
}

fn bat_top(chip: &Ay38500, side: PlayerSide) -> u16 {
    chip.tennis_state()
        .geometry()
        .unwrap()
        .bat(side)
        .bounds()
        .top
}

#[test]
fn normalized_paddles_map_to_independent_legal_raster_positions() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
        let mut chip = Ay38500::new(variant);
        chip.set_provisional_tennis_geometry(geometry).unwrap();
        for (drive, height, centre, maximum) in
            [(PinDrive::Low, 14, 26, 46), (PinDrive::High, 28, 19, 32)]
        {
            chip.drive(DigitalInputPin::BatSize, drive);
            for (value, expected_top) in [(0.0, 6), (0.5, centre), (1.0, maximum)] {
                let previous_right = bat_top(&chip, PlayerSide::Right);
                chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(value))
                    .unwrap();
                assert_eq!(bat_top(&chip, PlayerSide::Left), expected_top);
                assert_eq!(bat_top(&chip, PlayerSide::Right), previous_right);
                chip.set_paddle_position(PaddleInputPin::RightBat, paddle(value))
                    .unwrap();
                assert_eq!(bat_top(&chip, PlayerSide::Right), expected_top);
                assert_eq!(bat_top(&chip, PlayerSide::Left), expected_top);
                let before = chip.clone();
                chip.set_paddle_position(PaddleInputPin::RightBat, paddle(value))
                    .unwrap();
                assert_eq!(chip, before);
            }

            for (pin, side) in [
                (PaddleInputPin::LeftBat, PlayerSide::Left),
                (PaddleInputPin::RightBat, PlayerSide::Right),
            ] {
                let mut last = 6;
                for step in 0..=1000 {
                    chip.set_paddle_position(pin, paddle(f64::from(step) / 1000.0))
                        .unwrap();
                    let top = bat_top(&chip, side);
                    assert!(top >= last);
                    assert!(top >= 6 && top + height <= 60);
                    last = top;
                }
            }
        }
    }
}

#[test]
fn paddle_position_changes_player_video_at_the_current_raster() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
        let mut chip = Ay38500::new(variant);
        chip.set_provisional_tennis_geometry(geometry).unwrap();
        chip.run_clocks(6 * 128 + 15);
        let before = *chip.timing();
        assert_eq!(chip.video_sample().left_player, Some(false));
        chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(0.0))
            .unwrap();
        assert_eq!(chip.video_sample().left_player, Some(true));
        assert_eq!(*chip.timing(), before);
        chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(1.0))
            .unwrap();
        assert_eq!(chip.video_sample().left_player, Some(false));
        assert_eq!(*chip.timing(), before);
        chip.set_paddle_position(PaddleInputPin::RightBat, paddle(0.5))
            .unwrap();
        for _ in 0..variant.clocks_per_frame() {
            let raster = chip.timing().raster_position();
            let geometry = chip.tennis_state().geometry().unwrap();
            let sample = chip.video_sample();
            assert_eq!(
                sample.left_player,
                Some(geometry.bat(PlayerSide::Left).output(raster))
            );
            assert_eq!(
                sample.right_player,
                Some(geometry.bat(PlayerSide::Right).output(raster))
            );
            chip.clock();
        }
    }
}

#[test]
fn paddle_rounds_half_lines_down_and_handles_exact_fit() {
    let variant = ChipVariant::Ay38500;
    let mut odd_travel = fixture();
    odd_travel.bottom_boundary.top = 61;
    let geometry = TennisGeometry::new_provisional(variant, odd_travel).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry).unwrap();
    chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(0.5))
        .unwrap();
    assert_eq!(bat_top(&chip, PlayerSide::Left), 27);

    let mut exact_fit = fixture();
    exact_fit.bottom_boundary.top = 34;
    let geometry = TennisGeometry::new_provisional(variant, exact_fit).unwrap();
    chip.drive(DigitalInputPin::BatSize, PinDrive::High);
    chip.set_provisional_tennis_geometry(geometry).unwrap();
    for value in [0.0, 0.5, 1.0] {
        chip.set_paddle_position(PaddleInputPin::RightBat, paddle(value))
            .unwrap();
        assert_eq!(bat_top(&chip, PlayerSide::Right), 6);
    }
}

#[test]
fn invalid_paddle_inputs_and_unusable_geometry_are_rejected() {
    for value in [-0.01, 1.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(NormalisedPaddle::new(value).is_err());
    }
    let variant = ChipVariant::Ay38500;
    let mut chip = Ay38500::new(variant);
    let before = chip.clone();
    assert_eq!(
        chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(0.5)),
        Err(PaddlePositionError::GeometryNotConfigured)
    );
    assert_eq!(chip, before);

    let mut short_court = fixture();
    short_court.bottom_boundary.top = 26;
    assert_eq!(
        TennisGeometry::new_provisional(variant, short_court),
        Err(InvalidTennisGeometry::BatTravel)
    );
}

#[test]
fn pin_13_selects_shared_bat_size_and_video_height() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
        let mut chip = Ay38500::new(variant);
        chip.set_provisional_tennis_geometry(geometry).unwrap();
        for (drive, level, height) in [
            (PinDrive::Open, PinLevel::High, 28),
            (PinDrive::Low, PinLevel::Low, 14),
            (PinDrive::High, PinLevel::High, 28),
            (PinDrive::Low, PinLevel::Low, 14),
            (PinDrive::Open, PinLevel::High, 28),
        ] {
            chip.drive(DigitalInputPin::BatSize, drive);
            assert_eq!(chip.input_drive(DigitalInputPin::BatSize), drive);
            assert_eq!(chip.resolved_input(DigitalInputPin::BatSize), level);
            let geometry = chip.tennis_state().geometry().unwrap();
            for side in [PlayerSide::Left, PlayerSide::Right] {
                assert_eq!(geometry.bat(side).bounds().height_lines, height);
            }
            let mut left_samples = 0;
            let mut right_samples = 0;
            for _ in 0..variant.clocks_per_frame() {
                let sample = chip.video_sample();
                let raster = chip.timing().raster_position();
                let geometry = chip.tennis_state().geometry().unwrap();
                assert_eq!(
                    sample.left_player,
                    Some(geometry.bat(PlayerSide::Left).output(raster))
                );
                assert_eq!(
                    sample.right_player,
                    Some(geometry.bat(PlayerSide::Right).output(raster))
                );
                left_samples += u16::from(sample.left_player == Some(true));
                right_samples += u16::from(sample.right_player == Some(true));
                chip.clock();
            }
            assert_eq!(left_samples, height);
            assert_eq!(right_samples, height);
        }
    }
}

#[test]
fn bat_size_changes_preserve_paddle_inputs_and_update_current_video() {
    let variant = ChipVariant::Ay38500;
    let geometry = TennisGeometry::new_provisional(variant, fixture()).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry.clone())
        .unwrap();
    chip.set_paddle_position(PaddleInputPin::LeftBat, paddle(0.35))
        .unwrap();
    chip.set_paddle_position(PaddleInputPin::RightBat, paddle(1.0))
        .unwrap();
    assert_eq!(bat_top(&chip, PlayerSide::Left), 20);
    assert_eq!(bat_top(&chip, PlayerSide::Right), 46);
    chip.run_clocks(35 * 128 + 15);
    assert_eq!(chip.video_sample().left_player, Some(false));
    let timing = *chip.timing();
    chip.drive(DigitalInputPin::BatSize, PinDrive::High);
    assert_eq!(*chip.timing(), timing);
    assert_eq!(bat_top(&chip, PlayerSide::Left), 15);
    assert_eq!(bat_top(&chip, PlayerSide::Right), 32);
    assert_eq!(chip.video_sample().left_player, Some(true));
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    assert_eq!(bat_top(&chip, PlayerSide::Left), 20);
    assert_eq!(bat_top(&chip, PlayerSide::Right), 46);
    assert_eq!(chip.video_sample().left_player, Some(false));

    chip.set_provisional_tennis_geometry(geometry).unwrap();
    assert_eq!(bat_top(&chip, PlayerSide::Left), 20);
    assert_eq!(bat_top(&chip, PlayerSide::Right), 46);
}

#[test]
fn size_change_clamps_uncontrolled_fixture_bats_when_needed() {
    let variant = ChipVariant::Ay38500;
    let mut setup = fixture();
    setup.left_bat = PlayerGenerator::new_provisional(
        RasterPoint {
            h_clock: 15,
            v_line: 46,
        },
        BatSize::Small,
    );
    let geometry = TennisGeometry::new_provisional(variant, setup).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry).unwrap();
    assert_eq!(bat_top(&chip, PlayerSide::Left), 46);
    chip.drive(DigitalInputPin::BatSize, PinDrive::High);
    assert_eq!(bat_top(&chip, PlayerSide::Left), 32);
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    assert_eq!(bat_top(&chip, PlayerSide::Left), 32);
}
