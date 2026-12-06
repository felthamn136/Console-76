//! Score values and provisional raster glyphs.
//!
//! TODO(GEOMETRY-VERIFY): Numeral shapes and score positions are not verified.
//! Callers may supply explicit fixtures without claiming hardware accuracy.

use super::geometry::{RasterPoint, RasterRect};
use super::player::PlayerSide;
use crate::timing::RasterPosition;
use core::fmt;

/// A score in the hardware-supported range 0 through 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreValue(u8);

impl ScoreValue {
    /// A score of zero.
    pub const ZERO: Self = Self(0);

    /// Returns the score as an integer.
    pub const fn get(self) -> u8 {
        self.0
    }

    pub(crate) fn increment_saturating(&mut self) {
        self.0 = self.0.saturating_add(1).min(15);
    }
}

/// An attempted score outside the supported range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidScoreValue(pub u8);

impl fmt::Display for InvalidScoreValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid score (expected 0 through 15): {}", self.0)
    }
}

impl std::error::Error for InvalidScoreValue {}

impl TryFrom<u8> for ScoreValue {
    type Error = InvalidScoreValue;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value <= 15 {
            Ok(Self(value))
        } else {
            Err(InvalidScoreValue(value))
        }
    }
}

/// A provisional glyph made of rectangles relative to its score origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreGlyph {
    elements: Vec<RasterRect>,
}

impl ScoreGlyph {
    /// Creates a fixture glyph; its shape is not claimed to match hardware.
    pub fn new_provisional(elements: Vec<RasterRect>) -> Self {
        Self { elements }
    }

    fn output(&self, origin: RasterPoint, raster: RasterPosition) -> bool {
        self.elements
            .iter()
            .any(|element| element.contains_at_origin(raster, origin))
    }
}

/// Caller-supplied provisional origins of the left and right score glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreGeometry {
    pub left_origin: RasterPoint,
    pub right_origin: RasterPoint,
}

/// A score generator using caller-supplied glyphs and positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreGenerator {
    geometry: ScoreGeometry,
    glyphs: [Option<ScoreGlyph>; 16],
    left: ScoreValue,
    right: ScoreValue,
}

impl ScoreGenerator {
    /// Creates a provisional generator. Missing glyphs remain unavailable.
    pub fn new_provisional(
        geometry: ScoreGeometry,
        glyphs: [Option<ScoreGlyph>; 16],
        left: ScoreValue,
        right: ScoreValue,
    ) -> Self {
        Self {
            geometry,
            glyphs,
            left,
            right,
        }
    }

    /// Returns one side's score.
    pub const fn score(&self, side: PlayerSide) -> ScoreValue {
        match side {
            PlayerSide::Left => self.left,
            PlayerSide::Right => self.right,
        }
    }

    /// Sets one side's score without changing the other.
    pub fn set_score(&mut self, side: PlayerSide, value: ScoreValue) {
        match side {
            PlayerSide::Left => self.left = value,
            PlayerSide::Right => self.right = value,
        }
    }

    /// Returns the combined logical score signal, or `None` if unknown.
    ///
    /// An active known glyph makes the result active even if the other glyph
    /// is unavailable. Otherwise both glyphs must be available.
    pub fn output(&self, raster: RasterPosition) -> Option<bool> {
        let left = self.glyphs[usize::from(self.left.get())]
            .as_ref()
            .map(|glyph| glyph.output(self.geometry.left_origin, raster));
        let right = self.glyphs[usize::from(self.right.get())]
            .as_ref()
            .map(|glyph| glyph.output(self.geometry.right_origin, raster));
        super::combine_known_signals(left, right)
    }
}

/// A score was set before a provisional score generator was configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreNotConfigured;

impl fmt::Display for ScoreNotConfigured {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no score generator configured")
    }
}

impl std::error::Error for ScoreNotConfigured {}
