use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::pins::OutputPin;
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterRect, FIELD_ELEMENT_SIZE};

fn provisional_tennis_field() -> FieldGenerator {
    // Test fixture only; these positions are not verified hardware geometry.
    FieldGenerator::new_provisional(vec![
        RasterRect {
            left: 10,
            top: 3,
            width_clocks: 11,
            height_lines: FIELD_ELEMENT_SIZE.height_lines,
        },
        RasterRect {
            left: 10,
            top: 10,
            width_clocks: 11,
            height_lines: FIELD_ELEMENT_SIZE.height_lines,
        },
        RasterRect {
            left: 10,
            top: 3,
            width_clocks: FIELD_ELEMENT_SIZE.width_clocks,
            height_lines: 9,
        },
        RasterRect {
            left: 20,
            top: 3,
            width_clocks: FIELD_ELEMENT_SIZE.width_clocks,
            height_lines: 9,
        },
        RasterRect {
            left: 15,
            top: 3,
            width_clocks: FIELD_ELEMENT_SIZE.width_clocks,
            height_lines: 9,
        },
    ])
}

fn position(variant: ChipVariant, horizontal: u8, vertical: u16) -> RasterPosition {
    RasterPosition::new(variant, horizontal, vertical).unwrap()
}

#[test]
fn field_output_uses_half_open_raster_bounds() {
    let field = provisional_tennis_field();
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        for (h, v, expected) in [
            (9, 3, false),
            (10, 3, true),
            (20, 3, true),
            (21, 3, false),
            (12, 2, false),
            (12, 3, true),
            (12, 4, true),
            (12, 5, false),
            (15, 5, true),
            (15, 12, false),
        ] {
            let raster = position(variant, h, v);
            assert_eq!(field.output(raster), expected, "{variant:?} ({h}, {v})");
            assert_eq!(field.output(raster), field.output(raster));
        }
    }
}

fn transitions(variant: ChipVariant) -> Vec<(u64, u8, u16, bool)> {
    let field = provisional_tennis_field();
    let mut chip = Ay38500::new(variant).with_provisional_field(field.clone());
    let mut without_field = Ay38500::new(variant);
    let mut events = Vec::new();
    let mut previous = chip.video_sample().score_field.unwrap();

    for _ in 0..(128 * 13) {
        let result = chip.clock();
        without_field.clock();
        let sample = chip.video_sample();
        let active = sample.score_field.unwrap();
        let raster = chip.timing().raster_position();

        assert_eq!(active, field.output(raster));
        assert_eq!(result.outputs_changed, active != previous);
        assert_eq!(sample.sync, without_field.video_sample().sync);
        assert_eq!(chip.timing(), without_field.timing());
        if active != previous {
            events.push((
                chip.timing().master_clock(),
                raster.horizontal_clock(),
                raster.vertical_line(),
                active,
            ));
        }
        previous = active;
    }
    assert!(chip
        .snapshot()
        .output_pins
        .contains(&(OutputPin::ScoreAndField, None)));
    events
}

#[test]
fn clock_drives_logical_pin_24_deterministically_without_changing_sync() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let events = transitions(variant);
        assert_eq!(events, transitions(variant));
        assert_eq!(
            &events[..4],
            &[
                (394, 10, 3, true),
                (405, 21, 3, false),
                (522, 10, 4, true),
                (533, 21, 4, false),
            ]
        );
    }
}

#[test]
fn batch_counts_field_output_changes() {
    let mut single =
        Ay38500::new(ChipVariant::Ay38500).with_provisional_field(provisional_tennis_field());
    let mut batch = single.clone();
    let mut changes = 0;
    for _ in 0..(128 * 13) {
        changes += u64::from(single.clock().outputs_changed);
    }
    let result = batch.run_clocks(128 * 13);
    assert!(changes > 0);
    assert_eq!(result.output_transitions, changes);
    assert_eq!(batch, single);
}

#[test]
fn field_output_tracks_the_current_position_at_frame_rollover() {
    for (variant, clocks_per_frame) in [
        (ChipVariant::Ay38500, 39_936),
        (ChipVariant::Ay38500_1, 33_536),
    ] {
        let field = FieldGenerator::new_provisional(vec![RasterRect {
            left: 0,
            top: 0,
            width_clocks: 1,
            height_lines: 1,
        }]);
        let mut chip = Ay38500::new(variant).with_provisional_field(field);
        assert_eq!(chip.video_sample().score_field, Some(true));
        assert!(chip.clock().outputs_changed);
        assert_eq!(chip.video_sample().score_field, Some(false));
        chip.run_clocks(clocks_per_frame - 2);
        let result = chip.clock();
        assert!(result.frame_completed);
        assert!(result.outputs_changed);
        assert_eq!(chip.video_sample().score_field, Some(true));
    }
}
