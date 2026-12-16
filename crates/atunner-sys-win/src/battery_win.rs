use std::sync::Arc;

use atunner_core::battery_threshold::{clamp_thresholds, BatteryThresholdStatus};
use atunner_core::error::Result;
use atunner_core::hardware::HardwareProfile;
use atunner_core::ports::{BatteryThresholdBackend, RegHive};

use crate::com_mta::ComMtaWorker;
use crate::tweaks_win::WinTweaksBackend;
use crate::win_util::{reg_key_exists, reg_read_dword, reg_write_dword};

const PWRMGR_PATHS: &[&str] = &[
    r"SOFTWARE\WOW6432Node\Lenovo\PWRMGRV\Data",
    r"SOFTWARE\Lenovo\PWRMGRV\Data",
];

pub struct WinBatteryThresholdBackend {
    com: Arc<ComMtaWorker>,
}

impl WinBatteryThresholdBackend {
    pub fn new(com: Arc<ComMtaWorker>) -> Self {
        Self { com }
    }
}

impl BatteryThresholdBackend for WinBatteryThresholdBackend {
    fn detect(&self, hw: &HardwareProfile) -> Result<BatteryThresholdStatus> {
        for &path in PWRMGR_PATHS {
            if !reg_key_exists(RegHive::LocalMachine, path) {
                continue;
            }
            let start_ctrl = reg_read_dword(RegHive::LocalMachine, path, "ChargeStartControl")?;
            let stop_ctrl = reg_read_dword(RegHive::LocalMachine, path, "ChargeStopControl")?;
            let start_pct = reg_read_dword(RegHive::LocalMachine, path, "ChargeStartPercentage")?;
            let stop_pct = reg_read_dword(RegHive::LocalMachine, path, "ChargeStopPercentage")?;

            if start_ctrl.is_some()
                || stop_ctrl.is_some()
                || start_pct.is_some()
                || stop_pct.is_some()
            {
                let (s, e) = clamp_thresholds(
                    start_pct.unwrap_or(40).min(100) as u8,
                    stop_pct.unwrap_or(80).min(100) as u8,
                );
                return Ok(BatteryThresholdStatus {
                    hardware_supported: true,
                    backend_name: "ThinkPad Power Manager (PWRMGRV)".into(),
                    threshold_enabled: stop_ctrl.unwrap_or(0) == 1,
                    start_percent: s,
                    stop_percent: e,
                    notes: "Kontrol Charge Threshold ThinkPad aktif melalui Lenovo Power Management Driver.".into(),
                });
            }
        }

        if hw.manufacturer.to_ascii_uppercase().contains("LENOVO") {
            if let Ok(Some(setting)) = self.com.query_lenovo_bios_battery() {
                return Ok(BatteryThresholdStatus {
                    hardware_supported: false,
                    backend_name: "Lenovo BIOS WMI (Read-Only — perlu driver PWRMGRV)".into(),
                    threshold_enabled: false,
                    start_percent: 40,
                    stop_percent: 80,
                    notes: format!(
                        "Terdeteksi setting baterai Lenovo BIOS WMI ({}), namun driver Lenovo Power Management (PWRMGRV) diperlukan untuk menulis Charge Threshold hardware; menggunakan Smart Battery Alert.",
                        setting
                    ),
                });
            }
        }

        Ok(BatteryThresholdStatus::default())
    }

    fn apply(&self, enable: bool, start_pct: u8, stop_pct: u8) -> Result<String> {
        let (start, stop) = clamp_thresholds(start_pct, stop_pct);
        for &path in PWRMGR_PATHS {
            if !reg_key_exists(RegHive::LocalMachine, path) {
                continue;
            }
            let ctrl = u32::from(enable);
            if reg_write_dword(RegHive::LocalMachine, path, "ChargeStartControl", ctrl).is_ok()
                && reg_write_dword(RegHive::LocalMachine, path, "ChargeStopControl", ctrl).is_ok()
                && reg_write_dword(
                    RegHive::LocalMachine,
                    path,
                    "ChargeStartPercentage",
                    u32::from(start),
                )
                .is_ok()
                && reg_write_dword(
                    RegHive::LocalMachine,
                    path,
                    "ChargeStopPercentage",
                    u32::from(stop),
                )
                .is_ok()
            {
                for svc_name in ["IBMPMSVC", "PowerMgr"] {
                    if WinTweaksBackend::restart_service_if_running(svc_name) {
                        break;
                    }
                }
                return Ok(if enable {
                    format!(
                        "ThinkPad Charge Threshold diaktifkan ({}% – {}%).",
                        start, stop
                    )
                } else {
                    "ThinkPad Charge Threshold dinonaktifkan (cas penuh 100%).".into()
                });
            }
        }

        Ok(format!(
            "Smart Battery Care Alert disimpan (target {}% – {}%). Laptop akan memberi notifikasi Toast saat baterai mencapai batas.",
            start, stop
        ))
    }
}
