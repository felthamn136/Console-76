use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
use ay3_core::game::geometry::{ProvisionalTennisGeometry, TennisGeometry};
use ay3_core::game::TennisPhase;
use ay3_core::pins::{DigitalInputPin, PinDrive, PinLevel};
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};

fn geometry(variant: ChipVariant, bats_on_planes: bool) -> TennisGeometry {
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 35,
            },
            BatSize::Large,
        )
    };
    TennisGeometry::new_provisional(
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
            left_bat: bat(if bats_on_planes { 10 } else { 25 }),
            right_bat: bat(if bats_on_planes { 109 } else { 100 }),
            left_scoring_plane: 10,
            right_scoring_plane: 110,
        },
    )
    .unwrap()
}

fn configured_chip(variant: ChipVariant) -> Ay38500 {
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry(variant, false))
        .unwrap();
    chip
}

fn install_ball(chip: &mut Ay38500, x: u8, y: u16, direction: HorizontalDirection) {
    let mut ball = BallState::new(
        RasterPosition::new(chip.timing().variant(), x, y).unwrap(),
        direction,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    ball.set_movement_counter(20_435).unwrap();
    chip.set_tennis_ball_state(ball).unwrap();
}

fn miss(chip: &mut Ay38500, side: PlayerSide) {
    let (x, direction) = match side {
        PlayerSide::Left => (11, HorizontalDirection::Left),
        PlayerSide::Right => (107, HorizontalDirection::Right),
    };
    let restarting = matches!(
        chip.tennis_state().phase(),
        TennisPhase::PointScored | TennisPhase::WaitingForServe
    );
    install_ball(chip, x, 20, direction);
    if restarting {
        assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
    }
    chip.clock();
}

fn scores(chip: &Ay38500) -> (u8, u8) {
    (
        chip.tennis_state().left_score().get(),
        chip.tennis_state().right_score().get(),
    )
}

fn score_fixture() -> ScoreGenerator {
    let mut glyphs: [Option<ScoreGlyph>; 16] = Default::default();
    for (value, offset) in [(0, 0), (1, 2), (15, 4)] {
        glyphs[value] = Some(ScoreGlyph::new_provisional(vec![RasterRect {
            left: offset,
            top: 0,
            width_clocks: 1,
            height_lines: 1,
        }]));
    }
    ScoreGenerator::new_provisional(
        ScoreGeometry {
            left_origin: RasterPoint {
                h_clock: 0,
                v_line: 0,
            },
            right_origin: RasterPoint {
                h_clock: 6,
                v_line: 0,
            },
        },
        glyphs,
        ScoreValue::try_from(3).unwrap(),
        ScoreValue::try_from(4).unwrap(),
    )
}

#[test]
fn misses_score_for_the_opponent_once_and_stop_the_ball() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (side, x, direction, expected) in [
            (PlayerSide::Left, 12, HorizontalDirection::Left, (0, 1)),
            (PlayerSide::Right, 106, HorizontalDirection::Right, (1, 0)),
        ] {
            let mut chip = configured_chip(variant);
            install_ball(&mut chip, x, 20, direction);
            chip.clock();
            assert_eq!(scores(&chip), (0, 0), "{side:?}");
            chip.run_clocks(20_435);
            assert_eq!(scores(&chip), (0, 0), "{side:?}");
            chip.clock();
            assert_eq!(scores(&chip), expected, "{side:?}");
            assert_eq!(chip.tennis_state().phase(), TennisPhase::PointScored);
            let stopped = *chip.tennis_state().ball().unwrap();
            chip.run_clocks(2 * 20_436);
            assert_eq!(scores(&chip), expected);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
            assert_eq!(*chip.tennis_state().ball().unwrap(), stopped);
        }
    }
}

#[test]
fn a_valid_hit_takes_priority_over_a_simultaneous_scoring_plane() {
    let variant = ChipVariant::Ay38500;
    for (side, x, incoming, outgoing) in [
        (
            PlayerSide::Left,
            11,
            HorizontalDirection::Left,
            HorizontalDirection::Right,
        ),
        (
            PlayerSide::Right,
            107,
            HorizontalDirection::Right,
            HorizontalDirection::Left,
        ),
    ] {
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.set_provisional_tennis_geometry(geometry(variant, true))
            .unwrap();
        let bat = chip.tennis_state().geometry().unwrap().bat(side).bounds();
        install_ball(&mut chip, x, bat.top + 5, incoming);
        chip.clock();
        assert_eq!(
            chip.tennis_state().ball().unwrap().horizontal_direction(),
            outgoing
        );
        assert_eq!(scores(&chip), (0, 0));
        assert_ne!(chip.tennis_state().phase(), TennisPhase::PointScored);
    }
}

