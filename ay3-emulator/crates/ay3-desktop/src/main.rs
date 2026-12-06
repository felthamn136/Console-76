use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::geometry::{
    ProvisionalSquashCourtGeometry, ProvisionalTennisGeometry, SquashCourtGeometry, TennisGeometry,
};
use ay3_core::game::{GameState, ResolvedGameSelection};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive, PinLevel};
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};
use frame_export::monochrome;
use macroquad::prelude::*;
use std::error::Error;

#[cfg(test)]
#[path = "../../ay3-core/tests/support/practice_scenarios.rs"]
mod practice_scenarios;
#[cfg(test)]
#[path = "../../ay3-core/tests/support/tennis_scenarios.rs"]
mod tennis_scenarios;
#[cfg(test)]
#[path = "../../ay3-core/tests/support/tennis_script.rs"]
mod tennis_script;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GameMode {
    Tennis,
    Practice,
}

fn parse_mode(args: impl IntoIterator<Item = String>) -> Result<GameMode, String> {
    let mut args = args.into_iter();
    let mode = match args.next().as_deref() {
        None | Some("--tennis") => GameMode::Tennis,
        Some("--practice") => GameMode::Practice,
        Some(arg) => {
            return Err(format!(
                "unknown option {arg:?}; use --tennis or --practice"
            ))
        }
    };
    if let Some(arg) = args.next() {
        return Err(format!(
            "unexpected argument {arg:?}; use --tennis or --practice"
        ));
    }
    Ok(mode)
}

// TODO(GEOMETRY-VERIFY): This court and the score glyphs are playable fixtures,
// not verified AY-3-8500 positions or numeral shapes.
fn game_fixture(mode: GameMode) -> Result<Ay38500, Box<dyn Error>> {
    let variant = ChipVariant::Ay38500;
    let bat = |h_clock| {
        PlayerGenerator::new_provisional(
            RasterPoint {
                h_clock,
                v_line: 137,
            },
            BatSize::Large,
        )
    };
    let tennis_geometry = || {
        TennisGeometry::new_provisional(
            variant,
            ProvisionalTennisGeometry {
                top_boundary: RasterRect {
                    left: 9,
                    top: 40,
                    width_clocks: 110,
                    height_lines: 2,
                },
                bottom_boundary: RasterRect {
                    left: 9,
                    top: 260,
                    width_clocks: 110,
                    height_lines: 2,
                },
                other_field_elements: (50..255)
                    .step_by(12)
                    .map(|top| RasterRect {
                        left: 63,
                        top,
                        width_clocks: 1,
                        height_lines: 6,
                    })
                    .collect(),
                left_bat: bat(20),
                right_bat: bat(108),
                left_scoring_plane: 9,
                right_scoring_plane: 119,
            },
        )
    };
    let segments = [
        RasterRect {
            left: 0,
            top: 0,
            width_clocks: 5,
            height_lines: 1,
        },
        RasterRect {
            left: 4,
            top: 0,
            width_clocks: 1,
            height_lines: 5,
        },
        RasterRect {
            left: 4,
            top: 4,
            width_clocks: 1,
            height_lines: 5,
        },
        RasterRect {
            left: 0,
            top: 8,
            width_clocks: 5,
            height_lines: 1,
        },
        RasterRect {
            left: 0,
            top: 4,
            width_clocks: 1,
            height_lines: 5,
        },
        RasterRect {
            left: 0,
            top: 0,
            width_clocks: 1,
            height_lines: 5,
        },
        RasterRect {
            left: 0,
            top: 4,
            width_clocks: 5,
            height_lines: 1,
        },
    ];
    let masks = [
        0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f, 0x77, 0x7c, 0x39, 0x5e, 0x79,
        0x71,
    ];
    let glyphs = masks.map(|mask| {
        Some(ScoreGlyph::new_provisional(
            segments
                .iter()
                .enumerate()
                .filter_map(|(index, rect)| (mask & (1 << index) != 0).then_some(*rect))
                .collect(),
        ))
    });
    let score = ScoreGenerator::new_provisional(
        ScoreGeometry {
            left_origin: RasterPoint {
                h_clock: 35,
                v_line: 18,
            },
            right_origin: RasterPoint {
                h_clock: 85,
                v_line: 18,
            },
        },
        glyphs,
        ScoreValue::ZERO,
        ScoreValue::ZERO,
    );
    let mut chip = Ay38500::new(variant).with_provisional_score(score);
    match mode {
        GameMode::Tennis => chip.set_provisional_tennis_geometry(tennis_geometry()?)?,
        GameMode::Practice => {
            let court = SquashCourtGeometry::new_provisional(
                variant,
                ProvisionalSquashCourtGeometry {
                    left_wall: RasterRect {
                        left: 9,
                        top: 40,
                        width_clocks: 1,
                        height_lines: 222,
                    },
                    top_boundary: RasterRect {
                        left: 9,
                        top: 40,
                        width_clocks: 110,
                        height_lines: 2,
                    },
                    bottom_boundary: RasterRect {
                        left: 9,
                        top: 260,
                        width_clocks: 110,
                        height_lines: 2,
                    },
                },
            )?;
            chip.set_provisional_practice_court(court)?;
            chip.set_provisional_practice_bat(bat(108))?;
        }
    }
    let center = NormalisedPaddle::new(0.5)?;
    if mode == GameMode::Tennis {
        chip.set_paddle_position(PaddleInputPin::LeftBat, center)?;
    }
    chip.set_paddle_position(PaddleInputPin::RightBat, center)?;
    chip.drive(
        match mode {
            GameMode::Tennis => DigitalInputPin::Tennis,
            GameMode::Practice => DigitalInputPin::Practice,
        },
        PinDrive::Low,
    );
    chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Open);
    Ok(chip)
}

