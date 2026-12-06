use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{
    InvalidSquashCourtGeometry, ProvisionalSquashCourtGeometry, ProvisionalTennisGeometry,
    SquashCourtGeometry, TennisGeometry,
};
use ay3_core::game::practice::InvalidPracticeBat;
use ay3_core::game::{BallContact, GameObservation, GameState, PracticePhase, PracticeState};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::PaddleInputPin;
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};

fn fixture() -> ProvisionalSquashCourtGeometry {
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
    }
}

fn tennis_geometry(variant: ChipVariant) -> TennisGeometry {
    let court = fixture();
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 20,
            },
            BatSize::Large,
        )
    };
    TennisGeometry::new_provisional(
        variant,
        ProvisionalTennisGeometry {
            top_boundary: court.top_boundary,
            bottom_boundary: court.bottom_boundary,
            other_field_elements: vec![],
            left_bat: bat(15),
            right_bat: bat(90),
            left_scoring_plane: 8,
            right_scoring_plane: 100,
        },
    )
    .unwrap()
}

#[test]
fn practice_state_and_court_use_the_same_field_fixture() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let fixture = fixture();
        let court = SquashCourtGeometry::new_provisional(variant, fixture).unwrap();
        assert_eq!(
            court.field().elements(),
            &[
                fixture.left_wall,
                fixture.top_boundary,
                fixture.bottom_boundary
            ]
        );
        assert_eq!(court.left_wall(), fixture.left_wall);
        assert_eq!(court.top_boundary(), fixture.top_boundary);
        assert_eq!(court.bottom_boundary(), fixture.bottom_boundary);

        let mut chip = Ay38500::new(variant);
        assert_eq!(chip.practice_state(), &PracticeState::new());
        assert_eq!(chip.practice_state(), &PracticeState::default());
        assert_eq!(chip.practice_state().phase(), PracticePhase::Reset);
        assert_eq!(chip.practice_state().score().get(), 0);
        assert!(chip.practice_state().ball().is_none());
        assert!(chip.practice_state().paddle().is_none());
        chip.drive(DigitalInputPin::Practice, PinDrive::Low);
        chip.set_provisional_practice_court(court.clone()).unwrap();
        assert!(matches!(chip.game_state(), Some(GameState::Practice(_))));
        assert_eq!(chip.practice_state().court(), Some(&court));

        for (h, v, expected) in [(8, 4, true), (8, 20, true), (40, 30, false), (8, 100, true)] {
            let clock = u64::from(v) * u64::from(variant.clocks_per_line()) + u64::from(h);
            chip.run_clocks(clock - chip.timing().master_clock());
            let position = RasterPosition::new(variant, h, v).unwrap();
            assert_eq!(court.field().output(position), expected);
            assert_eq!(chip.video_sample().score_field, Some(expected));
        }
        assert_eq!(chip.practice_state().phase(), PracticePhase::Reset);
        assert!(chip.game_observations().is_empty());
        chip.drive(DigitalInputPin::Practice, PinDrive::Open);
        chip.drive(DigitalInputPin::Squash, PinDrive::Low);
        assert_eq!(chip.practice_state().court(), Some(&court));
        assert!(matches!(chip.game_state(), Some(GameState::Squash(_))));
    }
}

#[test]
fn rejects_invalid_court_fixtures_without_guessing_positions() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut invalid = fixture();
        invalid.left_wall.height_lines = 0;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, invalid),
            Err(InvalidSquashCourtGeometry::OutOfRaster)
        );
        let mut invalid = fixture();
        invalid.bottom_boundary.top = u16::try_from(variant.lines_per_frame()).unwrap();
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, invalid),
            Err(InvalidSquashCourtGeometry::OutOfRaster)
        );
        let mut invalid = fixture();
        invalid.bottom_boundary.top = invalid.top_boundary.top + 1;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, invalid),
            Err(InvalidSquashCourtGeometry::Boundaries)
        );
        let mut invalid = fixture();
        invalid.left_wall.height_lines = 10;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, invalid),
            Err(InvalidSquashCourtGeometry::LeftWall)
        );
        let mut invalid = fixture();
        invalid.top_boundary.left = 10;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, invalid),
            Err(InvalidSquashCourtGeometry::LeftWall)
        );
        let mut touching = fixture();
        touching.left_wall.top = 6;
        touching.left_wall.height_lines = 94;
        assert!(SquashCourtGeometry::new_provisional(variant, touching).is_ok());
        touching.top_boundary.left = 9;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, touching),
            Err(InvalidSquashCourtGeometry::LeftWall)
        );
        let mut touching = fixture();
        touching.left_wall.height_lines = 96;
        assert!(SquashCourtGeometry::new_provisional(variant, touching).is_ok());
        touching.bottom_boundary.left = 9;
        assert_eq!(
            SquashCourtGeometry::new_provisional(variant, touching),
            Err(InvalidSquashCourtGeometry::LeftWall)
        );
    }
}

