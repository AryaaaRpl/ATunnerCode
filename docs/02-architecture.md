# 02-architecture — ATunnerCode Windows Rust Migration

- **Inputs**: `docs/00-brief.md` | `docs/00-plan.md` | `docs/01-research.md`
- **Scope**: Windows x64 Rust rewrite (`ATunnerCode.exe` + `SHA256SUMS.txt`). `ATunnerCode-macOS/` untouched.
- **Principles**: Zero background CLI (`powercfg`/`sc`/`schtasks`/`netsh` → native Win32/NT/COM/IOCTL/PDH), zero bundled Ring-0 drivers, MIT-compatible stack, 100% unit-testable domain core via mocked ports.

---

## 1. System Overview & Data Flow

```text
ATunnerCode.exe (single elevated Win64 binary, requireAdministrator + PerMonitorV2)
├── CLI flags (--self-test | --clean) ──▶ AttachConsole ──▶ atunner-cli ──┐
└── GUI mode (default) ──▶ SingleInstanceIpc (Mutex+Event)                │
      └── atunner-app (iced::daemon + tray-icon + muda + rodio)           │
            │  AppCommand / watch<TelemetrySnapshot> / tracing ring-buf   ▼
            └──────────────────────────────────────────────────▶ atunner-core
                                                                  (pure domain, engines,
                                                                   config v2, AI, safety,
                                                                   AppService facade)
                                                                       │ trait ports
                                                                       ▼
                                                                atunner-sys-win
                                                                ├── Native Win32/NT/PDH/IOCTL/SCM/DPAPI
                                                                ├── Dedicated MTA COM Thread (WMI + TaskScheduler)
                                                                └── ExternalToolRunner (ThrottleStop.exe | ryzenadj.exe)
```

### Runtime Threading Model
| Thread | Owner | Responsibility |
|---|---|---|
| **Main UI (STA)** | `atunner-app` | Iced `wgpu`/`tiny-skia` render loop, Win32 tray/menu events (`tray-icon`/`muda`), zero blocking OS/COM calls. |
| **Tokio Worker Pool** | `atunner-app` / `atunner-core` | Async HTTP (`reqwest` Gemini & GitHub), background tasks (memory clean, profile apply, calibration, health scan). |
| **Telemetry Thread** | `atunner-core::telemetry` | Single owner of CPU delta (`GetSystemTimes`), PDH query, `IOCTL_BATTERY_QUERY_STATUS`, thermal poll. Publishes `watch::Sender<TelemetrySnapshot>`. Adaptive cadence: `1500ms` window open, `5000ms` in tray (skip thermal/PDH unless calibrating or stress-tracking). |
| **MTA COM Worker** | `atunner-sys-win::com_mta` | Single dedicated OS thread initialized once with `CoInitializeEx(COINIT_MULTITHREADED)`. Holds persistent `IWbemServices` (`root\WMI`, `root\CIMV2`, `root\Microsoft\Windows\Storage`, `root\StandardCimv2`) and lazy `ITaskService`. Serves typed requests via bounded channel + `oneshot`. |
| **IPC Wake Listener** | `atunner-sys-win::ipc` | Blocks on `WaitForSingleObject(focus_event)` so launching a second `.exe` restores & focuses the running window. |

---

## 2. Cargo Workspace Layout & Team Ownership

Replace C# `ATunnerCode/` (relocate `app.ico`, `app.manifest`, `notify.mp3` to `assets/windows/`; delete legacy `.cs` & `build.bat` once Rust workspace compiles). Leave `ATunnerCode-macOS/` completely untouched.

