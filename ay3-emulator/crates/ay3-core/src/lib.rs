//! A deterministic, clock-driven hardware model of the AY-3-8500 / AY-3-8500-1.
//!
//! The core is independent of host timing, graphics, windowing, and audio.

/// Chip state and clock-driven operation.
pub mod chip;

/// Hardware configuration.
pub mod config;

/// Read-only hardware diagnostics.
pub mod diagnostics;

/// Ball-game selection and gameplay state.
pub mod game;

/// Functional paddle positioning, separate from electrical RC inputs.
pub mod paddle;

/// Chip input and output pins.
pub mod pins;

/// Clock and hardware timing.
pub mod timing;

/// Structured signal transition tracing.
pub mod trace;

/// Logical video signal samples.
pub mod video;

/// Hardware output signals.
pub mod output {
    // TODO(HARDWARE-VERIFY): Establish horizontal and vertical sync edge
    // positions, polarity, and initial level before generating and tracing pin 16.
}

/// Core errors.
pub mod error {}
