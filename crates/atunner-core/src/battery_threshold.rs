use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::hardware::HardwareProfile;
use crate::ports::BatteryThresholdBackend;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryThresholdStatus {
    pub hardware_supported: bool,
    pub backend_name: String,
    pub threshold_enabled: bool,
    pub start_percent: u8,
    pub stop_percent: u8,
    pub notes: String,
}

impl Default for BatteryThresholdStatus {
    fn default() -> Self {
        Self {
            hardware_supported: false,
            backend_name: "Smart Battery Care Alert (Software)".into(),
            threshold_enabled: false,
            start_percent: 40,
            stop_percent: 80,
            notes: "Laptop ini tidak mengekspos Charge Threshold EC/BIOS secara langsung; gunakan Smart Battery Alert 20%–80%.".into(),
        }
    }
}

/// Clamps battery thresholds to safe bounds (`start: 20..=75`, `stop: 50..=95`, `start <= stop - 10`).
pub fn clamp_thresholds(start_pct: u8, stop_pct: u8) -> (u8, u8) {
    let stop = stop_pct.clamp(50, 95);
    let mut start = start_pct.clamp(20, 75);
    if start >= stop {
        start = stop.saturating_sub(10).max(20);
    }
    (start, stop)
}

pub struct BatteryThresholdService {
    backend: Arc<dyn BatteryThresholdBackend>,
}

impl BatteryThresholdService {
    pub fn new(backend: Arc<dyn BatteryThresholdBackend>) -> Self {
        Self { backend }
    }

    pub fn detect(&self, hw: &HardwareProfile) -> Result<BatteryThresholdStatus> {
        let mut status = self.backend.detect(hw)?;
        let (s, e) = clamp_thresholds(status.start_percent, status.stop_percent);
        status.start_percent = s;
        status.stop_percent = e;
        Ok(status)
    }

    pub fn apply(&self, enable: bool, start_pct: u8, stop_pct: u8) -> Result<String> {
        let (start, stop) = clamp_thresholds(start_pct, stop_pct);
        self.backend.apply(enable, start, stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_battery_threshold_bounds_and_gap() {
        assert_eq!(clamp_thresholds(5, 100), (20, 95));
        assert_eq!(clamp_thresholds(75, 50), (40, 50));
        assert_eq!(clamp_thresholds(60, 60), (50, 60));
        assert_eq!(clamp_thresholds(25, 80), (25, 80));
    }
}