#[derive(Debug, Clone, Copy, Default)]
struct HostControls {
    left_up: bool,
    left_down: bool,
    right_up: bool,
    right_down: bool,
    reset: bool,
    serve: bool,
    toggle_speed: bool,
    toggle_size: bool,
    toggle_angles: bool,
    toggle_serve_mode: bool,
}

struct Viewer {
    chip: Ay38500,
    pixels: Vec<u8>,
    paused: bool,
    left_paddle: f64,
    right_paddle: f64,
}

impl Viewer {
    fn new(mode: GameMode) -> Result<Self, Box<dyn Error>> {
        let chip = game_fixture(mode)?;
        let size = chip.timing().variant().clocks_per_frame() as usize;
        let mut pixels = Vec::with_capacity(size * 4);
        for _ in 0..size {
            pixels.extend_from_slice(&[64, 64, 64, 255]);
        }
        Ok(Self {
            chip,
            pixels,
            paused: false,
            left_paddle: 0.5,
            right_paddle: 0.5,
        })
    }

    fn apply_controls(&mut self, input: HostControls, clocks: u32) -> Result<(), Box<dyn Error>> {
        for (pressed, pin) in [
            (input.toggle_speed, DigitalInputPin::BallSpeed),
            (input.toggle_size, DigitalInputPin::BatSize),
            (input.toggle_angles, DigitalInputPin::BallAngles),
            (input.toggle_serve_mode, DigitalInputPin::ManualServe),
        ] {
            if pressed {
                let drive = match self.chip.resolved_input(pin) {
                    PinLevel::Low => PinDrive::Open,
                    PinLevel::High => PinDrive::Low,
                };
                self.chip.drive(pin, drive);
            }
        }
        let reset_edge =
            input.reset && self.chip.resolved_input(DigitalInputPin::Reset) == PinLevel::High;
        self.chip.drive(
            DigitalInputPin::Reset,
            if input.reset {
                PinDrive::Low
            } else {
                PinDrive::Open
            },
        );
        if reset_edge {
            for pixel in self.pixels.chunks_exact_mut(4) {
                pixel.copy_from_slice(&[64, 64, 64, 255]);
            }
        }
        self.chip.drive_manual_serve_action(if input.serve {
            PinDrive::Low
        } else {
            PinDrive::Open
        });

        let delta =
            0.025 * f64::from(clocks) / f64::from(self.chip.timing().variant().clocks_per_frame());
        let tennis_selected = self.chip.game_selection() == ResolvedGameSelection::Tennis;
        for (up, down, value, pin) in [
            (
                input.left_up && tennis_selected,
                input.left_down && tennis_selected,
                &mut self.left_paddle,
                PaddleInputPin::LeftBat,
            ),
            (
                input.right_up,
                input.right_down,
                &mut self.right_paddle,
                PaddleInputPin::RightBat,
            ),
        ] {
            let direction = i8::from(down) - i8::from(up);
            if direction != 0 && clocks != 0 {
                *value = (*value + f64::from(direction) * delta).clamp(0.0, 1.0);
                self.chip
                    .set_paddle_position(pin, NormalisedPaddle::new(*value)?)?;
            }
        }
        Ok(())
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
}

fn window_conf() -> Conf {
    Conf {
        window_title: "AY-3-8500 (provisional)".to_owned(),
        window_width: 1000,
        window_height: 760,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mode = match parse_mode(std::env::args().skip(1)) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("ay3-desktop: {error}");
            std::process::exit(2);
        }
    };
    let mut viewer = match Viewer::new(mode) {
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
        if is_key_pressed(KeyCode::P) {
            viewer.paused = !viewer.paused;
        }
        let clocks = if is_key_pressed(KeyCode::C) {
            1
        } else if is_key_pressed(KeyCode::L) {
            variant.clocks_per_line()
        } else if is_key_pressed(KeyCode::F) || !viewer.paused {
            variant.clocks_per_frame()
        } else {
            0
        };
        let input = HostControls {
            left_up: is_key_down(KeyCode::W),
            left_down: is_key_down(KeyCode::S),
            right_up: is_key_down(KeyCode::Up),
            right_down: is_key_down(KeyCode::Down),
            reset: is_key_down(KeyCode::R) || is_key_pressed(KeyCode::R),
            serve: is_key_down(KeyCode::Space) || is_key_pressed(KeyCode::Space),
            toggle_speed: is_key_pressed(KeyCode::B),
            toggle_size: is_key_pressed(KeyCode::N),
            toggle_angles: is_key_pressed(KeyCode::T),
            toggle_serve_mode: is_key_pressed(KeyCode::A),
        };
        if let Err(error) = viewer.apply_controls(input, clocks) {
            eprintln!("ay3-desktop: control input failed: {error}");
            return;
        }
        viewer.advance(clocks);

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
        let (game, phase, score) = match viewer.chip.game_state() {
            Some(GameState::Tennis(state)) => (
                "Tennis",
                format!("{:?}", state.phase()),
                format!(
                    "{} - {}",
                    state.left_score().get(),
                    state.right_score().get()
                ),
            ),
            Some(GameState::Practice(state)) => (
                "Practice",
                format!("{:?}", state.phase()),
                format!(
                    "misses {} (other {})",
                    state.score().get(),
                    state.right_score().get()
                ),
            ),
            _ => (
                "Unselected",
                "unavailable".to_owned(),
                "unavailable".to_owned(),
            ),
        };
        let setting = |pin| viewer.chip.resolved_input(pin) == PinLevel::Low;
        let lines = [
            format!("{game} (provisional fixture)"),
            format!(
                "Status: {}",
                if viewer.paused { "paused" } else { "running" }
            ),
            format!("Phase: {phase}"),
            format!("Score: {score}"),
            format!(
                "B speed: {}",
                if setting(DigitalInputPin::BallSpeed) {
                    "fast"
                } else {
                    "slow"
                }
            ),
            format!(
                "N bat: {}",
                if setting(DigitalInputPin::BatSize) {
                    "small"
                } else {
                    "large"
                }
            ),
            format!(
                "T angles: {}",
                if setting(DigitalInputPin::BallAngles) {
                    "four"
                } else {
                    "two"
                }
            ),
            format!(
                "A serve: {}",
                if setting(DigitalInputPin::ManualServe) {
                    "automatic"
                } else {
                    "manual"
                }
            ),
            format!("Master clock: {}", timing.master_clock()),
            format!(
                "Raster: {}, {}   Frame: {}",
                raster.horizontal_clock(),
                raster.vertical_line(),
                timing.frame_counter()
            ),
            String::new(),
            if game == "Practice" {
                "W / S: unused in Practice".to_owned()
            } else {
                "W / S: left bat".to_owned()
            },
            "Up / Down: right bat".to_owned(),
            "Space: manual serve".to_owned(),
            "R: reset".to_owned(),
            "P: pause / resume".to_owned(),
            "C / L / F: clock / line / frame".to_owned(),
            String::new(),
            "Grey: unavailable; white: active".to_owned(),
            "Raster score: hexadecimal 0-F".to_owned(),
            "Sync is not implemented.".to_owned(),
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
    use ay3_core::game::{PracticePhase, TennisPhase};
    use ay3_core::video::frame::LogicalFrame;
    use frame_export::{render, write_png, Mode};

    #[test]
    fn game_option_selects_the_physical_pin() {
        assert_eq!(parse_mode(Vec::new()).unwrap(), GameMode::Tennis);
        assert_eq!(
            parse_mode(["--tennis".to_owned()]).unwrap(),
            GameMode::Tennis
        );
        assert_eq!(
            parse_mode(["--practice".to_owned()]).unwrap(),
            GameMode::Practice
        );
        assert!(parse_mode(["--squash".to_owned()]).is_err());
        assert!(parse_mode(["--practice".to_owned(), "--tennis".to_owned()]).is_err());

        for (mode, expected, selected, other) in [
            (
                GameMode::Tennis,
                ResolvedGameSelection::Tennis,
                DigitalInputPin::Tennis,
                DigitalInputPin::Practice,
            ),
            (
                GameMode::Practice,
                ResolvedGameSelection::Practice,
                DigitalInputPin::Practice,
                DigitalInputPin::Tennis,
            ),
        ] {
            let viewer = Viewer::new(mode).unwrap();
            assert_eq!(viewer.chip.game_selection(), expected);
            assert_eq!(viewer.chip.input_drive(selected), PinDrive::Low);
            assert_eq!(viewer.chip.input_drive(other), PinDrive::Open);
            assert_eq!(
                viewer.chip.input_drive(DigitalInputPin::Squash),
                PinDrive::Open
            );
            assert_eq!(
                viewer.chip.input_drive(DigitalInputPin::Soccer),
                PinDrive::Open
            );
        }
    }

    #[test]
    fn practice_host_controls_only_apply_supported_inputs() {
        let mut viewer = Viewer::new(GameMode::Practice).unwrap();
        let mut expected = viewer.chip.clone();
        let input = HostControls {
            left_up: true,
            right_down: true,
            reset: true,
            serve: true,
            toggle_speed: true,
            toggle_size: true,
            toggle_angles: true,
            toggle_serve_mode: true,
            ..Default::default()
        };
        viewer.apply_controls(input, 39_936).unwrap();
        for pin in [
            DigitalInputPin::BallSpeed,
            DigitalInputPin::BatSize,
            DigitalInputPin::BallAngles,
        ] {
            expected.drive(pin, PinDrive::Low);
        }
        expected.drive(DigitalInputPin::ManualServe, PinDrive::Open);
        expected.drive(DigitalInputPin::Reset, PinDrive::Low);
        expected.drive_manual_serve_action(PinDrive::Low);
        expected
            .set_paddle_position(
                PaddleInputPin::RightBat,
                NormalisedPaddle::new(0.525).unwrap(),
            )
            .unwrap();
        assert_eq!(viewer.left_paddle, 0.5);
        assert_eq!(viewer.chip, expected);
        viewer.advance(1);
        expected.clock();
        assert_eq!(viewer.chip, expected);
        assert_eq!(viewer.chip.practice_state().phase(), PracticePhase::Playing);
        viewer.apply_controls(HostControls::default(), 0).unwrap();
        expected.drive(DigitalInputPin::Reset, PinDrive::Open);
        expected.drive_manual_serve_action(PinDrive::Open);
        assert_eq!(viewer.chip, expected);
    }

    #[test]
    fn practice_reset_and_serve_match_headless_scenarios_at_each_clock() {
        for name in ["practice_reset", "practice_basic_serve"] {
            let original = practice_scenarios::scenarios()
                .into_iter()
                .find(|scenario| scenario.name == name)
                .unwrap();
            let mut viewer = Viewer::new(GameMode::Practice).unwrap();
            viewer
                .apply_controls(
                    HostControls {
                        reset: true,
                        toggle_serve_mode: name == "practice_reset",
                        ..Default::default()
                    },
                    0,
                )
                .unwrap();
            for clock in 0..=original.end_clock {
                if clock > 0 {
                    viewer.advance(1);
                    if name == "practice_reset" {
                        viewer.apply_controls(HostControls::default(), 0).unwrap();
                    }
                }
                let mut scenario = original.clone();
                scenario.end_clock = clock;
                scenario.events.retain(|event| event.clock <= clock);
                scenario
                    .expectations
                    .retain(|expectation| expectation.clock <= clock);
                let scripted = tennis_script::run_practice(&scenario).unwrap();
                let actual = viewer.chip.practice_state();
                let expected = scripted.practice_state();
                assert_eq!(
                    viewer.chip.timing(),
                    scripted.timing(),
                    "{name} clock {clock}"
                );
                assert_eq!(actual.phase(), expected.phase(), "{name} clock {clock}");
                assert_eq!(
                    (actual.score(), actual.right_score()),
                    (expected.score(), expected.right_score()),
                    "{name} clock {clock}"
                );
                assert_eq!(
                    actual.manual_serve_pending(),
                    expected.manual_serve_pending(),
                    "{name} clock {clock}"
                );
                assert_eq!(
                    actual.ball().map(|b| (
                        b.horizontal_direction(),
                        b.vertical_direction(),
                        b.angle(),
                        b.movement_counter(),
                        b.vertical_phase()
                    )),
                    expected.ball().map(|b| (
                        b.horizontal_direction(),
                        b.vertical_direction(),
                        b.angle(),
                        b.movement_counter(),
                        b.vertical_phase()
                    )),
                    "{name} clock {clock}"
                );
                assert_eq!(
                    viewer.chip.game_observations(),
                    scripted.game_observations(),
                    "{name} clock {clock}"
                );
            }
        }
    }

    #[test]
    fn practice_viewer_frame_matches_headless_capture() {
        let mut viewer = Viewer::new(GameMode::Practice).unwrap();
        let mut reference = viewer.chip.clone();
        viewer.advance(reference.timing().variant().clocks_per_frame());
        let frame = LogicalFrame::capture(&mut reference).unwrap();
        assert_eq!(viewer.chip, reference);
        let image = render(&frame, Mode::Monochrome, 1).unwrap();
        for (rgba, rgb) in viewer
            .pixels
            .chunks_exact(4)
            .zip(image.pixels.chunks_exact(3))
        {
            assert_eq!(&rgba[..3], rgb);
        }
    }

    #[test]
    fn simulated_practice_controls_hit_wall_miss_and_reset() {
        use ay3_core::game::ball::HorizontalDirection;
        let mut viewer = Viewer::new(GameMode::Practice).unwrap();
        let frame = viewer.chip.timing().variant().clocks_per_frame();
        let mut hit = false;
        let mut wall = false;
        for index in 0..180 {
            viewer
                .apply_controls(
                    HostControls {
                        right_down: index < 2,
                        right_up: wall,
                        toggle_speed: index == 0,
                        ..Default::default()
                    },
                    frame,
                )
                .unwrap();
            viewer.advance(frame);
            if let Some(ball) = viewer.chip.practice_state().ball() {
                if ball.horizontal_direction() == HorizontalDirection::Left {
                    hit = true;
                } else if hit {
                    wall = true;
                }
            }
            if wall && viewer.chip.practice_state().score().get() > 0 {
                break;
            }
        }
        assert!(hit, "player did not return the serve");
        assert!(wall, "ball did not return from the wall");
        assert!(
            viewer.chip.practice_state().score().get() > 0,
            "miss was not scored"
        );
        viewer
            .apply_controls(
                HostControls {
                    reset: true,
                    ..Default::default()
                },
                0,
            )
            .unwrap();
        assert_eq!(viewer.chip.practice_state().score(), ScoreValue::ZERO);
        assert_eq!(
            viewer.chip.practice_state().phase(),
            PracticePhase::WaitingForServe
        );
        viewer.advance(1);
        assert_eq!(viewer.chip.practice_state().phase(), PracticePhase::Playing);
    }

    #[test]
    fn stepping_and_reset_use_core_clock_and_pin_interfaces() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        let mut expected = viewer.chip.clone();
        viewer.paused = true;
        for clocks in [1, 128, 39_936] {
            viewer.advance(clocks);
            expected.run_clocks(u64::from(clocks));
            assert_eq!(viewer.chip, expected);
        }
        assert_eq!(viewer.chip.timing().master_clock(), 40_065);
        assert!(viewer
            .pixels
            .chunks_exact(4)
            .any(|pixel| pixel != [64, 64, 64, 255]));
        viewer
            .apply_controls(
                HostControls {
                    reset: true,
                    ..Default::default()
                },
                0,
            )
            .unwrap();
        expected.drive(DigitalInputPin::Reset, PinDrive::Low);
        assert_eq!(viewer.chip, expected);
        assert_eq!(viewer.chip.timing().master_clock(), 40_065);
        assert_eq!(
            viewer.chip.tennis_state().phase(),
            TennisPhase::WaitingForServe
        );
        assert!(viewer
            .pixels
            .chunks_exact(4)
            .all(|pixel| pixel == [64, 64, 64, 255]));
        viewer.apply_controls(HostControls::default(), 0).unwrap();
        expected.drive(DigitalInputPin::Reset, PinDrive::Open);
        assert_eq!(viewer.chip, expected);
    }

    #[test]
    fn host_controls_match_hardware_input_sequence() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        let mut expected = viewer.chip.clone();
        let input = HostControls {
            left_up: true,
            right_down: true,
            reset: true,
            serve: true,
            toggle_speed: true,
            toggle_size: true,
            toggle_angles: true,
            toggle_serve_mode: true,
            ..Default::default()
        };
        viewer.apply_controls(input, 39_936).unwrap();
        for pin in [
            DigitalInputPin::BallSpeed,
            DigitalInputPin::BatSize,
            DigitalInputPin::BallAngles,
        ] {
            expected.drive(pin, PinDrive::Low);
        }
        expected.drive(DigitalInputPin::ManualServe, PinDrive::Open);
        expected.drive(DigitalInputPin::Reset, PinDrive::Low);
        expected.drive_manual_serve_action(PinDrive::Low);
        expected
            .set_paddle_position(
                PaddleInputPin::LeftBat,
                NormalisedPaddle::new(0.475).unwrap(),
            )
            .unwrap();
        expected
            .set_paddle_position(
                PaddleInputPin::RightBat,
                NormalisedPaddle::new(0.525).unwrap(),
            )
            .unwrap();
        assert_eq!(viewer.chip, expected);
        viewer.advance(1);
        expected.clock();
        assert_eq!(viewer.chip, expected);
        assert_eq!(viewer.chip.tennis_state().phase(), TennisPhase::Playing);
        viewer.apply_controls(HostControls::default(), 0).unwrap();
        expected.drive(DigitalInputPin::Reset, PinDrive::Open);
        expected.drive_manual_serve_action(PinDrive::Open);
        assert_eq!(viewer.chip, expected);
    }