```text
ATunnerCode/                                # Repo root
├── Cargo.toml                              # Workspace manifest (version = "2.2.0", resolver = "2")
├── .github/workflows/build.yml             # CI: clippy, test, release build, SHA256SUMS.txt, --self-test
├── assets/windows/
│   ├── app.ico                             # Relocated from ATunnerCode/app.ico
│   ├── app.manifest                        # Relocated from ATunnerCode/app.manifest (version="2.2.0.0")
│   └── notify.mp3                          # Relocated from ATunnerCode/notify.mp3 (include_bytes!)
├── crates/
│   ├── atunner-core/                       # [CARLO] Pure domain, engines, traits, HTTP, config v2, tests
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── error.rs                    # AppError (thiserror)
│   │       ├── ports.rs                    # All OS/vendor/IPC/HTTP abstraction traits
│   │       ├── hardware.rs                 # HardwareProfile, CpuVendor, RyzenSkuClass, classify_chip()
│   │       ├── power.rs                    # PowerProfile, PresetOverride, adaptive TDP/EPP, PowerService
│   │       ├── memory.rs                   # MemoryArea bitflags, MemoryService, Safe SSD Auto-Clean rules
│   │       ├── telemetry.rs                # TelemetrySnapshot, TelemetryEngine (single-owner), calibration
│   │       ├── health.rs                   # HealthReport, HealthEngine (0-100 score, adaptive 0.85×base_mhz)
│   │       ├── tweaks.rs                   # TweaksConfig, SystemSnapshot, TweaksService + RestoreDefaults
│   │       ├── battery_threshold.rs        # BatteryThresholdStatus, clamp 20..75 / 50..95, Smart Care
│   │       ├── screentime.rs               # ScreenTimeEngine (5s sample, 180s idle, 14d retention, 5 cats)
│   │       ├── vendor/
│   │       │   ├── mod.rs                  # VendorTier2Adapter enum/dispatch (Intel | Amd | None)
│   │       │   ├── throttlestop.rs         # ThrottleStop.ini MSR 0x610 writer, discovery, validation
│   │       │   └── ryzenadj.rs             # NEW RyzenAdj argv builder, SKU clamps, discovery, validation
│   │       ├── ai.rs                       # GeminiAdvisor (Interactions + fallback), ClampToSafeBounds, apply
│   │       ├── updater.rs                  # GitHub Releases 24h checker + semver compare
│   │       ├── config.rs                   # Config v2, atomic JSON store, legacy C# migrator
│   │       ├── security.rs                 # HTTPS domain allowlist, path canonicalization guards
│   │       └── service.rs                  # AppService facade consumed by atunner-app & atunner-cli
│   ├── atunner-sys-win/                    # [CARLO] Native Win32/NT/COM/IOCTL/PDH implementations
│   │   └── src/
│   │       ├── lib.rs                      # WinPlatform bundle implementing all atunner-core::ports
│   │       ├── com_mta.rs                  # Dedicated MTA thread (WMI + Task Scheduler 2.0 COM)
│   │       ├── power_win.rs                # powrprof.dll APIs + dynamic Intel DPST display enum
│   │       ├── memory_win.rs               # NtSetSystemInformation #[repr(C)] + size_of tests + WorkingSet
│   │       ├── telemetry_win.rs            # GetSystemTimes, CallNtPowerInformation, PDH, Battery IOCTL
│   │       ├── hardware_win.rs             # Reg BIOS/CPU, Battery IOCTL info, EventLog ID 37, Temp clean
│   │       ├── tweaks_win.rs               # Win32 SCM, Registry, TaskScheduler COM, MSFT_NetTCPSetting
│   │       ├── battery_win.rs              # ThinkPad PWRMGRV + SCM restart + Lenovo_BiosSetting WMI
│   │       ├── activity_win.rs             # GetForegroundWindow, QueryFullProcessImageNameW, GetLastInputInfo
│   │       ├── dpapi.rs                    # CryptProtectData/UnprotectData (v2 entropy + legacy fallback)
│   │       ├── tool_runner.rs              # ExternalToolRunner (Job Object, CREATE_NO_WINDOW, pipe drain)
│   │       ├── ipc.rs                      # SingleInstance Mutex + Focus Event + AttachConsole
│   │       └── shell_win.rs                # Fullscreen probe (SHQueryUserNotificationState) + ShellExecuteW
│   ├── atunner-cli/                        # [CARLO] CLI flag handler (--self-test, --clean)
│   │   └── src/lib.rs
│   └── atunner-app/                        # [ASTRA] Binary "ATunnerCode" (Iced GUI + Tray + Toast + Audio)
│       ├── build.rs                        # winresource: embed app.ico, app.manifest, CARGO_PKG_VERSION
│       └── src/
│           ├── main.rs                     # CLI fast-path -> SingleInstance -> tracing -> iced::daemon
│           ├── theme.rs                    # Clean Slate Dark palette & Iced widget styles
│           ├── state.rs                    # AppState, Page (7), Message, ModalState, ToastState
│           ├── app.rs                      # daemon update/view/subscription/window lifecycle
│           ├── tray.rs                     # tray-icon + muda menu builder & event subscription
│           ├── audio.rs                    # rodio embedded notify.mp3 playback (no %TEMP% extract)
│           ├── widgets/
│           │   ├── mod.rs
│           │   ├── icons.rs                # Brand logo & 24x24 Lucide-style SVG/Canvas icons
│           │   ├── oscilloscope.rs         # Canvas 2D CPU load/GHz/temp graph (60 pts, tiny-skia safe)
│           │   ├── spotlight_tour.rs       # 5-step onboarding overlay
│           │   ├── preset_editor.rs        # In-app modal (PL1/STAPM, PL2/FAST, SST/TCTL, EPP)
│           │   ├── toast_view.rs           # Secondary borderless topmost window (4.5s auto-dismiss)
│           │   └── log_drawer.rs           # Collapsible bottom log strip + ring-buffer viewer
│           └── pages/
│               ├── mod.rs
│               ├── dashboard.rs            # Page 0: Quick modes, Oscilloscope, Auto-Setup, Update banner
│               ├── memory.rs               # Page 1: 8 flags, exclusions, Safe SSD Auto-Clean, Notif toggles
│               ├── cpu_display.rs          # Page 2: Custom AC tuning, Calibration (15s), Intel DPST
│               ├── power_boost.rs          # Page 3: Adaptive Intel ThrottleStop OR AMD RyzenAdj panel
│               ├── tweaks.rs               # Page 4: DiagTrack/SysMain/Throttling/TCP/GameMode/AutoStart/Restore
│               ├── health.rs               # Page 5: Health score, Battery IOCTL, SSD, Repasta, Service Audit
│               └── activity_ai.rs          # Page 6: Screen Time 7d/Top apps + BYOK Gemini Advisor & Apply
├── ATunnerCode-macOS/                      # UNTOUCHED (SwiftUI)
└── docs/                                   # 00-brief, 00-plan, 01-research, 02-architecture
```

---

## 3. Pinned Tech Stack (MIT / Apache-2.0, MSRV 1.92)

| Crate | Version | Features / Config | Purpose |
|---|---|---|---|
| `iced` | `0.14.0` | `default-features = false, features = ["wgpu", "tiny-skia", "crisp", "canvas", "tokio", "svg"]` | GUI (`iced::daemon`), 2D `Canvas`, CPU fallback |
| `tray-icon` | `0.28.0` | `default-features = false` (Windows native) | System tray icon & click events |
| `muda` | `0.22.2` | `default-features = false` | Native Win32 tray context menu |
| `windows` | `0.101.0` | Minimal Win32/WMI/COM/Power/Services/TaskScheduler/Performance/Security/Storage/EventLog features | Zero-CLI native Windows APIs |
| `tokio` | `1.54.2` | `features = ["rt-multi-thread", "sync", "time", "macros"]` | Async tasks, `watch` channels, timers |
| `reqwest` | `0.13.5` | `default-features = false, features = ["json", "rustls"]` | Shared HTTPS client (TLS 1.2+, Gemini & GitHub) |
| `rodio` | `0.23.0` | `default-features = false, features = ["playback", "mp3"]` | In-memory `notify.mp3` playback |
| `serde` / `serde_json` | `1.0.230` / `1` | `derive` | Config v2, Snapshot, ScreenTime, Gemini JSON |
| `thiserror` | `2.0.21` | default | Typed error hierarchy (`AppError`) |
| `tracing` / `tracing-subscriber` / `tracing-appender` | `0.1` / `0.3` / `0.2.6` | `fmt`, `env-filter` | Daily rotating logs (`%LOCALAPPDATA%\ATunnerCode\logs`) + UI ring-buffer |
| `directories` | `6.0.0` | default | `%APPDATA%` & `%LOCALAPPDATA%` resolution |
| `chrono` | `0.4.46` | `serde`, `clock` | Local dates (ScreenTime) & UTC ISO-8601 (UpdateChecker) |
| `bitflags` | `2.13.2` | `serde` | `MemoryArea` 8-bit flags |
| `base64` | `0.23.1` | default | DPAPI blob encoding |
| `url` | `2.5.9` | default | Strict HTTPS URL & host allowlist parsing |
| `rfd` | `0.18.0` | `default-features = false` | Native Windows file picker for `ThrottleStop.exe` / `ryzenadj.exe` |
| `winresource` | `0.1.34` | build-dep (`atunner-app`) | Embed `app.ico`, `app.manifest`, version metadata |

