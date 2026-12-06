use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{
    GoalGeometry, InvalidSoccerGeometry, ProvisionalSoccerGeometry, ProvisionalSquashCourtGeometry,
    SoccerGeometry, SquashCourtGeometry, VerticalSpan,
};
use ay3_core::game::soccer::{
    InvalidSoccerSideGeometry, ProvisionalSoccerObject, SoccerSideGeometry,
};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::RasterRect;
use ay3_core::video::player::PlayerSide;

fn object(h_clock: u8, top_at_zero: u16, top_at_one: u16) -> ProvisionalSoccerObject {
    ProvisionalSoccerObject {
        h_clock,
        top_at_zero,
        top_at_one,
    }
}

fn goal(x: u8) -> GoalGeometry {
    GoalGeometry {
        upper_post: RasterRect {
            left: x,
            top: 5,
            width_clocks: 1,
            height_lines: 25,
        },
        lower_post: RasterRect {
            left: x,
            top: 80,
            width_clocks: 1,
            height_lines: 32,
        },
        opening: VerticalSpan {
            top: 30,
            bottom: 80,
        },
    }
}

fn fixture(variant: ChipVariant) -> ProvisionalSoccerGeometry {
    ProvisionalSoccerGeometry {
        top_boundary: RasterRect {
            left: 10,
            top: 5,
            width_clocks: 101,
            height_lines: 2,
        },
        bottom_boundary: RasterRect {
            left: 10,
            top: 110,
            width_clocks: 101,
            height_lines: 2,
        },
        centre_line: RasterRect {
            left: 60,
            top: 7,
            width_clocks: 1,
            height_lines: 103,
        },
        left_goal: goal(10),
        right_goal: goal(110),
        left_side: SoccerSideGeometry::new_provisional(
            variant,
            object(20, 10, 70),
            object(85, 15, 75),
        )
        .unwrap(),
        right_side: SoccerSideGeometry::new_provisional(
            variant,
            object(100, 10, 70),
            object(40, 75, 15),
        )
        .unwrap(),
    }
}

#[test]
fn soccer_field_goals_and_objects_share_semantic_raster_geometry() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let fixture = fixture(variant);
        let geometry = SoccerGeometry::new_provisional(variant, fixture.clone()).unwrap();
        assert_eq!(geometry.top_boundary(), fixture.top_boundary);
        assert_eq!(geometry.bottom_boundary(), fixture.bottom_boundary);
        assert_eq!(geometry.centre_line(), fixture.centre_line);
        assert_eq!(geometry.goal(PlayerSide::Left), fixture.left_goal);
        assert_eq!(geometry.goal(PlayerSide::Right), fixture.right_goal);
        assert_eq!(
            geometry.field().elements(),
            &[
                fixture.top_boundary,
                fixture.bottom_boundary,
                fixture.centre_line,
                fixture.left_goal.upper_post,
                fixture.left_goal.lower_post,
                fixture.right_goal.upper_post,
                fixture.right_goal.lower_post,
            ]
        );
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        chip.set_provisional_soccer_geometry(geometry.clone())
            .unwrap();
        assert_eq!(chip.soccer_state().geometry(), Some(&geometry));
        assert_eq!(chip.snapshot().soccer.geometry(), Some(&geometry));
        assert_eq!(
            geometry.side_objects(chip.soccer_side(PlayerSide::Left)),
            Ok(None)
        );
        chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(0.0).unwrap())
            .unwrap();
        chip.set_paddle_position(
            PaddleInputPin::RightBat,
            NormalisedPaddle::new(1.0).unwrap(),
        )
        .unwrap();
        let left = geometry
            .side_objects(chip.soccer_side(PlayerSide::Left))
            .unwrap()
            .unwrap();
        let right = geometry
            .side_objects(chip.soccer_side(PlayerSide::Right))
            .unwrap()
            .unwrap();
        assert_eq!(
            (left.goalkeeper.bounds().left, left.goalkeeper.bounds().top),
            (20, 10)
        );
        assert_eq!(
            (left.forward.bounds().left, left.forward.bounds().top),
            (85, 15)
        );
        assert_eq!(
            (
                right.goalkeeper.bounds().left,
                right.goalkeeper.bounds().top
            ),
            (100, 70)
        );
        assert_eq!(
            (right.forward.bounds().left, right.forward.bounds().top),
            (40, 15)
        );
        chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
        let left = geometry
            .side_objects(chip.soccer_side(PlayerSide::Left))
            .unwrap()
            .unwrap();
        assert_eq!(left.goalkeeper.bounds().height_lines, 14);
        assert_eq!(left.forward.bounds().height_lines, 14);
        chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(1.0).unwrap())
            .unwrap();
        assert_eq!(
            geometry
                .side_objects(chip.soccer_side(PlayerSide::Right))
                .unwrap()
                .unwrap()
                .goalkeeper
                .bounds()
                .top,
            70
        );

        for (h, v, active) in [
            (10, 10, true),
            (10, 40, false),
            (110, 40, false),
            (10, 90, true),
            (60, 100, true),
        ] {
            let clock = u64::from(v) * u64::from(variant.clocks_per_line()) + u64::from(h);
            chip.run_clocks(clock - chip.timing().master_clock());
            let raster = RasterPosition::new(variant, h, v).unwrap();
            assert_eq!(geometry.field().output(raster), active);
            assert_eq!(chip.video_sample().score_field, Some(active));
        }
        assert!(chip.game_observations().is_empty());
        assert_eq!(chip.soccer_state().score(PlayerSide::Left).get(), 0);
    }
}

