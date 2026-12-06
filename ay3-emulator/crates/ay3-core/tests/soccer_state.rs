use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{ProvisionalSquashCourtGeometry, SquashCourtGeometry};
use ay3_core::game::soccer::{
    InvalidSoccerSideGeometry, ProvisionalSoccerObject, SoccerSideGeometry,
};
use ay3_core::game::{GameState, ResolvedGameSelection, SoccerPhase, SoccerState};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::geometry::RasterRect;
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::ScoreValue;

fn object(h_clock: u8, top_at_zero: u16, top_at_one: u16) -> ProvisionalSoccerObject {
    ProvisionalSoccerObject {
        h_clock,
        top_at_zero,
        top_at_one,
    }
}

#[test]
fn soccer_sides_derive_both_objects_from_only_two_shared_inputs() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let left_geometry =
            SoccerSideGeometry::new_provisional(variant, object(20, 10, 110), object(85, 20, 100))
                .unwrap();
        let right_geometry =
            SoccerSideGeometry::new_provisional(variant, object(108, 10, 110), object(40, 100, 20))
                .unwrap();
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        assert_eq!(chip.game_selection(), ResolvedGameSelection::Soccer);
        assert_eq!(chip.input_drive(DigitalInputPin::Soccer), PinDrive::Low);
        assert!(matches!(chip.game_state(), Some(GameState::Soccer(_))));
        assert_eq!(
            chip.soccer_side(PlayerSide::Left).objects(&left_geometry),
            Ok(None)
        );
        assert_eq!(
            chip.soccer_side(PlayerSide::Right).objects(&right_geometry),
            Ok(None)
        );

        let left = NormalisedPaddle::new(0.25).unwrap();
        let right = NormalisedPaddle::new(0.75).unwrap();
        chip.set_paddle_position(PaddleInputPin::LeftBat, left)
            .unwrap();
        chip.set_paddle_position(PaddleInputPin::RightBat, right)
            .unwrap();
        assert_eq!(
            chip.snapshot().paddle_inputs,
            [
                (PaddleInputPin::LeftBat, Some(left)),
                (PaddleInputPin::RightBat, Some(right)),
            ]
        );
        let left_side = chip.soccer_side(PlayerSide::Left);
        assert_eq!(left_side.side(), PlayerSide::Left);
        assert_eq!(left_side.paddle(), Some(left));
        let left_objects = left_side.objects(&left_geometry).unwrap().unwrap();
        let right_side = chip.soccer_side(PlayerSide::Right);
        assert_eq!(right_side.paddle(), Some(right));
        let right_objects = right_side.objects(&right_geometry).unwrap().unwrap();
        assert_eq!(
            (
                left_objects.goalkeeper.bounds().top,
                left_objects.forward.bounds().top
            ),
            (35, 40)
        );
        assert_eq!(
            (
                right_objects.goalkeeper.bounds().top,
                right_objects.forward.bounds().top
            ),
            (85, 40)
        );
        assert_eq!(left_objects.goalkeeper.bounds().left, 20);
        assert_eq!(left_objects.forward.bounds().left, 85);
        assert_eq!(right_objects.goalkeeper.bounds().left, 108);
        assert_eq!(right_objects.forward.bounds().left, 40);

        chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
        let small = chip
            .soccer_side(PlayerSide::Left)
            .objects(&left_geometry)
            .unwrap()
            .unwrap();
        assert_eq!(small.goalkeeper.bounds().height_lines, 14);
        assert_eq!(small.forward.bounds().height_lines, 14);
        let right_small = chip
            .soccer_side(PlayerSide::Right)
            .objects(&right_geometry)
            .unwrap()
            .unwrap();
        assert_eq!(right_small.goalkeeper.bounds().height_lines, 14);
        assert_eq!(right_small.forward.bounds().height_lines, 14);
        chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(1.0).unwrap())
            .unwrap();
        let changed = chip
            .soccer_side(PlayerSide::Left)
            .objects(&left_geometry)
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                changed.goalkeeper.bounds().top,
                changed.forward.bounds().top
            ),
            (110, 100)
        );
        assert_eq!(
            chip.soccer_side(PlayerSide::Right)
                .objects(&right_geometry)
                .unwrap(),
            Some(right_small)
        );
    }
}

