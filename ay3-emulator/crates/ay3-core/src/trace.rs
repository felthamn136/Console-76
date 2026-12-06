//! Structured logical signal transitions without a serialization format.
//!
//! Currently only resolved digital control inputs emit events; sync output
//! generation is not yet implemented.

use crate::pins::{PinFunction, PinLevel};

/// A logical pin transition at the current chip clock and raster position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceEvent {
    pub master_clock: u64,
    pub horizontal_position: u8,
    pub vertical_position: u16,
    pub pin: PinFunction,
    pub previous_state: PinLevel,
    pub new_state: PinLevel,
}

/// Receives transitions in the order they occur.
pub trait TraceSink {
    fn record(&mut self, event: TraceEvent);
}

/// A sink that discards events.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NoTrace;

impl TraceSink for NoTrace {
    fn record(&mut self, _event: TraceEvent) {}
}

/// A sink that keeps events in memory.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MemoryTrace {
    events: Vec<TraceEvent>,
}

impl MemoryTrace {
    /// Returns recorded events in occurrence order.
    pub fn events(&self) -> &[TraceEvent] {
        &self.events
    }
}

impl TraceSink for MemoryTrace {
    fn record(&mut self, event: TraceEvent) {
        self.events.push(event);
    }
}
