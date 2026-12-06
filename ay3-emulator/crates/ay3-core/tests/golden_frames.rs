//! Provisional test fixtures, not manufacturer-confirmed reference screens.
//!
//! The golden rectangles below describe active samples with half-open raster
//! bounds. Configured signals are inactive elsewhere; unconfigured signals and
//! sync are unavailable. These expectations are independent of generator code.

use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::frame::LogicalFrame;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};
use ay3_core::video::VideoSample;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    Ball,
    LeftPlayer,
    RightPlayer,
    ScoreField,
    Sync,
}

const SIGNALS: [Signal; 5] = [
    Signal::Ball,
    Signal::LeftPlayer,
    Signal::RightPlayer,
    Signal::ScoreField,
    Signal::Sync,
];

impl Signal {
    fn get(self, sample: VideoSample) -> Option<bool> {
        match self {
            Self::Ball => sample.ball,
            Self::LeftPlayer => sample.left_player,
            Self::RightPlayer => sample.right_player,
            Self::ScoreField => sample.score_field,
            Self::Sync => sample.sync,
        }
    }
}

struct GoldenRegion {
    signal: Signal,
    horizontal: Range<usize>,
    lines: Range<usize>,
}

// Provisional golden data: these ranges are test geometry, not hardware claims.
const SCORE_FIELD: &[GoldenRegion] = &[
    GoldenRegion {
        signal: Signal::ScoreField,
        horizontal: 10..15,
        lines: 3..5,
    },
    GoldenRegion {
        signal: Signal::ScoreField,
        horizontal: 12..15,
        lines: 4..6,
    },
    GoldenRegion {
        signal: Signal::ScoreField,
        horizontal: 60..63,
        lines: 7..9,
    },
];
const LEFT_PLAYER: &[GoldenRegion] = &[GoldenRegion {
    signal: Signal::LeftPlayer,
    horizontal: 10..11,
    lines: 3..17,
}];
const RIGHT_PLAYER: &[GoldenRegion] = &[GoldenRegion {
    signal: Signal::RightPlayer,
    horizontal: 10..11,
    lines: 4..32,
}];
const BALL: &[GoldenRegion] = &[GoldenRegion {
    signal: Signal::Ball,
    horizontal: 10..12,
    lines: 4..9,
}];

#[derive(Debug, Clone, Copy)]
enum Fixture {
    ScoreField,
    LeftPlayer,
    RightPlayer,
    Ball,
    Combined,
}

impl Fixture {
    fn enabled(self, signal: Signal) -> bool {
        match signal {
            Signal::Ball => matches!(self, Self::Ball | Self::Combined),
            Signal::LeftPlayer => matches!(self, Self::LeftPlayer | Self::Combined),
            Signal::RightPlayer => matches!(self, Self::RightPlayer | Self::Combined),
            Signal::ScoreField => matches!(self, Self::ScoreField | Self::Combined),
            Signal::Sync => false,
        }
    }

    fn expected(self, signal: Signal, h: usize, v: usize) -> Option<bool> {
        if !self.enabled(signal) {
            return None;
        }
        let regions = match signal {
            Signal::Ball => BALL,
            Signal::LeftPlayer => LEFT_PLAYER,
            Signal::RightPlayer => RIGHT_PLAYER,
            Signal::ScoreField => SCORE_FIELD,
            Signal::Sync => unreachable!(),
        };
        Some(regions.iter().any(|region| {
            region.signal == signal && region.horizontal.contains(&h) && region.lines.contains(&v)
        }))
    }