#[test]
fn scores_are_independent_until_game_over() {
    let mut chip = configured_chip(ChipVariant::Ay38500);
    miss(&mut chip, PlayerSide::Left);
    assert_eq!(scores(&chip), (0, 1));
    miss(&mut chip, PlayerSide::Right);
    assert_eq!(scores(&chip), (1, 1));
    for point in 2..=14 {
        miss(&mut chip, PlayerSide::Right);
        assert_eq!(scores(&chip), (point, 1));
    }
    for point in 2..=14 {
        miss(&mut chip, PlayerSide::Left);
        assert_eq!(scores(&chip), (14, point));
    }
    miss(&mut chip, PlayerSide::Left);
    assert_eq!(scores(&chip), (14, 15));
    miss(&mut chip, PlayerSide::Right);
    assert_eq!(scores(&chip), (14, 15));
    assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
}

#[test]
fn score_video_tracks_game_state_and_reports_same_clock_transitions() {
    let variant = ChipVariant::Ay38500;
    let mut chip = Ay38500::new(variant).with_provisional_score(score_fixture());
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.set_provisional_tennis_geometry(geometry(variant, false))
        .unwrap();
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.clock();
    assert_eq!(chip.video_sample().score_field, Some(false));
    install_ball(&mut chip, 107, 20, HorizontalDirection::Right);
    assert!(chip.clock().outputs_changed);
    assert_eq!(scores(&chip), (1, 0));
    assert_eq!(chip.video_sample().score_field, Some(true));
    miss(&mut chip, PlayerSide::Left);
    assert_eq!(scores(&chip), (1, 1));
    chip.run_clocks(3);
    assert_eq!(chip.timing().raster_position().horizontal_clock(), 6);
    assert_eq!(chip.video_sample().score_field, Some(false));
    chip.run_clocks(2);
    assert_eq!(chip.video_sample().score_field, Some(true));

    let mut late = configured_chip(variant);
    miss(&mut late, PlayerSide::Right);
    late = late.with_provisional_score(score_fixture());
    late.run_clocks(u64::from(variant.clocks_per_frame()) - 1);
    assert_eq!(late.video_sample().score_field, Some(false));
    late.run_clocks(2);
    assert_eq!(late.video_sample().score_field, Some(true));
    late.set_score(PlayerSide::Left, ScoreValue::ZERO).unwrap();
    assert_eq!(scores(&late), (0, 0));
    assert_eq!(late.video_sample().score_field, Some(false));
}

#[test]
fn outward_ball_already_beyond_plane_scores_but_inward_ball_does_not() {
    for (x, outward, inward, expected) in [
        (
            9,
            HorizontalDirection::Left,
            HorizontalDirection::Right,
            (0, 1),
        ),
        (
            110,
            HorizontalDirection::Right,
            HorizontalDirection::Left,
            (1, 0),
        ),
    ] {
        let mut chip = configured_chip(ChipVariant::Ay38500);
        install_ball(&mut chip, x, 20, inward);
        chip.clock();
        assert_eq!(scores(&chip), (0, 0));
        install_ball(&mut chip, x, 20, outward);
        chip.clock();
        assert_eq!(scores(&chip), expected);
    }
}

#[test]
fn scoring_planes_at_raster_edges_remain_reachable() {
    let variant = ChipVariant::Ay38500;
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 35,
            },
            BatSize::Large,
        )
    };
    let geometry = TennisGeometry::new_provisional(
        variant,
        ProvisionalTennisGeometry {
            top_boundary: RasterRect {
                left: 0,
                top: 5,
                width_clocks: 127,
                height_lines: 2,
            },
            bottom_boundary: RasterRect {
                left: 0,
                top: 110,
                width_clocks: 127,
                height_lines: 2,
            },
            other_field_elements: vec![],
            left_bat: bat(0),
            right_bat: bat(126),
            left_scoring_plane: 0,
            right_scoring_plane: 127,
        },
    )
    .unwrap();
    for (x, direction, expected) in [
        (1, HorizontalDirection::Left, (0, 1)),
        (124, HorizontalDirection::Right, (1, 0)),
    ] {
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.set_provisional_tennis_geometry(geometry.clone())
            .unwrap();
        install_ball(&mut chip, x, 20, direction);
        chip.clock();
        assert_eq!(scores(&chip), expected);
        assert_eq!(chip.tennis_state().phase(), TennisPhase::PointScored);
    }
}

