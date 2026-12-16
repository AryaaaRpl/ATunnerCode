pub mod ryzenadj;
pub mod throttlestop;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::AppSettings;
use crate::error::{AppError, Result};
use crate::hardware::{CpuVendor, HardwareProfile, RyzenSkuClass};
use crate::ports::ExternalToolRunner;
use crate::power::EffectivePreset;
use crate::security::OfficialUrl;
use ryzenadj::{apply_ryzenadj, clamp_ryzen_limits, discover_ryzenadj, limits_from_preset};
use throttlestop::{apply_and_restart_throttlestop, discover_throttlestop, ThrottleStopParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VendorKind {
    IntelThrottleStop,
    AmdRyzenAdj,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VendorAdapterStatus {
    pub kind: VendorKind,
    pub display_name: String,
    pub available: bool,
    pub executable_path: Option<PathBuf>,
    pub official_url: Option<String>,
    pub ryzen_sku: Option<RyzenSkuClass>,
}

impl VendorAdapterStatus {
    pub fn official_url_target(&self) -> Option<OfficialUrl> {
        match self.kind {
            VendorKind::IntelThrottleStop => Some(OfficialUrl::ThrottleStopDownload),
            VendorKind::AmdRyzenAdj => Some(OfficialUrl::RyzenAdjReleases),
            VendorKind::None => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum VendorTuningRequest {
    IntelThrottleStop {
        pl1_watts: u32,
        pl2_watts: u32,
        sst_min: u32,
        sst_max: u32,
        epp_value: u32,
        sync_mmio: bool,
        clamp_pl: bool,
    },
    AmdRyzenAdj {
        stapm_watts: u32,
        slow_watts: u32,
        fast_watts: u32,
        tctl_temp_c: u32,
    },
}

pub fn resolve_vendor_status(
    hw: &HardwareProfile,
    settings: &AppSettings,
    exe_dir: &Path,
    user_profile: Option<&Path>,
) -> VendorAdapterStatus {
    match hw.cpu_vendor {
        CpuVendor::Intel => {
            let found = discover_throttlestop(&settings.throttlestop_path, exe_dir, user_profile);
            VendorAdapterStatus {
                kind: VendorKind::IntelThrottleStop,
                display_name: "Intel ThrottleStop Bridge".into(),
                available: found.is_some(),
                executable_path: found,
                official_url: Some(throttlestop::official_download_url().to_string()),
                ryzen_sku: None,
            }
        }
        CpuVendor::Amd => {
            let found = discover_ryzenadj(&settings.ryzenadj_path, exe_dir, user_profile);
            VendorAdapterStatus {
                kind: VendorKind::AmdRyzenAdj,
                display_name: "AMD RyzenAdj Bridge".into(),
                available: found.is_some(),
                executable_path: found,
                official_url: Some(ryzenadj::official_releases_url().to_string()),
                ryzen_sku: hw.ryzen_sku,
            }
        }
        CpuVendor::Unknown => VendorAdapterStatus {
            kind: VendorKind::None,
            display_name: "Tier-1 Windows Power Only".into(),
            available: false,
            executable_path: None,
            official_url: None,
            ryzen_sku: None,
        },
    }
}

pub fn apply_vendor_request(
    runner: &dyn ExternalToolRunner,
    hw: &HardwareProfile,
    settings: &AppSettings,
    status: &VendorAdapterStatus,
    req: VendorTuningRequest,
) -> Result<String> {
    let Some(exe_path) = status.executable_path.as_deref() else {
        return Err(AppError::external_tool(
            status.display_name.clone(),
            "External vendor binary tidak ditemukan. Pilih lokasi executable terlebih dahulu.",
        ));
    };

    match (status.kind, req) {
        (
            VendorKind::IntelThrottleStop,
            VendorTuningRequest::IntelThrottleStop {
                pl1_watts,
                pl2_watts,
                sst_min,
                sst_max,
                epp_value,
                sync_mmio,
                clamp_pl,
            },
        ) => apply_and_restart_throttlestop(
            runner,
            exe_path,
            ThrottleStopParams {
                pl1_watts,
                pl2_watts,
                sst_min,
                sst_max,
                epp_value,
                sync_mmio,
                clamp_pl,
            },
        ),
        (
            VendorKind::AmdRyzenAdj,
            VendorTuningRequest::AmdRyzenAdj {
                stapm_watts,
                slow_watts,
                fast_watts,
                tctl_temp_c,
            },
        ) => {
            let sku = hw.ryzen_sku.unwrap_or(RyzenSkuClass::RyzenU);
            let limits = clamp_ryzen_limits(
                sku,
                settings.thermal_ceiling_watts,
                stapm_watts,
                slow_watts,
                fast_watts,
                tctl_temp_c,
            );
            apply_ryzenadj(runner, exe_path, limits)
        }
        _ => Err(AppError::Validation(
            "Vendor tuning request tidak cocok dengan CPU vendor terdeteksi.".into(),
        )),
    }
}

pub fn apply_preset_to_vendor_if_available(
    runner: &dyn ExternalToolRunner,
    hw: &HardwareProfile,
    settings: &AppSettings,
    status: &VendorAdapterStatus,
    preset: &EffectivePreset,
) -> Option<Result<String>> {
    let exe_path = status.executable_path.as_deref()?;
    match status.kind {
        VendorKind::IntelThrottleStop => Some(apply_and_restart_throttlestop(
            runner,
            exe_path,
            ThrottleStopParams {
                pl1_watts: preset.pl1_watts,
                pl2_watts: preset.pl2_watts,
                sst_min: preset.sst_min,
                sst_max: preset.sst_max,
                epp_value: preset.ts_epp,
                sync_mmio: settings.last_sync_mmio,
                clamp_pl: settings.last_clamp_pl,
            },
        )),
        VendorKind::AmdRyzenAdj => {
            let limits = limits_from_preset(hw, preset, settings.thermal_ceiling_watts);
            Some(apply_ryzenadj(runner, exe_path, limits))
        }
        VendorKind::None => None,
    }
}
