//! Owned diagnostic snapshots of the core.

use crate::config::{ChipVariant, ClockProfile};
use crate::pins::{DigitalInputPin, OutputPin, PinDrive, PinLevel};

/// A point-in-time view of available hardware state.
///
/// External input drives and trace history are not included. Electrical output
/// drives are unavailable until they have been established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreSnapshot {
    pub variant: ChipVariant,
    /// `None` means no clock profile was selected.
    pub clock_profile: Option<ClockProfile>,
    pub master_clock: u64,
    pub horizontal_counter: u8,
    pub vertical_counter: u16,
    pub frame_counter: u64,
    pub resolved_inputs: [(DigitalInputPin, PinLevel); DigitalInputPin::ALL.len()],
    /// `None` means the electrical drive is unavailable, not an open drive.
    pub output_pins: [(OutputPin, Option<PinDrive>); OutputPin::ALL.len()],
}
