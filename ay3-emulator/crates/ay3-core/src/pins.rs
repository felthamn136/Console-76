//! Physical package pins and their signal types.

use core::fmt;

/// Ordinary digital control inputs, excluding clock and paddle RC inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitalInputPin {
    BallAngles,
    BallSpeed,
    ManualServe,
    BatSize,
    RifleGame1,
    RifleGame2,
    Tennis,
    Soccer,
    Squash,
    Practice,
    Reset,
    Shot,
    Hit,
}

impl DigitalInputPin {
    /// All ordinary digital control inputs.
    pub const ALL: [Self; 13] = [
        Self::BallAngles,
        Self::BallSpeed,
        Self::ManualServe,
        Self::BatSize,
        Self::RifleGame1,
        Self::RifleGame2,
        Self::Tennis,
        Self::Soccer,
        Self::Squash,
        Self::Practice,
        Self::Reset,
        Self::Shot,
        Self::Hit,
    ];

    pub(crate) const fn index(self) -> usize {
        match self {
            Self::BallAngles => 0,
            Self::BallSpeed => 1,
            Self::ManualServe => 2,
            Self::BatSize => 3,
            Self::RifleGame1 => 4,
            Self::RifleGame2 => 5,
            Self::Tennis => 6,
            Self::Soccer => 7,
            Self::Squash => 8,
            Self::Practice => 9,
            Self::Reset => 10,
            Self::Shot => 11,
            Self::Hit => 12,
        }
    }
}

/// Paddle RC inputs, distinct from digital control inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaddleInputPin {
    RightBat,
    LeftBat,
}

/// Signals driven by the chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputPin {
    Sound,
    Ball,
    RightPlayer,
    LeftPlayer,
    Sync,
    ScoreAndField,
}

impl OutputPin {
    /// All output pins.
    pub const ALL: [Self; 6] = [
        Self::Sound,
        Self::Ball,
        Self::RightPlayer,
        Self::LeftPlayer,
        Self::Sync,
        Self::ScoreAndField,
    ];
}

/// Power supply connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplyPin {
    Vss,
    Vcc,
}

/// A digital signal level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinLevel {
    Low,
    High,
}

/// An external input or chip output drive; open means no level is driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinDrive {
    Low,
    High,
    Open,
}

/// The function of a physical package pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinFunction {
    NotConnected,
    DigitalInput(DigitalInputPin),
    ClockInput,
    PaddleInput(PaddleInputPin),
    Output(OutputPin),
    Supply(SupplyPin),
}

/// A validated physical package pin and its function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalPin {
    number: u8,
    function: PinFunction,
}

impl PhysicalPin {
    /// Returns the physical pin number, from 1 through 28.
    pub const fn number(self) -> u8 {
        self.number
    }

    /// Returns the function associated with this physical pin.
    pub const fn function(self) -> PinFunction {
        self.function
    }
}

/// A pin number outside the 28-pin package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPinNumber(pub u8);

impl fmt::Display for InvalidPinNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid AY-3-8500 pin number: {}", self.0)
    }
}

impl std::error::Error for InvalidPinNumber {}

impl TryFrom<u8> for PhysicalPin {
    type Error = InvalidPinNumber;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        use PinFunction::{DigitalInput, NotConnected, Output, PaddleInput, Supply};

        let function = match number {
            1 | 14 | 15 | 28 => NotConnected,
            2 => Supply(SupplyPin::Vss),
            3 => Output(OutputPin::Sound),
            4 => Supply(SupplyPin::Vcc),
            5 => DigitalInput(DigitalInputPin::BallAngles),
            6 => Output(OutputPin::Ball),
            7 => DigitalInput(DigitalInputPin::BallSpeed),
            8 => DigitalInput(DigitalInputPin::ManualServe),
            9 => Output(OutputPin::RightPlayer),
            10 => Output(OutputPin::LeftPlayer),
            11 => PaddleInput(PaddleInputPin::RightBat),
            12 => PaddleInput(PaddleInputPin::LeftBat),
            13 => DigitalInput(DigitalInputPin::BatSize),
            16 => Output(OutputPin::Sync),
            17 => PinFunction::ClockInput,
            18 => DigitalInput(DigitalInputPin::RifleGame1),
            19 => DigitalInput(DigitalInputPin::RifleGame2),
            20 => DigitalInput(DigitalInputPin::Tennis),
            21 => DigitalInput(DigitalInputPin::Soccer),
            22 => DigitalInput(DigitalInputPin::Squash),
            23 => DigitalInput(DigitalInputPin::Practice),
            24 => Output(OutputPin::ScoreAndField),
            25 => DigitalInput(DigitalInputPin::Reset),
            26 => DigitalInput(DigitalInputPin::Shot),
            27 => DigitalInput(DigitalInputPin::Hit),
            _ => return Err(InvalidPinNumber(number)),
        };
        Ok(Self { number, function })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DigitalInputPin as Input, InvalidPinNumber, OutputPin as Out, PaddleInputPin as Paddle,
        PhysicalPin, PinFunction, SupplyPin,
    };
    use PinFunction::{DigitalInput, NotConnected, Output, PaddleInput, Supply};

    #[test]
    fn every_physical_pin_maps_to_its_function() {
        let expected = [
            NotConnected,
            Supply(SupplyPin::Vss),
            Output(Out::Sound),
            Supply(SupplyPin::Vcc),
            DigitalInput(Input::BallAngles),
            Output(Out::Ball),
            DigitalInput(Input::BallSpeed),
            DigitalInput(Input::ManualServe),
            Output(Out::RightPlayer),
            Output(Out::LeftPlayer),
            PaddleInput(Paddle::RightBat),
            PaddleInput(Paddle::LeftBat),
            DigitalInput(Input::BatSize),
            NotConnected,
            NotConnected,
            Output(Out::Sync),
            PinFunction::ClockInput,
            DigitalInput(Input::RifleGame1),
            DigitalInput(Input::RifleGame2),
            DigitalInput(Input::Tennis),
            DigitalInput(Input::Soccer),
            DigitalInput(Input::Squash),
            DigitalInput(Input::Practice),
            Output(Out::ScoreAndField),
            DigitalInput(Input::Reset),
            DigitalInput(Input::Shot),
            DigitalInput(Input::Hit),
            NotConnected,
        ];

        for (number, function) in (1_u8..=28).zip(expected) {
            let pin = PhysicalPin::try_from(number).unwrap();
            assert_eq!(pin.number(), number);
            assert_eq!(pin.function(), function, "pin {number}");
        }
    }

    #[test]
    fn rejects_numbers_outside_the_package() {
        for number in [0, 29, u8::MAX] {
            assert_eq!(PhysicalPin::try_from(number), Err(InvalidPinNumber(number)));
        }
    }
}
