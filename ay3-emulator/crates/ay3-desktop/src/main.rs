use ay3_core::chip::Ay38500;
use ay3_core::config::ChipVariant;
use ay3_core::game::geometry::{
    GoalGeometry, ProvisionalSoccerGeometry, ProvisionalSquashCourtGeometry,
    ProvisionalTennisGeometry, SoccerGeometry, SquashCourtGeometry, TennisGeometry, VerticalSpan,
};
use ay3_core::game::soccer::{ProvisionalSoccerObject, SoccerSideGeometry};
use ay3_core::game::{GameState, ResolvedGameSelection};
use ay3_core::paddle::NormalisedPaddle;
use ay3_core::pins::{DigitalInputPin, PaddleInputPin, PinDrive, PinLevel};
use ay3_core::video::geometry::{RasterPoint, RasterRect};
use ay3_core::video::player::{BatSize, PlayerGenerator, PlayerSide};
use ay3_core::video::score::{ScoreGenerator, ScoreGeometry, ScoreGlyph, ScoreValue};
use frame_export::monochrome;
use macroquad::prelude::*;
use std::error::Error;

#[cfg(test)]
#[path = "../../ay3-core/tests/support/practice_scenarios.rs"]
mod practice_scenarios;
#[cfg(test)]
#[path = "../../ay3-core/tests/support/squash_scenarios.rs"]
mod squash_scenarios;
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
    Squash,
    Soccer,
}

impl GameMode {
    fn pin(self) -> DigitalInputPin {
        match self {
            Self::Tennis => DigitalInputPin::Tennis,
            Self::Soccer => DigitalInputPin::Soccer,
            Self::Squash => DigitalInputPin::Squash,
            Self::Practice => DigitalInputPin::Practice,
        }
    }

    fn selection(self) -> ResolvedGameSelection {
        match self {
            Self::Tennis => ResolvedGameSelection::Tennis,
            Self::Soccer => ResolvedGameSelection::Soccer,
            Self::Squash => ResolvedGameSelection::Squash,
            Self::Practice => ResolvedGameSelection::Practice,
        }
    }
}

fn parse_mode(args: impl IntoIterator<Item = String>) -> Result<GameMode, String> {
    let mut args = args.into_iter();
    let mode = match args.next().as_deref() {
        None | Some("--tennis") => GameMode::Tennis,
        Some("--practice") => GameMode::Practice,
        Some("--squash") => GameMode::Squash,
        Some("--soccer") => GameMode::Soccer,
        Some(arg) => {
            return Err(format!(
                "unknown option {arg:?}; use --tennis, --soccer, --squash or --practice"
            ))
        }
    };
    if let Some(arg) = args.next() {
        return Err(format!(
            "unexpected argument {arg:?}; use --tennis, --soccer, --squash or --practice"
        ));
    }
    Ok(mode)
}

// TODO(GEOMETRY-VERIFY): These courts and players are unverified fixtures.
fn install_game_geometry(chip: &mut Ay38500, mode: GameMode) -> Result<(), Box<dyn Error>> {
    let variant = chip.timing().variant();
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
    match mode {
        GameMode::Tennis => chip.set_provisional_tennis_geometry(tennis_geometry()?)?,
        GameMode::Practice | GameMode::Squash => {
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
            if mode == GameMode::Practice {
                chip.set_provisional_practice_court(court)?;
                chip.set_provisional_practice_bat(bat(108))?;
            } else {
                chip.set_provisional_squash_court(court)?;
                chip.set_provisional_squash_bats(bat(100), bat(108))?;
            }
        }
        GameMode::Soccer => {
            let rect = |left, top, width_clocks, height_lines| RasterRect {
                left,
                top,
                width_clocks,
                height_lines,
            };
            let goal = |x| GoalGeometry {
                upper_post: rect(x, 40, 1, 75),
                lower_post: rect(x, 185, 1, 77),
                opening: VerticalSpan {
                    top: 115,
                    bottom: 185,
                },
            };
            let object = |h_clock| ProvisionalSoccerObject {
                h_clock,
                top_at_zero: 42,
                top_at_one: 232,
            };
            chip.set_provisional_soccer_geometry(SoccerGeometry::new_provisional(
                variant,
                ProvisionalSoccerGeometry {
                    top_boundary: rect(9, 40, 110, 2),
                    bottom_boundary: rect(9, 260, 110, 2),
                    centre_line: rect(63, 42, 1, 218),
                    left_goal: goal(9),
                    right_goal: goal(118),
                    left_side: SoccerSideGeometry::new_provisional(
                        variant,
                        object(20),
                        object(82),
                    )?,
                    right_side: SoccerSideGeometry::new_provisional(
                        variant,
                        object(108),
                        object(45),
                    )?,
                },
            )?)?;
        }
    }
    Ok(())
}

fn select_pins(chip: &mut Ay38500, mode: GameMode) {
    for pin in [
        DigitalInputPin::Tennis,
        DigitalInputPin::Soccer,
        DigitalInputPin::Squash,
        DigitalInputPin::Practice,
    ] {
        chip.drive(pin, PinDrive::Open);
    }
    chip.drive(mode.pin(), PinDrive::Low);
}

fn pulse_reset(chip: &mut Ay38500) {
    chip.drive(DigitalInputPin::Reset, PinDrive::Open);
    chip.drive(DigitalInputPin::Reset, PinDrive::Low);
    chip.drive(DigitalInputPin::Reset, PinDrive::Open);
}