    fn chip(self, variant: ChipVariant) -> Ay38500 {
        let mut chip = Ay38500::new(variant);
        if self.enabled(Signal::ScoreField) {
            let field = FieldGenerator::new_provisional(vec![RasterRect {
                left: 10,
                top: 3,
                width_clocks: 5,
                height_lines: 2,
            }]);
            let mut glyphs: [Option<ScoreGlyph>; 16] = Default::default();
            glyphs[0] = Some(ScoreGlyph::new_provisional(vec![RasterRect {
                left: 0,
                top: 0,
                width_clocks: 3,
                height_lines: 2,
            }]));
            let zero = ScoreValue::try_from(0).unwrap();
            let score = ScoreGenerator::new_provisional(
                ScoreGeometry {
                    left_origin: RasterPoint {
                        h_clock: 12,
                        v_line: 4,
                    },
                    right_origin: RasterPoint {
                        h_clock: 60,
                        v_line: 7,
                    },
                },
                glyphs,
                zero,
                zero,
            );
            chip = chip
                .with_provisional_field(field)
                .with_provisional_score(score);
        }
        if self.enabled(Signal::LeftPlayer) {
            chip = chip.with_provisional_player(
                PlayerSide::Left,
                PlayerGenerator::new_provisional(
                    RasterPoint {
                        h_clock: 10,
                        v_line: 3,
                    },
                    BatSize::Small,
                ),
            );
        }
        if self.enabled(Signal::RightPlayer) {
            chip = chip.with_provisional_player(
                PlayerSide::Right,
                PlayerGenerator::new_provisional(
                    RasterPoint {
                        h_clock: 10,
                        v_line: 4,
                    },
                    BatSize::Large,
                ),
            );
        }
        if self.enabled(Signal::Ball) {
            chip = chip.with_provisional_ball(BallGenerator::new_provisional(RasterPoint {
                h_clock: 10,
                v_line: 4,
            }));
        }
        chip
    }
}

fn compare(
    fixture: Fixture,
    variant: ChipVariant,
    frame_number: usize,
    frame: &LogicalFrame,
    actual: &[VideoSample],
) -> Result<(), String> {
    let height = match variant {
        ChipVariant::Ay38500 => 312,
        ChipVariant::Ay38500_1 => 262,
    };
    if frame.width() != 128 || frame.height() != height || actual.len() != 128 * height {
        return Err(format!(
            "{fixture:?} {variant:?} frame {frame_number}: expected 128x{height} samples, \
             got {}x{} and {} samples",
            frame.width(),
            frame.height(),
            actual.len()
        ));
    }
    for (index, &sample) in actual.iter().enumerate() {
        let h = index % 128;
        let v = index / 128;
        for signal in SIGNALS {
            let expected = fixture.expected(signal, h, v);
            let actual = signal.get(sample);
            if expected != actual {
                return Err(format!(
                    "{fixture:?} {variant:?} frame {frame_number}, raster line {v}, \
                     horizontal clock {h}, signal {signal:?}: expected {expected:?}, actual {actual:?}"
                ));
            }
        }
    }
    Ok(())
}

fn check_fixture(fixture: Fixture) {
    for variant in [ChipVariant::Ay38500, ChipVariant::Ay38500_1] {
        let mut chip = fixture.chip(variant);
        for frame_number in 0..2 {
            let frame = LogicalFrame::capture(&mut chip).unwrap();
            compare(fixture, variant, frame_number, &frame, frame.samples()).unwrap();
        }
    }
}

#[test]
fn golden_score_field_only() {
    check_fixture(Fixture::ScoreField);
}

#[test]
fn golden_left_player_only() {
    check_fixture(Fixture::LeftPlayer);
}

#[test]
fn golden_right_player_only() {
    check_fixture(Fixture::RightPlayer);
}

#[test]
fn golden_ball_only() {
    check_fixture(Fixture::Ball);
}

#[test]
fn golden_combined_static_frame() {
    check_fixture(Fixture::Combined);
}

#[test]
fn changed_signal_reports_frame_position_and_expected_and_actual_values() {
    let variant = ChipVariant::Ay38500;
    let fixture = Fixture::Combined;
    let frame = LogicalFrame::capture(&mut fixture.chip(variant)).unwrap();
    let mut altered = frame.samples().to_vec();
    altered[4 * 128 + 10].ball = Some(false);
    let error = compare(fixture, variant, 7, &frame, &altered).unwrap_err();
    assert_eq!(
        error,
        "Combined Ay38500 frame 7, raster line 4, horizontal clock 10, \
         signal Ball: expected Some(true), actual Some(false)"
    );
}
