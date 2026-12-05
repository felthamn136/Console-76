use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;

#[test]
fn tv_clk_001_one_call_advances_one_master_clock() {
    for (variant, clocks_per_frame) in [
        (ChipVariant::Ay38500, 39_936),
        (ChipVariant::Ay38500_1, 33_536),
    ] {
        let mut chip = Ay38500::new(variant);
        for advance_before in [0, 126, clocks_per_frame - 129] {
            chip.run_clocks(advance_before);
            let before = chip.timing().master_clock();
            chip.clock();
            assert_eq!(chip.timing().master_clock(), before + 1, "{variant:?}");
        }
    }
}

#[test]
fn tv_clk_002_horizontal_rollover_after_128_clocks() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = Ay38500::new(variant);
        for expected_clock in 1..128 {
            let result = chip.clock();
            assert!(!result.line_completed, "{variant:?} clock {expected_clock}");
            assert_eq!(
                chip.timing().raster_position().horizontal_clock(),
                expected_clock
            );
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
        }

        let result = chip.clock();
        assert!(result.line_completed, "{variant:?}");
        assert!(!result.frame_completed);
        assert_eq!(chip.timing().master_clock(), 128);
        assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
        assert_eq!(chip.timing().raster_position().vertical_line(), 1);
    }
}

fn assert_frame_boundary(variant: ChipVariant, clocks_per_frame: u64, last_line: u16) {
    let mut chip = Ay38500::new(variant);
    let before = chip.run_clocks(clocks_per_frame - 1);
    assert_eq!(before.clocks_executed, clocks_per_frame - 1);
    assert_eq!(before.frames_completed, 0);
    assert_eq!(chip.timing().master_clock(), clocks_per_frame - 1);
    assert_eq!(chip.timing().frame_counter(), 0);
    assert_eq!(chip.timing().raster_position().horizontal_clock(), 127);
    assert_eq!(chip.timing().raster_position().vertical_line(), last_line);

    let result = chip.clock();
    assert!(result.line_completed);
    assert!(result.frame_completed);
    assert_eq!(chip.timing().master_clock(), clocks_per_frame);
    assert_eq!(chip.timing().frame_counter(), 1);
    assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
    assert_eq!(chip.timing().raster_position().vertical_line(), 0);
}

#[test]
fn tv_625_001_frame_after_39936_clocks() {
    assert_frame_boundary(ChipVariant::Ay38500, 39_936, 311);
}

#[test]
fn tv_525_001_frame_after_33536_clocks() {
    assert_frame_boundary(ChipVariant::Ay38500_1, 33_536, 261);
}

fn assert_vertical_states(variant: ChipVariant, lines: u16) {
    let mut chip = Ay38500::new(variant);
    for line in 0..lines {
        for horizontal in 0..128 {
            let position = chip.timing().raster_position();
            assert_eq!(position.vertical_line(), line, "{variant:?}");
            assert_eq!(position.horizontal_clock(), horizontal, "{variant:?}");
            let result = chip.clock();
            assert_eq!(result.line_completed, horizontal == 127);
            assert_eq!(
                result.frame_completed,
                horizontal == 127 && line == lines - 1
            );
        }
    }
    assert_eq!(chip.timing().raster_position().vertical_line(), 0);
    assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
    assert_eq!(chip.timing().frame_counter(), 1);
}

#[test]
fn tv_625_002_vertical_counter_has_312_states() {
    assert_vertical_states(ChipVariant::Ay38500, 312);
}

#[test]
fn tv_525_002_vertical_counter_has_262_states() {
    assert_vertical_states(ChipVariant::Ay38500_1, 262);
}

#[test]
fn tv_frame_001_no_drift_after_1000_frames() {
    for (variant, clocks_per_frame, last_line) in [
        (ChipVariant::Ay38500, 39_936_u64, 311),
        (ChipVariant::Ay38500_1, 33_536_u64, 261),
    ] {
        let mut chip = Ay38500::new(variant);
        for frame in 1..=1_000_u64 {
            let before = chip.run_clocks(clocks_per_frame - 1);
            assert_eq!(before.frames_completed, 0, "{variant:?} frame {frame}");
            assert_eq!(chip.timing().frame_counter(), frame - 1);
            assert_eq!(chip.timing().master_clock(), frame * clocks_per_frame - 1);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 127);
            assert_eq!(chip.timing().raster_position().vertical_line(), last_line);

            let result = chip.clock();
            assert!(result.line_completed, "{variant:?} frame {frame}");
            assert!(result.frame_completed, "{variant:?} frame {frame}");
            assert_eq!(chip.timing().master_clock(), frame * clocks_per_frame);
            assert_eq!(chip.timing().frame_counter(), frame);
            assert_eq!(chip.timing().raster_position().horizontal_clock(), 0);
            assert_eq!(chip.timing().raster_position().vertical_line(), 0);
        }
    }
}