#[test]
fn automatic_serve_targets_the_missed_side_on_the_next_clock() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (missed, direction) in [
            (PlayerSide::Left, HorizontalDirection::Left),
            (PlayerSide::Right, HorizontalDirection::Right),
        ] {
            let mut chip = configured_chip(variant);
            chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
            miss(&mut chip, missed);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::PointScored);
            assert_eq!(chip.tennis_state().last_missed(), Some(missed));
            let area = chip.tennis_state().geometry().unwrap().playable_area();
            chip.clock();
            let ball = *chip.tennis_state().ball().unwrap();
            assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
            assert_eq!(ball.horizontal_direction(), direction);
            assert_eq!(ball.vertical_direction(), VerticalDirection::Down);
            assert_eq!(ball.angle(), BallAngle::Degrees20);
            assert_eq!(ball.movement_counter(), 0);
            assert_eq!(ball.vertical_phase(), 0);
            assert!(ball.visible());
            assert_eq!(
                ball.position(),
                RasterPoint {
                    h_clock: area.left + u8::try_from((area.width_clocks - 2) / 2).unwrap(),
                    v_line: area.top + (area.height_lines - 5) / 2,
                }
            );
            chip.clock();
            assert_eq!(chip.tennis_state().ball().unwrap().movement_counter(), 1);
            let position = ball.position();
            let clocks = u64::from(position.v_line) * 128 + u64::from(position.h_clock)
                - chip.timing().master_clock();
            chip.run_clocks(clocks);
            assert_eq!(chip.video_sample().ball, Some(true));
        }
    }
}

#[test]
fn manual_serve_waits_and_accepts_one_active_low_edge() {
    for mode in [PinDrive::Open, PinDrive::High] {
        for (missed, direction) in [
            (PlayerSide::Left, HorizontalDirection::Left),
            (PlayerSide::Right, HorizontalDirection::Right),
        ] {
            let mut chip = configured_chip(ChipVariant::Ay38500);
            chip.drive(DigitalInputPin::ManualServe, mode);
            miss(&mut chip, missed);
            let stopped = *chip.tennis_state().ball().unwrap();
            chip.run_clocks(40_000);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
            assert_eq!(*chip.tennis_state().ball().unwrap(), stopped);

            chip.drive_manual_serve_action(PinDrive::Low);
            assert!(chip.snapshot().manual_serve_pending);
            assert_eq!(chip.snapshot().manual_serve_action, PinLevel::Low);
            assert_eq!(chip.input_drive(DigitalInputPin::ManualServe), mode);
            let mut duplicate = chip.clone();
            chip.clock();
            duplicate.clock();
            assert_eq!(chip, duplicate);
            assert_eq!(chip.snapshot(), duplicate.snapshot());
            assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
            assert_eq!(
                chip.tennis_state().ball().unwrap().horizontal_direction(),
                direction
            );
            assert!(!chip.snapshot().manual_serve_pending);

            miss(&mut chip, missed);
            chip.drive_manual_serve_action(PinDrive::Low);
            chip.clock();
            assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
            let waiting = *chip.tennis_state().ball().unwrap();
            chip.run_clocks(20_436);
            assert_eq!(*chip.tennis_state().ball().unwrap(), waiting);
            chip.drive_manual_serve_action(PinDrive::Open);
            chip.drive_manual_serve_action(PinDrive::Low);
            chip.drive_manual_serve_action(PinDrive::High);
            chip.clock();
            assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
            assert_eq!(
                chip.tennis_state().ball().unwrap().horizontal_direction(),
                direction
            );
        }
    }
}

#[test]
fn early_or_automatic_mode_actions_do_not_queue_a_manual_serve() {
    let mut chip = configured_chip(ChipVariant::Ay38500);
    chip.drive_manual_serve_action(PinDrive::Low);
    miss(&mut chip, PlayerSide::Left);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
    assert!(!chip.snapshot().manual_serve_pending);
    chip.drive_manual_serve_action(PinDrive::Low);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);

    chip.drive_manual_serve_action(PinDrive::High);
    chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
    chip.drive_manual_serve_action(PinDrive::Low);
    assert!(!chip.snapshot().manual_serve_pending);
    chip.drive(DigitalInputPin::ManualServe, PinDrive::High);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
    chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
}

