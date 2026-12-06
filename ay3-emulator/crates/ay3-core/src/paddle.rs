//! Functional paddle positions, independent of the electrical RC model.

use core::fmt;

/// A normalized paddle input: 0 is highest, 0.5 is centered, and 1 is lowest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalisedPaddle(f64);

// Construction rejects NaN, so floating-point equality is reflexive.
impl Eq for NormalisedPaddle {}

impl NormalisedPaddle {
    /// Validates a finite position in the inclusive range 0.0 through 1.0.
    pub fn new(value: f64) -> Result<Self, InvalidPaddlePosition> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidPaddlePosition(value))
        }
    }

    /// Returns the normalized value.
    pub const fn get(self) -> f64 {
        self.0
    }

    pub(crate) fn raster_offset(self, travel: u16) -> u16 {
        (self.0 * f64::from(travel)).round() as u16
    }
}

/// A non-finite or out-of-range normalized input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidPaddlePosition(pub f64);

impl fmt::Display for InvalidPaddlePosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid paddle position (expected 0.0 through 1.0): {}",
            self.0
        )
    }
}

impl std::error::Error for InvalidPaddlePosition {}

/// A functional input cannot be applied to the configured game geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaddlePositionError {
    GeometryNotConfigured,
    BatTooTall,
}

impl fmt::Display for PaddlePositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GeometryNotConfigured => write!(f, "no compatible game geometry configured"),
            Self::BatTooTall => write!(f, "bat does not fit between the Tennis boundaries"),
        }
    }
}

impl std::error::Error for PaddlePositionError {}
