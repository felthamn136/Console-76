use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{
    InvalidSquashCourtGeometry, ProvisionalSquashCourtGeometry, SquashCourtGeometry,
};
use ay3_core::game::{GameState, ResolvedGameSelection, SquashState};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};

fn court(variant: ChipVariant) -> SquashCourtGeometry {
    SquashCourtGeometry::new_provisional(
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
    .unwrap()
}

fn score_fixture() -> ScoreGenerator {
    ScoreGenerator::new_provisional(
        ScoreGeometry {
            left_origin: RasterPoint {
                h_clock: 0,
                v_line: 0,
            },
            right_origin: RasterPoint {
                h_clock: 32,
                v_line: 0,
            },
        },
        std::array::from_fn(|value| {
            Some(ScoreGlyph::new_provisional(vec![RasterRect {
                left: u8::try_from(value).expect("score glyph index fits in a raster clock"),
                top: 0,
                width_clocks: 1,
                height_lines: 1,
            }]))
        }),
        ScoreValue::ZERO,
        ScoreValue::ZERO,
    )
}

#[test]
fn squash_state_keeps_player_unknown_and_fixtures_static() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant).with_provisional_score(score_fixture());
        assert_eq!(chip.squash_state(), &SquashState::new());
        assert_eq!(chip.squash_state(), &SquashState::default());
        assert_eq!(chip.squash_state().enabled_player(), None);
        assert_eq!(chip.squash_state().paddle(PlayerSide::Left), None);
        assert_eq!(chip.squash_state().paddle(PlayerSide::Right), None);
        assert_eq!(
            chip.squash_state().score(PlayerSide::Left),
            ScoreValue::ZERO
        );
        assert_eq!(
            chip.squash_state().score(PlayerSide::Right),
            ScoreValue::ZERO
        );
        chip.drive(DigitalInputPin::Squash, PinDrive::Low);
        chip.set_provisional_squash_court(court(variant)).unwrap();
        let left = NormalisedPaddle::new(0.25).unwrap();
        let right = NormalisedPaddle::new(0.75).unwrap();
        let video = chip.video_sample();
        chip.set_paddle_position(PaddleInputPin::LeftBat, left)
            .unwrap();
        chip.set_paddle_position(PaddleInputPin::RightBat, right)
            .unwrap();
        assert_eq!(chip.video_sample(), video);
        chip.set_score(PlayerSide::Left, ScoreValue::try_from(3).unwrap())
            .unwrap();
        chip.set_score(PlayerSide::Right, ScoreValue::try_from(7).unwrap())
            .unwrap();
        let ball = BallState::new(
            RasterPosition::new(variant, 35, 40).unwrap(),
            HorizontalDirection::Left,
            VerticalDirection::Up,
            BallAngle::Degrees40,
        );
        chip.set_squash_ball_state(ball).unwrap();
        chip.run_clocks(3);
        assert_eq!(chip.video_sample().score_field, Some(true));
        let expected = chip.squash_state().clone();
        assert_eq!(expected.paddle(PlayerSide::Left), Some(left));
        assert_eq!(expected.paddle(PlayerSide::Right), Some(right));
        assert_eq!(expected.score(PlayerSide::Left).get(), 3);
        assert_eq!(expected.score(PlayerSide::Right).get(), 7);
        assert_eq!(expected.ball(), Some(&ball));
        assert_eq!(chip.snapshot().squash, expected);
        assert!(matches!(chip.game_state(), Some(GameState::Squash(state)) if state == &expected));

        for pin in [
            DigitalInputPin::BallSpeed,
            DigitalInputPin::BatSize,
            DigitalInputPin::BallAngles,
            DigitalInputPin::Reset,
        ] {
            chip.drive(pin, PinDrive::Low);
        }
        chip.drive_manual_serve_action(PinDrive::Low);
        chip.run_clocks(40_000);
        assert_eq!(chip.squash_state(), &expected);
        assert_eq!(chip.squash_state().enabled_player(), None);
        assert!(chip.game_observations().is_empty());
        assert_eq!(chip.input_drive(DigitalInputPin::Squash), PinDrive::Low);

        chip.drive(DigitalInputPin::Practice, PinDrive::Low);
        assert_eq!(
            chip.game_selection(),
            ResolvedGameSelection::Invalid { mask: 12 }
        );
        chip.run_clocks(10);
        chip.drive(DigitalInputPin::Practice, PinDrive::Open);
        assert_eq!(chip.squash_state(), &expected);
    }
}

#[test]
fn squash_court_and_ball_share_video_fixtures_without_inventing_geometry() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let court = court(variant);
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Squash, PinDrive::Low);
        chip.set_provisional_squash_court(court.clone()).unwrap();
        assert_eq!(chip.squash_state().court(), Some(&court));
        let ball = BallState::new(
            RasterPosition::new(variant, 35, 40).unwrap(),
            HorizontalDirection::Left,
            VerticalDirection::Down,
            BallAngle::Degrees20,
        );
        chip.set_squash_ball_state(ball).unwrap();
        for (h, v) in [(8, 4), (8, 20), (35, 40), (8, 100)] {
            let clock = u64::from(v) * u64::from(variant.clocks_per_line()) + u64::from(h);
            chip.run_clocks(clock - chip.timing().master_clock());
            let raster = RasterPosition::new(variant, h, v).unwrap();
            assert_eq!(
                chip.video_sample().score_field,
                Some(court.field().output(raster))
            );
            assert_eq!(
                chip.video_sample().ball,
                Some(BallGenerator::from_state(ball).output(raster))
            );
        }
        let independent = chip
            .clone()
            .with_provisional_field(FieldGenerator::new_provisional(vec![]));
        assert!(independent.squash_state().court().is_none());
        let static_ball = chip
            .clone()
            .with_provisional_ball(BallGenerator::from_state(ball));
        assert!(static_ball.squash_state().ball().is_none());
        chip.set_provisional_practice_court(court.clone()).unwrap();
        assert!(chip.squash_state().court().is_none());
        assert_eq!(chip.practice_state().court(), Some(&court));
        chip.set_provisional_practice_bat(PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock: 90,
                v_line: 20,
            },
            BatSize::Large,
        ))
        .unwrap();
        let right = NormalisedPaddle::new(0.75).unwrap();
        chip.set_paddle_position(PaddleInputPin::RightBat, right)
            .unwrap();
        chip.set_provisional_squash_court(court.clone()).unwrap();
        assert!(chip.practice_state().court().is_none());
        assert_eq!(chip.squash_state().court(), Some(&court));
        assert_eq!(chip.squash_state().paddle(PlayerSide::Right), Some(right));
    }
}

#[test]
fn squash_court_rejects_variant_mismatch_without_mutation() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    chip.set_provisional_squash_court(court(ChipVariant::Ay38500))
        .unwrap();
    let before = chip.clone();
    assert_eq!(
        chip.set_provisional_squash_court(court(ChipVariant::Ay38500_1)),
        Err(InvalidSquashCourtGeometry::VariantMismatch)
    );
    assert_eq!(chip, before);
    let mut shorter = Ay38500::new(ChipVariant::Ay38500_1);
    let off_raster = BallState::new(
        RasterPosition::new(ChipVariant::Ay38500, 50, 300).unwrap(),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    let before = shorter.clone();
    assert!(shorter.set_squash_ball_state(off_raster).is_err());
    assert_eq!(shorter, before);
}
