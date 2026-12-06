//! Headless capture of complete logical raster frames.

use crate::chip::Ay38500;
use crate::timing::RasterPosition;
use crate::trace::TraceSink;
use crate::video::VideoSample;
use core::fmt;

/// One complete frame of unmerged logical video samples in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalFrame {
    width: usize,
    height: usize,
    samples: Vec<VideoSample>,
}

impl LogicalFrame {
    /// Captures the frame beginning at raster position (0, 0).
    ///
    /// Each current position is sampled before calling `clock`, which updates
    /// outputs for the next position. The final clock completes the frame and
    /// leaves the chip at (0, 0) of the next frame. An off-boundary start is
    /// rejected without advancing the chip.
    ///
    /// # Panics
    ///
    /// Panics if a clock or frame count overflows, as with `clock`; any clocks
    /// already executed remain applied.
    pub fn capture<S: TraceSink>(chip: &mut Ay38500<S>) -> Result<Self, FrameCaptureError> {
        let timing = chip.timing();
        let position = timing.raster_position();
        if position.horizontal_clock() != 0 || position.vertical_line() != 0 {
            return Err(FrameCaptureError { position });
        }

        let variant = timing.variant();
        let width = variant.clocks_per_line() as usize;
        let height = variant.lines_per_frame() as usize;
        let mut samples = Vec::with_capacity(width * height);
        loop {
            samples.push(chip.video_sample());
            if chip.clock().frame_completed {
                break;
            }
        }
        Ok(Self {
            width,
            height,
            samples,
        })
    }

    /// Number of master-clock positions per line.
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Number of internal raster lines.
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Samples in row-major order, starting at raster position (0, 0).
    pub fn samples(&self) -> &[VideoSample] {
        &self.samples
    }

    /// Returns the sample at `(horizontal_clock, vertical_line)`, if in bounds.
    pub fn sample(&self, horizontal_clock: usize, vertical_line: usize) -> Option<VideoSample> {
        if horizontal_clock >= self.width || vertical_line >= self.height {
            return None;
        }
        Some(self.samples[vertical_line * self.width + horizontal_clock])
    }
}

/// Frame capture was requested away from the start-of-frame boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCaptureError {
    pub position: RasterPosition,
}

impl fmt::Display for FrameCaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "frame capture requires raster position (0, 0), found ({}, {})",
            self.position.horizontal_clock(),
            self.position.vertical_line()
        )
    }
}

impl std::error::Error for FrameCaptureError {}