#[test]
fn pending_serve_waits_for_geometry_and_scripted_runs_are_deterministic() {
    for automatic in [false, true] {
        let variant = ChipVariant::Ay38500;
        let mut first = configured_chip(variant);
        if automatic {
            first.drive(DigitalInputPin::ManualServe, PinDrive::Low);
        }
        let mut second = first.clone();
        for chip in [&mut first, &mut second] {
            miss(chip, PlayerSide::Right);
            *chip = chip
                .clone()
                .with_provisional_field(FieldGenerator::new_provisional(vec![]));
            if !automatic {
                chip.drive_manual_serve_action(PinDrive::Low);
                assert!(chip.snapshot().manual_serve_pending);
            }
            chip.run_clocks(10);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
            chip.set_provisional_tennis_geometry(geometry(variant, false))
                .unwrap();
            chip.clock();
            assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
            assert_eq!(
                chip.tennis_state().ball().unwrap().horizontal_direction(),
                HorizontalDirection::Right
            );
        }
        assert_eq!(first, second);
        assert_eq!(first.snapshot(), second.snapshot());
    }
}

#[test]
fn reaching_fifteen_ends_game_but_ball_keeps_moving_without_hits_or_scores() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (winner, missed, direction, expected_scores) in [
            (
                PlayerSide::Left,
                PlayerSide::Right,
                HorizontalDirection::Right,
                (15, 0),
            ),
            (
                PlayerSide::Right,
                PlayerSide::Left,
                HorizontalDirection::Left,
                (0, 15),
            ),
        ] {
            let mut chip = configured_chip(variant).with_provisional_score(score_fixture());
            chip.set_score(winner, ScoreValue::try_from(14).unwrap())
                .unwrap();
            chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
            miss(&mut chip, missed);
            assert_eq!(scores(&chip), expected_scores);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
            let before = *chip.tennis_state().ball().unwrap();
            chip.run_clocks(20_436);
            let after = chip.tennis_state().ball().unwrap();
            let expected_x = match direction {
                HorizontalDirection::Left => before.position().h_clock - 1,
                HorizontalDirection::Right => before.position().h_clock + 1,
            };
            assert_eq!(after.position().h_clock, expected_x);
            assert_eq!(after.horizontal_direction(), direction);
            assert_eq!(scores(&chip), expected_scores);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);

            for side in [PlayerSide::Left, PlayerSide::Right] {
                let bat = chip.tennis_state().geometry().unwrap().bat(side).bounds();
                let (x, incoming) = match side {
                    PlayerSide::Left => (bat.left + 2, HorizontalDirection::Left),
                    PlayerSide::Right => (bat.left - 3, HorizontalDirection::Right),
                };
                install_ball(&mut chip, x, bat.top + 5, incoming);
                chip.clock();
                let ball = chip.tennis_state().ball().unwrap();
                assert_eq!(ball.horizontal_direction(), incoming);
                assert_eq!(
                    ball.position().h_clock,
                    match incoming {
                        HorizontalDirection::Left => x - 1,
                        HorizontalDirection::Right => x + 1,
                    }
                );
                assert_eq!(scores(&chip), expected_scores);
                assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
            }
            miss(&mut chip, PlayerSide::Left);
            miss(&mut chip, PlayerSide::Right);
            chip.drive_manual_serve_action(PinDrive::Low);
            chip.run_clocks(20_436);
            assert_eq!(scores(&chip), expected_scores);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
        }
    }
}

#[test]
fn game_over_retains_boundary_reflections() {
    let variant = ChipVariant::Ay38500;
    let mut chip = configured_chip(variant).with_provisional_score(score_fixture());
    chip.set_score(PlayerSide::Left, ScoreValue::try_from(15).unwrap())
        .unwrap();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
    install_ball(&mut chip, 50, 8, HorizontalDirection::Right);
    let mut ball = *chip.tennis_state().ball().unwrap();
    ball.set_angle(BallAngle::Degrees40);
    ball.set_vertical_direction(VerticalDirection::Up);
    chip.set_tennis_ball_state(ball).unwrap();
    chip.run_clocks(1 + 20_436);
    let after = chip.tennis_state().ball().unwrap();
    assert_eq!(after.position().v_line, 7);
    assert_eq!(after.vertical_direction(), VerticalDirection::Down);
    assert_eq!(after.horizontal_direction(), HorizontalDirection::Right);
    assert_eq!(scores(&chip), (15, 0));
}

