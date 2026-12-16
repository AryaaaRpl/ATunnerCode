use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::config::AppSettings;
use crate::error::{AppError, Result};
use crate::hardware::HardwareProfile;
use crate::ports::{DpstAdapterState, PowerBackend};

pub const SUB_PROCESSOR: &str = "54533251-82be-4824-96c1-47b60b740d00";
pub const PERF_BOOST_MODE: &str = "be337238-0d82-4146-a960-4f3749d470c7";
pub const PERF_EPP: &str = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
pub const PROC_MIN: &str = "893dee8e-2bef-41e0-89c6-b55d0929964c";
pub const PROC_MAX: &str = "bc5038f7-23e0-4960-96da-33abaf5935ec";
pub const SYS_COOL_POL: &str = "94d3a615-a233-4da3-a795-8436d2452e14";

pub const SUB_INTEL_GFX: &str = "44f3beca-a7c0-460e-9df2-bb8b99e0cba6";
pub const GPU_POWER_PLAN: &str = "3619c3f2-afb2-4afc-b0e9-e7fef372de36";

pub const SUB_PCI_EXPRESS: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
pub const PCIE_ASPM: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";

pub const ALL_MANAGED_POWER_SETTINGS: &[(&str, &str)] = &[
    (SUB_PROCESSOR, PERF_BOOST_MODE),
    (SUB_PROCESSOR, PERF_EPP),
    (SUB_PROCESSOR, PROC_MIN),
    (SUB_PROCESSOR, PROC_MAX),
    (SUB_PROCESSOR, SYS_COOL_POL),
    (SUB_INTEL_GFX, GPU_POWER_PLAN),
    (SUB_PCI_EXPRESS, PCIE_ASPM),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerProfile {
    BatteryEco,
    BalancedDaily,
    PerformanceGaming,
    OverclockSustained,
}

impl PowerProfile {
    pub const ALL: [Self; 4] = [
        Self::BatteryEco,
        Self::BalancedDaily,
        Self::PerformanceGaming,
        Self::OverclockSustained,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::BatteryEco => "BatteryEco",
            Self::BalancedDaily => "BalancedDaily",
            Self::PerformanceGaming => "PerformanceGaming",
            Self::OverclockSustained => "OverclockSustained",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::BatteryEco => "Hemat Baterai (Quiet)",
            Self::BalancedDaily => "Harian Seimbang",
            Self::PerformanceGaming => "Performa / Gaming",
            Self::OverclockSustained => "Overclock Sustained",
        }
    }

    pub fn parse_loose(raw: &str) -> Self {
        let lower = raw.to_ascii_lowercase();
        if lower.contains("eco") || lower.contains("battery") || lower.contains("hemat") {
            Self::BatteryEco
        } else if lower.contains("overclock") {
            Self::OverclockSustained
        } else if lower.contains("perf") || lower.contains("gaming") {
            Self::PerformanceGaming
        } else {
            Self::BalancedDaily
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetOverride {
    pub pl1_watts: u32,
    pub pl2_watts: u32,
    pub sst_min: u32,
    pub sst_max: u32,
    pub ts_epp: u32,
    pub win_epp: u32,
    #[serde(default = "default_tctl_temp")]
    pub tctl_temp_c: u32,
}

fn default_tctl_temp() -> u32 {
    85
}

impl PresetOverride {
    pub fn clamped(&self) -> Self {
        let pl1 = self.pl1_watts.clamp(10, 120);
        let pl2 = self.pl2_watts.clamp(pl1, 160);
        let sst_min = self.sst_min.clamp(1, 60);
        let sst_max = self.sst_max.clamp(sst_min, 60);
        Self {
            pl1_watts: pl1,
            pl2_watts: pl2,
            sst_min,
            sst_max,
            ts_epp: self.ts_epp.min(255),
            win_epp: self.win_epp.min(100),
            tctl_temp_c: self.tctl_temp_c.clamp(70, 98),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectivePreset {
    pub profile: PowerProfile,
    pub pl1_watts: u32,
    pub pl2_watts: u32,
    pub sst_min: u32,
    pub sst_max: u32,
    pub ts_epp: u32,
    pub win_epp: u32,
    pub tctl_temp_c: u32,
    pub is_custom_override: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivePowerState {
    pub windows_scheme_guid: String,
    pub windows_scheme_name: String,
    pub detected_mode_label: String,
    pub matched_profile: Option<PowerProfile>,
    pub boost_mode: u32,
    pub epp_value: u32,
    pub min_cpu_pct: u32,
    pub max_cpu_pct: u32,
    pub uhd_mode: u32,
    pub is_on_ac: bool,
}

impl LivePowerState {
    pub fn summary_detail(&self) -> String {
        let boost_txt = match self.boost_mode {
            0 => "Turbo Off".to_string(),
            2 => "Turbo Aggressive".to_string(),
            3 => "Turbo Efficient".to_string(),
            other => format!("Turbo Mode {}", other),
        };
        let uhd_txt = match self.uhd_mode {
            0 => "UHD Eco",
            2 => "UHD Max",
            _ => "UHD Balanced",
        };
        format!(
            "{} • {} • WinEPP {} • CPU {}–{}% • {}",
            if self.is_on_ac { "AC" } else { "Baterai" },
            boost_txt,
            self.epp_value,
            self.min_cpu_pct,
            self.max_cpu_pct,
            uhd_txt
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAcTuning {
    pub boost_mode_ac: u32,
    pub epp_ac: u32,
    pub min_cpu_ac: u32,
    pub max_cpu_ac: u32,
    pub uhd_mode_ac: u32,
    pub active_cooling_ac: bool,
}

impl CustomAcTuning {
    pub fn clamped(self) -> Self {
        let min_cpu = self.min_cpu_ac.clamp(1, 100);
        let max_cpu = self.max_cpu_ac.clamp(min_cpu, 100);
        Self {
            boost_mode_ac: self.boost_mode_ac.min(6),
            epp_ac: self.epp_ac.min(100),
            min_cpu_ac: min_cpu,
            max_cpu_ac: max_cpu,
            uhd_mode_ac: self.uhd_mode_ac.min(2),
            active_cooling_ac: self.active_cooling_ac,
        }
    }
}

/// Computes adaptive chip-aware TDP/SST/EPP specs before user overrides.
pub fn get_adaptive_preset_specs(
    hw: &HardwareProfile,
    profile: PowerProfile,
    thermal_ceiling_watts: u32,
) -> EffectivePreset {
    let base_tdp = if hw.baseline_tdp_watts > 0 {
        hw.baseline_tdp_watts
    } else {
        15
    };
    let max_mult = if hw.max_turbo_multiplier > 0 {
        hw.max_turbo_multiplier
    } else {
        42
    };
    let default_tctl = hw
        .ryzen_sku
        .map(|s| s.safe_bounds().default_tctl_c)
        .unwrap_or(85);

    let (mut pl1, mut pl2, sst_min, ts_epp, default_win_epp) = match profile {
        PowerProfile::BatteryEco => {
            let p1 = if base_tdp <= 15 {
                15
            } else {
                (f64::from(base_tdp) * 0.78).round() as u32
            };
            let p2 = if base_tdp <= 15 {
                25
            } else {
                (f64::from(base_tdp) * 1.35).round() as u32
            };
            (p1, p2, 1, 168, 66)
        }
        PowerProfile::BalancedDaily => {
            let p1 = if base_tdp <= 15 { 25 } else { base_tdp };
            let p2 = if base_tdp <= 15 {
                44
            } else {
                (f64::from(base_tdp) * 1.95).round() as u32
            };
            (p1, p2, 1, 90, 35)
        }
        PowerProfile::PerformanceGaming => {
            let p1 = if base_tdp <= 15 {
                35
            } else {
                (f64::from(base_tdp) * 1.35).round() as u32
            };
            let p2 = if base_tdp <= 15 {
                44
            } else {
                (f64::from(base_tdp) * 2.25).round() as u32
            };
            let min_m = ((f64::from(max_mult) * 0.28).round() as u32).max(8);
            (p1, p2, min_m, 0, 0)
        }
        PowerProfile::OverclockSustained => {
            let p1 = if base_tdp <= 15 {
                44
            } else {
                (f64::from(base_tdp) * 1.62).round() as u32
            };
            let p2 = if base_tdp <= 15 {
                51
            } else {
                (f64::from(base_tdp) * 2.35).round() as u32
            };
            let min_m = ((f64::from(max_mult) * 0.70).round() as u32).max(20);
            (p1, p2, min_m, 0, 0)
        }
    };

    if thermal_ceiling_watts >= 12 {
        pl1 = pl1.min(thermal_ceiling_watts);
        pl2 = pl2.min(thermal_ceiling_watts + 12).max(pl1);
    }

    EffectivePreset {
        profile,
        pl1_watts: pl1,
        pl2_watts: pl2,
        sst_min,
        sst_max: max_mult,
        ts_epp,
        win_epp: default_win_epp,
        tctl_temp_c: default_tctl,
        is_custom_override: false,
    }
}

pub fn get_effective_preset_specs(
    hw: &HardwareProfile,
    profile: PowerProfile,
    settings: &AppSettings,
) -> EffectivePreset {
    let mut base = get_adaptive_preset_specs(hw, profile, settings.thermal_ceiling_watts);
    if let Some(ov) = settings.custom_presets.get(profile.key()) {
        let c = ov.clamped();
        base.pl1_watts = c.pl1_watts;
        base.pl2_watts = c.pl2_watts;
        base.sst_min = c.sst_min;
        base.sst_max = c.sst_max;
        base.ts_epp = c.ts_epp;
        base.win_epp = c.win_epp;
        base.tctl_temp_c = c.tctl_temp_c;
        base.is_custom_override = true;
    }
    base
}

/// Filters enumerated display class adapters to Intel-only entries (Bug #9 fix).
pub fn filter_intel_adapters(adapters: &[DpstAdapterState]) -> Vec<DpstAdapterState> {
    adapters
        .iter()
        .filter(|a| a.provider_name.to_ascii_lowercase().contains("intel"))
        .cloned()
        .collect()
}

fn is_optional_power_setting(subgroup: &str, setting: &str) -> bool {
    subgroup == SUB_INTEL_GFX
        || (subgroup == SUB_PCI_EXPRESS && setting == PCIE_ASPM)
        || (subgroup == SUB_PROCESSOR && setting == SYS_COOL_POL)
}

fn is_missing_power_guid_error(err: &AppError) -> bool {
    match err {
        AppError::Platform { message, .. } => {
            let lower = message.to_ascii_lowercase();
            lower.contains("not found")
                || lower.contains("cannot find")
                || lower.contains("0x80070490")
                || lower.contains("0x80070002")
                || lower.contains("1168")
        }
        _ => false,
    }
}

pub struct PowerService {
    backend: Arc<dyn PowerBackend>,
}

impl PowerService {
    pub fn new(backend: Arc<dyn PowerBackend>) -> Self {
        Self { backend }
    }

    pub fn detect_live_state(&self, is_on_ac: bool) -> Result<LivePowerState> {
        let active = self.backend.get_active_scheme()?;
        let g = &active.guid;

        let boost_mode = self
            .backend
            .read_value(g, SUB_PROCESSOR, PERF_BOOST_MODE, is_on_ac)
            .unwrap_or(1);
        let epp_value = self
            .backend
            .read_value(g, SUB_PROCESSOR, PERF_EPP, is_on_ac)
            .unwrap_or(50);
        let min_cpu_pct = self
            .backend
            .read_value(g, SUB_PROCESSOR, PROC_MIN, is_on_ac)
            .unwrap_or(5);
        let max_cpu_pct = self
            .backend
            .read_value(g, SUB_PROCESSOR, PROC_MAX, is_on_ac)
            .unwrap_or(100);
        let cool_pol_opt = self
            .backend
            .read_value(g, SUB_PROCESSOR, SYS_COOL_POL, is_on_ac)
            .ok();
        let uhd_mode_opt = self
            .backend
            .read_value(g, SUB_INTEL_GFX, GPU_POWER_PLAN, is_on_ac)
            .ok();
        let uhd_mode = uhd_mode_opt.unwrap_or(1);

        let oc_min_ok = if is_on_ac {
            min_cpu_pct >= 95
        } else {
            min_cpu_pct >= 50
        };
        let is_non_intel_balanced_ac =
            is_on_ac && uhd_mode_opt.is_none() && cool_pol_opt == Some(1);

        let (matched_profile, detected_mode_label) =
            if (boost_mode == 0
                || (epp_value >= 60 && !is_non_intel_balanced_ac)
                || (uhd_mode_opt == Some(0) && boost_mode == 3))
                && uhd_mode_opt.is_none_or(|u| u == 0)
            {
                (
                    Some(PowerProfile::BatteryEco),
                    PowerProfile::BatteryEco.display_label().to_string(),
                )
            } else if oc_min_ok
                && boost_mode == 2
                && epp_value <= 20
                && uhd_mode_opt.is_none_or(|u| u == 2)
            {
                (
                    Some(PowerProfile::OverclockSustained),
                    PowerProfile::OverclockSustained.display_label().to_string(),
                )
            } else if (boost_mode == 2 || boost_mode == 1)
                && epp_value <= 30
                && uhd_mode_opt.is_none_or(|u| u >= 1)
            {
                (
                    Some(PowerProfile::PerformanceGaming),
                    PowerProfile::PerformanceGaming.display_label().to_string(),
                )
            } else if boost_mode == 3 && (uhd_mode_opt == Some(1) || epp_value < 60 || is_non_intel_balanced_ac) {
                (
                    Some(PowerProfile::BalancedDaily),
                    PowerProfile::BalancedDaily.display_label().to_string(),
                )
            } else {
                (None, format!("Custom ({})", active.friendly_name))
            };

        Ok(LivePowerState {
            windows_scheme_guid: active.guid,
            windows_scheme_name: active.friendly_name,
            detected_mode_label,
            matched_profile,
            boost_mode,
            epp_value,
            min_cpu_pct,
            max_cpu_pct,
            uhd_mode,
            is_on_ac,
        })
    }

    pub fn apply_profile(
        &self,
        profile: PowerProfile,
        custom_override: Option<&PresetOverride>,
    ) -> Result<Vec<String>> {
        let active = self.backend.get_active_scheme()?;
        let scheme = active.guid.as_str();
        let win_epp_override = custom_override.map(|o| o.clamped().win_epp);

        let (pairs, label): (Vec<(&str, &str, u32, u32)>, &str) = match profile {
            PowerProfile::BatteryEco => (
                vec![
                    (SUB_PROCESSOR, PERF_BOOST_MODE, 3, 3),
                    (SUB_PROCESSOR, PERF_EPP, win_epp_override.unwrap_or(66), 75),
                    (SUB_PROCESSOR, PROC_MIN, 5, 5),
                    (SUB_PROCESSOR, PROC_MAX, 100, 95),
                    (SUB_PROCESSOR, SYS_COOL_POL, 0, 0),
                    (SUB_INTEL_GFX, GPU_POWER_PLAN, 0, 0),
                    (SUB_PCI_EXPRESS, PCIE_ASPM, 2, 2),
                ],
                "Mode [Hemat Baterai / Quiet Spot] aktif.",
            ),
            PowerProfile::BalancedDaily => (
                vec![
                    (SUB_PROCESSOR, PERF_BOOST_MODE, 3, 3),
                    (SUB_PROCESSOR, PERF_EPP, win_epp_override.unwrap_or(35), 55),
                    (SUB_PROCESSOR, PROC_MIN, 5, 5),
                    (SUB_PROCESSOR, PROC_MAX, 100, 99),
                    (SUB_PROCESSOR, SYS_COOL_POL, 1, 0),
                    (SUB_INTEL_GFX, GPU_POWER_PLAN, 1, 1),
                    (SUB_PCI_EXPRESS, PCIE_ASPM, 1, 2),
                ],
                "Mode [Harian Seimbang] aktif.",
            ),
            PowerProfile::PerformanceGaming => (
                vec![
                    (SUB_PROCESSOR, PERF_BOOST_MODE, 2, 1),
                    (SUB_PROCESSOR, PERF_EPP, win_epp_override.unwrap_or(0), 20),
                    (SUB_PROCESSOR, PROC_MIN, 10, 5),
                    (SUB_PROCESSOR, PROC_MAX, 100, 100),
                    (SUB_PROCESSOR, SYS_COOL_POL, 1, 1),
                    (SUB_INTEL_GFX, GPU_POWER_PLAN, 2, 1),
                    (SUB_PCI_EXPRESS, PCIE_ASPM, 0, 1),
                ],
                "Mode [Performa / Gaming] aktif.",
            ),
            PowerProfile::OverclockSustained => (
                vec![
                    (SUB_PROCESSOR, PERF_BOOST_MODE, 2, 2),
                    (SUB_PROCESSOR, PERF_EPP, win_epp_override.unwrap_or(0), 0),
                    (SUB_PROCESSOR, PROC_MIN, 100, 50),
                    (SUB_PROCESSOR, PROC_MAX, 100, 100),
                    (SUB_PROCESSOR, SYS_COOL_POL, 1, 1),
                    (SUB_INTEL_GFX, GPU_POWER_PLAN, 2, 2),
                    (SUB_PCI_EXPRESS, PCIE_ASPM, 0, 0),
                ],
                "Mode [Overclock Sustained] aktif.",
            ),
        };

        let mut warnings = Vec::new();
        for (sub, setting, ac_val, dc_val) in pairs {
            for (is_ac, val) in [(true, ac_val), (false, dc_val)] {
                if let Err(e) = self.backend.write_value(scheme, sub, setting, is_ac, val) {
                    if is_optional_power_setting(sub, setting) || is_missing_power_guid_error(&e) {
                        warn!(
                            subgroup = sub,
                            setting = setting,
                            ac = is_ac,
                            error = %e,
                            "Skipping unsupported optional power GUID"
                        );
                        let note = format!(
                            "Power GUID opsional dilewati ({}/{}): {}",
                            sub, setting, e
                        );
                        if !warnings.contains(&note) {
                            warnings.push(note);
                        }
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        self.backend.set_active_scheme(scheme)?;
        info!(profile = ?profile, scheme = scheme, "Applied native power profile");
        let mut out = vec![label.to_string()];
        out.extend(warnings);
        Ok(out)
    }

    pub fn apply_custom_ac(&self, cfg: CustomAcTuning) -> Result<String> {
        let c = cfg.clamped();
        let active = self.backend.get_active_scheme()?;
        let scheme = active.guid.as_str();

        self.backend
            .write_value(scheme, SUB_PROCESSOR, PERF_BOOST_MODE, true, c.boost_mode_ac)?;
        self.backend
            .write_value(scheme, SUB_PROCESSOR, PERF_EPP, true, c.epp_ac)?;
        self.backend
            .write_value(scheme, SUB_PROCESSOR, PROC_MIN, true, c.min_cpu_ac)?;
        self.backend
            .write_value(scheme, SUB_PROCESSOR, PROC_MAX, true, c.max_cpu_ac)?;
        if let Err(e) = self.backend.write_value(
            scheme,
            SUB_PROCESSOR,
            SYS_COOL_POL,
            true,
            u32::from(c.active_cooling_ac),
        ) {
            warn!(error = %e, "Skipping unsupported SYS_COOL_POL in apply_custom_ac");
        }
        let mut igpu_note = "";
        if let Err(e) = self
            .backend
            .write_value(scheme, SUB_INTEL_GFX, GPU_POWER_PLAN, true, c.uhd_mode_ac)
        {
            warn!(error = %e, "Skipping unsupported SUB_INTEL_GFX in apply_custom_ac");
            igpu_note = " (iGPU dilewati: non-Intel)";
        }
        self.backend.set_active_scheme(scheme)?;

        let msg = format!(
            "Custom AC diterapkan: Boost={}, WinEPP={}, CPU={}%–{}%, iGPU={}, Cooling={}{}",
            c.boost_mode_ac,
            c.epp_ac,
            c.min_cpu_ac,
            c.max_cpu_ac,
            c.uhd_mode_ac,
            if c.active_cooling_ac {
                "Active"
            } else {
                "Passive"
            },
            igpu_note
        );
        debug!("{msg}");
        Ok(msg)
    }

    pub fn read_intel_dpst_enabled(&self) -> Result<Option<bool>> {
        let adapters = self.backend.read_intel_dpst()?;
        let intel = filter_intel_adapters(&adapters);
        Ok(intel.first().map(|a| a.dpst_enabled))
    }

    pub fn set_intel_dpst(&self, enable: bool) -> Result<String> {
        let updated = self.backend.write_intel_dpst(enable)?;
        if updated.is_empty() {
            return Ok("Adapter display Intel tidak ditemukan di registry Display Class.".into());
        }
        let keys: Vec<&str> = updated.iter().map(|a| a.subkey.as_str()).collect();
        if enable {
            Ok(format!(
                "Intel DPST Diaktifkan pada adapter [{}] (restart agar efek terlihat).",
                keys.join(", ")
            ))
        } else {
            Ok(format!(
                "Intel DPST Dinonaktifkan pada adapter [{}] (kecerahan & warna layar stabil; restart agar efek terlihat).",
                keys.join(", ")
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::classify_chip;
    use crate::ports::ActivePowerScheme;
    use std::collections::HashMap;
    use std::sync::Mutex;

    struct MockPowerBackend {
        values: Mutex<HashMap<(String, String, bool), u32>>,
        active_set_calls: Mutex<usize>,
        adapters: Mutex<Vec<DpstAdapterState>>,
    }

    impl MockPowerBackend {
        fn new() -> Self {
            Self {
                values: Mutex::new(HashMap::new()),
                active_set_calls: Mutex::new(0),
                adapters: Mutex::new(vec![
                    DpstAdapterState {
                        subkey: "0000".into(),
                        provider_name: "NVIDIA".into(),
                        feature_test_control: 0x0,
                        dpst_enabled: true,
                    },
                    DpstAdapterState {
                        subkey: "0001".into(),
                        provider_name: "Intel Corporation".into(),
                        feature_test_control: 0x9200,
                        dpst_enabled: true,
                    },
                ]),
            }
        }
    }

    impl PowerBackend for MockPowerBackend {
        fn get_active_scheme(&self) -> Result<ActivePowerScheme> {
            Ok(ActivePowerScheme {
                guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                friendly_name: "Balanced".into(),
            })
        }

        fn read_value(&self, _s: &str, sub: &str, setting: &str, ac: bool) -> Result<u32> {
            let map = self.values.lock().unwrap();
            Ok(*map
                .get(&(sub.to_string(), setting.to_string(), ac))
                .unwrap_or(&0))
        }

        fn write_value(&self, _s: &str, sub: &str, setting: &str, ac: bool, value: u32) -> Result<()> {
            let mut map = self.values.lock().unwrap();
            map.insert((sub.to_string(), setting.to_string(), ac), value);
            Ok(())
        }

        fn set_active_scheme(&self, _scheme: &str) -> Result<()> {
            *self.active_set_calls.lock().unwrap() += 1;
            Ok(())
        }

        fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>> {
            let adapters = self.adapters.lock().unwrap();
            Ok(filter_intel_adapters(&adapters))
        }

        fn write_intel_dpst(&self, enable: bool) -> Result<Vec<DpstAdapterState>> {
            let mut adapters = self.adapters.lock().unwrap();
            let mut changed = Vec::new();
            for a in adapters.iter_mut() {
                if a.provider_name.to_ascii_lowercase().contains("intel") {
                    a.feature_test_control = if enable {
                        a.feature_test_control & !0x10
                    } else {
                        a.feature_test_control | 0x10
                    };
                    a.dpst_enabled = (a.feature_test_control & 0x10) == 0;
                    changed.push(a.clone());
                }
            }
            Ok(changed)
        }

        fn write_intel_dpst_raw(&self, subkey: &str, val: u32) -> Result<()> {
            let mut adapters = self.adapters.lock().unwrap();
            for a in adapters.iter_mut() {
                if a.subkey == subkey {
                    a.feature_test_control = val;
                    a.dpst_enabled = (val & 0x10) == 0;
                }
            }
            Ok(())
        }
    }

    #[test]
    fn apply_profile_writes_all_7_ac_dc_settings_and_detects_back() {
        let mock = Arc::new(MockPowerBackend::new());
        let svc = PowerService::new(mock.clone());

        svc.apply_profile(PowerProfile::PerformanceGaming, None)
            .unwrap();
        assert_eq!(*mock.active_set_calls.lock().unwrap(), 1);

        let live = svc.detect_live_state(true).unwrap();
        assert_eq!(live.matched_profile, Some(PowerProfile::PerformanceGaming));
        assert_eq!(live.epp_value, 0);
        assert_eq!(live.boost_mode, 2);
        assert_eq!(live.uhd_mode, 2);
    }

    #[test]
    fn dynamic_intel_dpst_targets_0001_when_0000_is_nvidia() {
        let mock = Arc::new(MockPowerBackend::new());
        let svc = PowerService::new(mock.clone());

        assert_eq!(svc.read_intel_dpst_enabled().unwrap(), Some(true));
        let msg = svc.set_intel_dpst(false).unwrap();
        assert!(msg.contains("0001"));
        assert!(!msg.contains("0000"));
        assert_eq!(svc.read_intel_dpst_enabled().unwrap(), Some(false));

        let adapters = mock.adapters.lock().unwrap();
        assert_eq!(adapters[0].feature_test_control, 0x0); // NVIDIA untouched
        assert_eq!(adapters[1].feature_test_control, 0x9210); // Intel bit 0x10 set
    }

    #[test]
    fn adaptive_preset_respects_thermal_ceiling() {
        let mut hw = HardwareProfile {
            cpu_name: "Intel(R) Core(TM) i7-8650U".into(),
            ..Default::default()
        };
        classify_chip(&mut hw);
        let p = get_adaptive_preset_specs(&hw, PowerProfile::OverclockSustained, 28);
        assert_eq!(p.pl1_watts, 28);
        assert_eq!(p.pl2_watts, 40);
    }

    #[test]
    fn non_intel_host_applies_tier1_and_detects_all_profiles_ac_dc_and_custom_epp() {
        struct NonIntelPowerBackend {
            values: Mutex<HashMap<(String, String, bool), u32>>,
            active_set_calls: Mutex<usize>,
        }

        impl NonIntelPowerBackend {
            fn new() -> Self {
                Self {
                    values: Mutex::new(HashMap::new()),
                    active_set_calls: Mutex::new(0),
                }
            }
        }

        impl PowerBackend for NonIntelPowerBackend {
            fn get_active_scheme(&self) -> Result<ActivePowerScheme> {
                Ok(ActivePowerScheme {
                    guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                    friendly_name: "Balanced".into(),
                })
            }

            fn read_value(&self, _s: &str, sub: &str, setting: &str, ac: bool) -> Result<u32> {
                if sub == SUB_INTEL_GFX || sub == SUB_PCI_EXPRESS {
                    return Err(AppError::platform("PowerReadValueIndex", "Element not found"));
                }
                Ok(*self
                    .values
                    .lock()
                    .unwrap()
                    .get(&(sub.to_string(), setting.to_string(), ac))
                    .unwrap_or(&0))
            }

            fn write_value(&self, _s: &str, sub: &str, setting: &str, ac: bool, v: u32) -> Result<()> {
                if sub == SUB_INTEL_GFX || (sub == SUB_PCI_EXPRESS && setting == PCIE_ASPM) {
                    return Err(AppError::platform("PowerWriteValueIndex", "Element not found"));
                }
                self.values
                    .lock()
                    .unwrap()
                    .insert((sub.to_string(), setting.to_string(), ac), v);
                Ok(())
            }

            fn set_active_scheme(&self, _scheme: &str) -> Result<()> {
                *self.active_set_calls.lock().unwrap() += 1;
                Ok(())
            }

            fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>> {
                Ok(vec![])
            }
            fn write_intel_dpst(&self, _enable: bool) -> Result<Vec<DpstAdapterState>> {
                Ok(vec![])
            }
            fn write_intel_dpst_raw(&self, _subkey: &str, _val: u32) -> Result<()> {
                Ok(())
            }
        }

        let mock = Arc::new(NonIntelPowerBackend::new());
        let svc = PowerService::new(mock.clone());

        for profile in PowerProfile::ALL {
            let msgs = svc.apply_profile(profile, None).unwrap();
            assert!(!msgs.is_empty());
            assert_eq!(svc.detect_live_state(true).unwrap().matched_profile, Some(profile));
            assert_eq!(svc.detect_live_state(false).unwrap().matched_profile, Some(profile));
        }

        // Custom win_epp override still matches intended profile on AMD/non-Intel
        let custom_balanced = PresetOverride {
            pl1_watts: 25,
            pl2_watts: 44,
            sst_min: 1,
            sst_max: 42,
            ts_epp: 90,
            win_epp: 62,
            tctl_temp_c: 85,
        };
        svc.apply_profile(PowerProfile::BalancedDaily, Some(&custom_balanced))
            .unwrap();
        assert_eq!(
            svc.detect_live_state(true).unwrap().matched_profile,
            Some(PowerProfile::BalancedDaily)
        );

        let custom_oc = PresetOverride {
            pl1_watts: 45,
            pl2_watts: 60,
            sst_min: 20,
            sst_max: 42,
            ts_epp: 20,
            win_epp: 15,
            tctl_temp_c: 90,
        };
        svc.apply_profile(PowerProfile::OverclockSustained, Some(&custom_oc))
            .unwrap();
        assert_eq!(
            svc.detect_live_state(true).unwrap().matched_profile,
            Some(PowerProfile::OverclockSustained)
        );
        assert_eq!(
            svc.detect_live_state(false).unwrap().matched_profile,
            Some(PowerProfile::OverclockSustained)
        );

        // apply_custom_ac must succeed and call set_active_scheme even without SUB_INTEL_GFX
        let before = *mock.active_set_calls.lock().unwrap();
        let custom_msg = svc
            .apply_custom_ac(CustomAcTuning {
                boost_mode_ac: 3,
                epp_ac: 40,
                min_cpu_ac: 5,
                max_cpu_ac: 100,
                uhd_mode_ac: 2,
                active_cooling_ac: true,
            })
            .unwrap();
        assert!(custom_msg.contains("Custom AC diterapkan"));
        assert_eq!(*mock.active_set_calls.lock().unwrap(), before + 1);
    }
}
