use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::hardware::HardwareProfile;
use crate::ports::{HardwareBackend, RegHive, TelemetryBackend, TweaksBackend};
use crate::power::PowerProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThermalStatusLevel {
    Optimal,
    Warm,
    Repaste,
}

impl ThermalStatusLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Optimal => "OPTIMAL",
            Self::Warm => "HANGAT",
            Self::Repaste => "REPASTA",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthReport {
    pub score: u32,
    pub battery_id: String,
    pub design_capacity_mwh: u32,
    pub full_charge_capacity_mwh: u32,
    pub cycle_count: u32,
    pub battery_wear_pct: f64,
    pub ssd_smart_supported: bool,
    pub ssd_temp_c: u32,
    pub ssd_wear_pct: u32,
    pub ssd_power_on_hours: u32,
    pub system_drive_free_gb: f64,
    pub system_drive_total_gb: f64,
    pub system_drive_free_pct: f64,
    pub throttle_events_7d: u32,
    pub acpi_temp_c: Option<f64>,
    pub idle_avg_temp_c: Option<f64>,
    pub peak_temp_c: Option<f64>,
    pub context_throttle_count: u32,
    pub high_temp_stress_count: u32,
    pub thermal_status_level: ThermalStatusLevel,
    pub thermal_status_label: String,
    pub repaste_checklist: String,
    pub uptime_days: f64,
    pub temp_junk_mb: f64,
    pub reboot_required: bool,
    pub recommendations: Vec<String>,
    pub service_audit: Vec<(String, String)>,
}

#[derive(Debug, Default)]
struct HealthTrackerState {
    consecutive_throttle_samples: u32,
    consecutive_hot_samples: u32,
    idle_temp_sum: f64,
    idle_temp_count: u32,
    peak_temp_c: Option<f64>,
    context_throttle_count: u32,
    high_temp_stress_count: u32,
}

pub struct HealthEngine {
    hardware_backend: Arc<dyn HardwareBackend>,
    tweaks_backend: Arc<dyn TweaksBackend>,
    telemetry_backend: Arc<dyn TelemetryBackend>,
    tracker: Mutex<HealthTrackerState>,
    ac_throttle_threshold_ghz: f64,
}

impl HealthEngine {
    /// Uses adaptive `0.85 * base_mhz` threshold instead of hardcoded `1.85 GHz` (Bug #13 fix).
    pub fn new(
        hw: &HardwareProfile,
        hardware_backend: Arc<dyn HardwareBackend>,
        tweaks_backend: Arc<dyn TweaksBackend>,
        telemetry_backend: Arc<dyn TelemetryBackend>,
    ) -> Self {
        let base_ghz = hw.base_clock_ghz();
        let ac_throttle_threshold_ghz = (base_ghz * 0.85).max(0.8);
        Self {
            hardware_backend,
            tweaks_backend,
            telemetry_backend,
            tracker: Mutex::new(HealthTrackerState::default()),
            ac_throttle_threshold_ghz,
        }
    }

    pub fn ac_throttle_threshold_ghz(&self) -> f64 {
        self.ac_throttle_threshold_ghz
    }

    pub fn record_cpu_sample(
        &self,
        is_on_ac: bool,
        active_mode: Option<PowerProfile>,
        cpu_load_pct: f64,
        current_ghz: f64,
        temp_c: Option<f64>,
    ) {
        let mut st = self
            .tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(t) = temp_c {
            if t > 15.0 && t < 115.0 {
                if st.peak_temp_c.is_none_or(|peak| t > peak) {
                    st.peak_temp_c = Some(t);
                }
                if cpu_load_pct < 18.0 {
                    st.idle_temp_sum += t;
                    st.idle_temp_count += 1;
                }
                if is_on_ac && active_mode != Some(PowerProfile::BatteryEco) && t >= 88.0 {
                    st.consecutive_hot_samples += 1;
                    if st.consecutive_hot_samples == 5 {
                        st.high_temp_stress_count += 1;
                        st.consecutive_hot_samples = 0;
                    }
                } else {
                    st.consecutive_hot_samples = 0;
                }
            }
        }

        if !is_on_ac || active_mode == Some(PowerProfile::BatteryEco) {
            st.consecutive_throttle_samples = 0;
            return;
        }

        if cpu_load_pct >= 55.0 && current_ghz > 0.2 && current_ghz < self.ac_throttle_threshold_ghz {
            st.consecutive_throttle_samples += 1;
            if st.consecutive_throttle_samples == 6 {
                st.context_throttle_count += 1;
                st.consecutive_throttle_samples = 0;
            }
        } else {
            st.consecutive_throttle_samples = 0;
        }
    }

