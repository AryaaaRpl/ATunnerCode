//! Unidirectional UI state & Message contract (§7.4).

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;

use atunner_core::ai::AiPresetRecommendation;
use atunner_core::battery_threshold::BatteryThresholdStatus;
use atunner_core::config::AppSettings;
use atunner_core::hardware::HardwareProfile;
use atunner_core::health::HealthReport;
use atunner_core::memory::{CleanTrigger, MemoryArea, MemoryCleanResult, TaskProgress};
use atunner_core::legacy_mode::LegacyVisualSnapshot;
use atunner_core::power::{EffectivePreset, LivePowerState, PowerProfile};
use atunner_core::screentime::{ScreenTimeSummary, ScreenTimeTodayView};
use atunner_core::security::OfficialUrl;
use atunner_core::telemetry::TelemetrySnapshot;
use atunner_core::updater::UpdateCheckResult;
use atunner_core::vendor::throttlestop::ThrottleStopParams;
use atunner_core::vendor::VendorAdapterStatus;
use atunner_sys_win::junk_win::{JunkCategory, JunkCleanReport, JunkScanReport};
use atunner_sys_win::process_win::{ProcessEntry, ProcessSnapshot};
use atunner_sys_win::startup_win::StartupAppEntry;
use atunner_sys_win::storage_win::{DriveInfo, StorageScanResult};
use iced::{window, Color};

use crate::theme;
use crate::tray::TrayCmd;
use crate::widgets::icons::IconKind;
use crate::widgets::oscilloscope::OscilloscopeData;
use crate::widgets::preset_editor::{PresetEditorDraft, PresetField};
use crate::widgets::toast_view::ToastContent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Dashboard,
    TaskManager,
    Memory,
    CpuDisplay,
    PowerBoost,
    SystemTweaks,
    Health,
    Storage,
    ActivityAi,
}

impl Page {
    pub const ALL: [Self; 9] = [
        Self::Dashboard,
        Self::TaskManager,
        Self::Memory,
        Self::CpuDisplay,
        Self::PowerBoost,
        Self::SystemTweaks,
        Self::Health,
        Self::Storage,
        Self::ActivityAi,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::TaskManager => "Task Manager",
            Self::Memory => "Pembersih RAM",
            Self::CpuDisplay => "CPU & Layar",
            Self::PowerBoost => "Power & Boost",
            Self::SystemTweaks => "Optimasi OS",
            Self::Health => "Kesehatan",
            Self::Storage => "Storage",
            Self::ActivityAi => "Aktivitas",
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::Dashboard => IconKind::Dashboard,
            Self::TaskManager => IconKind::TaskList,
            Self::Memory => IconKind::Memory,
            Self::CpuDisplay => IconKind::Cpu,
            Self::PowerBoost => IconKind::Bolt,
            Self::SystemTweaks => IconKind::Sliders,
            Self::Health => IconKind::Shield,
            Self::Storage => IconKind::HardDrive,
            Self::ActivityAi => IconKind::Activity,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoostModeOption {
    Disabled,
    Enabled,
    Aggressive,
    EfficientEnabled,
    EfficientAggressive,
}

impl BoostModeOption {
    pub const ALL: [Self; 5] = [
        Self::Disabled,
        Self::Enabled,
        Self::Aggressive,
        Self::EfficientEnabled,
        Self::EfficientAggressive,
    ];

    pub fn code(self) -> u32 {
        match self {
            Self::Disabled => 0,
            Self::Enabled => 1,
            Self::Aggressive => 2,
            Self::EfficientEnabled => 3,
            Self::EfficientAggressive => 4,
        }
    }

    pub fn from_code(v: u32) -> Self {
        match v {
            0 => Self::Disabled,
            1 => Self::Enabled,
            2 => Self::Aggressive,
            4 => Self::EfficientAggressive,
            _ => Self::EfficientEnabled,
        }
    }
}

impl fmt::Display for BoostModeOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Disabled => "0 - Disabled (Paling Adem)",
            Self::Enabled => "1 - Enabled",
            Self::Aggressive => "2 - Aggressive (Maksimal)",
            Self::EfficientEnabled => "3 - Efficient Enabled (Disarankan)",
            Self::EfficientAggressive => "4 - Efficient Aggressive",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IgpuModeOption {
    MaxBattery,
    Balanced,
    MaxPerformance,
}

impl IgpuModeOption {
    pub const ALL: [Self; 3] = [Self::MaxBattery, Self::Balanced, Self::MaxPerformance];

    pub fn code(self) -> u32 {
        match self {
            Self::MaxBattery => 0,
            Self::Balanced => 1,
            Self::MaxPerformance => 2,
        }
    }

    pub fn from_code(v: u32) -> Self {
        match v {
            0 => Self::MaxBattery,
            2 => Self::MaxPerformance,
            _ => Self::Balanced,
        }
    }
}

impl fmt::Display for IgpuModeOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::MaxBattery => "0 - Maximum Battery Life",
            Self::Balanced => "1 - Balanced (Seimbang)",
            Self::MaxPerformance => "2 - Maximum Performance",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone)]
