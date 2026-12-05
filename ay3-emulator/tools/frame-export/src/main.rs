use ay3_core::config::ChipVariant;
use ay3_core::video::frame::LogicalFrame;
use frame_export::{render, write_png, Fixture, Mode};
use std::error::Error;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::PathBuf;

const HELP: &str = "\
Usage: frame-export --output PATH [--variant 8500|8500-1] \
[--fixture score-field|left-player|right-player|ball|combined] \
[--mode monochrome|sources] [--scale 1..8]

Writes a PNG using provisional test geometry, not an authentic reference screen.
Defaults: --variant 8500 --fixture combined --mode sources --scale 4.";

struct Options {
    variant: ChipVariant,
    fixture: Fixture,
    mode: Mode,
    scale: u32,
    output: PathBuf,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Option<Options>, Box<dyn Error>> {
    let mut variant = ChipVariant::Ay38500;
    let mut fixture = Fixture::Combined;
    let mut mode = Mode::Sources;
    let mut scale = 4;
    let mut output = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            return Ok(None);
        }
        let name = arg
            .to_str()
            .ok_or_else(|| invalid("option names must be valid Unicode"))?;
        if !matches!(
            name,
            "--variant" | "--fixture" | "--mode" | "--scale" | "--output"
        ) {
            return Err(invalid(format!("unknown option: {name}")).into());
        }
        let value = args
            .next()
            .ok_or_else(|| invalid(format!("missing value for {name}")))?;
        if name == "--output" {
            output = Some(PathBuf::from(value));
            continue;
        }
        let text = value
            .to_str()
            .ok_or_else(|| invalid(format!("invalid value for {name}")))?;
        match name {
            "--variant" => {
                variant = match text {
                    "8500" => ChipVariant::Ay38500,
                    "8500-1" => ChipVariant::Ay38500_1,
                    _ => return Err(invalid(format!("invalid variant: {text}")).into()),
                }
            }
            "--fixture" => {
                fixture = match text {
                    "score-field" => Fixture::ScoreField,
                    "left-player" => Fixture::LeftPlayer,
                    "right-player" => Fixture::RightPlayer,
                    "ball" => Fixture::Ball,
                    "combined" => Fixture::Combined,
                    _ => return Err(invalid(format!("invalid fixture: {text}")).into()),
                }
            }
            "--mode" => {
                mode = match text {
                    "monochrome" => Mode::Monochrome,
                    "sources" => Mode::Sources,
                    _ => return Err(invalid(format!("invalid mode: {text}")).into()),
                }
            }
            "--scale" => {
                scale = text
                    .parse::<u32>()
                    .map_err(|_| invalid("scale must be an integer from 1 to 8"))?;
                if !(1..=8).contains(&scale) {
                    return Err(invalid("scale must be an integer from 1 to 8").into());
                }
            }
            _ => unreachable!(),
        }
    }
    Ok(Some(Options {
        variant,
        fixture,
        mode,
        scale,
        output: output.ok_or_else(|| invalid("--output is required"))?,
    }))
}

fn run() -> Result<(), Box<dyn Error>> {
    let Some(options) = parse_args(std::env::args_os().skip(1))? else {
        println!("{HELP}");
        return Ok(());
    };
    let mut chip = options.fixture.chip(options.variant)?;
    let frame = LogicalFrame::capture(&mut chip)?;
    let image = render(&frame, options.mode, options.scale)?;
    let file = File::create(&options.output)?;
    write_png(&image, BufWriter::new(file))?;
    println!(
        "Wrote {}x{} PNG to {} (provisional test geometry)",
        image.width,
        image.height,
        options.output.display()
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("frame-export: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn arguments_select_variants_fixtures_modes_and_validate_scale() {
        let options = parse_args(args(&[
            "--variant",
            "8500-1",
            "--fixture",
            "left-player",
            "--mode",
            "monochrome",
            "--scale",
            "2",
            "--output",
            "frame.png",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(options.variant, ChipVariant::Ay38500_1);
        assert!(matches!(options.fixture, Fixture::LeftPlayer));
        assert!(matches!(options.mode, Mode::Monochrome));
        assert_eq!(options.scale, 2);
        assert_eq!(options.output, PathBuf::from("frame.png"));
        assert!(parse_args(args(&["--output", "frame.png", "--scale", "0"])).is_err());
        assert!(parse_args(args(&["--output", "frame.png", "--scale", "9"])).is_err());
        assert!(parse_args(args(&["--variant", "unknown"])).is_err());
        assert!(parse_args(args(&[])).is_err());
    }
}