    pub fn collect_report(&self, vendor_bridge_label: &str, vendor_connected: bool) -> Result<HealthReport> {
        let (context_throttle_count, high_temp_stress_count, idle_avg_temp_c, peak_temp_c) = {
            let st = self
                .tracker
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let idle_avg = if st.idle_temp_count > 0 {
                Some(st.idle_temp_sum / f64::from(st.idle_temp_count))
            } else {
                None
            };
            (
                st.context_throttle_count,
                st.high_temp_stress_count,
                idle_avg,
                st.peak_temp_c,
            )
        };

        let battery = self.hardware_backend.read_battery_health().ok().flatten();
        let storage = self
            .hardware_backend
            .read_storage_health()
            .unwrap_or_default();
        let throttle_events_7d = self
            .hardware_backend
            .count_throttle_events_7d()
            .unwrap_or(0);
        let acpi_temp_c = self
            .telemetry_backend
            .thermal_celsius()
            .ok()
            .flatten()
            .map(|c| (c * 10.0).round() / 10.0);
        let hygiene = self.hardware_backend.read_os_hygiene().unwrap_or_default();

        let diagtrack_state = self
            .tweaks_backend
            .get_service_state("DiagTrack")
            .map(|s| s.display_status)
            .unwrap_or_else(|_| "Unavailable".into());
        let sysmain_state = self
            .tweaks_backend
            .get_service_state("SysMain")
            .map(|s| s.display_status)
            .unwrap_or_else(|_| "Unavailable".into());
        let pt_off = self
            .tweaks_backend
            .read_reg_dword(
                RegHive::LocalMachine,
                r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
                "PowerThrottlingOff",
            )
            .ok()
            .flatten()
            .unwrap_or(0);
        let game_mode = self
            .tweaks_backend
            .read_reg_dword(
                RegHive::CurrentUser,
                r"Software\Microsoft\GameBar",
                "AutoGameModeEnabled",
            )
            .ok()
            .flatten()
            .unwrap_or(0);

        let service_audit = vec![
            ("DiagTrack (Windows Telemetry)".into(), diagtrack_state),
            ("SysMain (Superfetch)".into(), sysmain_state),
            (
                "Windows Power Throttling".into(),
                if pt_off == 1 {
                    "Disabled (Performance)".into()
                } else {
                    "Enabled (Default)".into()
                },
            ),
            (
                "Windows Game Mode".into(),
                if game_mode == 1 {
                    "Enabled".into()
                } else {
                    "Default".into()
                },
            ),
            (
                vendor_bridge_label.to_string(),
                if vendor_connected {
                    "Connected".into()
                } else {
                    "Not Found (Tier-1 Only)".into()
                },
            ),
        ];

        let mut report = HealthReport {
            score: 100,
            battery_id: battery
                .as_ref()
                .map(|b| b.battery_id.clone())
                .unwrap_or_else(|| "Tidak Terdeteksi".into()),
            design_capacity_mwh: battery.as_ref().map(|b| b.design_capacity_mwh).unwrap_or(0),
            full_charge_capacity_mwh: battery
                .as_ref()
                .map(|b| b.full_charge_capacity_mwh)
                .unwrap_or(0),
            cycle_count: battery.as_ref().map(|b| b.cycle_count).unwrap_or(0),
            battery_wear_pct: battery.as_ref().map(|b| b.wear_pct).unwrap_or(0.0),
            ssd_smart_supported: storage.smart_supported,
            ssd_temp_c: storage.temp_c,
            ssd_wear_pct: storage.wear_pct,
            ssd_power_on_hours: storage.power_on_hours,
            system_drive_free_gb: storage.system_drive_free_gb,
            system_drive_total_gb: storage.system_drive_total_gb,
            system_drive_free_pct: storage.system_drive_free_pct,
            throttle_events_7d,
            acpi_temp_c,
            idle_avg_temp_c,
            peak_temp_c,
            context_throttle_count,
            high_temp_stress_count,
            thermal_status_level: ThermalStatusLevel::Optimal,
            thermal_status_label: "OPTIMAL — Pendingin Sehat".into(),
            repaste_checklist: String::new(),
            uptime_days: hygiene.uptime_days,
            temp_junk_mb: hygiene.temp_junk_mb,
            reboot_required: hygiene.reboot_required,
            recommendations: Vec::new(),
            service_audit,
        };

        compute_score_and_advice(&mut report);
        Ok(report)
    }

    pub fn clean_temp_folders(&self) -> Result<f64> {
        self.hardware_backend.clean_temp_folders()
    }
}

