use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

static ATOMIC_NONCE: AtomicU64 = AtomicU64::new(0);

use crate::error::{AppError, Result};
use crate::memory::MemoryArea;
use crate::ports::SecretStore;
use crate::power::PresetOverride;
use crate::screentime::{DailyScreenTime, ScreenTimeStore};

pub const SETTINGS_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone)]
pub struct ConfigPaths {
    pub config_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub settings_path: PathBuf,
    pub screentime_path: PathBuf,
    pub snapshot_path: PathBuf,
}

impl ConfigPaths {
    pub fn resolve_default() -> Result<Self> {
        let base = BaseDirs::new()
            .ok_or_else(|| AppError::Config("Unable to resolve user BaseDirs".into()))?;
        let config_dir = base.config_dir().join("ATunnerCode");
        let logs_dir = base.data_local_dir().join("ATunnerCode").join("logs");
        Ok(Self::from_dirs(config_dir, logs_dir))
    }

    pub fn from_dirs(config_dir: PathBuf, logs_dir: PathBuf) -> Self {
        let settings_path = config_dir.join("settings.json");
        let screentime_path = config_dir.join("screentime.json");
        let snapshot_path = config_dir.join("snapshot.json");
        Self {
            config_dir,
            logs_dir,
            settings_path,
            screentime_path,
            snapshot_path,
        }
    }
}

pub fn default_excluded_processes() -> Vec<String> {
    [
        "Idle",
        "System",
        "Registry",
        "smss",
        "csrss",
        "wininit",
        "services",
        "lsass",
        "svchost",
        "Memory Compression",
        "dwm",
        "ATunnerCode",
        "T480sTuner",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub version: u32,
    pub auto_clean_enabled: bool,
    pub auto_clean_interval_minutes: u32,
    pub auto_clean_threshold_percent: u32,
    pub safe_auto_clean_ssd_mode: bool,
    pub notify_on_auto_clean: bool,
    pub notify_on_manual_clean: bool,
    pub use_modern_toast: bool,
    pub use_tray_balloon: bool,
    pub selected_memory_areas: u32,
    pub excluded_processes: Vec<String>,
    pub throttlestop_path: String,
    pub auto_apply_throttlestop_on_startup: bool,
    pub ryzenadj_path: String,
    pub auto_apply_ryzenadj_on_startup: bool,
    pub ryzen_tctl_temp_c: u32,
    pub last_profile: String,
    pub last_ac_profile: String,
    pub auto_switch_on_battery: bool,
    pub last_pl1_watts: u32,
    pub last_pl2_watts: u32,
    pub last_sst_min: u32,
    pub last_sst_max: u32,
    pub last_ts_epp: u32,
    pub last_sync_mmio: bool,
    pub last_clamp_pl: bool,
    pub thermal_ceiling_watts: u32,
    pub battery_care_alert_enabled: bool,
    pub battery_care_start_pct: u8,
    pub battery_care_stop_pct: u8,
    pub screen_time_enabled: bool,
    pub encrypted_gemini_api_key: String,
    pub check_updates_on_startup: bool,
    pub last_update_check_utc: String,
    pub has_completed_tour: bool,
    pub minimize_to_tray: bool,
    pub custom_presets: HashMap<String, PresetOverride>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_SCHEMA_VERSION,
            auto_clean_enabled: true,
            auto_clean_interval_minutes: 5,
            auto_clean_threshold_percent: 75,
            safe_auto_clean_ssd_mode: true,
            notify_on_auto_clean: true,
            notify_on_manual_clean: true,
            use_modern_toast: true,
            use_tray_balloon: false,
            selected_memory_areas: MemoryArea::DEFAULT_MASK,
            excluded_processes: default_excluded_processes(),
            throttlestop_path: String::new(),
            auto_apply_throttlestop_on_startup: true,
            ryzenadj_path: String::new(),
            auto_apply_ryzenadj_on_startup: true,
            ryzen_tctl_temp_c: 85,
            last_profile: "BalancedDaily".into(),
            last_ac_profile: "BalancedDaily".into(),
            auto_switch_on_battery: true,
            last_pl1_watts: 25,
            last_pl2_watts: 44,
            last_sst_min: 1,
            last_sst_max: 42,
            last_ts_epp: 90,
            last_sync_mmio: true,
            last_clamp_pl: false,
            thermal_ceiling_watts: 0,
            battery_care_alert_enabled: false,
            battery_care_start_pct: 25,
            battery_care_stop_pct: 80,
            screen_time_enabled: true,
            encrypted_gemini_api_key: String::new(),
            check_updates_on_startup: true,
            last_update_check_utc: String::new(),
            has_completed_tour: false,
            minimize_to_tray: true,
            custom_presets: HashMap::new(),
        }
    }
}

