//! Provisional diagnostic fixtures and monochrome presentation mapping.

use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::video::ball::BallGenerator;
use ay3_core::video::field::FieldGenerator;
use ay3_core::video::frame::LogicalFrame;
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};
use ay3_core::video::VideoSample;
use std::error::Error;
use std::io;

/// Provisional test geometry, not a hardware-verified reference screen.
#[derive(Debug, Clone, Copy)]
pub enum Fixture {
    ScoreField,
    LeftPlayer,
    RightPlayer,
    Ball,
    Combined,
}

impl Fixture {
    /// Constructs a chip using the M1-P009 provisional test fixture.
    pub fn chip(self, variant: ChipVariant) -> Result<Ay38500, Box<dyn Error>> {
        let mut chip = Ay38500::new(variant);
        if matches!(self, Self::ScoreField | Self::Combined) {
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
            let zero = ScoreValue::try_from(0)?;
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
        if matches!(self, Self::LeftPlayer | Self::Combined) {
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
        if matches!(self, Self::RightPlayer | Self::Combined) {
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
        if matches!(self, Self::Ball | Self::Combined) {
            chip = chip.with_provisional_ball(BallGenerator::new_provisional(RasterPoint {
                h_clock: 10,
                v_line: 4,
            }));
        }
        Ok(chip)
    }
}

/// Diagnostic RGB: white for any active signal, grey for unknown, black otherwise.
pub fn monochrome(sample: VideoSample) -> [u8; 3] {
    let signals = [
        sample.ball,
        sample.left_player,
        sample.right_player,
        sample.score_field,
        sample.sync,
    ];
    if signals.contains(&Some(true)) {
        [255, 255, 255]
    } else if signals.contains(&None) {
        [64, 64, 64]
    } else {
        [0, 0, 0]
    }
}

/// Diagnostic image mode.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    Monochrome,
    Sources,
}

const UNKNOWN: [u8; 3] = [64, 64, 64];
const INACTIVE: [u8; 3] = [0, 0, 0];
const SOURCE_COLOURS: [[u8; 3]; 5] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 128, 255],
    [255, 255, 0],
    [255, 0, 255],
];

fn colour(sample: VideoSample, mode: Mode, panel: usize) -> [u8; 3] {
    match mode {
        Mode::Monochrome => monochrome(sample),
        Mode::Sources => match [
            sample.ball,
            sample.left_player,
            sample.right_player,
            sample.score_field,
            sample.sync,
        ][panel]
        {
            Some(true) => SOURCE_COLOURS[panel],
            Some(false) => INACTIVE,
            None => UNKNOWN,
        },
    }
}

/// An RGB diagnostic image.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Converts a logical frame into a nearest-neighbour-scaled diagnostic image.
pub fn render(frame: &LogicalFrame, mode: Mode, scale: u32) -> Result<Image, Box<dyn Error>> {
    if !(1..=8).contains(&scale) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "scale must be an integer from 1 to 8",
        )
        .into());
    }
    let panels = match mode {
        Mode::Monochrome => 1,
        Mode::Sources => 5,
    };
    let width = u32::try_from(frame.width())? * scale;
    let height = u32::try_from(frame.height())? * scale * panels;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    for panel in 0..panels as usize {
        for line in frame.samples().chunks_exact(frame.width()) {
            for _ in 0..scale {
                for &sample in line {
                    let pixel = colour(sample, mode, panel);
                    for _ in 0..scale {
                        pixels.extend_from_slice(&pixel);
                    }
                }
            }
        }
    }
    Ok(Image {
        width,
        height,
        pixels,
    })
}

/// Encodes an RGB image as a PNG.
pub fn write_png(image: &Image, mut destination: impl io::Write) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(&mut destination, image.width, image.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.pixels)?;
    writer.finish()?;
    destination.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 3] {
        let index = ((y * image.width + x) * 3) as usize;
        image.pixels[index..index + 3].try_into().unwrap()
    }

    #[test]
    fn colour_mapping_retains_unknown_and_simultaneous_signals() {
        let mut sample = VideoSample {
            ball: Some(false),
            left_player: Some(false),
            right_player: Some(false),
            score_field: Some(false),
            sync: Some(false),
        };
        assert_eq!(colour(sample, Mode::Monochrome, 0), INACTIVE);
        for panel in 0..5 {
            assert_eq!(colour(sample, Mode::Sources, panel), INACTIVE);
        }
        sample = VideoSample {
            ball: Some(true),
            left_player: Some(true),
            right_player: Some(true),
            score_field: Some(true),
            sync: Some(true),
        };
        assert_eq!(colour(sample, Mode::Monochrome, 0), [255, 255, 255]);
        for (panel, expected) in SOURCE_COLOURS.iter().enumerate() {
            assert_eq!(colour(sample, Mode::Sources, panel), *expected);
        }
        sample.sync = None;
        assert_eq!(colour(sample, Mode::Sources, 4), UNKNOWN);
        assert_eq!(colour(sample, Mode::Monochrome, 0), [255, 255, 255]);
        sample.ball = Some(false);
        sample.left_player = Some(false);
        sample.right_player = Some(false);
        sample.score_field = Some(false);
        assert_eq!(colour(sample, Mode::Monochrome, 0), UNKNOWN);
    }

    #[test]
    fn frames_render_at_nearest_neighbour_scale_for_both_variants() {
        for (variant, height) in [(ChipVariant::Ay38500, 312), (ChipVariant::Ay38500_1, 262)] {
            let mut chip = Fixture::Combined.chip(variant).unwrap();
            let frame = LogicalFrame::capture(&mut chip).unwrap();
            let mono = render(&frame, Mode::Monochrome, 2).unwrap();
            let sources = render(&frame, Mode::Sources, 2).unwrap();
            assert_eq!((mono.width, mono.height), (256, height * 2));
            assert_eq!((sources.width, sources.height), (256, height * 2 * 5));
            assert_eq!(pixel(&mono, 0, 0), UNKNOWN);
            assert_eq!(pixel(&mono, 20, 8), [255, 255, 255]);
            for panel in 0..4 {
                for dy in 0..2 {
                    for dx in 0..2 {
                        assert_eq!(
                            pixel(&sources, 20 + dx, panel as u32 * height * 2 + 8 + dy),
                            SOURCE_COLOURS[panel]
                        );
                    }
                }
            }
            assert_eq!(pixel(&sources, 0, 0), INACTIVE);
            assert_eq!(pixel(&sources, 0, height * 2 * 4), UNKNOWN);
        }
    }

    #[test]
    fn png_encoding_is_valid_and_deterministic() {
        let mut chip = Fixture::Ball.chip(ChipVariant::Ay38500).unwrap();
        let frame = LogicalFrame::capture(&mut chip).unwrap();
        let image = render(&frame, Mode::Sources, 1).unwrap();
        let mut first = Vec::new();
        let mut second = Vec::new();
        write_png(&image, &mut first).unwrap();
        write_png(&image, &mut second).unwrap();
        assert_eq!(first, second);

        let decoder = png::Decoder::new(first.as_slice());
        let mut reader = decoder.read_info().unwrap();
        let mut decoded = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut decoded).unwrap();
        assert_eq!((info.width, info.height), (image.width, image.height));
        assert_eq!(&decoded[..info.buffer_size()], image.pixels);
    }
}