#[test]
fn reset_clears_game_over_and_prepares_manual_or_automatic_new_game() {
    for mode in [PinDrive::Open, PinDrive::Low] {
        let variant = ChipVariant::Ay38500;
        let mut chip = configured_chip(variant).with_provisional_score(score_fixture());
        chip.set_score(PlayerSide::Left, ScoreValue::try_from(14).unwrap())
            .unwrap();
        chip.set_score(PlayerSide::Right, ScoreValue::try_from(3).unwrap())
            .unwrap();
        chip.drive(DigitalInputPin::ManualServe, mode);
        miss(&mut chip, PlayerSide::Right);
        assert_eq!(scores(&chip), (15, 3));
        let geometry = chip.tennis_state().geometry().unwrap().clone();
        let time = *chip.timing();
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        assert_eq!(*chip.timing(), time);
        assert_eq!(scores(&chip), (0, 0));
        assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
        assert_eq!(chip.tennis_state().geometry(), Some(&geometry));
        assert!(chip.tennis_state().ball().is_none());
        assert_eq!(chip.video_sample().ball, Some(false));
        assert_eq!(chip.tennis_state().last_missed(), None);
        assert_eq!(chip.snapshot().tennis_serve_target, Some(PlayerSide::Right));
        if mode == PinDrive::Open {
            chip.run_clocks(10);
            assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
            chip.drive_manual_serve_action(PinDrive::Low);
        }
        chip.clock();
        assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
        assert_eq!(
            chip.tennis_state().ball().unwrap().horizontal_direction(),
            HorizontalDirection::Right
        );
        miss(&mut chip, PlayerSide::Left);
        assert_eq!(scores(&chip), (0, 1));
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        chip.clock();
        assert_eq!(scores(&chip), (0, 1));
        chip.drive(DigitalInputPin::Reset, PinDrive::High);
        chip.drive(DigitalInputPin::Reset, PinDrive::Low);
        assert_eq!(scores(&chip), (0, 0));
        assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
    }
}

#[test]
fn reset_updates_score_video_and_waits_for_geometry_if_needed() {
    let variant = ChipVariant::Ay38500;
    let mut chip = configured_chip(variant).with_provisional_score(score_fixture());
    chip.set_score(PlayerSide::Left, ScoreValue::try_from(1).unwrap())
        .unwrap();
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.run_clocks(2);
    assert_eq!(chip.video_sample().score_field, Some(false));

    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    chip.run_clocks(10);
    assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
    assert!(chip.tennis_state().ball().is_none());
    chip.set_provisional_tennis_geometry(geometry(variant, false))
        .unwrap();
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
    assert_eq!(
        chip.tennis_state().ball().unwrap().horizontal_direction(),
        HorizontalDirection::Right
    );
}

#[test]
fn winning_score_and_reset_update_the_raster_score_output() {
    let variant = ChipVariant::Ay38500;
    let mut chip = configured_chip(variant).with_provisional_score(score_fixture());
    chip.set_score(PlayerSide::Left, ScoreValue::try_from(14).unwrap())
        .unwrap();
    chip.run_clocks(3);
    miss(&mut chip, PlayerSide::Right);
    assert_eq!(chip.tennis_state().phase(), TennisPhase::GameOver);
    assert_eq!(chip.timing().raster_position().horizontal_clock(), 4);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    assert_eq!(scores(&chip), (0, 0));
    assert_eq!(chip.video_sample().score_field, Some(false));
}

#[test]
fn reset_discards_pending_serve_without_retriggering_a_held_action() {
    let mut chip = configured_chip(ChipVariant::Ay38500);
    miss(&mut chip, PlayerSide::Left);
    chip.clock();
    chip.drive_manual_serve_action(PinDrive::Low);
    assert!(chip.snapshot().manual_serve_pending);
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    assert!(!chip.snapshot().manual_serve_pending);
    assert_eq!(chip.snapshot().manual_serve_action, PinLevel::Low);
    chip.drive_manual_serve_action(PinDrive::Low);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::WaitingForServe);
    chip.drive_manual_serve_action(PinDrive::High);
    chip.drive_manual_serve_action(PinDrive::Low);
    chip.clock();
    assert_eq!(chip.tennis_state().phase(), TennisPhase::Playing);
}