#[test]
fn soccer_geometry_rejects_bad_goals_fields_and_object_sides() {
    let variant = ChipVariant::Ay38500_1;
    let mut bad = fixture(variant);
    bad.centre_line.height_lines = 0;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::OutOfRaster)
    );
    let mut bad = fixture(variant);
    bad.top_boundary.top = u16::MAX;
    bad.top_boundary.height_lines = u16::MAX;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::OutOfRaster)
    );
    let mut bad = fixture(variant);
    bad.bottom_boundary.top = 6;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Boundaries)
    );
    let mut bad = fixture(variant);
    bad.bottom_boundary.top = 10;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Boundaries)
    );
    let mut bad = fixture(variant);
    bad.bottom_boundary.width_clocks = 10;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Boundaries)
    );
    let mut bad = fixture(variant);
    bad.left_goal.opening.bottom = bad.left_goal.opening.top;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Goals)
    );
    let mut bad = fixture(variant);
    bad.right_goal.opening.top = u16::MAX;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Goals)
    );
    let mut bad = fixture(variant);
    bad.right_goal.lower_post.left -= 1;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Goals)
    );
    let mut bad = fixture(variant);
    bad.left_goal.upper_post.width_clocks = 100;
    bad.left_goal.lower_post.width_clocks = 100;
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::Goals)
    );
    let mut bad = fixture(variant);
    bad.left_side =
        SoccerSideGeometry::new_provisional(variant, object(20, 10, 70), object(40, 10, 70))
            .unwrap();
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::ObjectSides)
    );
    let mut bad = fixture(variant);
    bad.left_side = SoccerSideGeometry::new_provisional(
        ChipVariant::Ay38500,
        object(20, 10, 70),
        object(85, 10, 70),
    )
    .unwrap();
    assert_eq!(
        SoccerGeometry::new_provisional(variant, bad),
        Err(InvalidSoccerGeometry::VariantMismatch)
    );
}

#[test]
fn soccer_geometry_accepts_raster_edges_without_overflow() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let last = u16::try_from(variant.lines_per_frame() - 1).unwrap();
        let side = |goalkeeper_x, forward_x| {
            SoccerSideGeometry::new_provisional(
                variant,
                object(goalkeeper_x, 0, last - 27),
                object(forward_x, last - 27, 0),
            )
            .unwrap()
        };
        let edge_goal = |x| GoalGeometry {
            upper_post: RasterRect {
                left: x,
                top: 1,
                width_clocks: 1,
                height_lines: 1,
            },
            lower_post: RasterRect {
                left: x,
                top: last - 1,
                width_clocks: 1,
                height_lines: 2,
            },
            opening: VerticalSpan {
                top: 2,
                bottom: last - 1,
            },
        };
        let geometry = SoccerGeometry::new_provisional(
            variant,
            ProvisionalSoccerGeometry {
                top_boundary: RasterRect {
                    left: 0,
                    top: 0,
                    width_clocks: 128,
                    height_lines: 1,
                },
                bottom_boundary: RasterRect {
                    left: 0,
                    top: last,
                    width_clocks: 128,
                    height_lines: 1,
                },
                centre_line: RasterRect {
                    left: 64,
                    top: 0,
                    width_clocks: 1,
                    height_lines: last + 1,
                },
                left_goal: edge_goal(0),
                right_goal: edge_goal(127),
                left_side: side(1, 126),
                right_side: side(126, 1),
            },
        )
        .unwrap();
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
        chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(1.0).unwrap())
            .unwrap();
        let left = geometry
            .side_objects(chip.soccer_side(PlayerSide::Left))
            .unwrap()
            .unwrap();
        assert_eq!(
            u32::from(left.goalkeeper.bounds().top)
                + u32::from(left.goalkeeper.bounds().height_lines),
            variant.lines_per_frame()
        );
        assert!(geometry
            .field()
            .output(RasterPosition::new(variant, 127, last).unwrap()));
        assert_eq!(
            geometry.side_objects(Ay38500::new(ChipVariant::Ay38500).soccer_side(PlayerSide::Left)),
            if variant == ChipVariant::Ay38500 {
                Ok(None)
            } else {
                Err(InvalidSoccerSideGeometry::VariantMismatch)
            }
        );
    }
}