    #[test]
    fn host_reset_and_automatic_serve_match_scripted_scenarios() {
        for name in ["tennis_reset", "tennis_basic_serve"] {
            let scenario = tennis_scenarios::scenarios()
                .into_iter()
                .find(|scenario| scenario.name == name)
                .unwrap();
            let scripted = tennis_script::run(&scenario).unwrap();
            let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
            viewer
                .apply_controls(
                    HostControls {
                        reset: true,
                        toggle_serve_mode: name == "tennis_reset",
                        ..Default::default()
                    },
                    1,
                )
                .unwrap();
            viewer.advance(1);
            let remaining = u32::try_from(scenario.end_clock - 1).unwrap();
            viewer
                .apply_controls(HostControls::default(), remaining)
                .unwrap();
            viewer.advance(remaining);
            let actual = viewer.chip.tennis_state();
            let expected = scripted.tennis_state();
            assert_eq!(viewer.chip.timing(), scripted.timing(), "{name}");
            assert_eq!(actual.phase(), expected.phase(), "{name}");
            assert_eq!(actual.left_score(), expected.left_score(), "{name}");
            assert_eq!(actual.right_score(), expected.right_score(), "{name}");
            assert_eq!(
                actual.ball().map(|ball| (
                    ball.horizontal_direction(),
                    ball.vertical_direction(),
                    ball.angle(),
                    ball.movement_counter()
                )),
                expected.ball().map(|ball| (
                    ball.horizontal_direction(),
                    ball.vertical_direction(),
                    ball.angle(),
                    ball.movement_counter()
                )),
                "{name}"
            );
        }
    }