#[test]
fn soccer_views_follow_existing_shared_paddles_across_game_selection() {
    let variant = ChipVariant::Ay38500;
    let court = SquashCourtGeometry::new_provisional(
        variant,
        ProvisionalSquashCourtGeometry {
            left_wall: RasterRect {
                left: 8,
                top: 4,
                width_clocks: 1,
                height_lines: 98,
            },
            top_boundary: RasterRect {
                left: 8,
                top: 4,
                width_clocks: 92,
                height_lines: 2,
            },
            bottom_boundary: RasterRect {
                left: 8,
                top: 100,
                width_clocks: 92,
                height_lines: 2,
            },
        },
    )
    .unwrap();
    let mut chip = Ay38500::new(variant);
    chip.set_provisional_squash_court(court).unwrap();
    let left = NormalisedPaddle::new(0.2).unwrap();
    chip.set_paddle_position(PaddleInputPin::LeftBat, left)
        .unwrap();
    chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
    assert_eq!(chip.soccer_side(PlayerSide::Left).paddle(), Some(left));
    let before_video = chip.video_sample();
    let right = NormalisedPaddle::new(0.8).unwrap();
    chip.set_paddle_position(PaddleInputPin::RightBat, right)
        .unwrap();
    assert_eq!(chip.soccer_side(PlayerSide::Right).paddle(), Some(right));
    assert_eq!(chip.squash_state().paddle(PlayerSide::Right), Some(right));
    assert_eq!(chip.video_sample(), before_video);
}

#[test]
fn soccer_geometry_rejects_out_of_raster_and_variant_mismatch() {
    let variant = ChipVariant::Ay38500_1;
    let good = object(20, 0, 234);
    assert_eq!(
        SoccerSideGeometry::new_provisional(variant, good, object(128, 0, 100)),
        Err(InvalidSoccerSideGeometry::OutOfRaster)
    );
    assert_eq!(
        SoccerSideGeometry::new_provisional(variant, good, object(40, 235, 0)),
        Err(InvalidSoccerSideGeometry::OutOfRaster)
    );
    let fixture =
        SoccerSideGeometry::new_provisional(ChipVariant::Ay38500, good, object(40, 0, 250))
            .unwrap();
    let chip = Ay38500::new(variant);
    assert_eq!(
        chip.soccer_side(PlayerSide::Left).objects(&fixture),
        Err(InvalidSoccerSideGeometry::VariantMismatch)
    );
}

#[test]
fn soccer_ball_remains_static_without_geometry() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant);
        assert_eq!(chip.soccer_state(), &SoccerState::new());
        assert_eq!(chip.soccer_state(), &SoccerState::default());
        assert_eq!(chip.soccer_state().phase(), SoccerPhase::Reset);
        for side in [PlayerSide::Left, PlayerSide::Right] {
            assert_eq!(chip.soccer_state().score(side), ScoreValue::ZERO);
        }
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        let ball = BallState::new(
            RasterPosition::new(variant, 30, 40).unwrap(),
            HorizontalDirection::Right,
            VerticalDirection::Down,
            BallAngle::Degrees40,
        );
        chip.set_soccer_ball_state(ball).unwrap();
        let expected = chip.soccer_state().clone();
        chip.drive(DigitalInputPin::BallSpeed, PinDrive::Low);
        chip.drive(DigitalInputPin::BallAngles, PinDrive::Low);
        chip.drive_manual_serve_action(PinDrive::Low);
        chip.run_clocks(40_000);
        assert_eq!(chip.soccer_state(), &expected);
        assert_eq!(chip.snapshot().soccer, expected);
        assert!(chip.game_observations().is_empty());
        let independent = chip.with_provisional_ball(BallGenerator::from_state(ball));
        assert!(independent.soccer_state().ball().is_none());
    }
}