### Release Profile (`Cargo.toml`)
```toml
[profile.release]
opt-level = "s"
lto = "thin"
codegen-units = 1
strip = "symbols"
panic = "abort"
```
No UPX/packers (prevents Windows Defender false positives). Binary name: `ATunnerCode.exe` (via `[[bin]] name = "ATunnerCode"` in `crates/atunner-app/Cargo.toml`).

---

## 4. OS Abstraction Traits (`atunner-core::ports`) & Native Win32 Contracts

All traits are `Send + Sync + 'static` so `atunner-core` is 100% unit-testable with mock implementations.

### 4.1 Core Port Traits
```rust
pub trait PowerBackend: Send + Sync {
    fn get_active_scheme(&self) -> Result<ActivePowerScheme>; // GUID + friendly name via powrprof
    fn read_value(&self, scheme: &str, subgroup: &str, setting: &str, ac: bool) -> Result<u32>;
    fn write_value(&self, scheme: &str, subgroup: &str, setting: &str, ac: bool, value: u32) -> Result<()>;
    fn set_active_scheme(&self, scheme: &str) -> Result<()>;
    fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>>; // Dynamic Intel display class enum
    fn write_intel_dpst(&self, enable: bool) -> Result<Vec<DpstAdapterState>>;
}

pub trait MemoryBackend: Send + Sync {
    fn snapshot(&self) -> Result<MemorySnapshot>;
    fn enable_privileges(&self) -> PrivilegeReport;
    fn trim_working_sets(&self, excluded_lower: &HashSet<String>) -> Result<usize>;
    fn run_memory_list_cmd(&self, cmd: MemoryListCommand) -> Result<()>;
    fn combine_physical_memory(&self) -> Result<u64>; // returns pages_combined
    fn flush_system_file_cache(&self) -> Result<()>;
    fn flush_fixed_volumes(&self) -> Result<usize>;
    fn reconcile_registry_cache(&self) -> Result<()>;
}

pub trait TelemetryBackend: Send + Sync {
    fn system_power_status(&self) -> Result<SystemPowerStatus>;
    fn system_times(&self) -> Result<SystemTimes>;
    fn processor_power_info(&self) -> Result<ProcessorPowerInfo>; // CallNtPowerInformation
    fn pdh_processor_perf_pct(&self) -> Result<Option<f64>>;      // persistent PDH handle
    fn battery_power_draw_w(&self) -> Result<Option<(f64, PowerDrawSource)>>; // IOCTL_BATTERY_QUERY_STATUS
    fn thermal_celsius(&self) -> Result<Option<f64>>;             // MTA WMI 2-layer
}

pub trait HardwareBackend: Send + Sync {
    fn detect_hardware(&self) -> Result<HardwareProfile>;         // Reg + MTA WMI
    fn read_battery_health(&self) -> Result<Option<BatteryHealth>>; // SetupAPI + Battery IOCTL
    fn read_storage_health(&self) -> Result<StorageHealth>;       // Drive space + MTA WMI SMART
    fn count_throttle_events_7d(&self) -> Result<u32>;            // EvtQuery EventID 37
    fn read_os_hygiene(&self) -> Result<OsHygiene>;               // GetTickCount64, Temp bytes, RebootRequired
    fn clean_temp_folders(&self) -> Result<f64>;                  // returns freed MB
}

pub trait TweaksBackend: Send + Sync {
    fn get_service_state(&self, name: &str) -> Result<ServiceState>;
    fn set_service_startup(&self, name: &str, mode: ServiceStartMode, desired_running: bool) -> Result<()>;
    fn read_reg_dword(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<u32>>;
    fn write_reg_dword(&self, hive: RegHive, path: &str, name: &str, val: u32) -> Result<()>;
    fn delete_reg_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()>;
    fn list_active_tcp_interfaces(&self) -> Result<Vec<String>>;
    fn read_tcp_autotuning(&self) -> Result<Option<u32>>;         // MTA WMI MSFT_NetTCPSetting
    fn write_tcp_autotuning(&self, level: u32) -> Result<()>;     // Non-fatal if class missing
    fn is_autostart_enabled(&self, task_name: &str) -> Result<bool>; // MTA Task Scheduler COM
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
    fn encrypt(&self, plaintext: &str) -> Result<String>;           // DPAPI + v2 entropy -> base64
    fn decrypt(&self, ciphertext_b64: &str) -> Result<String>;      // Try v2 entropy, fallback legacy no-entropy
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
```

