use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::timing::RasterPosition;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::PlayerSide;
use ay3_core::video::score::{
    InvalidScoreValue, ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreNotConfigured, ScoreValue,
};

fn score(value: u8) -> ScoreValue {
    ScoreValue::try_from(value).unwrap()
}

fn fixture_score(left: u8, right: u8) -> ScoreGenerator {
    // Fixture shapes and positions are not verified numeral geometry.
    let mut glyphs: [Option<ScoreGlyph>; 16] = Default::default();
    for (value, offset) in [(0, 0), (1, 2)] {
        glyphs[value] = Some(ScoreGlyph::new_provisional(vec![RasterRect {
            left: offset,
            top: 0,
            width_clocks: 1,
            height_lines: 2,
        }]));
    }
    ScoreGenerator::new_provisional(
        ScoreGeometry {
            left_origin: RasterPoint {
                h_clock: 20,
                v_line: 2,
            },
            right_origin: RasterPoint {
                h_clock: 30,
                v_line: 2,
            },
        },
        glyphs,
        score(left),
        score(right),
    )
}

fn raster(variant: ChipVariant, horizontal: u8, vertical: u16) -> RasterPosition {
    RasterPosition::new(variant, horizontal, vertical).unwrap()
}

#[test]
fn scores_accept_only_values_from_zero_to_fifteen() {
    for value in 0..=15 {
        assert_eq!(ScoreValue::try_from(value).unwrap().get(), value);
    }
    for value in [16, u8::MAX] {
        assert_eq!(ScoreValue::try_from(value), Err(InvalidScoreValue(value)));
    }
}

#[test]
fn independent_scores_select_deterministic_fixture_glyphs() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut generator = fixture_score(0, 1);
        assert_eq!(generator.output(raster(variant, 20, 2)), Some(true));
        assert_eq!(generator.output(raster(variant, 22, 2)), Some(false));
        assert_eq!(generator.output(raster(variant, 30, 2)), Some(false));
        assert_eq!(generator.output(raster(variant, 32, 2)), Some(true));
        assert_eq!(generator.output(raster(variant, 20, 4)), Some(false));

        generator.set_score(PlayerSide::Left, score(1));
        assert_eq!(generator.score(PlayerSide::Left), score(1));
        assert_eq!(generator.score(PlayerSide::Right), score(1));
        assert_eq!(generator.output(raster(variant, 20, 2)), Some(false));
        assert_eq!(generator.output(raster(variant, 22, 2)), Some(true));
        assert_eq!(generator.output(raster(variant, 32, 2)), Some(true));
        let duplicate = generator.clone();
        for line in 0..6 {
            for horizontal in 0..40 {
                let position = raster(variant, horizontal, line);
                assert_eq!(generator.output(position), duplicate.output(position));
            }
        }
    }
}

#[test]
fn field_and_score_contribute_to_pin_24_without_overwriting_each_other() {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let field = FieldGenerator::new_provisional(vec![RasterRect {
            left: 10,
            top: 2,
            width_clocks: 2,
            height_lines: 2,
        }]);
        let mut chip = Ay38500::new(variant)
            .with_provisional_field(field.clone())
            .with_provisional_score(fixture_score(0, 1));
        let mut field_only = Ay38500::new(variant).with_provisional_field(field);
        let mut events = Vec::new();
        for _ in 0..(128 * 5) {
            let result = chip.clock();
            field_only.clock();
            let position = chip.timing().raster_position();
            if result.outputs_changed {
                events.push((
                    chip.timing().master_clock(),
                    position.horizontal_clock(),
                    position.vertical_line(),
                    chip.video_sample().score_field,
                ));
            }
            if field_only.video_sample().score_field == Some(true) {
                assert_eq!(chip.video_sample().score_field, Some(true));
            }
        }
        assert_eq!(
            &events[..6],
            &[
                (266, 10, 2, Some(true)),
                (268, 12, 2, Some(false)),
                (276, 20, 2, Some(true)),
                (277, 21, 2, Some(false)),
                (288, 32, 2, Some(true)),
                (289, 33, 2, Some(false)),
            ]
        );
    }
}

#[test]
fn score_updates_are_explicit_and_unconfigured_scores_fail() {
    let mut chip = Ay38500::new(ChipVariant::Ay38500);
    assert_eq!(
        chip.set_score(PlayerSide::Left, score(1)),
        Err(ScoreNotConfigured)
    );
    let mut chip = chip.with_provisional_score(fixture_score(0, 1));
    chip.run_clocks(2 * 128 + 20);
    assert_eq!(chip.video_sample().score_field, Some(true));
    let before = *chip.timing();
    chip.set_score(PlayerSide::Left, score(1)).unwrap();
    assert_eq!(chip.video_sample().score_field, Some(false));
    assert_eq!(*chip.timing(), before);
    chip.run_clocks(2);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.run_clocks(10);
    assert_eq!(chip.video_sample().score_field, Some(true));
}

#[test]
fn overlapping_field_and_score_survive_changes_to_either_contribution() {
    let field = FieldGenerator::new_provisional(vec![RasterRect {
        left: 20,
        top: 2,
        width_clocks: 1,
        height_lines: 1,
    }]);
    let mut chip = Ay38500::new(ChipVariant::Ay38500)
        .with_provisional_field(field)
        .with_provisional_score(fixture_score(0, 1));
    chip.run_clocks(2 * 128 + 20);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.set_score(PlayerSide::Left, score(1)).unwrap();
    assert_eq!(chip.video_sample().score_field, Some(true));
    assert!(chip.clock().outputs_changed);
    assert_eq!(chip.video_sample().score_field, Some(false));
    assert!(chip.clock().outputs_changed);
    assert_eq!(chip.video_sample().score_field, Some(true));
}

#[test]
fn missing_glyphs_remain_unknown_without_masking_known_active_signals() {
    let variant = ChipVariant::Ay38500;
    let generator = fixture_score(0, 15);
    assert_eq!(generator.output(raster(variant, 0, 0)), None);
    assert_eq!(generator.output(raster(variant, 20, 2)), Some(true));

    let field = FieldGenerator::new_provisional(vec![RasterRect {
        left: 10,
        top: 2,
        width_clocks: 1,
        height_lines: 1,
    }]);
    let mut chip = Ay38500::new(variant)
        .with_provisional_score(generator)
        .with_provisional_field(field);
    assert_eq!(chip.video_sample().score_field, None);
    chip.run_clocks(2 * 128 + 10);
    assert_eq!(chip.video_sample().score_field, Some(true));
    chip.clock();
    assert_eq!(chip.video_sample().score_field, None);
    chip.run_clocks(9);
    assert_eq!(chip.video_sample().score_field, Some(true));
}
