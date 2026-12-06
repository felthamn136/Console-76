use ay3_core::chip::Ay38500;
use ay3_core::config::{ChipVariant, ClockProfile};
use ay3_core::game::ball::{
    BallAngle, BallState, HorizontalDirection, InvalidMovementCounter, VerticalDirection,
};
use ay3_core::pins::{DigitalInputPin, PinDrive};
use ay3_core::timing::RasterPosition;
use ay3_core::video::geometry::RasterPoint;

fn ball(
    variant: ChipVariant,
    horizontal: u8,
    vertical: u16,
    direction: HorizontalDirection,
    vertical_direction: VerticalDirection,
    angle: BallAngle,
) -> BallState {
    BallState::new(
        RasterPosition::new(variant, horizontal, vertical).unwrap(),
        direction,
        vertical_direction,
        angle,
    )
}

#[test]
fn pin_7_traverses_fixed_raster_points_at_nominal_speeds() {
    const SLOW_TRAVERSE: u64 = 127 * 20_436;
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (drive, expected) in [
            (PinDrive::Open, SLOW_TRAVERSE),
            (PinDrive::High, SLOW_TRAVERSE),
            (PinDrive::Low, SLOW_TRAVERSE / 2),
        ] {
            let mut chip = Ay38500::with_clock_profile(variant, ClockProfile::Nominal);
            chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
            chip.drive(DigitalInputPin::BallSpeed, drive);
            chip.set_tennis_ball_state(ball(
                variant,
                0,
                10,
                HorizontalDirection::Right,
                VerticalDirection::Down,
                BallAngle::Degrees20,
            ))
            .unwrap();
            chip.run_clocks(expected - 1);
            assert_eq!(chip.tennis_state().ball().unwrap().position().h_clock, 126);
            chip.clock();
            let state = chip.tennis_state().ball().unwrap();
            assert_eq!(
                state.position(),
                RasterPoint {
                    h_clock: 127,
                    v_line: 57
                }
            );
            assert_eq!(chip.timing().master_clock(), expected);
            assert_eq!(state.movement_counter(), 0);
            assert_eq!(state.vertical_phase(), 15);
        }
    }

    // At 2,012,160 Hz, the 127-step traverse is within 1% of the nominal
    // 1.3-second slow and 0.65-second fast screen-traverse targets.
    let nominal_clock = 2_012_160_u64;
    assert!((SLOW_TRAVERSE * 10).abs_diff(nominal_clock * 13) * 100 < nominal_clock * 13);
    assert!(((SLOW_TRAVERSE / 2) * 20).abs_diff(nominal_clock * 13) * 100 < nominal_clock * 13);
}

#[test]
fn angles_and_directions_advance_in_integer_raster_steps() {
    let variant = ChipVariant::Ay38500;
    for (angle, lines) in [(BallAngle::Degrees20, 9), (BallAngle::Degrees40, 20)] {
        let mut chip = Ay38500::new(variant);
        chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
        chip.set_tennis_ball_state(ball(
            variant,
            60,
            100,
            HorizontalDirection::Left,
            VerticalDirection::Up,
            angle,
        ))
        .unwrap();
        chip.run_clocks(24 * 20_436);
        let state = chip.tennis_state().ball().unwrap();
        assert_eq!(
            state.position(),
            RasterPoint {
                h_clock: 36,
                v_line: 100 - lines
            }
        );
        assert_eq!(state.vertical_phase(), 0);
    }
}

#[test]
fn speed_switch_preserves_phase_and_snapshots_capture_resume_state() {
    let variant = ChipVariant::Ay38500_1;
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.set_tennis_ball_state(ball(
        variant,
        10,
        10,
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees40,
    ))
    .unwrap();
    chip.run_clocks(10_001);
    assert_eq!(
        chip.snapshot().tennis_ball.unwrap().movement_counter(),
        10_001
    );
    let mut same_phase = chip.clone();
    same_phase
        .set_tennis_ball_state(chip.snapshot().tennis_ball.unwrap())
        .unwrap();
    assert_eq!(chip, same_phase);
    chip.drive(DigitalInputPin::BallSpeed, PinDrive::Low);
    chip.run_clocks(5_217);
    assert_eq!(chip.tennis_state().ball().unwrap().position().h_clock, 10);
    chip.clock();
    let snapshot = chip.snapshot();
    let state = snapshot.tennis_ball.unwrap();
    assert_eq!(state.position().h_clock, 11);
    assert_eq!(state.movement_counter(), 1);
    assert_eq!(state.vertical_phase(), 20);
    let mut switched_back = chip.clone();
    switched_back.drive(DigitalInputPin::BallSpeed, PinDrive::Open);
    switched_back.run_clocks(20_434);
    assert_eq!(
        switched_back
            .tennis_state()
            .ball()
            .unwrap()
            .position()
            .h_clock,
        11
    );
    switched_back.clock();
    let slower = switched_back.tennis_state().ball().unwrap();
    assert_eq!(
        slower.position(),
        RasterPoint {
            h_clock: 12,
            v_line: 11
        }
    );
    assert_eq!(slower.vertical_phase(), 16);
    let mut resumed = chip.clone();
    let mut altered = state;
    altered.set_movement_counter(999).unwrap();
    resumed.set_tennis_ball_state(altered).unwrap();
    resumed.set_tennis_ball_state(state).unwrap();
    assert_eq!(chip, resumed);
    chip.run_clocks(60_000);
    resumed.run_clocks(60_000);
    assert_eq!(chip, resumed);
    assert_eq!(chip.snapshot(), resumed.snapshot());
    assert_eq!(chip.video_sample(), resumed.video_sample());
    assert_eq!(snapshot.tennis_ball, Some(state));
}

#[test]
fn movement_updates_video_and_does_not_wrap_or_bounce_at_raster_edges() {
    let variant = ChipVariant::Ay38500;
    let mut state = ball(
        variant,
        2,
        0,
        HorizontalDirection::Left,
        VerticalDirection::Up,
        BallAngle::Degrees40,
    );
    state.set_movement_counter(20_435).unwrap();
    assert_eq!(
        state.set_movement_counter(20_436),
        Err(InvalidMovementCounter(20_436))
    );
    assert_eq!(state.movement_counter(), 20_435);
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.set_tennis_ball_state(state).unwrap();
    assert_eq!(chip.video_sample().ball, Some(false));
    assert!(chip.clock().outputs_changed);
    assert_eq!(chip.video_sample().ball, Some(true));
    chip.run_clocks(3 * 20_436);
    let state = chip.tennis_state().ball().unwrap();
    assert_eq!(
        state.position(),
        RasterPoint {
            h_clock: 0,
            v_line: 0
        }
    );
    assert_eq!(state.horizontal_direction(), HorizontalDirection::Left);
    assert_eq!(state.vertical_direction(), VerticalDirection::Up);
}

#[test]
fn invisible_ball_continues_to_move_without_video_output() {
    let variant = ChipVariant::Ay38500_1;
    let mut state = ball(
        variant,
        10,
        10,
        HorizontalDirection::Right,
        VerticalDirection::Down,
        BallAngle::Degrees20,
    );
    state.set_visible(false);
    let mut chip = Ay38500::new(variant);
    chip.drive(DigitalInputPin::Tennis, PinDrive::Low);
    chip.drive(DigitalInputPin::BallSpeed, PinDrive::Low);
    chip.set_tennis_ball_state(state).unwrap();
    chip.run_clocks(10_218);
    assert_eq!(chip.tennis_state().ball().unwrap().position().h_clock, 11);
    assert_eq!(chip.video_sample().ball, Some(false));
}
