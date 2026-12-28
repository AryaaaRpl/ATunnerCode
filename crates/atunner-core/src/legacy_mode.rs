//! Mode Lancar Harian / Legacy Rescue — pure decision, diagnosis, and reversible plan logic.
//! Designed for older laptops (Intel Gen 2–6, 2C/4T, 4–8 GB RAM, HDD/SATA SSD) with zero OS side effects here.

use serde::{Deserialize, Serialize};

use crate::hardware::{HardwareProfile, HardwareTier};
use crate::power::PowerProfile;
use crate::telemetry::TelemetrySnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BottleneckKind {
    RamPressure,
    ThermalThrottling,
    DiskIoBusy,
    Healthy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BottleneckDiagnosis {
    pub kind: BottleneckKind,
    pub headline: String,
    pub suggestion: String,
}

/// Snapshot of user-scoped HKCU visual settings captured before enabling Mode Lancar Harian
/// so `Kembalikan Semula` can restore them cleanly without requiring Administrator rights.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyVisualSnapshot {
    pub visual_fx_setting: Option<u32>,
    pub enable_transparency: Option<u32>,
    pub font_smoothing: Option<String>,
}

/// Safe, reversible tuning plan computed for a given hardware profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyModePlan {
    pub tier: HardwareTier,
    pub disable_transparency: bool,
    pub lightweight_visual_fx: bool,
    pub preserve_font_smoothing: bool,
    pub recommended_profile: PowerProfile,
    pub suggest_eco_qos_background: bool,
    pub suggest_hdd_relief: bool,
    pub enable_auto_lite_ui: bool,
    pub honest_advice: String,
}

/// Builds a tailored, reversible Mode Lancar Harian plan based on detected hardware tier and storage type.
pub fn build_legacy_mode_plan(hw: &HardwareProfile, has_hdd: bool) -> LegacyModePlan {
    let tier = hw.tier();
    let is_legacy = tier == HardwareTier::LegacyPotato;
    let is_entry = tier == HardwareTier::EntryDaily;

    let honest_advice = if has_hdd {
        "Upgrade paling terasa untuk perangkat ini adalah ganti HDD ke SSD SATA (boot & buka aplikasi jauh lebih cepat).".into()
    } else if hw.total_ram_gb > 0.0 && hw.total_ram_gb <= 4.5 {
        "RAM <= 4 GB cepat penuh di browser modern; tambah RAM ke 8 GB akan jauh lebih terasa dibanding tweak software.".into()
    } else if is_legacy {
        "Mode Lancar Harian memprioritaskan suhu stabil, visual ringan, dan RAM lega untuk browsing & kerja harian.".into()
    } else if is_entry {
        "Cocok untuk menjaga responsivitas harian dan meredam aplikasi latar belakang saat bekerja.".into()
    } else {
        "Perangkat ini sudah modern — gunakan hanya jika ingin fokus hemat daya & minim animasi.".into()
    };

    LegacyModePlan {
        tier,
        disable_transparency: is_legacy || is_entry,
        lightweight_visual_fx: is_legacy,
        preserve_font_smoothing: true,
        recommended_profile: if is_legacy {
            PowerProfile::BatteryEco
        } else {
            PowerProfile::BalancedDaily
        },
        suggest_eco_qos_background: is_legacy || is_entry,
        suggest_hdd_relief: has_hdd,
        enable_auto_lite_ui: is_legacy,
        honest_advice,
    }
}

