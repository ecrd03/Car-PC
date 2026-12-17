//! Vehicle data shared by the UI and replaceable input sources.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub mph: u16,
    pub rpm: u16,
    pub coolant_f: u16,
}

pub trait Telemetry {
    /// Return None when disconnected or stale. Never block on device I/O.
    fn latest(&self) -> Option<Reading>;
}

/// A missing or stale signal is independent of every other signal.
#[derive(Default, Clone, Copy, Debug)]
pub struct VehicleStats {
    pub range_mi: Option<u16>,
    pub fuel_percent: Option<u8>,
    pub oil_f: Option<i16>,
    pub coolant_f: Option<i16>,
    pub mph: Option<u16>,
}