impl AppSettings {
    pub fn sanitize(&mut self) {
        self.version = SETTINGS_SCHEMA_VERSION;
        self.auto_clean_interval_minutes = self.auto_clean_interval_minutes.clamp(1, 240);
        self.auto_clean_threshold_percent = self.auto_clean_threshold_percent.clamp(40, 95);
        self.ryzen_tctl_temp_c = self.ryzen_tctl_temp_c.clamp(70, 98);
        self.last_pl1_watts = self.last_pl1_watts.clamp(10, 120);
        self.last_pl2_watts = self.last_pl2_watts.clamp(self.last_pl1_watts, 160);
        self.last_sst_min = self.last_sst_min.clamp(1, 60);
        self.last_sst_max = self.last_sst_max.clamp(self.last_sst_min, 60);
        self.last_ts_epp = self.last_ts_epp.min(255);
        let (start, stop) =
            crate::battery_threshold::clamp_thresholds(self.battery_care_start_pct, self.battery_care_stop_pct);
        self.battery_care_start_pct = start;
        self.battery_care_stop_pct = stop;
        if self.excluded_processes.is_empty() {
            self.excluded_processes = default_excluded_processes();
        }
        for ov in self.custom_presets.values_mut() {
            *ov = ov.clamped();
        }
    }
}

/// Quarantines a corrupt JSON file to `<filename>.corrupt.<unix_ts>.<nonce>` for diagnostics.
pub fn quarantine_corrupt_file(path: &Path) {
    if !path.exists() {
        return;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let nonce = ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.json");
    let quarantine = path.with_file_name(format!("{}.corrupt.{}.{}", file_name, ts, nonce));
    match fs::rename(path, &quarantine) {
        Ok(()) => warn!(
            src = %path.display(),
            dst = %quarantine.display(),
            "Quarantined corrupt JSON file"
        ),
        Err(e) => warn!(
            src = %path.display(),
            error = %e,
            "Failed to quarantine corrupt JSON file"
        ),
    }
}

/// Writes UTF-8 JSON atomically (`<path>.tmp.<pid>.<nanos>.<nonce>` -> `sync_all` -> atomic replace/rename).
pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let payload = serde_json::to_vec_pretty(value)?;
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let nonce = ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("state.json");
    let tmp_path = path.with_file_name(format!("{}.tmp.{}.{}.{}", file_name, pid, nanos, nonce));

    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(&payload)?;
        f.sync_all()?;
    }

    replace_file_atomic(&tmp_path, path)?;
    Ok(())
}

