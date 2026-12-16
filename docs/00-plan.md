# 00-plan — ATunnerCode Windows Rust Migration (Stage 2–4)

- **Source Brief**: `docs/00-brief.md` | **Stage 1 Research**: `docs/01-research.md` ([NEX-5](/NEX/issues/NEX-5#document-report))
- **Tracking Issue**: [NEX-6](/NEX/issues/NEX-6) | **Repo**: `AryaaaRpl/ATunnerCode` (`main`)
- **Stage 1 Status**: DONE (Venta skipped — proceed directly to Stage 2 Celoz).

---

## 1. MVP Scope (Locked Decisions)

### In Scope (v1)
- **Platform**: Windows x64 first — replace `ATunnerCode/` (C# WPF) with Rust Cargo workspace (`atunner-core`, `atunner-sys-win`, `atunner-cli`, `atunner-app`).
- **UI Stack**: Pure Rust **Iced** (`iced::daemon` + `tray-icon` + `muda`), MIT-compatible, zero WebView2, `Canvas` 2D oscilloscope with `tiny-skia` software fallback, Clean Slate Dark palette (`#11151C`/`#151B24`/`#19202B`/`#3B82F6`/`#F43F5E`/`#10B981`/`#F59E0B`), 5-step Spotlight Tour overlay, Preset Editor modal, fullscreen-aware Toast + embedded `notify.mp3` (`include_bytes!`).
- **UAC & Single Instance**: Single elevated `.exe` (`requireAdministrator` + `PerMonitorV2` DPI manifest via `winresource`), single-instance Named Pipe/Event focus restore.
- **100% Windows Feature Parity**:
  - Hardware profiler (Intel/AMD CPU, GPU, RAM, BIOS/OEM, adaptive `BaselineTdpWatts`)
  - Live telemetry (CPU load/freq via Win32/PDH, thermal via persistent MTA COM WMI, battery power draw via `IOCTL_BATTERY_QUERY_STATUS`)
  - 4 adaptive power presets + custom AC tuning + preset override + thermal ceiling + dynamic Intel DPST
  - Native NT Memory Engine (8 flags, exclusion list, Safe Auto-Clean SSD mode)
  - Vendor Tier-2 adapters: optional external `ThrottleStop.exe` (Intel) + **NEW optional external `ryzenadj.exe`** (AMD Ryzen `STAPM`/`FAST`/`SLOW` PPT + `TCTL` temp limit, hardware-clamped, zero bundled Ring-0 drivers) + ThinkPad OEM battery charge threshold (`PWRMGRV`/WMI)
  - System Tweaks (`DiagTrack`, `SysMain`, `PowerThrottlingOff`, TCP Nagle/Autotuning, Game Mode, Task Scheduler Auto-Run) + initial Windows **System Snapshot** & 100% reversible `RestoreDefaults()`
  - Hardware Health Engine (0–100 score, native Battery IOCTL wear/cycles, SSD SMART, Event ID 37, adaptive AC throttle threshold, temp cleaner)
  - Privacy-first Screen Time tracker (5s `GetForegroundWindow`/`GetLastInputInfo`, 14-day retention)
  - Gemini AI Advisor (BYOK DPAPI encrypted, structured JSON, safety clamping, working **"Terapkan Saran AI"** applying `PL1`/`PL2`/`EPP` + profile + RAM threshold)
  - CLI `--self-test` & `--clean` with `AttachConsole(ATTACH_PARENT_PROCESS)`
  - GitHub Releases Update Checker (1×/24h, allowlisted `https://` URL open)
- **Zero Background CLI**: Eliminate 100% of `powercfg.exe`, `sc.exe`, `schtasks.exe`, `netsh.exe` via native Win32/COM/IOCTL/PDH (`windows` crate + dedicated MTA COM worker thread).
- **Persistence & Migration**: Atomic JSON writes in `%APPDATA%\ATunnerCode\` (`version: 2`) + one-time legacy migrator (`ATunnerCode.settings.json`, `T480sTuner.settings.json`, `ATunnerCode.screentime.json`, DPAPI-compatible) + daily rotating logs in `%LOCALAPPDATA%\ATunnerCode\logs`.
- **Distribution & CI**: GitHub Actions `windows-latest` building single portable `ATunnerCode.exe` + `SHA256SUMS.txt` (no UPX/packers), running `cargo test` + `cargo clippy -- -D warnings`.

### Out of Scope (v1 — YAGNI)
- Migrating `ATunnerCode-macOS/` (leave SwiftUI codebase completely untouched)
- MSI/NSIS installer or Windows Service privilege separation
- Bundling third-party Ring-0 kernel drivers (e.g., `WinRing0`, `ThrottleStop.sys`)
- ThinkPad BIOS WMI Fn-Ctrl/keyboard backlight controls (deferred post-v1)

---

## 2. 13 Audit Bugs Acceptance Matrix (Must-Fix)

| # | Bug (from `docs/01-research.md` §1.3) | Required Rust Fix | Verification Gate |
|---|---|---|---|
| 1 | 4.5s `powercfg /getactivescheme` loop | `PowerGetActiveScheme` + `PowerReadFriendlyName` (`powrprof`) | Zero `powercfg` spawns in code/tests |
| 2 | 15× `powercfg` per profile apply | `PowerWriteACValueIndex`/`DC` + `PowerSetActiveScheme` | Unit test w/ mock `PowerBackend` |
| 3 | Pipe deadlock & ignored timeout | Concurrent stdout/stderr drain (512 KB cap) + timeout + Job Object | Unit test on `ExternalToolRunner` |
| 4 | Heavy 2s WMI polling (`WmiPrvSE`) | Native `IOCTL_BATTERY_QUERY_STATUS` + persistent MTA WMI w/ adaptive tray cadence | Architecture + code audit |
| 5 | CPU delta race & unsynced cached fields | Single-owner `TelemetryEngine` thread + `watch`/atomic snapshot | Unit test concurrent reads |
| 6 | "Terapkan Saran AI" ignores PL1/PL2/EPP | Apply clamped `PL1`/`PL2`/`EPP` to active preset & vendor adapter + profile + RAM threshold | Unit test `apply_ai_recommendation` |
| 7 | Incomplete `RestoreDefaults()` | Persist initial Windows System Snapshot before first tweak; restore all keys/services/TCP/GameMode | Snapshot/restore round-trip test |
| 8 | Broken ThrottleStop ZIP auto-download | Replace with honest allowlisted `https://` official download link + extract guide | URL allowlist test + UI check |
| 9 | Hardcoded Intel DPST `\0000` | Dynamically enumerate Display Class subkeys matching `ProviderName` containing `"Intel"` | Unit test multi-GPU enum |
| 10 | Silent `--self-test` / `--clean` | Call `AttachConsole(ATTACH_PARENT_PROCESS)` on CLI flags before stdout | CI `--self-test` stdout check |
| 11 | Non-atomic `BaseDirectory` config writes | Atomic `.tmp` → `sync_all` → `rename` in `%APPDATA%\ATunnerCode\` + legacy migrator | Migrator + atomic write test |
| 12 | Startup UI thread blocking (`schtasks`) | Async/background Task Scheduler COM check via MTA worker | Non-blocking startup audit |
| 13 | Hardcoded `1.85 GHz` throttle & version/T480s drift | Adaptive `0.85 × base_mhz`, unified Cargo workspace version, zero `T480sTuner` UI/code leakage (except migrator) | Unit test + grep audit |

---

## 3. Stage Milestones & Pipeline

| Stage | Owner | Deliverable | Exit Criteria |
|---|---|---|---|
| **Stage 1** | Venta | `docs/01-research.md` ([NEX-5](/NEX/issues/NEX-5#document-report)) | **DONE** |
| **Stage 2** | **Celoz** (Architect) | `docs/02-architecture.md` | Crate layout, all OS/vendor traits (incl. `RyzenAdj`), NT `#[repr(C)]` contracts, MTA COM design, Iced state/message/page contracts, config v2 schema, task split for Carlo + Astra |
| **Stage 3A** | **Carlo** (Backend) | `atunner-core`, `atunner-sys-win`, `atunner-cli`, `.github/workflows/build.yml` | Compiles clean, `cargo test` & NT struct size assertions pass, `cargo clippy -- -D warnings`, zero background CLI, RyzenAdj + ThrottleStop clean runner |
| **Stage 3B** | **Astra** (Frontend) | `atunner-app` (Iced GUI, 7 pages, Oscilloscope `Canvas`, Spotlight Tour, Preset Editor modal, tray, fullscreen Toast, audio) | Full feature parity wired to `atunner-core`/`atunner-sys-win`, Clean Slate Dark theme, `cargo clippy -- -D warnings`, DPI 100–150% clean |
| **Stage 4** | **Kennedy** (QA) | QA Report → **Gekko** | Verified `cargo build --release` (`ATunnerCode.exe` + `SHA256SUMS.txt`), `cargo test`, `cargo clippy -- -D warnings`, all 13 audit bugs closed, zero background CLI verified, `ATunnerCode-macOS/` untouched |

---

## 4. Focused Architecture Requirements for Celoz (Stage 2)

Celoz must resolve and specify in `docs/02-architecture.md`:
1. **Workspace Layout**: Exact Cargo workspace structure replacing `ATunnerCode/` C# while preserving `ATunnerCode-macOS/` untouched, resource embedding (`app.ico`, `app.manifest`, `notify.mp3`), and single release binary output `ATunnerCode.exe`.
2. **OS Abstraction Traits (`atunner-core` ↔ `atunner-sys-win`)**: Trait boundaries for `PowerBackend`, `MemoryBackend`, `TelemetryBackend`, `HardwareBackend`, `TweaksBackend`, `BatteryThresholdBackend`, `SecretStore` (DPAPI w/ legacy fallback), `ExternalToolRunner`, and `SingleInstanceIpc` so `atunner-core` is 100% unit-testable via mocks.
3. **Dedicated MTA COM & Native API Contracts**:
   - Thread model for `COINIT_MULTITHREADED` worker (`ITaskService`, `IWbemServices` for thermal, SMART, Lenovo BIOS, `MSFT_NetTCPSetting` with graceful non-fatal handling on debloated Windows).
   - Exact x64 `#[repr(C)]` layouts + `size_of` test targets for `NtSetSystemInformation` structs (`SYSTEM_FILECACHE_INFORMATION`, `MEMORY_COMBINE_INFORMATION_EX`, `SYSTEM_MEMORY_LIST_COMMAND`).
   - Native Battery IOCTL (`IOCTL_BATTERY_QUERY_TAG`/`INFORMATION`/`STATUS`) & PDH counter query lifecycle.
4. **New `RyzenAdj` Tier-2 Adapter Spec**:
   - External optional `ryzenadj.exe` discovery & user-configured path validation (no bundled Ring-0 drivers).
   - CLI argument mapping (`--stapm-limit`, `--fast-limit`, `--slow-limit`, `--tctl-temp` in mW/°C) + hardware-clamped safety bounds per Ryzen SKU (`U`/`H`/`HS`/`HX`) + profile/AI apply integration.
   - Shared `ExternalToolRunner` contract for `ThrottleStop.exe` & `ryzenadj.exe`: `CREATE_NO_WINDOW`, abs path + argv array, concurrent stdout/stderr drain (512 KB cap), timeout, Win32 Job Object (`KILL_ON_JOB_CLOSE`), graceful `WM_CLOSE` restart for ThrottleStop.
5. **Iced UI & Daemon Architecture (`atunner-app`)**:
   - Pin exact compatible crate versions (`iced`, `tray-icon`, `muda`, `windows`, `rodio`, `reqwest`, `tracing`, `thiserror`, `directories`, `winresource`).
   - `iced::daemon` multi-window lifecycle (main window hide/destroy on tray minimize, secondary borderless fullscreen-aware Toast, single-instance IPC wake).
   - Unidirectional `State` / `Message` / `Subscription` contract separating Carlo's backend service API from Astra's 7 pages + `Canvas` oscilloscope + 5-step Spotlight Tour + Preset Editor modal so Stage 3A & 3B can run cleanly in parallel.
6. **Config v2, Legacy Migrator & System Snapshot**: Exact JSON schema for `%APPDATA%\ATunnerCode\settings.json`, `screentime.json`, and `snapshot.json`, plus one-time migration rules from C# files and DPAPI entropy handling (decrypt legacy no-entropy → re-encrypt with app entropy).
7. **Security, Validation & A11y Baseline**: HTTPS domain allowlist (`github.com`, `api.github.com`, `generativelanguage.googleapis.com`, `www.techpowerup.com`), zero silent error swallows, keyboard navigation & readable contrast on Clean Slate Dark theme.

---

## 5. Token Budget & Handoff Guardrail

- **Compact Handoffs**: Every Paperclip issue description & handoff comment **<= 1,500 chars**; store detailed specs in `docs/*.md` (`docs/00-brief.md`, `docs/00-plan.md`, `docs/01-research.md`, `docs/02-architecture.md`).
- **No Raw Doc Pasting**: Reference file paths and clickable Paperclip issue links only.
- **No Unrequested Scope**: Enforce YAGNI; never drop validation, error handling, security, or accessibility requirements.
