//! Structured logical signal transitions without a serialization format.
//!
//! Resolved digital input transitions and observed gameplay are traced
//! separately; sync output generation is not yet implemented.

use crate::game::{GameObservation, ResolvedGameSelection};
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

/// One gameplay observation at the completed clock's resulting raster position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameTraceEvent {
    pub master_clock: u64,
    pub horizontal_position: u8,
    pub vertical_position: u16,
    pub game: ResolvedGameSelection,
    pub observation: GameObservation,
}

/// Receives transitions in the order they occur.
pub trait TraceSink {
    fn record(&mut self, event: TraceEvent);

    /// Receives observed game logic without affecting gameplay.
    fn record_game_observation(&mut self, _event: GameTraceEvent) {}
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
    game_events: Vec<GameTraceEvent>,
}

impl MemoryTrace {
    /// Returns recorded events in occurrence order.
    pub fn events(&self) -> &[TraceEvent] {
        &self.events
    }

    /// Returns recorded contacts and game events in occurrence order.
    pub fn game_events(&self) -> &[GameTraceEvent] {
        &self.game_events
    }
}

impl TraceSink for MemoryTrace {
    fn record(&mut self, event: TraceEvent) {
        self.events.push(event);
    }

    fn record_game_observation(&mut self, event: GameTraceEvent) {
        self.game_events.push(event);
    }
}