#[test]
fn court_replacement_and_variant_mismatch_preserve_geometry_invariants() {
    let variant = ChipVariant::Ay38500;
    let court = SquashCourtGeometry::new_provisional(variant, fixture()).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.set_provisional_tennis_geometry(tennis_geometry(variant))
        .unwrap();
    chip.set_provisional_practice_court(court.clone()).unwrap();
    assert!(chip.tennis_state().geometry().is_none());
    assert_eq!(chip.practice_state().court(), Some(&court));

    let wrong = SquashCourtGeometry::new_provisional(ChipVariant::Ay38500_1, fixture()).unwrap();
    let before = chip.clone();
    assert_eq!(
        chip.set_provisional_practice_court(wrong),
        Err(InvalidSquashCourtGeometry::VariantMismatch)
    );
    assert_eq!(chip, before);

    let independent = chip
        .clone()
        .with_provisional_field(FieldGenerator::new_provisional(vec![]));
    assert!(independent.practice_state().court().is_none());
    chip.set_provisional_tennis_geometry(tennis_geometry(variant))
        .unwrap();
    assert!(chip.practice_state().court().is_none());
    chip.set_provisional_squash_court(court).unwrap();
    chip.set_provisional_tennis_geometry(tennis_geometry(variant))
        .unwrap();
    assert!(chip.squash_state().court().is_none());
}

#[test]
fn practice_bat_validation_is_atomic_and_uses_actual_video_geometry() {
    let variant = ChipVariant::Ay38500;
    let court = SquashCourtGeometry::new_provisional(variant, fixture()).unwrap();
    let player = |x, y| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock: x,
                v_line: y,
            },
            BatSize::Small,
        )
    };
    let mut chip = Ay38500::new(variant);
    assert_eq!(
        chip.set_provisional_practice_bat(player(90, 20)),
        Err(InvalidPracticeBat::CourtNotConfigured)
    );
    chip.set_provisional_practice_court(court).unwrap();
    chip.set_provisional_practice_bat(player(90, 20)).unwrap();
    let before = chip.clone();
    assert_eq!(
        chip.set_provisional_practice_bat(player(9, 20)),
        Err(InvalidPracticeBat::BatTravel)
    );
    assert_eq!(chip, before);
    assert_eq!(
        chip.set_provisional_practice_bat(player(100, 20)),
        Err(InvalidPracticeBat::BatOutsideCourt)
    );
    assert_eq!(chip, before);
    chip.set_paddle_position(
        PaddleInputPin::RightBat,
        NormalisedPaddle::new(1.0).unwrap(),
    )
    .unwrap();
    assert_eq!(chip.practice_state().bat().unwrap().bounds().top, 72);
    chip.run_clocks(72 * u64::from(variant.clocks_per_line()) + 90);
    assert_eq!(chip.video_sample().right_player, Some(true));
    assert_eq!(chip.video_sample().left_player, Some(false));
    let independent = chip.with_provisional_player(PlayerSide::Right, player(90, 20));
    assert!(independent.practice_state().bat().is_none());

    let mut short = fixture();
    short.bottom_boundary.top = 30;
    let mut chip = Ay38500::new(variant);
    chip.set_provisional_practice_court(
        SquashCourtGeometry::new_provisional(variant, short).unwrap(),
    )
    .unwrap();
    assert_eq!(
        chip.set_provisional_practice_bat(player(90, 20)),
        Err(InvalidPracticeBat::BatTravel)
    );
}

#[test]
fn wall_and_bat_contacts_require_visible_overlap() {
    let variant = ChipVariant::Ay38500;
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Practice, PinDrive::Low);
    chip.set_provisional_practice_court(
        SquashCourtGeometry::new_provisional(variant, fixture()).unwrap(),
    )
    .unwrap();
    chip.set_provisional_practice_bat(PlayerGenerator::new_provisional(
        RasterPoint {
            h_clock: 90,
            v_line: 20,
        },
        BatSize::Large,
    ))
    .unwrap();
    // At y=102 the ball touches the wall's lower edge but does not overlap it.
    let mut ball = BallState::new(
        RasterPosition::new(variant, 10, 102).unwrap(),
        HorizontalDirection::Left,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    chip.set_practice_ball_state(ball).unwrap();
    chip.clock();
    assert_eq!(
        chip.practice_state().ball().unwrap().horizontal_direction(),
        HorizontalDirection::Left
    );
    assert!(!chip.game_observations().iter().any(|o| matches!(o,
        GameObservation::Contact(c) if c.kind == BallContact::LeftWall)));
    // A ball ending exactly at the bat's top has no vertical overlap.
    let mut ball = BallState::new(
        RasterPosition::new(variant, 87, 15).unwrap(),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    chip.set_practice_ball_state(ball).unwrap();
    chip.clock();
    assert_eq!(chip.practice_state().phase(), PracticePhase::PointScored);
    assert_eq!(chip.practice_state().score().get(), 1);
    assert!(!chip.game_observations().iter().any(|o| matches!(o,
        GameObservation::Contact(c) if c.kind == BallContact::RightBat)));
}

#[test]
fn pending_manual_serve_waits_for_complete_geometry() {
    let variant = ChipVariant::Ay38500;
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Practice, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    chip.drive_manual_serve_action(PinDrive::Low);
    chip.clock();
    assert!(chip.practice_state().manual_serve_pending());
    assert!(chip.practice_state().ball().is_none());
    chip.set_provisional_practice_court(
        SquashCourtGeometry::new_provisional(variant, fixture()).unwrap(),
    )
    .unwrap();
    chip.clock();
    assert!(chip.practice_state().manual_serve_pending());
    chip.set_provisional_practice_bat(PlayerGenerator::new_provisional(
        RasterPoint {
            h_clock: 90,
            v_line: 20,
        },
        BatSize::Large,
    ))
    .unwrap();
    chip.clock();
    assert_eq!(chip.practice_state().phase(), PracticePhase::Playing);
    assert!(!chip.practice_state().manual_serve_pending());
    assert!(chip.practice_state().ball().is_some());
}