    #[test]
    fn paddle_inputs_are_independent_clamped_and_clock_scaled() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        let input = HostControls {
            left_up: true,
            right_down: true,
            ..Default::default()
        };
        viewer.apply_controls(input, 0).unwrap();
        assert_eq!((viewer.left_paddle, viewer.right_paddle), (0.5, 0.5));
        viewer.apply_controls(input, 39_936 * 40).unwrap();
        assert_eq!((viewer.left_paddle, viewer.right_paddle), (0.0, 1.0));
        let geometry = viewer.chip.tennis_state().geometry().unwrap();
        assert_eq!(
            geometry
                .bat(ay3_core::video::player::PlayerSide::Left)
                .bounds()
                .top,
            42
        );
        assert_eq!(
            geometry
                .bat(ay3_core::video::player::PlayerSide::Right)
                .bounds()
                .top,
            232
        );
        let before = viewer.chip.clone();
        viewer
            .apply_controls(
                HostControls {
                    left_up: true,
                    left_down: true,
                    right_up: true,
                    right_down: true,
                    ..Default::default()
                },
                39_936,
            )
            .unwrap();
        assert_eq!(viewer.chip, before);
    }

    #[test]
    fn simulated_host_controls_can_play_a_complete_two_player_game() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        let frame = viewer.chip.timing().variant().clocks_per_frame();
        let mut input = HostControls {
            left_up: true,
            right_down: true,
            toggle_speed: true,
            ..Default::default()
        };
        for _ in 0..1_000 {
            viewer.apply_controls(input, frame).unwrap();
            viewer.advance(frame);
            input.toggle_speed = false;
            if viewer.chip.tennis_state().left_score().get() > 0 {
                break;
            }
        }
        assert!(viewer.chip.tennis_state().left_score().get() > 0);
        for _ in 0..1_000 {
            let input = HostControls {
                left_up: true,
                right_up: viewer.right_paddle > 0.5,
                ..Default::default()
            };
            viewer.apply_controls(input, frame).unwrap();
            viewer.advance(frame);
            if viewer.chip.tennis_state().phase() == TennisPhase::GameOver {
                break;
            }
        }
        let state = viewer.chip.tennis_state();
        assert_eq!(state.phase(), TennisPhase::GameOver);
        assert!(state.left_score().get() > 0);
        assert!(state.right_score().get() > 0);
        assert!(state.left_score().get() == 15 || state.right_score().get() == 15);
    }

    #[test]
    fn completed_viewer_frame_matches_headless_exported_png() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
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