/// Translates live telemetry into a single plain-language Indonesian diagnosis for non-technical users.
pub fn diagnose_bottleneck(
    snap: &TelemetrySnapshot,
    hw: &HardwareProfile,
    has_hdd: bool,
    total_disk_mbs: f64,
    top_ram_app: Option<(&str, f64)>,
) -> BottleneckDiagnosis {
    // 1. Thermal throttling / stuck low clock under real load
    let temp_hot = snap.temp_celsius.is_some_and(|t| t >= 85.0);
    let clock_stuck_low = snap.load_percent >= 60.0 && snap.current_ghz() > 0.0 && snap.current_ghz() < 1.1;
    if temp_hot || clock_stuck_low {
        let headline = match snap.temp_celsius {
            Some(t) => format!("CPU panas ({t:.0}°C) — kecepatan diturunkan sementara."),
            None => format!(
                "CPU melambat di {:.2} GHz saat beban tinggi.",
                snap.current_ghz()
            ),
        };
        return BottleneckDiagnosis {
            kind: BottleneckKind::ThermalThrottling,
            headline,
            suggestion: "Gunakan Mode Hemat / Seimbang dan cek ventilasi atau pasta termal.".into(),
        };
    }

    // 2. High RAM pressure (primary culprit for stuttering on 4–8 GB laptops)
    if snap.memory.load_percent >= 85 {
        let headline = match top_ram_app {
            Some((name, gb)) if gb >= 0.2 => {
                format!("RAM hampir penuh ({}%) — {name} memakai {gb:.1} GB.", snap.memory.load_percent)
            }
            _ => format!("RAM hampir penuh ({}%).", snap.memory.load_percent),
        };
        return BottleneckDiagnosis {
            kind: BottleneckKind::RamPressure,
            headline,
            suggestion: "Klik Bersihkan RAM atau tutup tab/aplikasi berat yang tidak dipakai.".into(),
        };
    }

    // 3. Heavy disk I/O (especially noticeable on HDD)
    let disk_thr = if has_hdd { 15.0 } else { 120.0 };
    if total_disk_mbs >= disk_thr {
        let media = if has_hdd { "HDD" } else { "Penyimpanan" };
        return BottleneckDiagnosis {
            kind: BottleneckKind::DiskIoBusy,
            headline: format!("{media} sedang sibuk ({total_disk_mbs:.0} MB/s)."),
            suggestion: "Buka Task Manager untuk melihat proses latar yang memakai disk.".into(),
        };
    }

    // 4. Healthy baseline
    let tier_label = hw.tier_summary();
    BottleneckDiagnosis {
        kind: BottleneckKind::Healthy,
        headline: format!("Performa stabil ({tier_label})."),
        suggestion: "Siap untuk browsing & kerja ringan dengan lancar.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemorySnapshot;

    fn legacy_hw() -> HardwareProfile {
        HardwareProfile {
            cpu_name: "Intel(R) Core(TM) i3-4005U CPU @ 1.70GHz".into(),
            physical_cores: 2,
            total_ram_gb: 4.0,
            gpu_summary: "Intel(R) HD Graphics 4400".into(),
            ..Default::default()
        }
    }

    #[test]
    fn builds_safe_legacy_plan_for_old_hdd_laptop() {
        let plan = build_legacy_mode_plan(&legacy_hw(), true);
        assert_eq!(plan.tier, HardwareTier::LegacyPotato);
        assert!(plan.lightweight_visual_fx);
        assert!(plan.disable_transparency);
        assert!(plan.preserve_font_smoothing);
        assert!(plan.suggest_hdd_relief);
        assert!(plan.enable_auto_lite_ui);
        assert!(plan.honest_advice.contains("SSD"));
    }

    #[test]
    fn diagnoses_thermal_ram_disk_and_healthy_states() {
        let hw = legacy_hw();

        let mut hot = TelemetrySnapshot::default();
        hot.temp_celsius = Some(89.0);
        hot.memory = MemorySnapshot { load_percent: 50, ..Default::default() };
        assert_eq!(
            diagnose_bottleneck(&hot, &hw, false, 0.0, None).kind,
            BottleneckKind::ThermalThrottling
        );

        let mut ram_full = TelemetrySnapshot::default();
        ram_full.current_mhz = 2000.0;
        ram_full.memory = MemorySnapshot { load_percent: 91, ..Default::default() };
        let d_ram = diagnose_bottleneck(&ram_full, &hw, false, 0.0, Some(("Chrome", 2.1)));
        assert_eq!(d_ram.kind, BottleneckKind::RamPressure);
        assert!(d_ram.headline.contains("Chrome"));

        let mut disk_busy = TelemetrySnapshot::default();
        disk_busy.current_mhz = 2000.0;
        disk_busy.memory = MemorySnapshot { load_percent: 45, ..Default::default() };
        assert_eq!(
            diagnose_bottleneck(&disk_busy, &hw, true, 25.0, None).kind,
            BottleneckKind::DiskIoBusy
        );

        let mut ok = TelemetrySnapshot::default();
        ok.current_mhz = 2000.0;
        ok.memory = MemorySnapshot { load_percent: 42, ..Default::default() };
        assert_eq!(
            diagnose_bottleneck(&ok, &hw, false, 2.0, None).kind,
            BottleneckKind::Healthy
        );
    }
}