pub enum ModalState {
    None,
    Tour(usize),
    PresetEditor {
        profile: PowerProfile,
        draft: PresetEditorDraft,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayPhase {
    #[default]
    Hidden,
    CurtainUp,
    Running,
    Checkmark,
    CurtainDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayMetricsKind {
    #[default]
    None,
    RamClean,
    PowerCpu,
}

#[derive(Debug, Clone)]
pub struct OverlayStep {
    pub label: String,
    #[allow(dead_code)]
    pub status: String,
    #[allow(dead_code)]
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct ProgressBanner {
    pub visible: bool,
    pub phase: OverlayPhase,
    pub metrics_kind: OverlayMetricsKind,
    pub curtain_t: f32,
    pub check_t: f32,
    pub percent: u8,
    pub display_percent: f32,
    pub finished: bool,
    pub anim_tick: u32,
    pub phase_ticks: u16,
    pub message: String,
    pub final_message: Option<String>,
    pub accent: Color,
    /// Real backend steps/details captured from actual execution (zero fake entries).
    pub real_steps: Vec<OverlayStep>,
    // Baseline & smoothly interpolated realtime metrics shown in the overlay
    pub start_ram_gb: f64,
    pub start_ram_pct: u32,
    pub display_ram_gb: f64,
    pub display_ram_pct: f32,
    pub display_cpu_load: f32,
    pub display_ghz: f32,
    pub display_temp_c: Option<f32>,
    pub display_watts: f32,
}

impl Default for ProgressBanner {
    fn default() -> Self {
        Self {
            visible: false,
            phase: OverlayPhase::Hidden,
            metrics_kind: OverlayMetricsKind::None,
            curtain_t: 0.0,
            check_t: 0.0,
            percent: 0,
            display_percent: 0.0,
            finished: false,
            anim_tick: 0,
            phase_ticks: 0,
            message: String::new(),
            final_message: None,
            accent: theme::ACCENT_PHANTOM,
            real_steps: Vec::new(),
            start_ram_gb: 0.0,
            start_ram_pct: 0,
            display_ram_gb: 0.0,
            display_ram_pct: 0.0,
            display_cpu_load: 0.0,
            display_ghz: 0.0,
            display_temp_c: None,
            display_watts: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MemoryForm {
    pub areas: MemoryArea,
    pub auto_clean_enabled: bool,
    pub safe_ssd_mode: bool,
    pub interval_text: String,
    pub threshold_text: String,
    pub exclusions_csv: String,
    pub notify_auto: bool,
    pub notify_manual: bool,
    pub use_toast: bool,
    pub use_tray_balloon: bool,
    pub last_clean_summary: String,
}

impl MemoryForm {
    pub fn from_settings(s: &AppSettings) -> Self {
        Self {
            areas: MemoryArea::from_bits_truncate(s.selected_memory_areas),
            auto_clean_enabled: s.auto_clean_enabled,
            safe_ssd_mode: s.safe_auto_clean_ssd_mode,
            interval_text: s.auto_clean_interval_minutes.to_string(),
            threshold_text: s.auto_clean_threshold_percent.to_string(),
            exclusions_csv: s.excluded_processes.join(", "),
            notify_auto: s.notify_on_auto_clean,
            notify_manual: s.notify_on_manual_clean,
            use_toast: s.use_modern_toast,
            use_tray_balloon: s.use_tray_balloon,
            last_clean_summary: "Status: Belum ada pembersihan pada sesi ini.".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CpuForm {
    pub boost_mode: BoostModeOption,
    pub epp_val: u32,
    pub min_cpu_text: String,
    pub max_cpu_text: String,
    pub igpu_mode: IgpuModeOption,
    pub active_cooling: bool,
    pub dpst_enabled: Option<bool>,
}

impl Default for CpuForm {
    fn default() -> Self {
        Self {
            boost_mode: BoostModeOption::EfficientEnabled,
            epp_val: 35,
            min_cpu_text: "5".into(),
            max_cpu_text: "100".into(),
            igpu_mode: IgpuModeOption::Balanced,
            active_cooling: true,
            dpst_enabled: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VendorForm {
    pub path_text: String,
    pub pl1_text: String,
    pub pl2_text: String,
    pub slow_text: String,
    pub sst_min_text: String,
    pub sst_max_text: String,
    pub tctl_text: String,
    pub ts_epp_text: String,
    pub sync_mmio: bool,
    pub clamp_pl: bool,
    pub auto_apply_startup: bool,
}

impl VendorForm {
    pub fn from_settings(s: &AppSettings, hw: &HardwareProfile) -> Self {
        let path_text = if hw.is_amd() {
            s.ryzenadj_path.clone()
        } else {
            s.throttlestop_path.clone()
        };
        let auto_apply = if hw.is_amd() {
            s.auto_apply_ryzenadj_on_startup
        } else {
            s.auto_apply_throttlestop_on_startup
        };
        let slow = (s.last_pl1_watts + s.last_pl2_watts) / 2;
        Self {
            path_text,
            pl1_text: s.last_pl1_watts.to_string(),
            pl2_text: s.last_pl2_watts.to_string(),
            slow_text: slow.to_string(),
            sst_min_text: s.last_sst_min.to_string(),
            sst_max_text: s.last_sst_max.to_string(),
            tctl_text: s.ryzen_tctl_temp_c.to_string(),
            ts_epp_text: s.last_ts_epp.to_string(),
            sync_mmio: s.last_sync_mmio,
            clamp_pl: s.last_clamp_pl,
            auto_apply_startup: auto_apply,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TweaksForm {
    pub disable_telemetry: bool,
    pub disable_sysmain: bool,
    pub disable_power_throttling: bool,
    pub optimize_tcp_nagle: bool,
    pub enable_game_mode: bool,
    pub auto_start_windows: bool,
    pub auto_start_loading: bool,
}

impl Default for TweaksForm {
    fn default() -> Self {
        Self {
            disable_telemetry: true,
            disable_sysmain: false,
            disable_power_throttling: true,
            optimize_tcp_nagle: true,
            enable_game_mode: true,
            auto_start_windows: false,
            auto_start_loading: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BatteryForm {
    pub enabled: bool,
    pub start_pct_text: String,
    pub stop_pct_text: String,
    pub status: BatteryThresholdStatus,
    pub loaded: bool,
    pub high_alert_sent: bool,
    pub low_alert_sent: bool,
}

impl BatteryForm {
    pub fn from_settings(s: &AppSettings) -> Self {
        Self {
            enabled: s.battery_care_alert_enabled,
            start_pct_text: s.battery_care_start_pct.to_string(),
            stop_pct_text: s.battery_care_stop_pct.to_string(),
            status: BatteryThresholdStatus::default(),
            loaded: false,
            high_alert_sent: false,
            low_alert_sent: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActivityAiForm {
    pub screen_time_enabled: bool,
    pub gemini_key_input: String,
    pub has_saved_key: bool,
    pub ai_status_text: String,
    pub ai_error: bool,
    pub latest_rec: Option<AiPresetRecommendation>,
}

impl ActivityAiForm {
    pub fn from_settings(s: &AppSettings, has_key: bool) -> Self {
        Self {
            screen_time_enabled: s.screen_time_enabled,
            gemini_key_input: String::new(),
            has_saved_key: has_key,
            ai_status_text: "Belum ada rekomendasi AI di sesi ini. Klik 'Minta Rekomendasi AI' untuk menganalisis konteks laptop Anda.".into(),
            ai_error: false,
            latest_rec: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSortColumn {
    Name,
    Cpu,
    Memory,
    Disk,
}

#[derive(Debug, Clone)]
pub struct TaskContextMenu {
    pub exe_key: String,
    pub pid: Option<u32>,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskManagerTab {
    #[default]
    Processes,
    StartupApps,
}

#[derive(Debug, Clone)]
pub struct TaskManagerState {
    pub active_tab: TaskManagerTab,
    pub processes: Vec<ProcessEntry>,
    pub total_disk_mbs: f64,
    pub search_query: String,
    pub startup_search: String,
    pub sort_col: TaskSortColumn,
    pub sort_desc: bool,
    pub selected_key: Option<String>,
    pub selected_pid: Option<u32>,
    pub expanded_groups: HashSet<String>,
    pub status_banner: Option<String>,
    pub icon_cache: HashMap<String, Option<iced::widget::image::Handle>>,
    pub context_menu: Option<TaskContextMenu>,
    pub window_size: iced::Size,
}

impl Default for TaskManagerState {
    fn default() -> Self {
        Self {
            active_tab: TaskManagerTab::Processes,
            processes: Vec::new(),
            total_disk_mbs: 0.0,
            search_query: String::new(),
            startup_search: String::new(),
            sort_col: TaskSortColumn::Memory,
            sort_desc: true,
            selected_key: None,
            selected_pid: None,
            expanded_groups: HashSet::new(),
            status_banner: None,
            icon_cache: HashMap::new(),
            context_menu: None,
            window_size: iced::Size::new(1240.0, 800.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct JunkCleanerState {
    pub selected: HashSet<JunkCategory>,
    pub scan: Option<JunkScanReport>,
    pub scanning: bool,
    pub last_cleaned_summary: Option<String>,
}

impl Default for JunkCleanerState {
    fn default() -> Self {
        let mut selected = HashSet::new();
        selected.insert(JunkCategory::TempFiles);
        selected.insert(JunkCategory::GpuShaderCache);
        selected.insert(JunkCategory::BrowserCache);
        selected.insert(JunkCategory::WindowsUpdateCache);
        // RecycleBin off by default so user explicitly opts in before emptying
        Self {
            selected,
            scan: None,
            scanning: false,
            last_cleaned_summary: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StartupAppsState {
    pub apps: Vec<StartupAppEntry>,
    pub loaded: bool,
    pub loading: bool,
    pub status_banner: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StorageViewMode {
    #[default]
    Folders,
    LargestFiles,
    #[allow(dead_code)]
    FileTypes,
}

#[derive(Debug, Clone)]
pub struct StorageContextMenu {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct StorageDeleteConfirm {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct StorageAnalyzerState {
    pub drives: Vec<DriveInfo>,
    pub selected_drive: String,
    pub scanning: bool,
    pub scan: Option<Arc<StorageScanResult>>,
    /// Inline expanded folder paths in Tree View (WizTree-style).
    pub expanded_paths: HashSet<String>,
    /// Currently selected file or folder path.
    pub selected_path: Option<(String, bool)>,
    pub view_mode: StorageViewMode,
    pub file_search: String,
    pub show_treemap: bool,
    pub context_menu: Option<StorageContextMenu>,
    pub delete_confirm: Option<StorageDeleteConfirm>,
    pub status_banner: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LegacyModeState {
    pub has_hdd: Option<bool>,
    pub active: bool,
    pub snapshot: Option<LegacyVisualSnapshot>,
    pub status_msg: String,
}

pub struct UiState {
    pub active_page: Page,
    /// Staggered top-to-bottom page entrance progress (`0.0` -> `1.0`).
    pub page_anim_t: f32,
    /// Auto-collapsing sidebar state (0.0 = icon-only 62px, 1.0 = expanded 218px).
    pub sidebar_hovered: bool,
    pub sidebar_width_t: f32,
    pub sidebar_collapse_deadline: Option<std::time::Instant>,
    pub task_manager: TaskManagerState,
    pub junk_cleaner: JunkCleanerState,
    pub startup_apps: StartupAppsState,
    pub storage_analyzer: StorageAnalyzerState,
    pub main_window: Option<window::Id>,
    pub toast_window: Option<window::Id>,
    pub toast_content: Option<ToastContent>,
    pub toast_generation: u64,

    pub hardware: HardwareProfile,
    pub settings: AppSettings,
    pub telemetry: TelemetrySnapshot,
    pub oscilloscope: OscilloscopeData,
    pub live_power: Option<LivePowerState>,
    pub effective_presets: HashMap<PowerProfile, EffectivePreset>,
    pub measured_profile_ghz: HashMap<PowerProfile, (f64, f64)>,
    pub before_compare: String,
    pub prev_is_on_ac: Option<bool>,
    pub last_auto_clean_label: String,
    pub last_auto_clean_instant: Option<std::time::Instant>,
    pub last_battery_alert_instant: Option<std::time::Instant>,

    pub is_busy: bool,
    pub progress: ProgressBanner,
    pub modal: ModalState,
    pub update_result: Option<UpdateCheckResult>,
    pub vendor_status: VendorAdapterStatus,

    pub memory_form: MemoryForm,
    pub cpu_form: CpuForm,
    /// True while the CPU & Layar form holds edits not yet applied; blocks the 4.5s poll overwrite.
    pub cpu_form_dirty: bool,
    pub vendor_form: VendorForm,
    pub tweaks_form: TweaksForm,
    pub battery_form: BatteryForm,
    pub legacy_mode: LegacyModeState,
    pub health_report: Option<HealthReport>,
    pub health_loading: bool,
    pub health_show_progress: bool,
    pub screen_time_today: ScreenTimeTodayView,
    pub screen_time_7d: ScreenTimeSummary,
    pub activity_ai: ActivityAiForm,

    pub logs: VecDeque<String>,
    pub log_expanded: bool,
}

#[derive(Debug, Clone)]
pub enum MemoryField {
    ToggleArea(MemoryArea, bool),
    AutoClean(bool),
    SafeSsd(bool),
    Interval(String),
    Threshold(String),
    Exclusions(String),
    NotifyAuto(bool),
    NotifyManual(bool),
    UseToast(bool),
    SelectRecommendedSafe,
}

#[derive(Debug, Clone)]
pub enum CpuField {
    BoostMode(BoostModeOption),
    Epp(u32),
    MinCpu(String),
    MaxCpu(String),
    IgpuMode(IgpuModeOption),
    ActiveCooling(bool),
}

#[derive(Debug, Clone)]
pub enum VendorField {
    #[allow(dead_code)]
    Path(String),
    Pl1(String),
    Pl2(String),
    Slow(String),
    SstMin(String),
    SstMax(String),
    Tctl(String),
    TsEpp(String),
    SyncMmio(bool),
    ClampPl(bool),
    AutoApplyStartup(bool),
    LoadQuickPreset {
        pl1: u32,
        pl2: u32,
        slow: u32,
        sst_min: u32,
        sst_max: u32,
        tctl: u32,
        epp: u32,
    },
}

#[derive(Debug, Clone)]
pub enum TweaksField {
    Telemetry(bool),
    SysMain(bool),
    PowerThrottling(bool),
    TcpNagle(bool),
    GameMode(bool),
}

#[derive(Debug, Clone)]
pub enum BatteryField {
    Enabled(bool),
    StartPct(String),
    StopPct(String),
}

pub type ExtractedIcons = Vec<(String, Option<(u32, u32, Vec<u8>)>)>;

#[derive(Debug, Clone)]
pub enum Message {
    // Window, Navigation & Lifecycle
    SelectPage(Page),
    SidebarHoverEnter,
    SidebarHoverExit,
    WindowOpened(window::Id),
    WindowCloseRequested(window::Id),
    KeyboardEscape,
    KeyboardTab { shift: bool },
    PollPlatformTick,
    TrayAction(TrayCmd),
    SingleInstanceWake,
    ToggleLogDrawer,
    ClearLogs,
    OpenFromToast,
    DismissToast(u64),
    #[allow(dead_code)]
    HideProgressIfIdle,

    // Telemetry & Async updates
    TelemetryTick(TelemetrySnapshot),
    LivePowerLoaded(Result<LivePowerState, String>),
    DpstStateLoaded(Result<Option<bool>, String>),
    AutoStartLoaded(Result<bool, String>),
    BatteryThresholdLoaded(Result<BatteryThresholdStatus, String>),
    HealthLoaded(Result<HealthReport, String>),
    UpdateChecked(Result<UpdateCheckResult, String>),
    TaskProgress(TaskProgress),

    // Dashboard & Profiles
    ApplyProfile(PowerProfile),
    ProfileApplied(PowerProfile, Result<(Vec<String>, String), String>),
    StartupAutoApplied(Result<(Vec<String>, String), String>),
    ToggleAutoSwitchBattery(bool),
    OpenUpdateUrl(String),
    RunQuickOptimize,
    RunSafeAutoSetup,
    OpenPresetEditor(PowerProfile),
    PresetEditorChanged(PresetField, String),
    SavePresetOverride,
    ResetPresetOverride,
    CloseModal,

    // Memory Page
    MemoryChanged(MemoryField),
    SaveMemorySettings,
    TestNotification,
    RunMemoryClean(CleanTrigger),
    MemoryCleanFinished(Result<MemoryCleanResult, String>),

    // CPU & Display Page
    CpuChanged(CpuField),
    ApplyCustomAc,
    ToggleDpst(bool),
    DpstToggled(bool, Result<String, String>),
    SimpleActionFinished(String, Result<String, String>),

    // Power & Boost Page (Intel ThrottleStop / AMD RyzenAdj)
    VendorChanged(VendorField),
    PickVendorBinary,
    VendorBinaryPicked(Option<String>),
    ApplyVendorTuning { restart_tool: bool },
    ThrottleStopIniSaved(ThrottleStopParams, Result<String, String>),
    StartCalibration,
    CalibrationFinished(Result<u32, String>),
    OpenOfficialUrl(OfficialUrl),

    // System Tweaks Page
    TweaksChanged(TweaksField),
    ApplyTweaks,
    RestoreDefaults,
    TweaksBatchFinished(String, Result<Vec<String>, String>),
    ToggleAutoStart(bool),
    AutoStartToggled(bool, Result<String, String>),
    ToggleMinimizeToTray(bool),
    ToggleCheckUpdates(bool),
    RefreshStartupApps,
    StartupAppsLoaded(Vec<StartupAppEntry>, ExtractedIcons),
    ToggleStartupApp(usize, bool),
    StartupAppOpenFolder(String),

    // Health & Deep Junk Cleaner Page
    RefreshHealth(bool),
    #[allow(dead_code)]
    CleanTemp,
    TempCleaned(Result<f64, String>),
    ToggleJunkCategory(JunkCategory, bool),
    ScanJunk,
    JunkScanned(JunkScanReport),
    CleanSelectedJunk,
    JunkCleaned(JunkCleanReport),
    BatteryChanged(BatteryField),
    ApplyBatteryThreshold,
    BatteryThresholdApplied(bool, u8, u8, Result<String, String>),

    // Activity & AI Page
    ToggleScreenTime(bool),
    RefreshActivity,
    ResetScreenTime,
    #[allow(dead_code)]
    GeminiKeyChanged(String),
    #[allow(dead_code)]
    SaveGeminiKey,
    #[allow(dead_code)]
    RequestAiAdvice,
    AiAdviceLoaded(Result<AiPresetRecommendation, String>),
    #[allow(dead_code)]
    ApplyAiAdvice,

    // Task Manager Page
    CursorMoved(iced::Point),
    WindowResized(iced::Size),
    TaskManagerSelectTab(TaskManagerTab),
    TaskManagerSearch(String),
    StartupAppsSearch(String),
    TaskManagerSort(TaskSortColumn),
    TaskManagerSelectGroup(String),
    TaskManagerSelectPid(String, u32),
    TaskManagerToggleExpand(String),
    TaskManagerOpenContextMenu {
        exe_key: String,
        pid: Option<u32>,
    },
    TaskManagerCloseContextMenu,
    TaskManagerEndTask,
    TaskManagerToggleEfficiency,
    TaskManagerGoToFile,
    TaskManagerCopyPid,
    TaskManagerSnapshotLoaded(ProcessSnapshot, ExtractedIcons),

    // Storage Analyzer Page (WizTree-style 3-pane)
    StorageSelectDrive(String),
    StorageScanPath(String),
    StorageScanFinished(StorageScanResult),
    StorageToggleExpand(String),
    StorageSelectItem {
        path: String,
        is_dir: bool,
    },
    StorageOpenContextMenu {
        path: String,
        name: String,
        is_dir: bool,
        bytes: u64,
    },
    StorageCloseContextMenu,
    StorageRequestDeleteConfirm,
    StorageCancelDelete,
    StorageConfirmDelete,
    StorageCopyPath(String),
    StorageSetViewMode(StorageViewMode),
    StorageSearchFiles(String),
    StorageFilterByExt(String),
    StorageToggleTreemap,
    StorageOpenInExplorer {
        path: String,
        is_dir: bool,
    },

    // Mode Lancar Harian / Legacy Rescue
    LegacyStorageProbed(Option<bool>),
    ApplyLegacyMode,
    RestoreLegacyMode,
    LegacyModeFinished {
        active: bool,
        snapshot: Option<LegacyVisualSnapshot>,
        res: Result<Vec<String>, String>,
    },

    // Spotlight Tour
    #[allow(dead_code)]
    StartTour(usize),
    PrevTourStep,
    NextTourStep,
    FinishTour,
}