### 4.2 Zero-Background-CLI Native API Mapping (`atunner-sys-win`)
| Legacy CLI (Eliminated) | Native Win32 / COM Replacement | Notes |
|---|---|---|
| `powercfg /getactivescheme` (4.5s loop) | `PowerGetActiveScheme` + `PowerReadFriendlyName` (`powrprof`) | Zero spawns; < 1ms; fixes `@%SystemRoot%` indirect string bug. |
| `powercfg /setacvalueindex`, `/setdcvalueindex`, `/setactive` (15×/apply) | `PowerWriteACValueIndex` + `PowerWriteDCValueIndex` + `PowerSetActiveScheme` | Read via `PowerReadACValueIndex`/`PowerReadDCValueIndex` (fallback default scheme). Same 7 power GUIDs (`54533251-...`, `44f3beca-...`, `501a4d13-...`). |
| `powercfg /batteryreport /xml` | `SetupDiGetClassDevsW(GUID_DEVCLASS_BATTERY)` → `CreateFileW` → `DeviceIoControl(IOCTL_BATTERY_QUERY_TAG)` → `IOCTL_BATTERY_QUERY_INFORMATION` (`BatteryInformation`, `BatteryDeviceName`) | Zero temp XML; gives `DesignedCapacity`, `FullChargedCapacity`, `CycleCount`, device ID. |
| WMI `BatteryStatus` 2s poll | `DeviceIoControl(IOCTL_BATTERY_QUERY_STATUS)` (`BATTERY_STATUS.Rate` in mW + `BATTERY_DISCHARGING`/`BATTERY_CHARGING`) | Zero `WmiPrvSE` wakeups; falls back to load formula only when `Rate == BATTERY_UNKNOWN_RATE (0x80000000)` or `0`. |
| `sc.exe config` | `OpenSCManagerW` → `OpenServiceW` → `ChangeServiceConfigW` (`SERVICE_DISABLED`/`SERVICE_AUTO_START`) + `ControlService`/`StartServiceW` | Used for `DiagTrack`, `SysMain`, `IBMPMSVC`/`PowerMgr`. |
| `schtasks.exe` (`/Query`, `/Create`, `/Delete`) | Task Scheduler 2.0 COM (`CLSID_TaskScheduler` → `ITaskService::Connect` → `GetFolder("\\")` → `GetTask`/`RegisterTaskDefinition` w/ `TASK_TRIGGER_LOGON` + `TASK_RUNLEVEL_HIGHEST` / `DeleteTask`) | Runs on **MTA COM thread** asynchronously (fixes Bug #12 UI freeze). |
| `netsh int tcp set global autotuninglevel` | WMI COM `root\StandardCimv2` → `MSFT_NetTCPSetting` (`SettingName='Internet'`, `AutoTuningLevelLocal = 4` for `normal`) | On `WBEM_E_INVALID_CLASS` (debloated Windows), log non-fatal warning and continue (zero `netsh.exe` spawn). |
| `PerformanceCounter` | Win32 PDH: `PdhOpenQueryW` → `PdhAddEnglishCounterW(r"\Processor Information(_Total)\% Processor Performance")` → `PdhCollectQueryData` → `PdhGetFormattedCounterValue` | Persistent query handle owned by Telemetry thread; closed on `Drop`. |
| Hardcoded Intel DPST `\0000` | Enumerate `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000..0015`; filter subkeys where `ProviderName` contains `"Intel"` (case-insensitive) | Toggle bit `0x10` of `FeatureTestControl` (`REG_DWORD`) on matched Intel adapter(s) only; fixes Bug #9. |

### 4.3 Exact x64 NT `#[repr(C)]` Structs & `size_of` Assertions (`memory_win.rs`)
> **Critical Fix**: Legacy C# used `Pack = 1` on `SYSTEM_FILECACHE_INFORMATION` (52B instead of 64B on x64), silently failing `NtSetSystemInformation` with `STATUS_INFO_LENGTH_MISMATCH`. Rust MUST use natural C alignment `#[repr(C)]` (no `packed`).

```rust
// Class 21: SystemFileCacheInformation
#[repr(C)]
pub struct SystemFileCacheInformation {
    pub current_size: usize,                                  // offset 0
    pub peak_size: usize,                                     // offset 8
    pub page_fault_count: u32,                                // offset 16 (+4 pad on x64)
    pub minimum_working_set: usize,                           // offset 24 (usize::MAX to flush)
    pub maximum_working_set: usize,                           // offset 32 (usize::MAX to flush)
    pub current_size_including_transition_in_pages: usize,    // offset 40
    pub peak_size_including_transition_in_pages: usize,       // offset 48
    pub transition_repurpose_count: u32,                      // offset 56
    pub flags: u32,                                           // offset 60
} // x64 size = 64 bytes

// Class 130: SystemCombinePhysicalMemoryInformation
#[repr(C)]
pub struct MemoryCombineInformationEx {
    pub handle: *mut core::ffi::c_void,                       // offset 0
    pub pages_combined: usize,                                // offset 8
    pub flags: u32,                                           // offset 16 (+4 tail pad on x64)
} // x64 size = 24 bytes

// Class 80: SystemMemoryListInformation (2=EmptyWorkingSets, 3=FlushModified, 4=PurgeStandby, 5=PurgeLowPriorityStandby)
#[repr(i32)]
pub enum SystemMemoryListCommand {
    EmptyWorkingSets = 2,
    FlushModifiedList = 3,
    PurgeStandbyList = 4,
    PurgeLowPriorityStandbyList = 5,
} // size = 4 bytes

// Class 155: SystemRegistryReconciliationInformation (null ptr, len = 0)
```
**Mandatory CI unit tests** (`#[cfg(target_arch = "x86_64")]`):
- `assert_eq!(size_of::<SystemFileCacheInformation>(), 64);`
- `assert_eq!(size_of::<MemoryCombineInformationEx>(), 24);`
- `assert_eq!(size_of::<SystemMemoryListCommand>(), 4);`
- `assert_eq!(size_of::<ProcessorPowerInformation>(), 24);`

### 4.4 Dedicated MTA COM Worker (`com_mta.rs`)
- Spawned once at startup; calls `CoInitializeEx(None, COINIT_MULTITHREADED)` + `CoInitializeSecurity(...)`.
- Connects lazily & caches `IWbemServices` for 4 namespaces: `root\WMI`, `root\CIMV2`, `root\Microsoft\Windows\Storage`, `root\StandardCimv2`. Reconnects automatically on `RPC_E_DISCONNECTED` / `WBEM_E_TRANSPORT_FAILURE`.
- Holds lazy `ITaskService` (`CLSID_TaskScheduler`).
- All WMI/TaskScheduler calls execute on this thread via `ComCommand` enum + `oneshot::Sender<Result<T>>`. Never called from Iced UI thread.

---

## 5. Vendor Tier-2 Adapters & Clean ExternalToolRunner

**Hard Policy**: Zero bundled Ring-0 kernel drivers. Both Tier-2 tools are optional external binaries supplied/installed by the user.

### 5.1 Shared `ExternalToolRunner` Contract (`tool_runner.rs`)
1. **No Console Flash**: `CommandExt::creation_flags(CREATE_NO_WINDOW)` (`0x0800_0000`).
2. **No Shell / No PATH Hijack**: Require absolute canonical `PathBuf` + explicit `Vec<String>` argv. Reject relative paths, UNC paths (`\\...`), non-`.exe` extensions, and shell metacharacter wrappers (`cmd`/`powershell`).
3. **Anti-Deadlock Concurrent Pipe Drain**: Spawn 2 dedicated reader threads for `stdout` and `stderr` with hard **512 KiB cap per stream** (read & discard excess bytes cleanly without blocking child).
4. **Hard Timeout & Job Object Ownership**: Assign child handle to a Win32 Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. Wait with `timeout` (default `4_000ms` for `ryzenadj.exe`); on timeout or drop, `TerminateJobObject` guarantees zero orphan processes.
5. **Graceful Restart (`ThrottleStop.exe`)**: Enumerate top-level windows matching PID → post `WM_CLOSE` → wait `1_500ms` → fallback `TerminateProcess` → relaunch detached with `working_dir = exe.parent()`.

### 5.2 Intel `ThrottleStopAdapter` (`vendor/throttlestop.rs`)
- **Discovery**: User `settings.throttlestop_path`, else probe `exe_dir\ThrottleStop.exe`, `exe_dir\ThrottleStop\ThrottleStop.exe`, `C:\ThrottleStop\ThrottleStop.exe`, `C:\Program Files\ThrottleStop\ThrottleStop.exe`, `C:\Program Files (x86)\ThrottleStop\ThrottleStop.exe`, `%USERPROFILE%\Downloads\ThrottleStop*\ThrottleStop.exe`.
- **INI Write**: Create `ThrottleStop.ini.bak` once if missing. Clamp `PL1 10..=120`, `PL2 pl1..=160`, `SSTMin 1..=60`, `SSTMax sst_min..=60`, `EPP 0..=255`.
- **Exact MSR `0x610` Encoding** (100% parity with C#):
  - `clamp_bit = if clamp_pl { 0x0001_0000 } else { 0 }`
  - `POWERLIMITEAX = format!("0x{:08X}", 0x00DD_8000u32 | clamp_bit | ((pl1 * 8) & 0x7FFF))`
  - `POWERLIMITEDX = format!("0x{:08X}", 0x0042_8000u32 | clamp_bit | ((pl2 * 8) & 0x7FFF))`
  - `Payload1..4 = format!("0x{:04X}", (sst_max & 0xFF) << 8)`
  - Write atomic temp → rename; remove legacy conflicting keys (`PL1`, `PL2`, `EPP`, `BDPROCHOT`, `C1E`, `DisableTurbo`, `TPL_Enable`, `TurboTimeLimit`, `FIVR_*`).
- **Download UX (Fixes Bug #8)**: No fake ZIP auto-download. Button *"Buka Halaman Resmi ThrottleStop + Panduan Ekstrak"* opens allowlisted `https://www.techpowerup.com/download/techpowerup-throttlestop/` and shows 3-step extract + *"Pilih ThrottleStop.exe..."* picker.

### 5.3 NEW AMD `RyzenAdjAdapter` (`vendor/ryzenadj.rs`)
- **Discovery**: User `settings.ryzenadj_path`, else probe `exe_dir\ryzenadj.exe`, `exe_dir\ryzenadj\ryzenadj.exe`, `C:\ryzenadj\ryzenadj.exe`, `%USERPROFILE%\Downloads\ryzenadj*\ryzenadj.exe`. Validate canonical regular file named `ryzenadj.exe` (case-insensitive).
- **Download UX**: Button *"Buka GitHub Releases RyzenAdj"* opens allowlisted `https://github.com/FlyGoat/RyzenAdj/releases` + *"Pilih ryzenadj.exe..."* picker.
- **SKU Classification & Safety Clamps** (`HardwareProfile::ryzen_sku`):

| `RyzenSkuClass` | Regex Match (`CpuName`) | `STAPM` (W) | `SLOW` PPT (W) | `FAST` PPT (W) | `TCTL` (°C) | Default `TCTL` |
|---|---|---|---|---|---|---|
| `RyzenU` (15W) | Default AMD Ryzen / `\d{4}U\b` | `10..=30` | `12..=35` | `15..=45` | `70..=95` | `85` |
| `RyzenHS` (35W) | `\d{4}HS\b` | `15..=54` | `20..=65` | `25..=80` | `75..=95` | `90` |
| `RyzenH` / `RyzenHX` (45W+) | `\d{4}(H\|HX)\b` | `20..=75` | `25..=90` | `30..=115` | `75..=98` | `92` |

- **Monotonic & Ceiling Invariants**:
  1. If `thermal_ceiling_watts >= 12`: `stapm = min(stapm, ceiling)`, `slow = min(slow, ceiling + 8)`, `fast = min(fast, ceiling + 12)`.
  2. Enforce `stapm_w <= slow_w <= fast_w` after SKU clamping.
- **Exact CLI Invocation** (watts converted to mW = `w * 1000`):
  ```text
  ryzenadj.exe --stapm-limit <stapm_mw> --fast-limit <fast_mw> --slow-limit <slow_mw> --tctl-temp <tctl_c>
  ```
- **Profile & AI Mapping**:
  - From any `EffectivePreset` (`pl1_w`, `pl2_w`): `stapm_w = pl1_w`, `fast_w = pl2_w`, `slow_w = (pl1_w + pl2_w) / 2` (then clamped via `clamp_ryzen_limits(sku, ceiling, ...)`).
  - Triggered on preset apply, manual apply on Power & Boost page, startup auto-apply (if `auto_apply_ryzenadj_on_startup`), 15s Thermal Calibration, and **Apply AI Recommendation**.

---

## 6. Persistence: Config v2, Legacy Migrator & System Snapshot

### 6.1 Storage Paths & Atomic Writes
- **Config Dir**: `%APPDATA%\ATunnerCode\` (`directories::BaseDirs::config_dir().join("ATunnerCode")`)
  - `settings.json` (Config v2)
  - `screentime.json` (14-day local usage)
  - `snapshot.json` (Initial Windows System Snapshot)
- **Logs Dir**: `%LOCALAPPDATA%\ATunnerCode\logs\` (`atunner.YYYY-MM-DD.log`, 7-file rotation).
- **Atomic Write**: Write UTF-8 JSON to `<path>.tmp.<pid>` → `File::sync_all()` → Windows atomic replace (`ReplaceFileW` if target exists, else `std::fs::rename`). Zero partial/corrupted files on crash.

### 6.2 `settings.json` Schema (v2)
```json
{
  "version": 2,
  "auto_clean_enabled": true,
  "auto_clean_interval_minutes": 5,
  "auto_clean_threshold_percent": 75,
  "safe_auto_clean_ssd_mode": true,
  "notify_on_auto_clean": true,
  "notify_on_manual_clean": true,
  "use_modern_toast": true,
  "use_tray_balloon": false,
  "selected_memory_areas": 59,
  "excluded_processes": ["Idle","System","Registry","smss","csrss","wininit","services","lsass","svchost","Memory Compression","dwm","ATunnerCode","T480sTuner"],
  "throttlestop_path": "",
  "auto_apply_throttlestop_on_startup": true,
  "ryzenadj_path": "",
  "auto_apply_ryzenadj_on_startup": true,
  "ryzen_tctl_temp_c": 85,
  "last_profile": "BalancedDaily",
  "last_ac_profile": "BalancedDaily",
  "auto_switch_on_battery": true,
  "last_pl1_watts": 25,
  "last_pl2_watts": 44,
  "last_sst_min": 1,
  "last_sst_max": 42,
  "last_ts_epp": 90,
  "last_sync_mmio": true,
  "last_clamp_pl": false,
  "thermal_ceiling_watts": 0,
  "battery_care_alert_enabled": true,
  "battery_care_start_pct": 25,
  "battery_care_stop_pct": 80,
  "screen_time_enabled": true,
  "encrypted_gemini_api_key": "",
  "check_updates_on_startup": true,
  "last_update_check_utc": "",
  "has_completed_tour": false,
  "minimize_to_tray": true,
  "custom_presets": {
    "BalancedDaily": { "pl1_watts": 25, "pl2_watts": 44, "sst_min": 1, "sst_max": 42, "ts_epp": 90, "win_epp": 35, "tctl_temp_c": 85 }
  }
}
```
*(Note: `selected_memory_areas = 59` = `WorkingSet(1) | StandbyList(2) | ModifiedPageList(8) | CombinedPageList(16) | SystemFileCache(32)` — exact C# default.)*

### 6.3 `screentime.json` Schema (v2)
```json
{
  "version": 2,
  "days": [
    {
      "date": "2026-12-16",
      "total_seconds": 3600,
      "ac_seconds": 2400,
      "battery_seconds": 1200,
      "category_seconds": { "Work / Coding": 2500, "Media / Browsing": 1100 },
      "app_seconds": { "Code": 2100, "chrome": 1100 }
    }
  ]
}
```

### 6.4 `snapshot.json` Schema (Initial Windows System Snapshot — Fixes Bug #7)
Captured **once** before the first mutation (Power profile, DPST, or System Tweaks) if `snapshot.json` does not exist:
```json
{
  "version": 1,
  "captured_utc": "2026-12-16T03:00:00Z",
  "active_scheme_guid": "381b4222-f694-41f0-9685-ff5bb260df2e",
  "power_values": [
    { "subgroup": "54533251-...", "setting": "be337238-...", "ac": 2, "dc": 2 }
  ],
  "services": { "DiagTrack": "auto", "SysMain": "auto" },
  "registry": {
    "allow_telemetry": null,
    "power_throttling_off": null,
    "allow_auto_game_mode": 1,
    "auto_game_mode_enabled": 1,
    "intel_dpst": [{ "subkey": "0001", "feature_test_control": 37376 }],
    "tcp_interfaces": [{ "guid": "{...}", "tcp_ack_frequency": null, "tcp_no_delay": null }]
  },
  "tcp_autotuning_level": 4
}
```
`RestoreDefaults()` restores every recorded field (deleting registry values that were originally `null`), restores `AutoTuningLevelLocal` via WMI if captured, restores `DiagTrack`/`SysMain` startup types, restores `PowerThrottlingOff`, `AllowTelemetry`, `GameBar`, Nagle keys, DPST, and Power Plan values.

### 6.5 One-Time Legacy Migrator & DPAPI Compatibility
1. Runs on startup **only if** `%APPDATA%\ATunnerCode\settings.json` is absent.
2. Probes `exe_dir\ATunnerCode.settings.json`, then `exe_dir\T480sTuner.settings.json` (PascalCase JSON deserialized via `LegacyAppSettings`).
3. If `EncryptedGeminiApiKey` is non-empty: calls `SecretStore::decrypt()` which tries v2 entropy (`b"ATunnerCode.v2.DPAPI.Entropy"`), falls back to `None` entropy (exact .NET `ProtectedData.Protect(bytes, null, CurrentUser)` wire format), then re-encrypts with v2 entropy.
4. Migrates `exe_dir\ATunnerCode.screentime.json` if `%APPDATA%\ATunnerCode\screentime.json` is absent.
5. Saves atomically to `%APPDATA%\ATunnerCode\`. Legacy files are left untouched (safe rollback).

---

## 7. Iced GUI & Daemon Architecture (`atunner-app`) — Parallel Stage 3 Contract

### 7.1 `AppService` Facade (`atunner-core::service`) — Carlo ↔ Astra Boundary
Carlo exposes `Arc<AppService>` with non-blocking async/sync methods so Astra writes zero Win32/WMI/JSON logic:
```rust
impl AppService {
    pub fn hardware(&self) -> &HardwareProfile;
    pub fn settings(&self) -> AppSettings;
    pub fn update_settings(&self, f: impl FnOnce(&mut AppSettings)) -> Result<AppSettings>;
    pub fn telemetry_rx(&self) -> tokio::sync::watch::Receiver<TelemetrySnapshot>;
    pub fn set_window_visible(&self, visible: bool); // drives adaptive telemetry cadence
    pub async fn detect_live_power_state(&self, is_on_ac: bool) -> Result<LivePowerState>;
    pub async fn apply_power_profile(&self, profile: PowerProfile) -> Result<ApplyReport>;
    pub async fn apply_custom_ac(&self, cfg: CustomAcTuning) -> Result<String>;
    pub async fn set_intel_dpst(&self, enable: bool) -> Result<String>;
    pub async fn clean_memory(&self, areas: MemoryArea, trigger: CleanTrigger, progress: mpsc::Sender<TaskProgress>) -> Result<MemoryCleanResult>;
    pub async fn apply_vendor_tuning(&self, req: VendorTuningRequest) -> Result<String>; // Intel ThrottleStop OR AMD RyzenAdj
    pub fn vendor_status(&self) -> VendorAdapterStatus;
    pub async fn run_thermal_calibration(&self, progress: mpsc::Sender<TaskProgress>) -> Result<u32>;
    pub async fn apply_tweaks(&self, cfg: TweaksSelection) -> Result<Vec<String>>;
    pub async fn restore_defaults(&self) -> Result<Vec<String>>;
    pub async fn query_autostart(&self) -> Result<bool>;
    pub async fn set_autostart(&self, enable: bool) -> Result<String>;
    pub async fn collect_health_report(&self) -> Result<HealthReport>;
    pub async fn clean_temp_folders(&self) -> Result<f64>;
    pub async fn detect_battery_threshold(&self) -> Result<BatteryThresholdStatus>;
    pub async fn apply_battery_threshold(&self, enable: bool, start: u8, stop: u8) -> Result<String>;
    pub fn screen_time_today(&self) -> ScreenTimeTodayView;
    pub fn screen_time_7d_summary(&self) -> ScreenTimeSummary;
    pub fn reset_screen_time_today(&self) -> Result<()>;
    pub fn save_gemini_api_key(&self, plain_key: &str) -> Result<()>;
    pub fn has_gemini_api_key(&self) -> bool;
    pub async fn request_ai_recommendation(&self) -> Result<AiPresetRecommendation>;
    pub async fn apply_ai_recommendation(&self, rec: &AiPresetRecommendation) -> Result<ApplyReport>; // FIXES BUG #6!
    pub async fn check_updates(&self) -> Result<UpdateCheckResult>;
    pub fn run_safe_auto_setup(&self) -> Result<ApplyReport>;
    pub fn open_official_url(&self, target: OfficialUrl) -> Result<()>;
    pub fn is_user_in_fullscreen(&self) -> bool;
}
```

### 7.2 `iced::daemon` Multi-Window & Tray Lifecycle
- **Windows**:
  - `main_window: Option<window::Id>`: `1160 × 760` (min `960 × 640`), dark titlebar (`DWMWA_USE_IMMERSIVE_DARK_MODE`). On close request when `settings.minimize_to_tray == true`, call `window::close(main_id)` while keeping daemon alive (~6–12 MB RAM) and notify `service.set_window_visible(false)`.
  - `toast_window: Option<window::Id>`: `388 × 110`, `decorations: false`, `transparent: true`, `level: AlwaysOnTop`, bottom-right of primary work area, auto-closes after `4.5s`. Suppressed when `service.is_user_in_fullscreen()` returns `true` (audio also suppressed in fullscreen).
- **Tray (`tray.rs`)**: Exact menu parity — `"Buka ATunnerCode"`, `"Bersihkan RAM Sekarang"`, separator, `"Mode: Hemat Baterai"`, `"Mode: Harian Seimbang"`, `"Mode: Performa / Gaming"`, `"Mode: Overclock Sustained"`, separator, `"Keluar"`. Polled via Iced `Subscription` (`50ms` lightweight channel bridge from `TrayIconEvent`/`MenuEvent` + `SingleInstanceIpc` focus event).
- **Embedded Audio (`audio.rs`)**: `include_bytes!("../../../assets/windows/notify.mp3")` played via `rodio::Decoder::new(Cursor::new(BYTES))` on a reusable non-blocking audio thread (zero `%TEMP%` extraction!).

### 7.3 Clean Slate Dark Theme Tokens (`theme.rs`)
Exact palette from `ModernTheme.cs`:
| Token | Hex | Role |
|---|---|---|
| `BG_CANVAS` | `#11151C` | Main content canvas |
| `BG_SIDEBAR` | `#151B24` | Left 220px sidebar |
| `BG_CARD` | `#19202B` | Primary cards |
| `BG_CARD_ELEVATED` | `#222B3A` | Hover / modal / secondary buttons |
| `BG_INPUT` | `#10141B` | Text inputs, progress tracks |
| `BORDER_SUBTLE` / `BORDER_HOVER` | `#273142` / `#3B4961` | 1px borders (`radius: 8–10`) |
| `TEXT_PRIMARY` / `SECONDARY` / `MUTED` | `#F8FAFC` / `#94A3B8` / `#64748B` | Hierarchy (AA contrast >= 5.5:1 on cards) |
| `ACCENT_VOLT` / `BLUE` / `GREEN` / `AMBER` / `RED` | `#3B82F6` / `#38BDF8` / `#10B981` / `#F59E0B` / `#F43F5E` | Primary actions, telemetry, healthy, warn, danger/throttle |

### 7.4 Unidirectional `Page` & `Message` Contract (`state.rs`)
- **7 Pages**: `Dashboard`, `Memory`, `CpuDisplay`, `PowerBoost` (renders Intel ThrottleStop controls when `hw.cpu_vendor == Intel`, AMD RyzenAdj controls when `hw.cpu_vendor == Amd`, plus clear status badge), `SystemTweaks`, `Health`, `ActivityAi`.
- **Key `Message` groups**:
  - Navigation & Window: `SelectPage(Page)`, `WindowOpened(window::Id)`, `WindowCloseRequested(window::Id)`, `TrayAction(TrayCmd)`, `SingleInstanceWake`, `ToggleLogDrawer`, `DismissToast`
  - Telemetry & Background: `TelemetryTick(TelemetrySnapshot)`, `LivePowerUpdated(LivePowerState)`, `TaskProgress(TaskProgress)`, `TaskFinished(Result<String, String>)`, `UpdateChecked(UpdateCheckResult)`
  - Actions: `ApplyProfile(PowerProfile)`, `OpenPresetEditor(PowerProfile)`, `SavePresetOverride(...)`, `ResetPresetOverride(PowerProfile)`, `RunMemoryClean(CleanTrigger)`, `SaveMemorySettings(...)`, `ApplyCustomAc(...)`, `ToggleDpst(bool)`, `StartCalibration`, `PickVendorBinary`, `ApplyVendorTuning`, `OpenOfficialUrl(OfficialUrl)`, `ApplyTweaks`, `RestoreDefaults`, `ToggleAutoStart(bool)`, `RefreshHealth`, `CleanTemp`, `ApplyBatteryThreshold`, `ResetScreenTime`, `SaveGeminiKey`, `RequestAiAdvice`, `ApplyAiAdvice`, `RunSafeAutoSetup`
  - Spotlight Tour: `StartTour(usize)`, `NextTourStep`, `PrevTourStep`, `FinishTour`

### 7.5 Custom Widgets (`widgets/`)
1. **`oscilloscope.rs`**: `iced::widget::Canvas` plotting 60-sample ring buffer (`cpu_load_pct` blue fill/line, `freq_ghz` cyan, `temp_c` amber/red), horizontal gridlines, tabular numeric legend (`Font::MONOSPACE` / tabular alignment). Works cleanly on both `wgpu` and `tiny-skia` software fallback.
2. **`spotlight_tour.rs`**: 5-step modal/overlay matching C# steps (`1/5` CPU & Temp → `2/5` Power Modes → `3/5` 1-Click Auto-Setup → `4/5` RAM Clean → `5/5` Health & Gemini AI), `Esc` to dismiss, persists `has_completed_tour = true`.
3. **`preset_editor.rs`**: Centered modal overlay editing `PL1/STAPM (W)`, `PL2/FAST (W)`, `SST Min/Max` (Intel) or `TCTL °C` (AMD), `Vendor EPP (0-255)`, `Windows EPP (0-100%)` with live clamping, **Reset Default**, **Batal**, **Simpan Preset**.

---

## 8. Security, Validation, A11y & Acceptance Criteria

### 8.1 Security & Validation Baseline
- **HTTPS Domain Allowlist (`security.rs`)**: `url::Url::parse` MUST enforce `scheme == "https"` and exact host in `["github.com", "api.github.com", "generativelanguage.googleapis.com", "www.techpowerup.com"]`. Applied to both `reqwest` and `ShellExecuteW`.
- **Single Shared `reqwest::Client`**: Built once with `rustls`, TLS 1.2+, explicit timeouts (`25s` Gemini, `6s` GitHub), unified `User-Agent: ATunnerCode/<CARGO_PKG_VERSION>`.
- **BYOK Secret Protection**: Gemini API key never logged (`tracing` redaction), encrypted at rest with DPAPI + v2 entropy, zero plaintext temp files.
- **No Silent Error Swallows**: All `Result` errors mapped via `thiserror`, logged to `tracing` (file + UI Log Drawer), and surfaced cleanly in UI banners/toasts.
- **Safety Clamping**: All AI recommendations (`Apply AI` bug #6 fix) pass `clamp_to_safe_bounds(hw, rec)` before writing to active preset override, Tier-1 Windows power scheme, Tier-2 vendor adapter (`ThrottleStop` or `RyzenAdj`), and `auto_clean_threshold_percent (60..=90)`.

### 8.2 Accessibility & UX Baseline
- High-contrast Clean Slate Dark palette (`#F8FAFC` / `#94A3B8` on `#11151C` / `#19202B`).
- Full keyboard accessibility: `Tab` focus indicators (`#3B82F6`), `Esc` closes Preset Editor & Spotlight Tour, `Enter` submits active form.
- DPI scaling verified at **100%, 125%, 150%** with scrollable page containers and zero text clipping.
- Tabular numeric alignment on all live telemetry readouts (`GHz`, `%`, `°C`, `W`, `GB`) to eliminate layout jitter.

### 8.3 Acceptance Criteria & 13-Bug Closure Checklist
| Gate | Requirement | Owner |
|---|---|---|
| **Zero Background CLI** | `grep` confirms zero `powercfg`, `sc.exe`, `schtasks`, `netsh` spawns anywhere in `crates/` (Fixes Bugs #1, #2, #3-battery, #12). | Carlo / Kennedy |
| **Clean External Runner** | Unit tests verify `CREATE_NO_WINDOW`, abs path + argv validation, concurrent 512 KB pipe drain, timeout kill + Job Object (Fixes Bug #3). | Carlo |
| **NT Struct Alignment** | `size_of` unit tests pass (`64B`, `24B`, `4B`, `24B`) + `--clean` works without `STATUS_INFO_LENGTH_MISMATCH`. | Carlo |
| **Telemetry & Health Accuracy** | Single-owner `TelemetryEngine` concurrent read test passes (Bug #5); native Battery IOCTL + adaptive tray cadence (Bug #4); AC throttle threshold uses `0.85 * base_mhz` (Bug #13). | Carlo |
| **AI Apply Fixed** | Unit test verifies `apply_ai_recommendation()` applies clamped `PL1`/`PL2`/`EPP` to active preset & vendor adapter (Intel/AMD) + profile + RAM threshold (Bug #6). | Carlo |
| **Complete Snapshot & Restore** | Round-trip test proves `RestoreDefaults()` restores all services, registry keys (`AllowTelemetry`, `GameBar`, `PowerThrottlingOff`, Nagle, DPST), power values, and TCP autotuning (Bug #7). | Carlo |
| **Dynamic Intel DPST** | Mock registry multi-GPU test proves Intel adapter discovered at `\0001` when `\0000` is NVIDIA/AMD (Bug #9). | Carlo |
| **RyzenAdj + Honest ThrottleStop** | Unit tests verify RyzenAdj SKU clamps + mW argv builder; ThrottleStop uses allowlisted official URL only (Bug #8). | Carlo / Astra |
| **Atomic Config v2 + Migrator** | Tests verify atomic `.tmp`→rename in `%APPDATA%\ATunnerCode\` + legacy C# settings/screentime/DPAPI migration (Bug #11). | Carlo |
| **CLI AttachConsole** | `ATunnerCode.exe --self-test` & `--clean` print cleanly to parent PowerShell/cmd stdout (Bug #10). | Carlo / Kennedy |
| **Zero Legacy Drift** | Unified Cargo workspace version (`2.2.0`), zero `T480sTuner` UI/code strings outside legacy migrator (Bug #13). | Carlo / Astra |
| **Iced UI Parity & Build** | All 7 pages, Oscilloscope `Canvas`, 5-step Tour, Preset Editor modal, Tray, fullscreen Toast + audio wired; `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --release` → `ATunnerCode.exe` + `SHA256SUMS.txt`; `ATunnerCode-macOS/` untouched. | Astra / Carlo / Kennedy |