// TODO(GEOMETRY-VERIFY): Score glyphs are fixtures, not verified numerals.
fn game_fixture(mode: GameMode) -> Result<Ay38500, Box<dyn Error>> {
    let variant = ChipVariant::Ay38500;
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
    install_game_geometry(&mut chip, mode)?;
    let center = NormalisedPaddle::new(0.5)?;
    if mode != GameMode::Practice {
        chip.set_paddle_position(PaddleInputPin::LeftBat, center)?;
    }
    chip.set_paddle_position(PaddleInputPin::RightBat, center)?;
    select_pins(&mut chip, mode);
    chip.drive(DigitalInputPin::ManualServe, PinDrive::Low);
    pulse_reset(&mut chip);
    Ok(chip)
}

#[derive(Debug, Clone, Copy, Default)]
struct HostControls {
    select_mode: Option<GameMode>,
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

    fn clear_pixels(&mut self) {
        for pixel in self.pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[64, 64, 64, 255]);
        }
    }

    fn switch_game(&mut self, mode: GameMode) -> Result<(), Box<dyn Error>> {
        if self.chip.game_selection() == mode.selection() {
            return Ok(());
        }
        // TODO(HARDWARE-VERIFY): This is a console policy, not chip
        // live-switch behavior. Reset both the outgoing and incoming game.
        pulse_reset(&mut self.chip);
        select_pins(&mut self.chip, mode);
        install_game_geometry(&mut self.chip, mode)?;
        if mode != GameMode::Practice {
            self.chip.set_paddle_position(
                PaddleInputPin::LeftBat,
                NormalisedPaddle::new(self.left_paddle)?,
            )?;
        }
        self.chip.set_paddle_position(
            PaddleInputPin::RightBat,
            NormalisedPaddle::new(self.right_paddle)?,
        )?;
        pulse_reset(&mut self.chip);
        self.clear_pixels();
        Ok(())
    }

    fn apply_controls(&mut self, input: HostControls, clocks: u32) -> Result<(), Box<dyn Error>> {
        if let Some(mode) = input.select_mode {
            self.switch_game(mode)?;
        }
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
            self.clear_pixels();
        }
        self.chip.drive_manual_serve_action(if input.serve {
            PinDrive::Low
        } else {
            PinDrive::Open
        });

        let delta =
            0.025 * f64::from(clocks) / f64::from(self.chip.timing().variant().clocks_per_frame());
        let left_player_available = matches!(
            self.chip.game_selection(),
            ResolvedGameSelection::Tennis
                | ResolvedGameSelection::Squash
                | ResolvedGameSelection::Soccer
        );
        for (up, down, value, pin) in [
            (
                input.left_up && left_player_available,
                input.left_down && left_player_available,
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
            select_mode: if is_key_pressed(KeyCode::Key1) {
                Some(GameMode::Tennis)
            } else if is_key_pressed(KeyCode::Key2) {
                Some(GameMode::Soccer)
            } else if is_key_pressed(KeyCode::Key3) {
                Some(GameMode::Squash)
            } else if is_key_pressed(KeyCode::Key4) {
                Some(GameMode::Practice)
            } else {
                None
            },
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
            Some(GameState::Squash(state)) => (
                "Squash",
                format!(
                    "{:?} (next {})",
                    state.phase(),
                    match state.enabled_player() {
                        Some(ay3_core::game::EnabledPlayer::Left) => "left",
                        Some(ay3_core::game::EnabledPlayer::Right) => "right",
                        None => "unknown",
                    }
                ),
                format!(
                    "{} - {}",
                    state.score(PlayerSide::Left).get(),
                    state.score(PlayerSide::Right).get()
                ),
            ),
            Some(GameState::Soccer(state)) => (
                "Soccer",
                format!("{:?}", state.phase()),
                format!(
                    "{} - {}",
                    state.score(PlayerSide::Left).get(),
                    state.score(PlayerSide::Right).get()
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
            "1 Tennis / 2 Soccer / 3 Squash / 4 Practice".to_owned(),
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
    use ay3_core::game::{PracticePhase, SoccerPhase, SquashPhase, TennisPhase};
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
        assert_eq!(
            parse_mode(["--squash".to_owned()]).unwrap(),
            GameMode::Squash
        );
        assert_eq!(
            parse_mode(["--soccer".to_owned()]).unwrap(),
            GameMode::Soccer
        );
        assert!(parse_mode(["--unknown".to_owned()]).is_err());
        assert!(parse_mode(["--practice".to_owned(), "--tennis".to_owned()]).is_err());

        for (mode, expected, selected) in [
            (
                GameMode::Tennis,
                ResolvedGameSelection::Tennis,
                DigitalInputPin::Tennis,
            ),
            (
                GameMode::Practice,
                ResolvedGameSelection::Practice,
                DigitalInputPin::Practice,
            ),
            (
                GameMode::Squash,
                ResolvedGameSelection::Squash,
                DigitalInputPin::Squash,
            ),
            (
                GameMode::Soccer,
                ResolvedGameSelection::Soccer,
                DigitalInputPin::Soccer,
            ),
        ] {
            let viewer = Viewer::new(mode).unwrap();
            assert_eq!(viewer.chip.game_selection(), expected);
            assert_eq!(viewer.chip.input_drive(selected), PinDrive::Low);
            for other in [
                DigitalInputPin::Tennis,
                DigitalInputPin::Practice,
                DigitalInputPin::Squash,
                DigitalInputPin::Soccer,
            ] {
                if other != selected {
                    assert_eq!(viewer.chip.input_drive(other), PinDrive::Open);
                }
            }
        }
    }

    #[test]
    fn mode_switches_reset_both_games_through_pins_without_stale_video() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        viewer
            .apply_controls(
                HostControls {
                    left_up: true,
                    right_down: true,
                    toggle_speed: true,
                    toggle_size: true,
                    toggle_serve_mode: true,
                    ..Default::default()
                },
                39_936,
            )
            .unwrap();
        let left = viewer.left_paddle;
        let right = viewer.right_paddle;
        viewer.chip.drive_manual_serve_action(PinDrive::Low);
        viewer.chip.clock();
        viewer.chip.drive_manual_serve_action(PinDrive::Open);
        for (old, next) in [
            (GameMode::Tennis, GameMode::Practice),
            (GameMode::Practice, GameMode::Squash),
            (GameMode::Squash, GameMode::Soccer),
            (GameMode::Soccer, GameMode::Tennis),
            (GameMode::Tennis, GameMode::Practice),
        ] {
            assert_eq!(viewer.chip.game_selection(), old.selection());
            viewer
                .chip
                .set_score(PlayerSide::Left, ScoreValue::try_from(15).unwrap())
                .unwrap();
            viewer
                .chip
                .set_score(PlayerSide::Right, ScoreValue::try_from(6).unwrap())
                .unwrap();
            viewer.pixels[0] = 255;
            let clock = viewer.chip.timing().master_clock();
            let mut expected = viewer.chip.clone();
            expected.drive(DigitalInputPin::Reset, PinDrive::Open);
            expected.drive(DigitalInputPin::Reset, PinDrive::Low);
            expected.drive(DigitalInputPin::Reset, PinDrive::Open);
            for pin in [
                DigitalInputPin::Tennis,
                DigitalInputPin::Soccer,
                DigitalInputPin::Squash,
                DigitalInputPin::Practice,
            ] {
                expected.drive(pin, PinDrive::Open);
            }
            expected.drive(next.pin(), PinDrive::Low);
            install_game_geometry(&mut expected, next).unwrap();
            if next != GameMode::Practice {
                expected
                    .set_paddle_position(
                        PaddleInputPin::LeftBat,
                        NormalisedPaddle::new(left).unwrap(),
                    )
                    .unwrap();
            }
            expected
                .set_paddle_position(
                    PaddleInputPin::RightBat,
                    NormalisedPaddle::new(right).unwrap(),
                )
                .unwrap();
            expected.drive(DigitalInputPin::Reset, PinDrive::Open);
            expected.drive(DigitalInputPin::Reset, PinDrive::Low);
            expected.drive(DigitalInputPin::Reset, PinDrive::Open);
            expected.drive_manual_serve_action(PinDrive::Open);

            viewer
                .apply_controls(
                    HostControls {
                        select_mode: Some(next),
                        ..Default::default()
                    },
                    0,
                )
                .unwrap();
            assert_eq!(viewer.chip, expected, "{old:?} -> {next:?}");
            assert_eq!(viewer.chip.timing().master_clock(), clock);
            assert_eq!(
                viewer.chip.tennis_state().geometry().is_some(),
                next == GameMode::Tennis
            );
            assert_eq!(
                viewer.chip.practice_state().court().is_some(),
                next == GameMode::Practice
            );
            assert_eq!(
                viewer.chip.squash_state().court().is_some(),
                next == GameMode::Squash
            );
            assert_eq!(
                viewer.chip.soccer_state().geometry().is_some(),
                next == GameMode::Soccer
            );
            for mode in [
                GameMode::Tennis,
                GameMode::Soccer,
                GameMode::Squash,
                GameMode::Practice,
            ] {
                assert_eq!(
                    viewer.chip.input_drive(mode.pin()),
                    if mode == next {
                        PinDrive::Low
                    } else {
                        PinDrive::Open
                    }
                );
            }
            assert_eq!(
                viewer.chip.resolved_input(DigitalInputPin::BallSpeed),
                PinLevel::Low
            );
            assert_eq!(
                viewer.chip.resolved_input(DigitalInputPin::BatSize),
                PinLevel::Low
            );
            assert_eq!(
                viewer.chip.resolved_input(DigitalInputPin::ManualServe),
                PinLevel::High
            );
            assert!(viewer
                .pixels
                .chunks_exact(4)
                .all(|pixel| pixel == [64, 64, 64, 255]));
            assert_eq!(viewer.chip.video_sample().ball, Some(false));
            match viewer.chip.game_state().unwrap() {
                GameState::Tennis(state) => {
                    assert_eq!(next, GameMode::Tennis);
                    assert_eq!(
                        (state.left_score(), state.right_score()),
                        (ScoreValue::ZERO, ScoreValue::ZERO)
                    );
                    assert_eq!(state.phase(), TennisPhase::WaitingForServe);
                    assert!(state.ball().is_none());
                }
                GameState::Practice(state) => {
                    assert_eq!(next, GameMode::Practice);
                    assert_eq!(
                        (state.score(), state.right_score()),
                        (ScoreValue::ZERO, ScoreValue::ZERO)
                    );
                    assert_eq!(state.phase(), PracticePhase::WaitingForServe);
                    assert!(state.ball().is_none());
                }
                GameState::Squash(state) => {
                    assert_eq!(next, GameMode::Squash);
                    assert_eq!(
                        (
                            state.score(PlayerSide::Left),
                            state.score(PlayerSide::Right)
                        ),
                        (ScoreValue::ZERO, ScoreValue::ZERO)
                    );
                    assert_eq!(state.phase(), SquashPhase::WaitingForServe);
                    assert_eq!(
                        state.enabled_player(),
                        Some(ay3_core::game::EnabledPlayer::Right)
                    );
                    assert!(state.ball().is_none());
                }
                GameState::Soccer(state) => {
                    assert_eq!(next, GameMode::Soccer);
                    assert_eq!(
                        (
                            state.score(PlayerSide::Left),
                            state.score(PlayerSide::Right)
                        ),
                        (ScoreValue::ZERO, ScoreValue::ZERO)
                    );
                    assert_eq!(state.phase(), SoccerPhase::WaitingForServe);
                    assert_eq!(state.serve_target(), Some(PlayerSide::Right));
                    assert!(state.ball().is_none());
                }
                GameState::Rifle1(_) | GameState::Rifle2(_) => {
                    panic!("unexpected rifle selection")
                }
            }
            assert_eq!(viewer.left_paddle, left);
            assert_eq!(viewer.right_paddle, right);
            viewer.chip.drive_manual_serve_action(PinDrive::Low);
            viewer.chip.clock();
            assert!(match viewer.chip.game_state().unwrap() {
                GameState::Tennis(state) => state.ball().is_some(),
                GameState::Practice(state) => state.ball().is_some(),
                GameState::Squash(state) => state.ball().is_some(),
                GameState::Soccer(state) => state.ball().is_some(),
                GameState::Rifle1(_) | GameState::Rifle2(_) => {
                    panic!("unexpected rifle selection")
                }
            });
        }
    }

    #[test]
    fn reselecting_current_game_does_not_reset_it() {
        let mut viewer = Viewer::new(GameMode::Soccer).unwrap();
        viewer
            .chip
            .set_score(PlayerSide::Left, ScoreValue::try_from(4).unwrap())
            .unwrap();
        let before = viewer.chip.clone();
        viewer
            .apply_controls(
                HostControls {
                    select_mode: Some(GameMode::Soccer),
                    ..Default::default()
                },
                0,
            )
            .unwrap();
        assert_eq!(viewer.chip, before);
    }

    #[test]
    fn repeated_switches_keep_games_isolated_and_replay_identically() {
        use ay3_core::game::ball::{BallAngle, BallState, HorizontalDirection, VerticalDirection};
        use ay3_core::game::EnabledPlayer;
        use ay3_core::timing::RasterPosition;

        fn configure(viewer: &mut Viewer) {
            viewer
                .apply_controls(
                    HostControls {
                        left_up: true,
                        right_down: true,
                        toggle_speed: true,
                        toggle_size: true,
                        toggle_angles: true,
                        toggle_serve_mode: true,
                        ..Default::default()
                    },
                    39_936,
                )
                .unwrap();
        }

        fn seed_game(viewer: &mut Viewer, mode: GameMode) {
            for (side, score) in [(PlayerSide::Left, 6_u8), (PlayerSide::Right, 9_u8)] {
                viewer
                    .chip
                    .set_score(side, ScoreValue::try_from(score).unwrap())
                    .unwrap();
            }
            let (x, y) = if mode == GameMode::Squash {
                let bat = viewer.chip.squash_state().bat(PlayerSide::Right).unwrap();
                (105, bat.bounds().top + 5)
            } else {
                (60, 140)
            };
            let mut ball = BallState::new(
                RasterPosition::new(ChipVariant::Ay38500, x, y).unwrap(),
                HorizontalDirection::Right,
                VerticalDirection::Down,
                BallAngle::Degrees20,
            );
            ball.set_movement_counter(20_435).unwrap();
            match mode {
                GameMode::Tennis => viewer.chip.set_tennis_ball_state(ball),
                GameMode::Soccer => viewer.chip.set_soccer_ball_state(ball),
                GameMode::Squash => viewer.chip.set_squash_ball_state(ball),
                GameMode::Practice => viewer.chip.set_practice_ball_state(ball),
            }
            .unwrap();
            viewer.advance(60_000);
            let scores = match viewer.chip.game_state().unwrap() {
                GameState::Tennis(state) => (state.left_score(), state.right_score()),
                GameState::Practice(state) => (state.score(), state.right_score()),
                GameState::Squash(state) => (
                    state.score(PlayerSide::Left),
                    state.score(PlayerSide::Right),
                ),
                GameState::Soccer(state) => (
                    state.score(PlayerSide::Left),
                    state.score(PlayerSide::Right),
                ),
                GameState::Rifle1(_) | GameState::Rifle2(_) => {
                    panic!("unexpected rifle selection")
                }
            };
            assert_eq!((scores.0.get(), scores.1.get()), (6, 9), "{mode:?}");
            if mode == GameMode::Squash {
                assert_eq!(
                    viewer.chip.squash_state().enabled_player(),
                    Some(EnabledPlayer::Left)
                );
            }
        }

        fn assert_reset_game(viewer: &Viewer, mode: GameMode, ctx: &str) {
            let zero = ScoreValue::ZERO;
            match viewer.chip.game_state().unwrap() {
                GameState::Tennis(state) => {
                    assert_eq!(mode, GameMode::Tennis, "{ctx}");
                    assert_eq!(
                        (state.left_score(), state.right_score()),
                        (zero, zero),
                        "{ctx}"
                    );
                    assert_eq!(state.phase(), TennisPhase::WaitingForServe, "{ctx}");
                    assert!(state.ball().is_none(), "{ctx}");
                }
                GameState::Practice(state) => {
                    assert_eq!(mode, GameMode::Practice, "{ctx}");
                    assert_eq!((state.score(), state.right_score()), (zero, zero), "{ctx}");
                    assert_eq!(state.phase(), PracticePhase::WaitingForServe, "{ctx}");
                    assert!(state.ball().is_none(), "{ctx}");
                }
                GameState::Squash(state) => {
                    assert_eq!(mode, GameMode::Squash, "{ctx}");
                    assert_eq!(
                        (
                            state.score(PlayerSide::Left),
                            state.score(PlayerSide::Right)
                        ),
                        (zero, zero),
                        "{ctx}"
                    );
                    assert_eq!(state.phase(), SquashPhase::WaitingForServe, "{ctx}");
                    assert_eq!(state.enabled_player(), Some(EnabledPlayer::Right), "{ctx}");
                    assert!(state.ball().is_none(), "{ctx}");
                }
                GameState::Soccer(state) => {
                    assert_eq!(mode, GameMode::Soccer, "{ctx}");
                    assert_eq!(
                        (
                            state.score(PlayerSide::Left),
                            state.score(PlayerSide::Right)
                        ),
                        (zero, zero),
                        "{ctx}"
                    );
                    assert_eq!(state.phase(), SoccerPhase::WaitingForServe, "{ctx}");
                    assert_eq!(state.serve_target(), Some(PlayerSide::Right), "{ctx}");
                    assert!(state.ball().is_none(), "{ctx}");
                }
                GameState::Rifle1(_) | GameState::Rifle2(_) => {
                    panic!("unexpected rifle selection: {ctx}")
                }
            }
        }

        let mut first = Viewer::new(GameMode::Tennis).unwrap();
        let mut second = Viewer::new(GameMode::Tennis).unwrap();
        configure(&mut first);
        configure(&mut second);
        let modes = [
            GameMode::Tennis,
            GameMode::Soccer,
            GameMode::Squash,
            GameMode::Practice,
            GameMode::Tennis,
        ];
        for cycle in 0..3 {
            for pair in modes.windows(2) {
                let (old, next) = (pair[0], pair[1]);
                for viewer in [&mut first, &mut second] {
                    assert_eq!(viewer.chip.game_selection(), old.selection());
                    seed_game(viewer, old);
                    let clock = viewer.chip.timing().master_clock();
                    let paddles = viewer.chip.snapshot().paddle_inputs;
                    viewer.switch_game(next).unwrap();
                    let ctx = format!(
                        "cycle {cycle}; {old:?} -> {next:?}; clock {}; raster {:?}; observations {:?}; state {:?}",
                        viewer.chip.timing().master_clock(),
                        viewer.chip.timing().raster_position(),
                        viewer.chip.game_observations(),
                        viewer.chip.game_state()
                    );
                    assert_eq!(viewer.chip.timing().master_clock(), clock, "{ctx}");
                    assert_eq!(viewer.chip.snapshot().paddle_inputs, paddles, "{ctx}");
                    assert_eq!(viewer.chip.game_selection(), next.selection(), "{ctx}");
                    for mode in [
                        GameMode::Tennis,
                        GameMode::Soccer,
                        GameMode::Squash,
                        GameMode::Practice,
                    ] {
                        assert_eq!(
                            viewer.chip.input_drive(mode.pin()),
                            if mode == next {
                                PinDrive::Low
                            } else {
                                PinDrive::Open
                            },
                            "{ctx}; selector {mode:?}"
                        );
                    }
                    for pin in [
                        DigitalInputPin::BallSpeed,
                        DigitalInputPin::BatSize,
                        DigitalInputPin::BallAngles,
                    ] {
                        assert_eq!(
                            viewer.chip.input_drive(pin),
                            PinDrive::Low,
                            "{ctx}; config {pin:?}"
                        );
                    }
                    assert_eq!(
                        viewer.chip.input_drive(DigitalInputPin::ManualServe),
                        PinDrive::Open,
                        "{ctx}"
                    );
                    assert_eq!(
                        viewer.chip.input_drive(DigitalInputPin::Reset),
                        PinDrive::Open,
                        "{ctx}"
                    );
                    assert_eq!(
                        viewer.chip.tennis_state().geometry().is_some(),
                        next == GameMode::Tennis,
                        "{ctx}"
                    );
                    assert_eq!(
                        viewer.chip.soccer_state().geometry().is_some(),
                        next == GameMode::Soccer,
                        "{ctx}"
                    );
                    assert_eq!(
                        viewer.chip.squash_state().court().is_some(),
                        next == GameMode::Squash,
                        "{ctx}"
                    );
                    assert_eq!(
                        viewer.chip.practice_state().court().is_some(),
                        next == GameMode::Practice,
                        "{ctx}"
                    );
                    let state = viewer.chip.snapshot();
                    assert!(
                        state.tennis_ball.is_none()
                            && state.practice.ball().is_none()
                            && state.squash.ball().is_none()
                            && state.soccer.ball().is_none(),
                        "{ctx}; old game ball remained"
                    );
                    let scores = [
                        viewer.chip.tennis_state().left_score(),
                        viewer.chip.tennis_state().right_score(),
                        state.practice.score(),
                        state.practice.right_score(),
                        state.squash.score(PlayerSide::Left),
                        state.squash.score(PlayerSide::Right),
                        state.soccer.score(PlayerSide::Left),
                        state.soccer.score(PlayerSide::Right),
                    ];
                    assert!(
                        scores.iter().all(|score| *score == ScoreValue::ZERO),
                        "{ctx}; stale scores {scores:?}"
                    );
                    assert_eq!(
                        state.squash.enabled_player(),
                        Some(EnabledPlayer::Right),
                        "{ctx}; stale Squash turn"
                    );
                    assert_reset_game(viewer, next, &ctx);
                    assert_eq!(viewer.chip.video_sample().ball, Some(false), "{ctx}");
                    assert!(
                        viewer
                            .pixels
                            .chunks_exact(4)
                            .all(|pixel| pixel == [64, 64, 64, 255]),
                        "{ctx}"
                    );

                    let reference_mode = if next == GameMode::Tennis {
                        GameMode::Soccer
                    } else {
                        GameMode::Tennis
                    };
                    let mut reference = Viewer::new(reference_mode).unwrap();
                    configure(&mut reference);
                    seed_game(&mut reference, reference_mode);
                    reference.switch_game(next).unwrap();
                    let mut actual_frame_chip = viewer.chip.clone();
                    let frame_clocks = u64::from(ChipVariant::Ay38500.clocks_per_frame());
                    let offset = actual_frame_chip.timing().master_clock() % frame_clocks;
                    actual_frame_chip.run_clocks((frame_clocks - offset) % frame_clocks);
                    let actual_frame = LogicalFrame::capture(&mut actual_frame_chip).unwrap();
                    let reference_offset = reference.chip.timing().master_clock() % frame_clocks;
                    reference
                        .chip
                        .run_clocks((frame_clocks - reference_offset) % frame_clocks);
                    let expected_frame = LogicalFrame::capture(&mut reference.chip).unwrap();
                    if let Some((index, (actual, expected))) = actual_frame
                        .samples()
                        .iter()
                        .zip(expected_frame.samples())
                        .enumerate()
                        .find(|(_, (actual, expected))| actual != expected)
                    {
                        panic!(
                            "{ctx}; frame sample {index}: expected {expected:?}; actual {actual:?}"
                        );
                    }

                    viewer.advance(1);
                    assert!(
                        viewer.chip.game_observations().is_empty(),
                        "{ctx}; stale observation after next clock"
                    );
                }
                assert_eq!(
                    first.chip, second.chip,
                    "cycle {cycle}; {old:?} -> {next:?}: machine replay"
                );
                assert_eq!(
                    first.pixels, second.pixels,
                    "cycle {cycle}; {old:?} -> {next:?}: viewer replay"
                );
            }
        }
    }

    #[test]
    fn soccer_controls_drive_both_shared_paddles() {
        let mut viewer = Viewer::new(GameMode::Soccer).unwrap();
        let mut expected = viewer.chip.clone();
        viewer
            .apply_controls(
                HostControls {
                    left_up: true,
                    right_down: true,
                    toggle_size: true,
                    ..Default::default()
                },
                39_936,
            )
            .unwrap();
        expected.drive(DigitalInputPin::BatSize, PinDrive::Low);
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
    }

    #[test]
    fn soccer_viewer_frame_uses_all_four_core_player_objects() {
        let mut viewer = Viewer::new(GameMode::Soccer).unwrap();
        let mut reference = viewer.chip.clone();
        viewer.advance(reference.timing().variant().clocks_per_frame());
        let frame = LogicalFrame::capture(&mut reference).unwrap();
        assert_eq!(viewer.chip, reference);
        for x in [20, 82] {
            assert_eq!(frame.sample(x, 140).unwrap().left_player, Some(true));
        }
        for x in [45, 108] {
            assert_eq!(frame.sample(x, 140).unwrap().right_player, Some(true));
        }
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
    fn switched_video_contains_only_the_selected_modes_players() {
        let mut viewer = Viewer::new(GameMode::Tennis).unwrap();
        for (next, left, right) in [
            (GameMode::Practice, &[][..], &[108][..]),
            (GameMode::Squash, &[100][..], &[108][..]),
            (GameMode::Soccer, &[20, 82][..], &[45, 108][..]),
            (GameMode::Tennis, &[20][..], &[108][..]),
        ] {
            viewer.switch_game(next).unwrap();
            let frame = LogicalFrame::capture(&mut viewer.chip.clone()).unwrap();
            for x in [20, 45, 82, 100, 108] {
                let sample = frame.sample(x, 140).unwrap();
                assert_eq!(
                    sample.left_player,
                    Some(left.contains(&x)),
                    "{next:?} left x={x}"
                );
                assert_eq!(
                    sample.right_player,
                    Some(right.contains(&x)),
                    "{next:?} right x={x}"
                );
            }
        }
    }

    #[test]
    fn soccer_automatic_and_manual_serves_match_headless_scripts() {
        use tennis_script::{Scenario, ScriptedInputEvent as Event, TestInputAction as A};
        for manual in [false, true] {
            let mut events = Vec::new();
            if !manual {
                events.push(Event {
                    clock: 0,
                    action: A::DrivePin {
                        pin: DigitalInputPin::ManualServe,
                        drive: PinDrive::Low,
                    },
                });
            }
            events.push(Event {
                clock: 0,
                action: A::AssertReset,
            });
            if manual {
                events.push(Event {
                    clock: 0,
                    action: A::AssertServe,
                });
            }
            let scenario = Scenario {
                name: "desktop_soccer_serve",
                variant: ChipVariant::Ay38500,
                initial_scores: (0, 0),
                initial_ball: None,
                events,
                expectations: vec![],
                end_clock: 1,
            };
            let scripted = tennis_script::run_soccer(&scenario).unwrap();
            let mut viewer = Viewer::new(GameMode::Soccer).unwrap();
            viewer
                .apply_controls(
                    HostControls {
                        reset: true,
                        serve: manual,
                        toggle_serve_mode: manual,
                        ..Default::default()
                    },
                    0,
                )
                .unwrap();
            viewer.advance(1);
            assert_eq!(
                viewer.chip.soccer_state().phase(),
                scripted.soccer_state().phase()
            );
            assert_eq!(
                viewer.chip.soccer_state().score(PlayerSide::Left),
                scripted.soccer_state().score(PlayerSide::Left)
            );
            assert_eq!(
                viewer.chip.soccer_state().score(PlayerSide::Right),
                scripted.soccer_state().score(PlayerSide::Right)
            );
            assert_eq!(
                viewer.chip.game_observations(),
                scripted.game_observations()
            );
            let actual = viewer.chip.soccer_state().ball().unwrap();
            let expected = scripted.soccer_state().ball().unwrap();
            assert_eq!(
                (
                    actual.horizontal_direction(),
                    actual.vertical_direction(),
                    actual.angle(),
                    actual.movement_counter()
                ),
                (
                    expected.horizontal_direction(),
                    expected.vertical_direction(),
                    expected.angle(),
                    expected.movement_counter()
                )
            );
        }
    }
    #[test]
    fn squash_controls_use_only_input_interfaces() {
        let mut viewer = Viewer::new(GameMode::Squash).unwrap();
        let mut expected = viewer.chip.clone();
        viewer
            .apply_controls(
                HostControls {
                    left_up: true,
                    right_down: true,
                    reset: true,
                    serve: true,
                    toggle_speed: true,
                    toggle_size: true,
                    toggle_angles: true,
                    toggle_serve_mode: true,
                    ..Default::default()
                },
                39_936,
            )
            .unwrap();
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
        assert_eq!(viewer.chip.squash_state().phase(), SquashPhase::Playing);
        viewer.apply_controls(HostControls::default(), 0).unwrap();
        expected.drive(DigitalInputPin::Reset, PinDrive::Open);
        expected.drive_manual_serve_action(PinDrive::Open);
        assert_eq!(viewer.chip, expected);
    }

    #[test]
    fn squash_serves_match_headless_scenarios_at_each_clock() {
        for name in ["squash_automatic_serve", "squash_manual_serve"] {
            let original = squash_scenarios::scenarios()
                .into_iter()
                .find(|scenario| scenario.name == name)
                .unwrap();
            let mut viewer = Viewer::new(GameMode::Squash).unwrap();
            viewer
                .apply_controls(
                    HostControls {
                        reset: true,
                        serve: name == "squash_manual_serve",
                        toggle_serve_mode: name == "squash_manual_serve",
                        ..Default::default()
                    },
                    0,
                )
                .unwrap();
            for clock in 0..=original.end_clock {
                if clock > 0 {
                    viewer.advance(1);
                }
                let mut scenario = original.clone();
                scenario.end_clock = clock;
                scenario.events.retain(|event| event.clock <= clock);
                scenario
                    .expectations
                    .retain(|expectation| expectation.clock <= clock);
                let scripted = tennis_script::run_squash(&scenario).unwrap();
                let actual = viewer.chip.squash_state();
                let expected = scripted.squash_state();
                assert_eq!(
                    viewer.chip.timing(),
                    scripted.timing(),
                    "{name} clock {clock}"
                );
                assert_eq!(actual.phase(), expected.phase(), "{name} clock {clock}");
                assert_eq!(
                    actual.enabled_player(),
                    expected.enabled_player(),
                    "{name} clock {clock}"
                );
                for side in [PlayerSide::Left, PlayerSide::Right] {
                    assert_eq!(
                        actual.score(side),
                        expected.score(side),
                        "{name} clock {clock}"
                    );
                }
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
    fn squash_viewer_frame_matches_headless_capture_with_both_players() {
        let mut viewer = Viewer::new(GameMode::Squash).unwrap();
        let mut reference = viewer.chip.clone();
        viewer.advance(reference.timing().variant().clocks_per_frame());
        let frame = LogicalFrame::capture(&mut reference).unwrap();
        assert_eq!(viewer.chip, reference);
        assert_eq!(frame.sample(100, 140).unwrap().left_player, Some(true));
        assert_eq!(frame.sample(108, 140).unwrap().right_player, Some(true));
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
    fn simulated_squash_controls_match_scripted_hit_sequence() {
        use ay3_core::game::{BallContact, EnabledPlayer, GameEvent, GameObservation};

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum Marker {
            Ignored(BallContact, Option<EnabledPlayer>),
            Hit(BallContact),
            Enabled(EnabledPlayer),
            Wall,
        }
        fn marker(observation: GameObservation) -> Option<Marker> {
            match observation {
                GameObservation::Event(GameEvent::BatContactIgnored {
                    contact,
                    enabled_player,
                }) => Some(Marker::Ignored(contact.kind, enabled_player)),
                GameObservation::Event(GameEvent::BatHit { contact }) => {
                    Some(Marker::Hit(contact.kind))
                }
                GameObservation::Event(GameEvent::PlayerEnabled { player }) => {
                    Some(Marker::Enabled(player))
                }
                GameObservation::Event(GameEvent::WallReflection { .. }) => Some(Marker::Wall),
                _ => None,
            }
        }
        let scripted_events = |name| {
            let script = squash_scenarios::scenarios()
                .into_iter()
                .find(|script| script.name == name)
                .unwrap();
            tennis_script::run_squash(&script)
                .unwrap()
                .trace_sink()
                .game_events()
                .iter()
                .filter_map(|event| marker(event.observation))
                .collect::<Vec<_>>()
        };
        let wrong = scripted_events("squash_wrong_player_contact");
        let wall = scripted_events("squash_wall_reflection");
        let second = scripted_events("squash_second_valid_hit");
        let expected = [
            wrong
                .iter()
                .find(|event| matches!(event, Marker::Ignored(..)))
                .copied()
                .unwrap(),
            wrong
                .iter()
                .find(|event| **event == Marker::Hit(BallContact::RightBat))
                .copied()
                .unwrap(),
            Marker::Enabled(EnabledPlayer::Left),
            *wall.first().unwrap(),
            second
                .iter()
                .find(|event| **event == Marker::Hit(BallContact::LeftBat))
                .copied()
                .unwrap(),
            Marker::Enabled(EnabledPlayer::Right),
        ];

        let mut viewer = Viewer::new(GameMode::Squash).unwrap();
        let frame = viewer.chip.timing().variant().clocks_per_frame();
        let mut observed = Vec::new();
        for index in 0..200 {
            let target = viewer
                .chip
                .squash_state()
                .ball()
                .map(|ball| {
                    ((f64::from(ball.position().v_line) + 2.5 - 42.0 - 14.0) / 190.0)
                        .clamp(0.0, 1.0)
                })
                .unwrap_or(0.5);
            viewer
                .apply_controls(
                    HostControls {
                        left_up: viewer.left_paddle > target + 0.012,
                        left_down: viewer.left_paddle < target - 0.012,
                        right_up: viewer.right_paddle > target + 0.012,
                        right_down: viewer.right_paddle < target - 0.012,
                        toggle_speed: index == 0,
                        ..Default::default()
                    },
                    frame,
                )
                .unwrap();
            for _ in 0..frame {
                viewer.advance(1);
                observed.extend(
                    viewer
                        .chip
                        .game_observations()
                        .iter()
                        .copied()
                        .filter_map(marker),
                );
            }
            if observed.contains(&Marker::Hit(BallContact::LeftBat)) {
                break;
            }
        }
        let mut remaining = expected.iter();
        let mut next = remaining.next();
        for item in &observed {
            if next == Some(item) {
                next = remaining.next();
            }
        }
        assert!(
            next.is_none(),
            "expected {expected:?}; observed {observed:?}"
        );
    }

    #[test]
    fn simulated_squash_misses_game_over_and_reset_match_scripts() {
        use ay3_core::game::{GameEvent, GameObservation};

        let script = squash_scenarios::scenarios()
            .into_iter()
            .find(|script| script.name == "squash_miss")
            .unwrap();
        let scripted_miss = tennis_script::run_squash(&script).unwrap();
        let mut viewer = Viewer::new(GameMode::Squash).unwrap();
        let frame = viewer.chip.timing().variant().clocks_per_frame();
        let mut found_score = false;
        for index in 0..100 {
            viewer
                .apply_controls(
                    HostControls {
                        right_up: true,
                        toggle_speed: index == 0,
                        ..Default::default()
                    },
                    frame,
                )
                .unwrap();
            for _ in 0..frame {
                viewer.advance(1);
                if viewer.chip.game_observations().iter().any(|observation| {
                    matches!(observation, GameObservation::Event(GameEvent::Score { .. }))
                }) {
                    found_score = true;
                    break;
                }
            }
            if found_score {
                break;
            }
        }
        assert!(found_score, "no Squash miss occurred");
        assert_eq!(
            viewer.chip.game_observations(),
            scripted_miss.game_observations()
        );
        assert_eq!(
            viewer.chip.squash_state().phase(),
            scripted_miss.squash_state().phase()
        );
        assert_eq!(
            viewer.chip.squash_state().enabled_player(),
            scripted_miss.squash_state().enabled_player()
        );

        for _ in 0..400 {
            viewer
                .apply_controls(
                    HostControls {
                        right_up: true,
                        ..Default::default()
                    },
                    frame,
                )
                .unwrap();
            viewer.advance(frame);
            if viewer.chip.squash_state().phase() == SquashPhase::GameOver {
                break;
            }
        }
        let mut script = squash_scenarios::scenarios()
            .into_iter()
            .find(|script| script.name == "squash_game_end_provisional")
            .unwrap();
        script.end_clock = 1;
        script.events.retain(|event| event.clock <= 1);
        script
            .expectations
            .retain(|expectation| expectation.clock <= 1);
        let scripted_end = tennis_script::run_squash(&script).unwrap();
        assert_eq!(viewer.chip.squash_state().phase(), SquashPhase::GameOver);
        for side in [PlayerSide::Left, PlayerSide::Right] {
            assert_eq!(
                viewer.chip.squash_state().score(side),
                scripted_end.squash_state().score(side)
            );
        }
        assert_eq!(
            viewer.chip.squash_state().enabled_player(),
            scripted_end.squash_state().enabled_player()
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
        assert_eq!(
            viewer.chip.squash_state().phase(),
            SquashPhase::WaitingForServe
        );
        assert_eq!(
            viewer.chip.squash_state().score(PlayerSide::Left),
            ScoreValue::ZERO
        );
        viewer.advance(1);
        assert_eq!(viewer.chip.squash_state().phase(), SquashPhase::Playing);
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
