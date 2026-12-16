use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::battery_threshold::BatteryThresholdStatus;
use crate::error::Result;
use crate::hardware::HardwareProfile;
use crate::memory::MemorySnapshot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivePowerScheme {
    pub guid: String,
    pub friendly_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpstAdapterState {
    pub subkey: String,
    pub provider_name: String,
    pub feature_test_control: u32,
    pub dpst_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryListCommand {
    EmptyWorkingSets = 2,
    FlushModifiedList = 3,
    PurgeStandbyList = 4,
    PurgeLowPriorityStandbyList = 5,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrivilegeReport {
    pub profile_single_process: bool,
    pub increase_quota: bool,
    pub debug: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SystemPowerStatus {
    pub is_on_ac: bool,
    pub battery_percent: u8,
    pub has_battery: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SystemTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ProcessorPowerInfo {
    pub current_mhz: f64,
    pub max_mhz: f64,
    pub limit_mhz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerDrawSource {
    BatteryLive,
    ChargingAc,
    LoadEstimate,
}

impl PowerDrawSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::BatteryLive => "Baterai Live",
            Self::ChargingAc => "Charging + AC",
            Self::LoadEstimate => "Estimasi Load",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatteryHealth {
    pub battery_id: String,
    pub design_capacity_mwh: u32,
    pub full_charge_capacity_mwh: u32,
    pub cycle_count: u32,
    pub wear_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageHealth {
    pub smart_supported: bool,
    pub temp_c: u32,
    pub wear_pct: u32,
    pub power_on_hours: u32,
    pub system_drive_free_gb: f64,
    pub system_drive_total_gb: f64,
    pub system_drive_free_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OsHygiene {
    pub uptime_days: f64,
    pub temp_junk_mb: f64,
    pub reboot_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceStartMode {
    Auto,
    Manual,
    Disabled,
}

impl ServiceStartMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
            Self::Disabled => "disabled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceState {
    pub exists: bool,
    pub running: bool,
    pub start_mode: Option<ServiceStartMode>,
    pub display_status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegHive {
    LocalMachine,
    CurrentUser,
}

#[derive(Debug, Clone)]
pub struct ToolExecSpec {
    pub exe_path: PathBuf,
    pub args: Vec<String>,
    pub working_dir: Option<PathBuf>,
    pub timeout: Duration,
    pub max_output_bytes: usize,
}

impl ToolExecSpec {
    pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 512 * 1024;
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(4_000);
}

#[derive(Debug, Clone)]
pub struct ToolExecOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

pub trait PowerBackend: Send + Sync {
    fn get_active_scheme(&self) -> Result<ActivePowerScheme>;
    fn read_value(&self, scheme: &str, subgroup: &str, setting: &str, ac: bool) -> Result<u32>;
    fn write_value(
        &self,
        scheme: &str,
        subgroup: &str,
        setting: &str,
        ac: bool,
        value: u32,
    ) -> Result<()>;
    fn set_active_scheme(&self, scheme: &str) -> Result<()>;
    fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>>;
    fn write_intel_dpst(&self, enable: bool) -> Result<Vec<DpstAdapterState>>;
    fn write_intel_dpst_raw(&self, subkey: &str, feature_test_control: u32) -> Result<()>;
}

pub trait MemoryBackend: Send + Sync {
    fn snapshot(&self) -> Result<MemorySnapshot>;
    fn enable_privileges(&self) -> PrivilegeReport;
    fn trim_working_sets(&self, excluded_lower: &HashSet<String>) -> Result<usize>;
    fn run_memory_list_cmd(&self, cmd: MemoryListCommand) -> Result<()>;
    fn combine_physical_memory(&self) -> Result<u64>;
    fn flush_system_file_cache(&self) -> Result<()>;
    fn flush_fixed_volumes(&self) -> Result<usize>;
    fn reconcile_registry_cache(&self) -> Result<()>;
}

pub trait TelemetryBackend: Send + Sync {
    fn system_power_status(&self) -> Result<SystemPowerStatus>;
    fn system_times(&self) -> Result<SystemTimes>;
    fn processor_power_info(&self) -> Result<ProcessorPowerInfo>;
    fn pdh_processor_perf_pct(&self) -> Result<Option<f64>>;
    fn battery_power_draw_w(&self) -> Result<Option<(f64, PowerDrawSource)>>;
    fn thermal_celsius(&self) -> Result<Option<f64>>;
}

pub trait HardwareBackend: Send + Sync {
    fn detect_hardware(&self) -> Result<HardwareProfile>;
    fn read_battery_health(&self) -> Result<Option<BatteryHealth>>;
    fn read_storage_health(&self) -> Result<StorageHealth>;
    fn count_throttle_events_7d(&self) -> Result<u32>;
    fn read_os_hygiene(&self) -> Result<OsHygiene>;
    fn clean_temp_folders(&self) -> Result<f64>;
}

pub trait TweaksBackend: Send + Sync {
    fn get_service_state(&self, name: &str) -> Result<ServiceState>;
    fn set_service_startup(
        &self,
        name: &str,
        mode: ServiceStartMode,
        desired_running: bool,
    ) -> Result<()>;
    fn read_reg_dword(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<u32>>;
    fn write_reg_dword(&self, hive: RegHive, path: &str, name: &str, val: u32) -> Result<()>;
    fn delete_reg_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()>;
    fn list_active_tcp_interfaces(&self) -> Result<Vec<String>>;
    fn read_tcp_autotuning(&self) -> Result<Option<u32>>;
    fn write_tcp_autotuning(&self, level: u32) -> Result<()>;
    fn is_autostart_enabled(&self, task_name: &str) -> Result<bool>;
    fn set_autostart(&self, task_name: &str, exe_path: &Path, enable: bool) -> Result<()>;
}

pub trait BatteryThresholdBackend: Send + Sync {
    fn detect(&self, hw: &HardwareProfile) -> Result<BatteryThresholdStatus>;
    fn apply(&self, enable: bool, start_pct: u8, stop_pct: u8) -> Result<String>;
}

pub trait ActivityBackend: Send + Sync {
    fn foreground_process_name(&self) -> Option<String>;
    fn idle_seconds(&self) -> u32;
}

pub trait SecretStore: Send + Sync {
    fn encrypt(&self, plaintext: &str) -> Result<String>;
    fn decrypt(&self, ciphertext_b64: &str) -> Result<String>;
}

pub trait ExternalToolRunner: Send + Sync {
    fn run(&self, spec: ToolExecSpec) -> Result<ToolExecOutput>;
    fn graceful_stop_by_name(&self, process_name: &str, grace_ms: u64) -> Result<usize>;
    fn launch_detached(&self, exe: &Path, working_dir: &Path) -> Result<()>;
}

pub trait NotificationEnv: Send + Sync {
    fn is_user_in_fullscreen(&self) -> bool;
    fn open_allowlisted_url(&self, url: &str) -> Result<()>;
}

/// Container holding all platform backends for dependency injection into `AppService`.
#[derive(Clone)]
pub struct PlatformBundle {
    pub power: Arc<dyn PowerBackend>,
    pub memory: Arc<dyn MemoryBackend>,
    pub telemetry: Arc<dyn TelemetryBackend>,
    pub hardware: Arc<dyn HardwareBackend>,
    pub tweaks: Arc<dyn TweaksBackend>,
    pub battery_threshold: Arc<dyn BatteryThresholdBackend>,
    pub activity: Arc<dyn ActivityBackend>,
    pub secrets: Arc<dyn SecretStore>,
    pub tool_runner: Arc<dyn ExternalToolRunner>,
    pub notification: Arc<dyn NotificationEnv>,
    pub exe_path: PathBuf,
}
