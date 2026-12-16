use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch};
use tracing::{info, warn};

use crate::ai::{clamp_to_safe_bounds, AiPresetRecommendation, GeminiAdvisor};
use crate::battery_threshold::{BatteryThresholdService, BatteryThresholdStatus};
use crate::config::{atomic_write_json, load_or_migrate_settings, AppSettings, ConfigPaths};
use crate::error::{AppError, Result};
use crate::hardware::HardwareProfile;
use crate::health::{HealthEngine, HealthReport};
use crate::memory::{CleanTrigger, MemoryArea, MemoryCleanResult, MemoryService, TaskProgress};
use crate::ports::PlatformBundle;
use crate::power::{
    get_effective_preset_specs, CustomAcTuning, EffectivePreset, LivePowerState, PowerProfile,
    PowerService, PresetOverride,
};
use crate::screentime::{ScreenTimeEngine, ScreenTimeSummary, ScreenTimeTodayView};
use crate::security::{build_shared_http_client, validate_allowlisted_https_url, OfficialUrl};
use crate::telemetry::{TelemetryEngine, TelemetrySnapshot};
use crate::tweaks::{TweaksSelection, TweaksService};
use crate::updater::{UpdateCheckResult, UpdateChecker};
use crate::vendor::{
    apply_preset_to_vendor_if_available, apply_vendor_request, resolve_vendor_status,
    VendorAdapterStatus, VendorTuningRequest,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyReport {
    pub profile: PowerProfile,
    pub effective_preset: EffectivePreset,
    pub messages: Vec<String>,
    pub vendor_applied: bool,
}

/// Primary facade consumed by `atunner-app` (Iced GUI) and `atunner-cli`.
/// Matches `docs/02-architecture.md` §7.1.
pub struct AppService {
    platform: PlatformBundle,
    paths: ConfigPaths,
    exe_dir: PathBuf,
    user_profile: Option<PathBuf>,
    hardware: HardwareProfile,
    settings: RwLock<AppSettings>,
    power: PowerService,
    memory: MemoryService,
    telemetry: Arc<TelemetryEngine>,
    health: Arc<HealthEngine>,
    tweaks: TweaksService,
    battery_threshold: BatteryThresholdService,
    screentime: Arc<ScreenTimeEngine>,
    ai: GeminiAdvisor,
    updater: UpdateChecker,
}

impl AppService {
    pub fn initialize(platform: PlatformBundle) -> Result<Arc<Self>> {
        let paths = ConfigPaths::resolve_default()?;
        let user_profile = directories::UserDirs::new().map(|u| u.home_dir().to_path_buf());
        Self::initialize_with_paths(platform, paths, user_profile)
    }

    pub fn initialize_with_paths(
        platform: PlatformBundle,
        paths: ConfigPaths,
        user_profile: Option<PathBuf>,
    ) -> Result<Arc<Self>> {
        let exe_dir = platform
            .exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));

        let settings = load_or_migrate_settings(&paths, &exe_dir, platform.secrets.as_ref())?;
        let hardware = platform.hardware.detect_hardware().unwrap_or_default();
        let http = build_shared_http_client()?;

        let power = PowerService::new(platform.power.clone());
        let memory = MemoryService::new(platform.memory.clone());
        let telemetry = Arc::new(TelemetryEngine::new(
            platform.telemetry.clone(),
            platform.memory.clone(),
        ));
        let health = Arc::new(HealthEngine::new(
            &hardware,
            platform.hardware.clone(),
            platform.tweaks.clone(),
            platform.telemetry.clone(),
        ));
        let tweaks = TweaksService::new(
            platform.tweaks.clone(),
            platform.power.clone(),
            paths.snapshot_path.clone(),
            platform.exe_path.clone(),
        );
        let battery_threshold = BatteryThresholdService::new(platform.battery_threshold.clone());
        let screentime = Arc::new(ScreenTimeEngine::new(
            platform.activity.clone(),
            paths.screentime_path.clone(),
        ));

        Ok(Arc::new(Self {
            platform,
            paths,
            exe_dir,
            user_profile,
            hardware,
            settings: RwLock::new(settings),
            power,
            memory,
            telemetry,
            health,
            tweaks,
            battery_threshold,
            screentime,
            ai: GeminiAdvisor::new(http.clone()),
            updater: UpdateChecker::new(http),
        }))
    }

    pub fn paths(&self) -> &ConfigPaths {
        &self.paths
    }

    pub fn hardware(&self) -> &HardwareProfile {
        &self.hardware
    }

    pub fn settings(&self) -> AppSettings {
        self.settings
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut AppSettings)) -> Result<AppSettings> {
        let snapshot = {
            let mut guard = self.settings.write().unwrap_or_else(|p| p.into_inner());
            f(&mut guard);
            guard.sanitize();
            guard.clone()
        };
        atomic_write_json(&self.paths.settings_path, &snapshot)?;
        Ok(snapshot)
    }

    pub fn telemetry_rx(&self) -> watch::Receiver<TelemetrySnapshot> {
        self.telemetry.subscribe()
    }

    pub fn telemetry_latest(&self) -> TelemetrySnapshot {
        self.telemetry.latest()
    }

    pub fn sample_telemetry_once(&self, allow_heavy_sensors: bool) -> TelemetrySnapshot {
        let snap = self.telemetry.sample_once(allow_heavy_sensors);
        let active_profile = Some(PowerProfile::parse_loose(&self.settings().last_profile));
        self.health.record_cpu_sample(
            snap.is_on_ac,
            active_profile,
            snap.load_percent,
            snap.current_ghz(),
            snap.temp_celsius,
        );
        snap
    }

    /// Spawns the single-owner background telemetry & screen-time loops onto the Tokio runtime.
    pub fn spawn_background_loops(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let svc = Arc::clone(self);
        tokio::spawn(async move {
            // Prime first sample on blocking pool
            let prime_svc = Arc::clone(&svc);
            let _ = tokio::task::spawn_blocking(move || prime_svc.sample_telemetry_once(true)).await;
            let mut st_elapsed_ms: u64 = 0;
            loop {
                let cadence = svc.telemetry.current_cadence();
                tokio::time::sleep(cadence).await;
                let allow_heavy = cadence <= crate::telemetry::CADENCE_VISIBLE;

                st_elapsed_ms = st_elapsed_ms.saturating_add(cadence.as_millis() as u64);
                let delta_sec = if st_elapsed_ms >= 5_000 {
                    let d = (st_elapsed_ms / 1_000) as u32;
                    st_elapsed_ms %= 1_000;
                    Some(d)
                } else {
                    None
                };

                let loop_svc = Arc::clone(&svc);
                let _ = tokio::task::spawn_blocking(move || {
                    let snap = loop_svc.sample_telemetry_once(allow_heavy);
                    if let Some(secs) = delta_sec {
                        if loop_svc.settings().screen_time_enabled {
                            loop_svc.screentime.sample(secs, snap.is_on_ac);
                        }
                    }
                })
                .await;
            }
        })
    }

    async fn run_blocking<T, F>(self: &Arc<Self>, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Arc<Self>) -> Result<T> + Send + 'static,
    {
        let svc = Arc::clone(self);
        tokio::task::spawn_blocking(move || f(&svc))
            .await
            .map_err(|e| AppError::platform("tokio::spawn_blocking", e.to_string()))?
    }

    pub fn set_window_visible(&self, visible: bool) {
        self.telemetry.set_window_visible(visible);
    }

    pub fn effective_preset(&self, profile: PowerProfile) -> EffectivePreset {
        let cfg = self.settings();
        get_effective_preset_specs(&self.hardware, profile, &cfg)
    }

    pub async fn detect_live_power_state(self: &Arc<Self>, is_on_ac: bool) -> Result<LivePowerState> {
        self.run_blocking(move |s| s.power.detect_live_state(is_on_ac))
            .await
    }

    pub fn detect_live_power_state_sync(&self, is_on_ac: bool) -> Result<LivePowerState> {
        self.power.detect_live_state(is_on_ac)
    }

    pub async fn apply_power_profile(self: &Arc<Self>, profile: PowerProfile) -> Result<ApplyReport> {
        self.run_blocking(move |s| s.apply_power_profile_sync(profile))
            .await
    }

    pub fn apply_power_profile_sync(&self, profile: PowerProfile) -> Result<ApplyReport> {
        if let Err(e) = self.tweaks.ensure_initial_snapshot() {
            warn!(error = %e, "Failed to capture initial snapshot before power profile apply");
        }

        let cfg = self.settings();
        let effective = get_effective_preset_specs(&self.hardware, profile, &cfg);
        let custom_override = cfg.custom_presets.get(profile.key());

        let mut messages = self.power.apply_profile(profile, custom_override)?;

        let status = self.vendor_status();
        let mut vendor_applied = false;
        if let Some(res) = apply_preset_to_vendor_if_available(
            self.platform.tool_runner.as_ref(),
            &self.hardware,
            &cfg,
            &status,
            &effective,
        ) {
            match res {
                Ok(m) => {
                    vendor_applied = true;
                    messages.push(m);
                }
                Err(e) => {
                    warn!(error = %e, "Tier-2 vendor tuning failed during profile apply");
                    messages.push(format!("Tier-2 warning: {}", e));
                }
            }
        }

        let _ = self.update_settings(|s| {
            s.last_profile = profile.key().to_string();
            if profile != PowerProfile::BatteryEco {
                s.last_ac_profile = profile.key().to_string();
            }
            s.last_pl1_watts = effective.pl1_watts;
            s.last_pl2_watts = effective.pl2_watts;
            s.last_sst_min = effective.sst_min;
            s.last_sst_max = effective.sst_max;
            s.last_ts_epp = effective.ts_epp;
            s.ryzen_tctl_temp_c = effective.tctl_temp_c;
        });

        Ok(ApplyReport {
            profile,
            effective_preset: effective,
            messages,
            vendor_applied,
        })
    }

    pub async fn apply_custom_ac(self: &Arc<Self>, cfg: CustomAcTuning) -> Result<String> {
        self.run_blocking(move |s| {
            let _ = s.tweaks.ensure_initial_snapshot();
            s.power.apply_custom_ac(cfg)
        })
        .await
    }

    pub fn read_intel_dpst_enabled(&self) -> Result<Option<bool>> {
        self.power.read_intel_dpst_enabled()
    }

    pub async fn set_intel_dpst(self: &Arc<Self>, enable: bool) -> Result<String> {
        self.run_blocking(move |s| {
            let _ = s.tweaks.ensure_initial_snapshot();
            s.power.set_intel_dpst(enable)
        })
        .await
    }

    pub async fn clean_memory(
        self: &Arc<Self>,
        areas: MemoryArea,
        trigger: CleanTrigger,
        progress: mpsc::Sender<TaskProgress>,
    ) -> Result<MemoryCleanResult> {
        self.run_blocking(move |s| {
            let cfg = s.settings();
            s.memory.optimize(
                areas,
                trigger,
                cfg.safe_auto_clean_ssd_mode,
                &cfg.excluded_processes,
                Some(&progress),
            )
        })
        .await
    }

    pub fn clean_memory_sync(
        &self,
        areas: MemoryArea,
        trigger: CleanTrigger,
    ) -> Result<MemoryCleanResult> {
        let cfg = self.settings();
        self.memory.optimize(
            areas,
            trigger,
            cfg.safe_auto_clean_ssd_mode,
            &cfg.excluded_processes,
            None,
        )
    }

    pub fn vendor_status(&self) -> VendorAdapterStatus {
        let cfg = self.settings();
        resolve_vendor_status(
            &self.hardware,
            &cfg,
            &self.exe_dir,
            self.user_profile.as_deref(),
        )
    }

    pub async fn apply_vendor_tuning(self: &Arc<Self>, req: VendorTuningRequest) -> Result<String> {
        self.run_blocking(move |s| {
            let cfg = s.settings();
            let status = s.vendor_status();
            let msg = apply_vendor_request(
                s.platform.tool_runner.as_ref(),
                &s.hardware,
                &cfg,
                &status,
                req,
            )?;
            let _ = s.update_settings(|settings| match req {
                VendorTuningRequest::IntelThrottleStop {
                    pl1_watts,
                    pl2_watts,
                    sst_min,
                    sst_max,
                    epp_value,
                    sync_mmio,
                    clamp_pl,
                } => {
                    settings.last_pl1_watts = pl1_watts;
                    settings.last_pl2_watts = pl2_watts;
                    settings.last_sst_min = sst_min;
                    settings.last_sst_max = sst_max;
                    settings.last_ts_epp = epp_value;
                    settings.last_sync_mmio = sync_mmio;
                    settings.last_clamp_pl = clamp_pl;
                }
                VendorTuningRequest::AmdRyzenAdj {
                    stapm_watts,
                    fast_watts,
                    tctl_temp_c,
                    ..
                } => {
                    settings.last_pl1_watts = stapm_watts;
                    settings.last_pl2_watts = fast_watts;
                    settings.ryzen_tctl_temp_c = tctl_temp_c;
                }
            });
            Ok(msg)
        })
        .await
    }

    /// 15-second 3-stage thermal ceiling calibration using single-owner `TelemetryEngine`
    /// and Tier-2 vendor adapter (Intel ThrottleStop or AMD RyzenAdj).
    pub async fn run_thermal_calibration(
        self: &Arc<Self>,
        progress: mpsc::Sender<TaskProgress>,
    ) -> Result<u32> {
        use crate::vendor::VendorAdapterStatus;

        struct CalibrationGuard {
            service: Arc<AppService>,
            prev_cfg: AppSettings,
            prev_effective: EffectivePreset,
            status: VendorAdapterStatus,
            active_workers: Option<(Arc<AtomicBool>, Vec<std::thread::JoinHandle<()>>)>,
            vendor_mutated: bool,
        }

        impl CalibrationGuard {
            fn stop_workers(&mut self) {
                if let Some((stop, workers)) = self.active_workers.take() {
                    stop.store(true, Ordering::Relaxed);
                    for w in workers {
                        let _ = w.join();
                    }
                }
            }

            fn restore_prior_profile(&mut self) {
                if self.vendor_mutated && self.status.available {
                    self.vendor_mutated = false;
                    let _ = apply_preset_to_vendor_if_available(
                        self.service.platform.tool_runner.as_ref(),
                        &self.service.hardware,
                        &self.prev_cfg,
                        &self.status,
                        &self.prev_effective,
                    );
                }
            }
        }

        impl Drop for CalibrationGuard {
            fn drop(&mut self) {
                self.stop_workers();
                self.service.telemetry.set_high_priority_probe(false);
                self.restore_prior_profile();
            }
        }

        self.telemetry.set_high_priority_probe(true);
        let base_tdp = self.hardware.baseline_tdp_watts.max(12);
        let stages = [
            base_tdp,
            (f64::from(base_tdp) * 1.35).round() as u32,
            (f64::from(base_tdp) * 1.65).round() as u32,
        ];
        let mut best_stable = base_tdp;
        let base_clock_ghz = self.hardware.base_clock_ghz();
        let status = self.vendor_status();
        let cfg = self.settings();
        let prev_profile = PowerProfile::parse_loose(&cfg.last_profile);
        let prev_effective = get_effective_preset_specs(&self.hardware, prev_profile, &cfg);

        let mut guard = CalibrationGuard {
            service: Arc::clone(self),
            prev_cfg: cfg.clone(),
            prev_effective,
            status: status.clone(),
            active_workers: None,
            vendor_mutated: false,
        };

        for (idx, &watts) in stages.iter().enumerate() {
            let pct = (15 + idx * 28) as u8;
            let _ = progress.try_send(TaskProgress::new(
                pct,
                format!(
                    "Menguji stabilitas clock pada beban {}W (Tahap {}/3)...",
                    watts,
                    idx + 1
                ),
            ));

            if status.available {
                guard.vendor_mutated = true;
                let test_preset = EffectivePreset {
                    profile: PowerProfile::PerformanceGaming,
                    pl1_watts: watts,
                    pl2_watts: (f64::from(watts) * 1.4).round() as u32,
                    sst_min: 1,
                    sst_max: self.hardware.max_turbo_multiplier,
                    ts_epp: 0,
                    win_epp: 0,
                    tctl_temp_c: cfg.ryzen_tctl_temp_c,
                    is_custom_override: false,
                };
                let svc_c = Arc::clone(self);
                let cfg_c = cfg.clone();
                let status_c = status.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    apply_preset_to_vendor_if_available(
                        svc_c.platform.tool_runner.as_ref(),
                        &svc_c.hardware,
                        &cfg_c,
                        &status_c,
                        &test_preset,
                    )
                })
                .await;
            }

            let stop = Arc::new(AtomicBool::new(false));
            let worker_count = (self.hardware.logical_processors / 2).clamp(2, 8);
            let mut workers = Vec::new();
            for _ in 0..worker_count {
                let stop_flag = Arc::clone(&stop);
                workers.push(std::thread::spawn(move || {
                    let mut x = 1.0001_f64;
                    while !stop_flag.load(Ordering::Relaxed) {
                        x = (x * 1.00001 + 1.0).sqrt();
                        if x > 1e9 {
                            x = 1.0001;
                        }
                    }
                    std::hint::black_box(x);
                }));
            }
            guard.active_workers = Some((stop, workers));

            let mut throttle_drops = 0u32;
            for _ in 0..4 {
                tokio::time::sleep(Duration::from_millis(950)).await;
                let svc_c = Arc::clone(self);
                if let Ok(sample) =
                    tokio::task::spawn_blocking(move || svc_c.telemetry.sample_once(true)).await
                {
                    if sample.load_percent >= 45.0 && sample.current_ghz() < base_clock_ghz * 0.90 {
                        throttle_drops += 1;
                    }
                }
            }

            guard.stop_workers();

            if throttle_drops <= 1 {
                best_stable = watts;
            } else {
                break;
            }
        }

        self.telemetry.set_high_priority_probe(false);
        if guard.vendor_mutated && guard.status.available {
            guard.vendor_mutated = false;
            let svc_c = Arc::clone(self);
            let prev_cfg_c = guard.prev_cfg.clone();
            let status_c = guard.status.clone();
            let prev_eff_c = guard.prev_effective.clone();
            let _ = tokio::task::spawn_blocking(move || {
                apply_preset_to_vendor_if_available(
                    svc_c.platform.tool_runner.as_ref(),
                    &svc_c.hardware,
                    &prev_cfg_c,
                    &status_c,
                    &prev_eff_c,
                )
            })
            .await;
        }
        self.update_settings(|s| {
            s.thermal_ceiling_watts = best_stable;
        })?;
        let _ = progress.try_send(TaskProgress::new(
            100,
            format!("Kalibrasi selesai — ThermalCeiling optimal: {}W!", best_stable),
        ));
        info!(thermal_ceiling_watts = best_stable, "Thermal calibration completed");
        Ok(best_stable)
    }

    pub async fn apply_tweaks(self: &Arc<Self>, cfg: TweaksSelection) -> Result<Vec<String>> {
        self.run_blocking(move |s| s.tweaks.apply_tweaks(cfg)).await
    }

    pub async fn restore_defaults(self: &Arc<Self>) -> Result<Vec<String>> {
        self.run_blocking(|s| s.tweaks.restore_defaults()).await
    }

    pub async fn query_autostart(self: &Arc<Self>) -> Result<bool> {
        self.run_blocking(|s| s.tweaks.query_autostart()).await
    }

    pub async fn set_autostart(self: &Arc<Self>, enable: bool) -> Result<String> {
        self.run_blocking(move |s| s.tweaks.set_autostart(enable))
            .await
    }

    pub async fn collect_health_report(self: &Arc<Self>) -> Result<HealthReport> {
        self.run_blocking(|s| {
            let vendor = s.vendor_status();
            s.health
                .collect_report(&vendor.display_name, vendor.available)
        })
        .await
    }

    pub async fn clean_temp_folders(self: &Arc<Self>) -> Result<f64> {
        self.run_blocking(|s| s.health.clean_temp_folders()).await
    }

    pub async fn detect_battery_threshold(self: &Arc<Self>) -> Result<BatteryThresholdStatus> {
        self.run_blocking(|s| s.battery_threshold.detect(&s.hardware))
            .await
    }

    pub async fn apply_battery_threshold(
        self: &Arc<Self>,
        enable: bool,
        start: u8,
        stop: u8,
    ) -> Result<String> {
        self.run_blocking(move |s| {
            let msg = s.battery_threshold.apply(enable, start, stop)?;
            let _ = s.update_settings(|settings| {
                settings.battery_care_start_pct = start;
                settings.battery_care_stop_pct = stop;
            });
            Ok(msg)
        })
        .await
    }

    pub fn screen_time_today(&self) -> ScreenTimeTodayView {
        self.screentime.today_view(8)
    }

    pub fn screen_time_7d_summary(&self) -> ScreenTimeSummary {
        self.screentime.summary_7d()
    }

    pub fn reset_screen_time_today(&self) -> Result<()> {
        self.screentime.reset_today()
    }

    pub fn save_gemini_api_key(&self, plain_key: &str) -> Result<()> {
        let trimmed = plain_key.trim();
        let encrypted = if trimmed.is_empty() {
            String::new()
        } else {
            self.platform.secrets.encrypt(trimmed)?
        };
        self.update_settings(|s| {
            s.encrypted_gemini_api_key = encrypted;
        })?;
        Ok(())
    }

    pub fn has_gemini_api_key(&self) -> bool {
        !self.settings().encrypted_gemini_api_key.trim().is_empty()
    }

    pub async fn request_ai_recommendation(&self) -> Result<AiPresetRecommendation> {
        let cfg = self.settings();
        if cfg.encrypted_gemini_api_key.trim().is_empty() {
            return Err(AppError::Ai(
                "API key Gemini belum diisi. Masukkan API key Anda terlebih dahulu (BYOK).".into(),
            ));
        }
        let plain_key = self
            .platform
            .secrets
            .decrypt(&cfg.encrypted_gemini_api_key)?;
        let st = self.screentime.summary_7d();
        let snap = self.telemetry.latest();
        let ram_pct = if snap.memory.total_bytes > 0 {
            snap.memory.load_percent
        } else {
            self.memory
                .snapshot()
                .map(|m| m.load_percent)
                .unwrap_or(50)
        };
        self.ai
            .request_recommendation(
                &plain_key,
                &self.hardware,
                &st.text,
                &st.dominant_category,
                ram_pct,
                snap.is_on_ac,
            )
            .await
    }

    /// Fixes Bug #6: Clamps AI recommendation, writes `PL1`/`PL2`/`EPP` to active preset override,
    /// updates `auto_clean_threshold_percent`, and applies BOTH Tier-1 Windows power plan and
    /// Tier-2 vendor adapter (Intel ThrottleStop or AMD RyzenAdj)!
    pub async fn apply_ai_recommendation(
        self: &Arc<Self>,
        rec: &AiPresetRecommendation,
    ) -> Result<ApplyReport> {
        let mut clamped = rec.clone();
        clamp_to_safe_bounds(&self.hardware, &mut clamped);
        let profile = clamped.parsed_profile();
        let win_epp = ((f64::from(clamped.suggested_epp) / 255.0) * 100.0).round() as u32;
        let current = self.effective_preset(profile);

        let override_spec = PresetOverride {
            pl1_watts: clamped.suggested_pl1_watts,
            pl2_watts: clamped.suggested_pl2_watts,
            sst_min: current.sst_min,
            sst_max: current.sst_max,
            ts_epp: clamped.suggested_epp,
            win_epp: win_epp.min(100),
            tctl_temp_c: current.tctl_temp_c,
        }
        .clamped();

        self.update_settings(|s| {
            s.auto_clean_threshold_percent = clamped.ram_auto_clean_threshold_pct;
            s.custom_presets
                .insert(profile.key().to_string(), override_spec.clone());
        })?;

        let mut report = self.apply_power_profile(profile).await?;
        report.messages.push(format!(
            "Saran AI diterapkan penuh: Mode={}, PL1={}W, PL2={}W, EPP={} (WinEPP {}), RAM Threshold={}%.",
            profile.key(),
            override_spec.pl1_watts,
            override_spec.pl2_watts,
            override_spec.ts_epp,
            override_spec.win_epp,
            clamped.ram_auto_clean_threshold_pct
        ));
        Ok(report)
    }

    pub async fn check_updates(&self) -> Result<UpdateCheckResult> {
        let mut cfg = self.settings();
        let prev_ts = cfg.last_update_check_utc.clone();
        let res = self.updater.check(&mut cfg).await?;
        if cfg.last_update_check_utc != prev_ts {
            let new_ts = cfg.last_update_check_utc;
            let _ = self.update_settings(|s| {
                s.last_update_check_utc = new_ts;
            });
        }
        Ok(res)
    }

    pub fn run_safe_auto_setup(&self) -> Result<ApplyReport> {
        self.update_settings(|s| {
            s.auto_clean_enabled = true;
            s.auto_clean_interval_minutes = 5;
            s.auto_clean_threshold_percent = 75;
            s.safe_auto_clean_ssd_mode = true;
            s.notify_on_auto_clean = true;
            s.notify_on_manual_clean = true;
            s.use_modern_toast = true;
            s.use_tray_balloon = false;
            s.auto_switch_on_battery = true;
            s.battery_care_alert_enabled = true;
            s.battery_care_start_pct = 25;
            s.battery_care_stop_pct = 80;
            s.screen_time_enabled = true;
        })?;
        let mut report = self.apply_power_profile_sync(PowerProfile::BalancedDaily)?;
        report.messages.push(
            "Auto-Setup Aman selesai: Mode Harian Seimbang + Auto-Clean RAM aman SSD (75%) + Battery Care 25%–80% + Screen Time lokal diaktifkan.".into(),
        );
        Ok(report)
    }

    pub fn open_official_url(&self, target: OfficialUrl) -> Result<()> {
        let url = validate_allowlisted_https_url(target.as_str())?;
        self.platform
            .notification
            .open_allowlisted_url(url.as_str())
    }

    pub fn open_allowlisted_url(&self, raw: &str) -> Result<()> {
        let url = validate_allowlisted_https_url(raw)?;
        self.platform
            .notification
            .open_allowlisted_url(url.as_str())
    }

    pub fn is_user_in_fullscreen(&self) -> bool {
        self.platform.notification.is_user_in_fullscreen()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::classify_chip;
    use crate::memory::MemorySnapshot;
    use crate::ports::*;
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::sync::Mutex;

    struct FullMock {
        power_writes: Mutex<HashMap<(String, String, bool), u32>>,
        tool_runs: Mutex<Vec<ToolExecSpec>>,
    }

    impl FullMock {
        fn new() -> Self {
            Self {
                power_writes: Mutex::new(HashMap::new()),
                tool_runs: Mutex::new(Vec::new()),
            }
        }
    }

    impl PowerBackend for FullMock {
        fn get_active_scheme(&self) -> Result<ActivePowerScheme> {
            Ok(ActivePowerScheme {
                guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                friendly_name: "Balanced".into(),
            })
        }
        fn read_value(&self, _: &str, sub: &str, set: &str, ac: bool) -> Result<u32> {
            Ok(*self
                .power_writes
                .lock()
                .unwrap()
                .get(&(sub.into(), set.into(), ac))
                .unwrap_or(&0))
        }
        fn write_value(&self, _: &str, sub: &str, set: &str, ac: bool, v: u32) -> Result<()> {
            self.power_writes
                .lock()
                .unwrap()
                .insert((sub.into(), set.into(), ac), v);
            Ok(())
        }
        fn set_active_scheme(&self, _: &str) -> Result<()> {
            Ok(())
        }
        fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>> {
            Ok(vec![])
        }
        fn write_intel_dpst(&self, _: bool) -> Result<Vec<DpstAdapterState>> {
            Ok(vec![])
        }
        fn write_intel_dpst_raw(&self, _: &str, _: u32) -> Result<()> {
            Ok(())
        }
    }

    impl MemoryBackend for FullMock {
        fn snapshot(&self) -> Result<MemorySnapshot> {
            Ok(MemorySnapshot {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: 8 * 1024 * 1024 * 1024,
                used_bytes: 8 * 1024 * 1024 * 1024,
                load_percent: 50,
                total_page_file_bytes: 0,
                available_page_file_bytes: 0,
            })
        }
        fn enable_privileges(&self) -> PrivilegeReport {
            PrivilegeReport::default()
        }
        fn trim_working_sets(&self, _: &HashSet<String>) -> Result<usize> {
            Ok(10)
        }
        fn run_memory_list_cmd(&self, _: MemoryListCommand) -> Result<()> {
            Ok(())
        }
        fn combine_physical_memory(&self) -> Result<u64> {
            Ok(0)
        }
        fn flush_system_file_cache(&self) -> Result<()> {
            Ok(())
        }
        fn flush_fixed_volumes(&self) -> Result<usize> {
            Ok(1)
        }
        fn reconcile_registry_cache(&self) -> Result<()> {
            Ok(())
        }
    }

    impl TelemetryBackend for FullMock {
        fn system_power_status(&self) -> Result<SystemPowerStatus> {
            Ok(SystemPowerStatus {
                is_on_ac: true,
                battery_percent: 85,
                has_battery: true,
            })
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
            Ok(Some(50.0))
        }
    }

    impl HardwareBackend for FullMock {
        fn detect_hardware(&self) -> Result<HardwareProfile> {
            let mut hw = HardwareProfile {
                cpu_name: "AMD Ryzen 7 6800HS".into(),
                ..Default::default()
            };
            classify_chip(&mut hw);
            Ok(hw)
        }
        fn read_battery_health(&self) -> Result<Option<BatteryHealth>> {
            Ok(None)
        }
        fn read_storage_health(&self) -> Result<StorageHealth> {
            Ok(StorageHealth::default())
        }
        fn count_throttle_events_7d(&self) -> Result<u32> {
            Ok(0)
        }
        fn read_os_hygiene(&self) -> Result<OsHygiene> {
            Ok(OsHygiene::default())
        }
        fn clean_temp_folders(&self) -> Result<f64> {
            Ok(0.0)
        }
    }

    impl TweaksBackend for FullMock {
        fn get_service_state(&self, _: &str) -> Result<ServiceState> {
            Ok(ServiceState {
                exists: true,
                running: true,
                start_mode: Some(ServiceStartMode::Auto),
                display_status: "Running".into(),
            })
        }
        fn set_service_startup(&self, _: &str, _: ServiceStartMode, _: bool) -> Result<()> {
            Ok(())
        }
        fn read_reg_dword(&self, _: RegHive, _: &str, _: &str) -> Result<Option<u32>> {
            Ok(None)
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

    impl BatteryThresholdBackend for FullMock {
        fn detect(&self, _: &HardwareProfile) -> Result<BatteryThresholdStatus> {
            Ok(BatteryThresholdStatus::default())
        }
        fn apply(&self, _: bool, _: u8, _: u8) -> Result<String> {
            Ok("ok".into())
        }
    }

    impl ActivityBackend for FullMock {
        fn foreground_process_name(&self) -> Option<String> {
            Some("Code".into())
        }
        fn idle_seconds(&self) -> u32 {
            0
        }
    }

    impl SecretStore for FullMock {
        fn encrypt(&self, p: &str) -> Result<String> {
            Ok(format!("enc:{}", p))
        }
        fn decrypt(&self, c: &str) -> Result<String> {
            Ok(c.trim_start_matches("enc:").to_string())
        }
    }

    impl ExternalToolRunner for FullMock {
        fn run(&self, spec: ToolExecSpec) -> Result<ToolExecOutput> {
            self.tool_runs.lock().unwrap().push(spec);
            Ok(ToolExecOutput {
                exit_code: 0,
                stdout: "Sucessfully set".into(),
                stderr: String::new(),
                stdout_truncated: false,
                stderr_truncated: false,
            })
        }
        fn graceful_stop_by_name(&self, _: &str, _: u64) -> Result<usize> {
            Ok(0)
        }
        fn launch_detached(&self, _: &Path, _: &Path) -> Result<()> {
            Ok(())
        }
    }

    impl NotificationEnv for FullMock {
        fn is_user_in_fullscreen(&self) -> bool {
            false
        }
        fn open_allowlisted_url(&self, _: &str) -> Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn apply_ai_recommendation_applies_pl1_pl2_epp_ram_and_ryzenadj() {
        let dir = std::env::temp_dir().join(format!("atunner_svc_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fake_ryzenadj = dir.join("ryzenadj.exe");
        fs::write(&fake_ryzenadj, b"MZ").unwrap();

        let mock = Arc::new(FullMock::new());
        let bundle = PlatformBundle {
            power: mock.clone(),
            memory: mock.clone(),
            telemetry: mock.clone(),
            hardware: mock.clone(),
            tweaks: mock.clone(),
            battery_threshold: mock.clone(),
            activity: mock.clone(),
            secrets: mock.clone(),
            tool_runner: mock.clone(),
            notification: mock.clone(),
            exe_path: dir.join("ATunnerCode.exe"),
        };

        let paths = ConfigPaths::from_dirs(dir.join("appdata"), dir.join("logs"));
        let svc = AppService::initialize_with_paths(bundle, paths, None).unwrap();
        svc.update_settings(|s| {
            s.ryzenadj_path = fake_ryzenadj.to_string_lossy().to_string();
        })
        .unwrap();

        let rec = AiPresetRecommendation {
            recommended_mode: "PerformanceGaming".into(),
            suggested_pl1_watts: 42,
            suggested_pl2_watts: 65,
            suggested_epp: 51, // ~20% WinEPP
            ram_auto_clean_threshold_pct: 80,
            reasoning_id: "Cocok untuk beban berat".into(),
            safety_notes: vec![],
        };

        let rep = svc.apply_ai_recommendation(&rec).await.unwrap();
        assert_eq!(rep.profile, PowerProfile::PerformanceGaming);
        assert!(rep.vendor_applied);
        assert_eq!(rep.effective_preset.pl1_watts, 42);
        assert_eq!(rep.effective_preset.pl2_watts, 65);
        assert_eq!(rep.effective_preset.ts_epp, 51);
        assert_eq!(rep.effective_preset.win_epp, 20);

        // Verify persisted settings + custom preset override + Tier-1 EPP + Tier-2 RyzenAdj argv
        let cfg = svc.settings();
        assert_eq!(cfg.auto_clean_threshold_percent, 80);
        assert_eq!(cfg.custom_presets["PerformanceGaming"].pl1_watts, 42);
        assert_eq!(
            mock.power_writes.lock().unwrap()[&(
                crate::power::SUB_PROCESSOR.into(),
                crate::power::PERF_EPP.into(),
                true
            )],
            20
        );

        let runs = mock.tool_runs.lock().unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].args,
            vec![
                "--stapm-limit",
                "42000",
                "--fast-limit",
                "65000",
                "--slow-limit",
                "53000",
                "--tctl-temp",
                "90"
            ]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn thermal_calibration_restores_prior_profile_and_cleans_up_on_drop() {
        let dir = std::env::temp_dir().join(format!("atunner_calib_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fake_ryzenadj = dir.join("ryzenadj.exe");
        fs::write(&fake_ryzenadj, b"MZ").unwrap();

        let mock = Arc::new(FullMock::new());
        let bundle = PlatformBundle {
            power: mock.clone(),
            memory: mock.clone(),
            telemetry: mock.clone(),
            hardware: mock.clone(),
            tweaks: mock.clone(),
            battery_threshold: mock.clone(),
            activity: mock.clone(),
            secrets: mock.clone(),
            tool_runner: mock.clone(),
            notification: mock.clone(),
            exe_path: dir.join("ATunnerCode.exe"),
        };

        let paths = ConfigPaths::from_dirs(dir.join("appdata"), dir.join("logs"));
        let svc = AppService::initialize_with_paths(bundle, paths, None).unwrap();
        svc.update_settings(|s| {
            s.ryzenadj_path = fake_ryzenadj.to_string_lossy().to_string();
            s.last_profile = "BatteryEco".into();
        })
        .unwrap();

        let prev_expected = svc.effective_preset(PowerProfile::BatteryEco);
        let (tx, _rx) = mpsc::channel(8);

        // Cancel calibration mid-flight to verify RAII Drop guard cleanup & profile restore
        let fut = svc.run_thermal_calibration(tx);
        tokio::select! {
            _ = fut => panic!("calibration should not finish in 150ms"),
            _ = tokio::time::sleep(Duration::from_millis(150)) => {}
        }

        assert_eq!(svc.telemetry.current_cadence(), crate::telemetry::CADENCE_VISIBLE);
        let runs = mock.tool_runs.lock().unwrap();
        assert!(
            runs.len() >= 2,
            "expected stress push followed by prior-profile restore, got {:?}",
            runs.len()
        );
        let last = runs.last().unwrap();
        assert_eq!(
            last.args,
            vec![
                "--stapm-limit",
                &(prev_expected.pl1_watts * 1000).to_string(),
                "--fast-limit",
                &(prev_expected.pl2_watts * 1000).to_string(),
                "--slow-limit",
                &(((f64::from(prev_expected.pl1_watts) + f64::from(prev_expected.pl2_watts)) * 0.5).round() as u32 * 1000).to_string(),
                "--tctl-temp",
                &prev_expected.tctl_temp_c.to_string(),
            ]
        );
        drop(runs);

        let _ = fs::remove_dir_all(&dir);
    }
}