fn replace_file_atomic(tmp_path: &Path, target_path: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        // std::fs::rename on Windows fails if target already exists; use a unique backup
        // swap fallback when rename cannot overwrite directly.
        if let Err(first_err) = fs::rename(tmp_path, target_path) {
            if target_path.exists() {
                let pid = std::process::id();
                let nonce = ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed);
                let file_name = target_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("state.json");
                let backup =
                    target_path.with_file_name(format!("{}.prev.{}.{}", file_name, pid, nonce));
                let _ = fs::remove_file(&backup);
                fs::rename(target_path, &backup)?;
                if let Err(e) = fs::rename(tmp_path, target_path) {
                    let _ = fs::rename(&backup, target_path);
                    let _ = fs::remove_file(tmp_path);
                    return Err(AppError::Io(e));
                }
                let _ = fs::remove_file(&backup);
            } else {
                let _ = fs::remove_file(tmp_path);
                return Err(AppError::Io(first_err));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        if let Err(e) = fs::rename(tmp_path, target_path) {
            let _ = fs::remove_file(tmp_path);
            return Err(AppError::Io(e));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct LegacyPresetOverride {
    pl1_watts: u32,
    pl2_watts: u32,
    sst_min: u32,
    sst_max: u32,
    ts_epp: u32,
    win_epp: u32,
}

impl Default for LegacyPresetOverride {
    fn default() -> Self {
        Self {
            pl1_watts: 25,
            pl2_watts: 44,
            sst_min: 1,
            sst_max: 42,
            ts_epp: 90,
            win_epp: 35,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct LegacyAppSettings {
    auto_clean_enabled: bool,
    auto_clean_interval_minutes: u32,
    auto_clean_threshold_percent: u32,
    safe_auto_clean_ssd_mode: bool,
    notify_on_auto_clean: bool,
    notify_on_manual_clean: bool,
    use_modern_toast: bool,
    use_tray_balloon: bool,
    selected_memory_areas: u32,
    excluded_processes_csv: String,
    throttle_stop_path: String,
    auto_apply_throttle_stop_on_startup: bool,
    last_profile: String,
    last_ac_profile: String,
    auto_switch_on_battery: bool,
    last_pl1_watts: u32,
    last_pl2_watts: u32,
    last_sst_min: u32,
    last_sst_max: u32,
    last_ts_epp: u32,
    last_sync_mmio: bool,
    last_clamp_pl: bool,
    thermal_ceiling_watts: u32,
    battery_care_alert_enabled: bool,
    battery_care_start_pct: u8,
    battery_care_stop_pct: u8,
    screen_time_enabled: bool,
    encrypted_gemini_api_key: String,
    check_updates_on_startup: bool,
    last_update_check_utc: String,
    has_completed_tour: bool,
    custom_presets: HashMap<String, LegacyPresetOverride>,
    minimize_to_tray: bool,
}

impl Default for LegacyAppSettings {
    fn default() -> Self {
        let def = AppSettings::default();
        Self {
            auto_clean_enabled: def.auto_clean_enabled,
            auto_clean_interval_minutes: def.auto_clean_interval_minutes,
            auto_clean_threshold_percent: def.auto_clean_threshold_percent,
            safe_auto_clean_ssd_mode: def.safe_auto_clean_ssd_mode,
            notify_on_auto_clean: def.notify_on_auto_clean,
            notify_on_manual_clean: def.notify_on_manual_clean,
            use_modern_toast: def.use_modern_toast,
            use_tray_balloon: def.use_tray_balloon,
            selected_memory_areas: def.selected_memory_areas,
            excluded_processes_csv: def.excluded_processes.join(","),
            throttle_stop_path: String::new(),
            auto_apply_throttle_stop_on_startup: def.auto_apply_throttlestop_on_startup,
            last_profile: def.last_profile,
            last_ac_profile: def.last_ac_profile,
            auto_switch_on_battery: def.auto_switch_on_battery,
            last_pl1_watts: def.last_pl1_watts,
            last_pl2_watts: def.last_pl2_watts,
            last_sst_min: def.last_sst_min,
            last_sst_max: def.last_sst_max,
            last_ts_epp: def.last_ts_epp,
            last_sync_mmio: def.last_sync_mmio,
            last_clamp_pl: def.last_clamp_pl,
            thermal_ceiling_watts: def.thermal_ceiling_watts,
            battery_care_alert_enabled: def.battery_care_alert_enabled,
            battery_care_start_pct: def.battery_care_start_pct,
            battery_care_stop_pct: def.battery_care_stop_pct,
            screen_time_enabled: def.screen_time_enabled,
            encrypted_gemini_api_key: String::new(),
            check_updates_on_startup: def.check_updates_on_startup,
            last_update_check_utc: String::new(),
            has_completed_tour: def.has_completed_tour,
            custom_presets: HashMap::new(),
            minimize_to_tray: def.minimize_to_tray,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct LegacyDailyScreenTime {
    date: String,
    total_seconds: u32,
    ac_seconds: u32,
    battery_seconds: u32,
    category_seconds: HashMap<String, u32>,
    app_seconds: HashMap<String, u32>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct LegacyScreenTimeStore {
    days: Vec<LegacyDailyScreenTime>,
}

/// Loads `settings.json` from `%APPDATA%\ATunnerCode\`, running the one-time legacy C# migrator
/// if `settings.json` does not exist yet (Bug #11 fix). Legacy files are left untouched.
pub fn load_or_migrate_settings(
    paths: &ConfigPaths,
    legacy_dir: &Path,
    secrets: &dyn SecretStore,
) -> Result<AppSettings> {
    if paths.settings_path.exists() {
        match fs::read_to_string(&paths.settings_path)
            .map_err(AppError::from)
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).map_err(AppError::from))
        {
            Ok(mut parsed) => {
                parsed.sanitize();
                return Ok(parsed);
            }
            Err(e) => {
                warn!(
                    path = %paths.settings_path.display(),
                    error = %e,
                    "Corrupt settings.json detected; quarantining and falling back to defaults"
                );
                quarantine_corrupt_file(&paths.settings_path);
                let mut def = AppSettings::default();
                def.sanitize();
                return Ok(def);
            }
        }
    }

    // One-time migration from legacy C# files in exe_dir
    let candidates = [
        legacy_dir.join("ATunnerCode.settings.json"),
        legacy_dir.join("T480sTuner.settings.json"),
    ];

    for legacy_path in candidates {
        if legacy_path.exists() {
            match fs::read_to_string(&legacy_path)
                .map_err(AppError::from)
                .and_then(|s| serde_json::from_str::<LegacyAppSettings>(&s).map_err(AppError::from))
            {
                Ok(legacy) => {
                    let mut migrated = convert_legacy_settings(legacy, secrets);
                    migrated.sanitize();
                    atomic_write_json(&paths.settings_path, &migrated)?;
                    info!(
                        src = %legacy_path.display(),
                        dst = %paths.settings_path.display(),
                        "Migrated legacy C# settings to Config v2"
                    );
                    migrate_legacy_screentime_if_needed(paths, legacy_dir);
                    return Ok(migrated);
                }
                Err(e) => {
                    warn!(
                        src = %legacy_path.display(),
                        error = %e,
                        "Failed to parse legacy settings; continuing with next candidate/default"
                    );
                }
            }
        }
    }

    migrate_legacy_screentime_if_needed(paths, legacy_dir);
    let mut def = AppSettings::default();
    def.sanitize();
    Ok(def)
}

pub fn migrate_legacy_screentime_if_needed(paths: &ConfigPaths, legacy_dir: &Path) {
    if paths.screentime_path.exists() {
        return;
    }
    let legacy_st = legacy_dir.join("ATunnerCode.screentime.json");
    if !legacy_st.exists() {
        return;
    }
    match fs::read_to_string(&legacy_st)
        .map_err(AppError::from)
        .and_then(|raw| serde_json::from_str::<LegacyScreenTimeStore>(&raw).map_err(AppError::from))
    {
        Ok(legacy) => {
            let mut store = ScreenTimeStore {
                version: 2,
                days: legacy
                    .days
                    .into_iter()
                    .filter(|d| !d.date.is_empty())
                    .map(|d| DailyScreenTime {
                        date: d.date,
                        total_seconds: d.total_seconds,
                        ac_seconds: d.ac_seconds,
                        battery_seconds: d.battery_seconds,
                        category_seconds: d.category_seconds,
                        app_seconds: d.app_seconds,
                    })
                    .collect(),
            };
            while store.days.len() > 14 {
                store.days.remove(0);
            }
            if let Err(e) = atomic_write_json(&paths.screentime_path, &store) {
                warn!(error = %e, "Failed to persist migrated screentime.json");
            } else {
                info!(
                    src = %legacy_st.display(),
                    dst = %paths.screentime_path.display(),
                    "Migrated legacy screentime.json to v2"
                );
            }
        }
        Err(e) => {
            warn!(src = %legacy_st.display(), error = %e, "Failed to parse legacy screentime JSON");
        }
    }
}

fn convert_legacy_settings(legacy: LegacyAppSettings, secrets: &dyn SecretStore) -> AppSettings {
    let excluded: Vec<String> = legacy
        .excluded_processes_csv
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let reencrypted_key = if !legacy.encrypted_gemini_api_key.trim().is_empty() {
        match secrets.decrypt(&legacy.encrypted_gemini_api_key) {
            Ok(plain) if !plain.trim().is_empty() => match secrets.encrypt(&plain) {
                Ok(v2_cipher) => v2_cipher,
                Err(e) => {
                    warn!(error = %e, "Failed to re-encrypt migrated Gemini API key with v2 entropy");
                    legacy.encrypted_gemini_api_key.clone()
                }
            },
            Ok(_) => String::new(),
            Err(e) => {
                warn!(error = %e, "Failed to decrypt legacy Gemini API key during migration");
                String::new()
            }
        }
    } else {
        String::new()
    };

    let custom_presets = legacy
        .custom_presets
        .into_iter()
        .map(|(k, v)| {
            (
                k,
                PresetOverride {
                    pl1_watts: v.pl1_watts,
                    pl2_watts: v.pl2_watts,
                    sst_min: v.sst_min,
                    sst_max: v.sst_max,
                    ts_epp: v.ts_epp,
                    win_epp: v.win_epp,
                    tctl_temp_c: 85,
                }
                .clamped(),
            )
        })
        .collect();

    AppSettings {
        version: SETTINGS_SCHEMA_VERSION,
        auto_clean_enabled: legacy.auto_clean_enabled,
        auto_clean_interval_minutes: legacy.auto_clean_interval_minutes,
        auto_clean_threshold_percent: legacy.auto_clean_threshold_percent,
        safe_auto_clean_ssd_mode: legacy.safe_auto_clean_ssd_mode,
        notify_on_auto_clean: legacy.notify_on_auto_clean,
        notify_on_manual_clean: legacy.notify_on_manual_clean,
        use_modern_toast: legacy.use_modern_toast,
        use_tray_balloon: legacy.use_tray_balloon,
        selected_memory_areas: legacy.selected_memory_areas,
        excluded_processes: if excluded.is_empty() {
            default_excluded_processes()
        } else {
            excluded
        },
        throttlestop_path: legacy.throttle_stop_path,
        auto_apply_throttlestop_on_startup: legacy.auto_apply_throttle_stop_on_startup,
        ryzenadj_path: String::new(),
        auto_apply_ryzenadj_on_startup: true,
        ryzen_tctl_temp_c: 85,
        last_profile: legacy.last_profile,
        last_ac_profile: legacy.last_ac_profile,
        auto_switch_on_battery: legacy.auto_switch_on_battery,
        last_pl1_watts: legacy.last_pl1_watts,
        last_pl2_watts: legacy.last_pl2_watts,
        last_sst_min: legacy.last_sst_min,
        last_sst_max: legacy.last_sst_max,
        last_ts_epp: legacy.last_ts_epp,
        last_sync_mmio: legacy.last_sync_mmio,
        last_clamp_pl: legacy.last_clamp_pl,
        thermal_ceiling_watts: legacy.thermal_ceiling_watts,
        battery_care_alert_enabled: legacy.battery_care_alert_enabled,
        battery_care_start_pct: legacy.battery_care_start_pct,
        battery_care_stop_pct: legacy.battery_care_stop_pct,
        screen_time_enabled: legacy.screen_time_enabled,
        encrypted_gemini_api_key: reencrypted_key,
        check_updates_on_startup: legacy.check_updates_on_startup,
        last_update_check_utc: legacy.last_update_check_utc,
        has_completed_tour: legacy.has_completed_tour,
        minimize_to_tray: legacy.minimize_to_tray,
        custom_presets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSecretStore;
    impl SecretStore for FakeSecretStore {
        fn encrypt(&self, plaintext: &str) -> Result<String> {
            Ok(format!("v2:{}", plaintext))
        }
        fn decrypt(&self, ciphertext_b64: &str) -> Result<String> {
            if let Some(s) = ciphertext_b64.strip_prefix("v2:") {
                Ok(s.to_string())
            } else if let Some(s) = ciphertext_b64.strip_prefix("legacy:") {
                Ok(s.to_string())
            } else {
                Err(AppError::Secret("bad cipher".into()))
            }
        }
    }

    #[test]
    fn migrates_legacy_settings_screentime_and_reencrypts_dpapi_key() {
        let root = std::env::temp_dir().join(format!(
            "atunner_cfg_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let appdata = root.join("appdata");
        let legacy_dir = root.join("legacy");
        fs::create_dir_all(&legacy_dir).unwrap();

        let legacy_json = r#"{
            "AutoCleanThresholdPercent": 80,
            "ExcludedProcessesCsv": "Idle, System, CustomApp",
            "ThrottleStopPath": "C:\\ThrottleStop\\ThrottleStop.exe",
            "EncryptedGeminiApiKey": "legacy:AIzaSySecret123",
            "HasCompletedTour": true,
            "CustomPresets": {
                "BalancedDaily": { "Pl1Watts": 28, "Pl2Watts": 50, "SstMin": 2, "SstMax": 44, "TsEpp": 80, "WinEpp": 30 }
            }
        }"#;
        fs::write(legacy_dir.join("T480sTuner.settings.json"), legacy_json).unwrap();

        let legacy_st = r#"{
            "Days": [
                {
                    "Date": "2026-12-16",
                    "TotalSeconds": 1200,
                    "AcSeconds": 900,
                    "BatterySeconds": 300,
                    "CategorySeconds": { "Work / Coding": 1200 },
                    "AppSeconds": { "Code": 1200 }
                }
            ]
        }"#;
        fs::write(legacy_dir.join("ATunnerCode.screentime.json"), legacy_st).unwrap();

        let paths = ConfigPaths::from_dirs(appdata.clone(), root.join("logs"));
        let loaded = load_or_migrate_settings(&paths, &legacy_dir, &FakeSecretStore).unwrap();

        assert_eq!(loaded.version, 2);
        assert_eq!(loaded.auto_clean_threshold_percent, 80);
        assert_eq!(loaded.excluded_processes, vec!["Idle", "System", "CustomApp"]);
        assert_eq!(loaded.encrypted_gemini_api_key, "v2:AIzaSySecret123");
        assert!(loaded.has_completed_tour);
        assert_eq!(loaded.custom_presets["BalancedDaily"].pl1_watts, 28);
        assert!(paths.settings_path.exists());
        assert!(paths.screentime_path.exists());
        // Legacy files preserved untouched
        assert!(legacy_dir.join("T480sTuner.settings.json").exists());

        // Atomic overwrite test
        let mut updated = loaded.clone();
        updated.auto_clean_threshold_percent = 70;
        atomic_write_json(&paths.settings_path, &updated).unwrap();
        let reloaded = load_or_migrate_settings(&paths, &legacy_dir, &FakeSecretStore).unwrap();
        assert_eq!(reloaded.auto_clean_threshold_percent, 70);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_settings_is_quarantined_and_falls_back_to_defaults() {
        let root = std::env::temp_dir().join(format!(
            "atunner_cfg_corrupt_{}_{}",
            std::process::id(),
            ATOMIC_NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        let appdata = root.join("appdata");
        fs::create_dir_all(&appdata).unwrap();
        let paths = ConfigPaths::from_dirs(appdata.clone(), root.join("logs"));
        fs::write(&paths.settings_path, "{ truncated-json").unwrap();

        let loaded = load_or_migrate_settings(&paths, &root, &FakeSecretStore).unwrap();
        assert_eq!(loaded.version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(loaded.last_profile, "BalancedDaily");
        assert!(!paths.settings_path.exists());

        let quarantined = fs::read_dir(&appdata)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("settings.json.corrupt.")
            });
        assert!(quarantined, "Expected settings.json.corrupt.* quarantine file");

        let _ = fs::remove_dir_all(&root);
    }
}