pub fn compute_score_and_advice(r: &mut HealthReport) {
    let mut score: i32 = 100;

    if r.battery_wear_pct > 25.0 {
        score -= 12;
        r.recommendations.push(format!(
            "Wear baterai {:.1}% ({} siklus). Gunakan Charge Threshold 80% jika sering colok charger.",
            r.battery_wear_pct, r.cycle_count
        ));
    } else if r.battery_wear_pct > 15.0 {
        score -= 5;
        r.recommendations.push(format!(
            "Wear baterai {:.1}% ({} siklus). Kondisi baik; hindari membiarkan baterai habis < 10%.",
            r.battery_wear_pct, r.cycle_count
        ));
    }

    if r.system_drive_free_pct > 0.0 && r.system_drive_free_pct < 15.0 {
        score -= 18;
        r.recommendations.push(format!(
            "Ruang kosong SSD C: tersisa {:.1}% ({:.1} GB). Sisakan minimal 15% agar SSD awet & cepat.",
            r.system_drive_free_pct, r.system_drive_free_gb
        ));
    }

    if r.ssd_smart_supported && r.ssd_temp_c > 65 {
        score -= 12;
        r.recommendations.push(format!(
            "Suhu SSD tinggi ({}°C). Pastikan aliran udara bawah laptop tidak tertutup.",
            r.ssd_temp_c
        ));
    }

    let high_idle = r.idle_avg_temp_c.is_some_and(|t| t >= 65.0);
    let warm_idle = r.idle_avg_temp_c.is_some_and(|t| t >= 56.0);
    let severe_throttle =
        r.throttle_events_7d >= 10 || r.context_throttle_count >= 3 || r.high_temp_stress_count >= 2;
    let mild_throttle =
        r.throttle_events_7d >= 4 || r.context_throttle_count >= 1 || r.high_temp_stress_count >= 1;

    if high_idle || severe_throttle {
        score -= 20;
        r.thermal_status_level = ThermalStatusLevel::Repaste;
        r.thermal_status_label = "DISARANKAN BERSIH DEBU / REPASTA".into();
        r.repaste_checklist = "Langkah: 1) Bersihkan debu kipas & sirip heatsink, 2) Ganti thermal paste (disarankan PTM7950 / pasta non-konduktif), 3) Pastikan ventilasi bawah tidak tertutup.".into();
        let idle_txt = r
            .idle_avg_temp_c
            .map(|t| format!(", Suhu Idle={:.1}°C", t))
            .unwrap_or_default();
        r.recommendations.push(format!(
            "Indikasi termal berat: Event ID 37={}x (7 hari), AC Throttle={}x, Stress >=88°C={}x{}. {}",
            r.throttle_events_7d,
            r.context_throttle_count,
            r.high_temp_stress_count,
            idle_txt,
            r.repaste_checklist
        ));
    } else if warm_idle || mild_throttle {
        score -= 8;
        r.thermal_status_level = ThermalStatusLevel::Warm;
        r.thermal_status_label = "HANGAT — Cek Aliran Udara / Kipas".into();
        r.repaste_checklist =
            "Tips: Gunakan laptop di permukaan keras/datar, jangan tutup lubang hisap udara bawah."
                .into();
        let idle_txt = r
            .idle_avg_temp_c
            .map(|t| format!(", Suhu Idle={:.1}°C", t))
            .unwrap_or_default();
        r.recommendations.push(format!(
            "Pendingin mulai hangat (Event ID 37={}x{}). Pastikan ventilasi bawah lancar.",
            r.throttle_events_7d, idle_txt
        ));
    } else {
        r.thermal_status_level = ThermalStatusLevel::Optimal;
        r.thermal_status_label = "OPTIMAL — Pendingin Sehat".into();
    }

    if r.uptime_days >= 7.0 {
        score -= 8;
        r.recommendations.push(format!(
            "Uptime Windows {:.1} hari tanpa restart penuh. Disarankan Restart untuk menyegarkan kernel.",
            r.uptime_days
        ));
    }
    if r.temp_junk_mb >= 1024.0 {
        score -= 7;
        r.recommendations.push(format!(
            "File sementara (%TEMP%) menumpuk {:.0} MB. Gunakan tombol Bersihkan Sampah.",
            r.temp_junk_mb
        ));
    }
    if r.reboot_required {
        score -= 5;
        r.recommendations
            .push("Ada Windows Update menunggu Restart.".into());
    }

    if r.recommendations.is_empty() {
        r.recommendations.push(
            "Semua metrik kesehatan laptop dalam kondisi optimal. Pertahankan perawatan rutin!"
                .into(),
        );
    }

    r.score = score.clamp(0, 100) as u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{
        BatteryHealth, OsHygiene, PowerDrawSource, ProcessorPowerInfo, ServiceStartMode,
        ServiceState, StorageHealth, SystemPowerStatus, SystemTimes,
    };
    use std::path::Path;

    struct DummyHw;
    impl HardwareBackend for DummyHw {
        fn detect_hardware(&self) -> Result<HardwareProfile> {
            Ok(HardwareProfile::default())
        }
        fn read_battery_health(&self) -> Result<Option<BatteryHealth>> {
            Ok(Some(BatteryHealth {
                battery_id: "LNV-57Wh".into(),
                design_capacity_mwh: 57000,
                full_charge_capacity_mwh: 50000,
                cycle_count: 140,
                wear_pct: 12.3,
            }))
        }
        fn read_storage_health(&self) -> Result<StorageHealth> {
            Ok(StorageHealth {
                smart_supported: true,
                temp_c: 42,
                wear_pct: 5,
                power_on_hours: 1200,
                system_drive_free_gb: 120.0,
                system_drive_total_gb: 500.0,
                system_drive_free_pct: 24.0,
            })
        }
        fn count_throttle_events_7d(&self) -> Result<u32> {
            Ok(0)
        }
        fn read_os_hygiene(&self) -> Result<OsHygiene> {
            Ok(OsHygiene {
                uptime_days: 1.5,
                temp_junk_mb: 120.0,
                reboot_required: false,
            })
        }
        fn clean_temp_folders(&self) -> Result<f64> {
            Ok(12.5)
        }
    }

    struct DummyTweaks;
    impl TweaksBackend for DummyTweaks {
        fn get_service_state(&self, _: &str) -> Result<ServiceState> {
            Ok(ServiceState {
                exists: true,
                running: false,
                start_mode: Some(ServiceStartMode::Disabled),
                display_status: "Stopped".into(),
            })
        }
        fn set_service_startup(&self, _: &str, _: ServiceStartMode, _: bool) -> Result<()> {
            Ok(())
        }
        fn read_reg_dword(&self, _: RegHive, _: &str, _: &str) -> Result<Option<u32>> {
            Ok(Some(1))
        }
        fn write_reg_dword(&self, _: RegHive, _: &str, _: &str, _: u32) -> Result<()> {
            Ok(())
        }
        fn delete_reg_value(&self, _: RegHive, _: &str, _: &str) -> Result<()> {
            Ok(())
        }
        fn list_active_tcp_interfaces(&self) -> Result<Vec<String>> {
            Ok(vec![])
        }
        fn read_tcp_autotuning(&self) -> Result<Option<u32>> {
            Ok(Some(4))
        }
        fn write_tcp_autotuning(&self, _: u32) -> Result<()> {
            Ok(())
        }
        fn is_autostart_enabled(&self, _: &str) -> Result<bool> {
            Ok(false)
        }
        fn set_autostart(&self, _: &str, _: &Path, _: bool) -> Result<()> {
            Ok(())
        }
    }

    struct DummyTel;
    impl TelemetryBackend for DummyTel {
        fn system_power_status(&self) -> Result<SystemPowerStatus> {
            Ok(SystemPowerStatus::default())
        }
        fn system_times(&self) -> Result<SystemTimes> {
            Ok(SystemTimes::default())
        }
        fn processor_power_info(&self) -> Result<ProcessorPowerInfo> {
            Ok(ProcessorPowerInfo::default())
        }
        fn pdh_processor_perf_pct(&self) -> Result<Option<f64>> {
            Ok(None)
        }
        fn battery_power_draw_w(&self) -> Result<Option<(f64, PowerDrawSource)>> {
            Ok(None)
        }
        fn thermal_celsius(&self) -> Result<Option<f64>> {
            Ok(Some(48.2))
        }
    }

    #[test]
    fn adaptive_ac_throttle_threshold_avoids_false_positive_on_low_base_clock() {
        // Low-power 1.5 GHz base clock CPU -> threshold = 0.85 * 1.5 = 1.275 GHz (NOT hardcoded 1.85 GHz!)
        let hw = HardwareProfile {
            max_clock_mhz: 1500,
            ..Default::default()
        };
        let eng = HealthEngine::new(&hw, Arc::new(DummyHw), Arc::new(DummyTweaks), Arc::new(DummyTel));
        assert!((eng.ac_throttle_threshold_ghz() - 1.275).abs() < 0.001);

        // 1.50 GHz under load would have falsely triggered old <1.85 GHz bug; now it does NOT.
        for _ in 0..8 {
            eng.record_cpu_sample(true, Some(PowerProfile::BalancedDaily), 70.0, 1.50, Some(65.0));
        }
        let rep = eng.collect_report("RyzenAdj Bridge", false).unwrap();
        assert_eq!(rep.context_throttle_count, 0);
        assert_eq!(rep.score, 100);

        // Dropping to 1.10 GHz (< 1.275 GHz) for 6 samples triggers context throttle.
        for _ in 0..6 {
            eng.record_cpu_sample(true, Some(PowerProfile::BalancedDaily), 75.0, 1.10, Some(72.0));
        }
        let rep2 = eng.collect_report("RyzenAdj Bridge", false).unwrap();
        assert_eq!(rep2.context_throttle_count, 1);
        assert_eq!(rep2.thermal_status_level, ThermalStatusLevel::Warm);
    }
}
