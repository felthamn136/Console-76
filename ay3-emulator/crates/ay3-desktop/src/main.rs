use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use frame_export::{monochrome, Fixture};
use macroquad::prelude::*;
use std::error::Error;

struct Viewer {
    chip: Ay38500,
    pixels: Vec<u8>,
    paused: bool,
}

impl Viewer {
    fn new() -> Result<Self, Box<dyn Error>> {
        let chip = Fixture::Combined.chip(ChipVariant::Ay38500)?;
        let size = chip.timing().variant().clocks_per_frame() as usize;
        let mut pixels = Vec::with_capacity(size * 4);
        for _ in 0..size {
            pixels.extend_from_slice(&[64, 64, 64, 255]);
        }
        Ok(Self {
            chip,
            pixels,
            paused: false,
        })
    }

    fn advance(&mut self, clocks: u32) {
        let width = self.chip.timing().variant().clocks_per_line() as usize;
        for _ in 0..clocks {
            let raster = self.chip.timing().raster_position();
            let index = (usize::from(raster.vertical_line()) * width
                + usize::from(raster.horizontal_clock()))
                * 4;
            let colour = monochrome(self.chip.video_sample());
            self.pixels[index..index + 3].copy_from_slice(&colour);
            self.chip.clock();
        }
    }

    fn reset(&mut self) -> Result<(), Box<dyn Error>> {
        *self = Self::new()?;
        self.paused = true;
        Ok(())
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "AY-3-8500 diagnostic viewer".to_owned(),
        window_width: 1000,
        window_height: 760,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut viewer = match Viewer::new() {
        Ok(viewer) => viewer,
        Err(error) => {
            eprintln!("ay3-desktop: {error}");
            return;
        }
    };
    let variant = viewer.chip.timing().variant();
    let width = variant.clocks_per_line() as u16;
    let height = variant.lines_per_frame() as u16;
    let texture = Texture2D::from_rgba8(width, height, &viewer.pixels);
    texture.set_filter(FilterMode::Nearest);

    loop {
        if is_key_pressed(KeyCode::Space) {
            viewer.paused = !viewer.paused;
        }
        if is_key_pressed(KeyCode::R) {
            if let Err(error) = viewer.reset() {
                eprintln!("ay3-desktop: reset failed: {error}");
                return;
            }
        } else if is_key_pressed(KeyCode::C) {
            viewer.advance(1);
        } else if is_key_pressed(KeyCode::L) {
            viewer.advance(variant.clocks_per_line());
        } else if is_key_pressed(KeyCode::F) || !viewer.paused {
            viewer.advance(variant.clocks_per_frame());
        }

        texture.update_from_bytes(u32::from(width), u32::from(height), &viewer.pixels);
        clear_background(Color::from_rgba(20, 20, 20, 255));

        let available_width = (screen_width() - 380.0).max(1.0);
        let available_height = (screen_height() - 40.0).max(1.0);
        let fit = (available_width / f32::from(width)).min(available_height / f32::from(height));
        let scale = if fit >= 1.0 { fit.floor() } else { fit };
        let raster_width = f32::from(width) * scale;
        let raster_height = f32::from(height) * scale;
        draw_texture_ex(
            &texture,
            20.0,
            20.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(raster_width, raster_height)),
                ..Default::default()
            },
        );

        let x = 40.0 + raster_width;
        let timing = viewer.chip.timing();
        let raster = timing.raster_position();
        let lines = [
            "AY-3-8500 (provisional fixture)".to_owned(),
            format!(
                "Status: {}",
                if viewer.paused { "paused" } else { "running" }
            ),
            format!("Master clock: {}", timing.master_clock()),
            format!("Horizontal: {}", raster.horizontal_clock()),
            format!("Vertical line: {}", raster.vertical_line()),
            format!("Frame: {}", timing.frame_counter()),
            String::new(),
            "Space: pause / resume".to_owned(),
            "C: one master clock".to_owned(),
            "L: 128 clocks (one scanline)".to_owned(),
            "F: 39,936 clocks (one frame)".to_owned(),
            "R: reset and pause".to_owned(),
            String::new(),
            "Grey: unavailable; white: active".to_owned(),
            "Sync is not yet implemented.".to_owned(),
        ];
        for (index, line) in lines.iter().enumerate() {
            draw_text(line, x, 40.0 + index as f32 * 25.0, 20.0, WHITE);
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ay3_core::video::frame::LogicalFrame;
    use frame_export::{render, write_png, Mode};

    #[test]
    fn stepping_and_reset_use_core_clock_counts() {
        let mut viewer = Viewer::new().unwrap();
        let mut expected = viewer.chip.clone();
        viewer.paused = true;
        for clocks in [1, 128, 39_936] {
            viewer.advance(clocks);
            expected.run_clocks(u64::from(clocks));
            assert_eq!(viewer.chip, expected);
        }
        assert_eq!(viewer.chip.timing().master_clock(), 40_065);
        viewer.reset().unwrap();
        assert!(viewer.paused);
        assert_eq!(viewer.chip, Viewer::new().unwrap().chip);
        assert!(viewer
            .pixels
            .chunks_exact(4)
            .all(|pixel| pixel == [64, 64, 64, 255]));
    }

    #[test]
    fn completed_viewer_frame_matches_headless_exported_png() {
        let mut viewer = Viewer::new().unwrap();
        let mut reference = viewer.chip.clone();
        viewer.advance(reference.timing().variant().clocks_per_frame());
        let frame = LogicalFrame::capture(&mut reference).unwrap();
        assert_eq!(viewer.chip, reference);
        let image = render(&frame, Mode::Monochrome, 1).unwrap();
        let mut png_bytes = Vec::new();
        write_png(&image, &mut png_bytes).unwrap();
        let mut decoder = png::Decoder::new(png_bytes.as_slice()).read_info().unwrap();
        let mut rgb = vec![0; decoder.output_buffer_size()];
        let info = decoder.next_frame(&mut rgb).unwrap();
        assert_eq!((info.width, info.height), (128, 312));
        for (index, (rgba, rgb)) in viewer
            .pixels
            .chunks_exact(4)
            .zip(rgb[..info.buffer_size()].chunks_exact(3))
            .enumerate()
        {
            assert_eq!(&rgba[..3], rgb, "raster position {index}");
            assert_eq!(rgba[3], 255);
        }
    }
}