#[test]
fn soccer_geometry_installation_is_atomic_and_replaced_with_other_fields() {
    let variant = ChipVariant::Ay38500;
    let geometry = SoccerGeometry::new_provisional(variant, fixture(variant)).unwrap();
    let other =
        SoccerGeometry::new_provisional(ChipVariant::Ay38500_1, fixture(ChipVariant::Ay38500_1))
            .unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
    chip.set_provisional_soccer_geometry(geometry.clone())
        .unwrap();
    let ball = BallState::new(
        RasterPosition::new(variant, 35, 40).unwrap(),
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    chip.set_soccer_ball_state(ball).unwrap();
    let before = chip.clone();
    assert_eq!(
        chip.set_provisional_soccer_geometry(other),
        Err(InvalidSoccerGeometry::VariantMismatch)
    );
    assert_eq!(chip, before);
    chip.run_clocks(40_000);
    assert_eq!(chip.soccer_state().ball().unwrap().position().h_clock, 36);
    assert!(chip.game_observations().is_empty());
    assert!(chip
        .clone()
        .with_provisional_field(FieldGenerator::new_provisional(vec![]))
        .soccer_state()
        .geometry()
        .is_none());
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
    chip.set_provisional_squash_court(court.clone()).unwrap();
    assert!(chip.soccer_state().geometry().is_none());
    chip.set_provisional_soccer_geometry(geometry).unwrap();
    assert!(chip.squash_state().court().is_none());
    chip.set_provisional_practice_court(court).unwrap();
    assert!(chip.soccer_state().geometry().is_none());
}

#[test]
fn soccer_player_video_follows_shared_paddles_and_bat_size() {
    let variant = ChipVariant::Ay38500;
    let geometry = SoccerGeometry::new_provisional(variant, fixture(variant)).unwrap();
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Soccer, PinDrive::Low);
    chip.set_provisional_soccer_geometry(geometry.clone())
        .unwrap();
    chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(0.0).unwrap())
        .unwrap();
    chip.set_paddle_position(
        PaddleInputPin::RightBat,
        NormalisedPaddle::new(1.0).unwrap(),
    )
    .unwrap();
    for (h, v) in [(20_u8, 10_u16), (40, 15), (85, 15), (100, 70)] {
        let target = u64::from(v) * u64::from(variant.clocks_per_line()) + u64::from(h);
        chip.run_clocks(target - chip.timing().master_clock());
        let raster = chip.timing().raster_position();
        for side in [PlayerSide::Left, PlayerSide::Right] {
            let objects = geometry
                .side_objects(chip.soccer_side(side))
                .unwrap()
                .unwrap();
            let expected = objects.goalkeeper.output(raster) || objects.forward.output(raster);
            let actual = match side {
                PlayerSide::Left => chip.video_sample().left_player,
                PlayerSide::Right => chip.video_sample().right_player,
            };
            assert_eq!(actual, Some(expected), "{side:?} at {raster:?}");
        }
    }
    let target = 80 * u64::from(variant.clocks_per_line()) + 20;
    chip.run_clocks(target - chip.timing().master_clock());
    chip.set_paddle_position(PaddleInputPin::LeftBat, NormalisedPaddle::new(1.0).unwrap())
        .unwrap();
    assert_eq!(chip.video_sample().left_player, Some(true));
    chip.drive(DigitalInputPin::BatSize, PinDrive::Low);
    assert_eq!(chip.video_sample().left_player, Some(true));
    let target = 85 * u64::from(variant.clocks_per_line()) + 20;
    chip.run_clocks(target - chip.timing().master_clock());
    assert_eq!(chip.video_sample().left_player, Some(false));
    chip.drive(DigitalInputPin::BatSize, PinDrive::High);
    assert_eq!(chip.video_sample().left_player, Some(true));

    let chip = chip.with_provisional_player(
        PlayerSide::Left,
        ay3_core::video::player::PlayerGenerator::new_provisional(
            ay3_core::video::geometry::RasterPoint {
                h_clock: 20,
                v_line: 85,
            },
            ay3_core::video::player::BatSize::Small,
        ),
    );
    assert!(chip.soccer_state().geometry().is_none());
    assert_eq!(chip.video_sample().right_player, Some(false));
}

#[test]
fn soccer_goal_end_regions_are_separate_from_scoring() {
    let goal = goal(10);
    let ball = |left, top| RasterRect {
        left,
        top,
        width_clocks: 2,
        height_lines: 5,
    };
    let above = goal.detect_end_regions(ball(9, 25));
    assert!(above.upper_post);
    assert!(!above.opening);
    let straddling = goal.detect_end_regions(ball(9, 28));
    assert!(straddling.upper_post && straddling.opening);
    let inside = goal.detect_end_regions(ball(9, 30));
    assert!(inside.opening && !inside.upper_post && !inside.lower_post);
    let below = goal.detect_end_regions(ball(9, 80));
    assert!(below.lower_post && !below.opening);
    let away = goal.detect_end_regions(ball(11, 40));
    assert!(!away.upper_post && !away.opening && !away.lower_post);
}
