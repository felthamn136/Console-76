//! Static field geometry in chip raster coordinates.

use super::geometry::RasterRect;
use crate::timing::RasterPosition;

/// A field assembled from caller-supplied provisional rectangles.
///
/// The rectangles use half-open bounds. Empty rectangles never produce a
/// signal, and portions outside the raster cannot be reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldGenerator {
    elements: Vec<RasterRect>,
}

impl FieldGenerator {
    /// Creates a field without claiming that the supplied positions are verified.
    pub fn new_provisional(elements: Vec<RasterRect>) -> Self {
        Self { elements }
    }

    /// Returns the rectangles used to generate the field signal.
    pub fn elements(&self) -> &[RasterRect] {
        &self.elements
    }

    /// Returns whether any field element is active at this raster position.
    pub fn output(&self, raster: RasterPosition) -> bool {
        self.elements.iter().any(|element| element.contains(raster))
    }
}
