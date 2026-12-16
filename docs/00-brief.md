# 00-brief — ATunnerCode Windows Rust Migration

- **Repo**: `https://github.com/AryaaaRpl/ATunnerCode.git` (`main`)
- **Stage 1 Research**: [NEX-5](/NEX/issues/NEX-5#document-report) (completed by Venta; 13 bugs & full subprocess audit recorded)
- **Status**: Decisions locked by user (`comment 535cd5ac-99e7-4b01-8b9b-3ef698a13aa5`). Ready for Stage 2 Architecture → Implementation → QA.

## 1. Locked User Decisions
1. **Platform Scope**: **Windows-first** — replace C#/.NET Framework 4.0 WPF (`ATunnerCode/`) with Rust. Leave `ATunnerCode-macOS/` (SwiftUI) untouched for future phase.
2. **UI Stack**: **Iced** (`iced::daemon` + `tray-icon` + `muda`) — pure Rust, MIT-compatible, zero WebView2 (~6–12 MB tray / ~20–35 MB open), `Canvas` oscilloscope + `tiny-skia` software fallback.
3. **UAC Model**: Single elevated `.exe` with `requireAdministrator` manifest (same trust model as existing Windows app).
4. **v1 Feature Scope**: **100% parity** with existing Windows features + **new `RyzenAdj` adapter** for AMD Ryzen Tier-2 power/TDP limits (`STAPM` / `FAST` / `SLOW` PPT, `TCTL` temp limit).
5. **Distribution**: Single portable `ATunnerCode.exe` + `SHA256SUMS.txt` only (no MSI/NSIS installer).

## 2. MVP Feature Scope (Parity + RyzenAdj + Audit Fixes)
- **Cargo Workspace**: `atunner-core` (pure domain/engines/unit-testable), `atunner-sys-win` (Win32/NT/COM/IOCTL/PDH/DPAPI/SCM/TaskScheduler/PowerProf + vendor adapters), `atunner-cli` (`--self-test`, `--clean` with `AttachConsole`), `atunner-app` (Iced GUI + tray + fullscreen-aware toast + embedded audio).
- **Full Windows Parity**:
  - Hardware auto-detect & capability profiling (Intel + AMD Ryzen + GPU + RAM + BIOS/OEM)
  - Live CPU / Thermal / Battery / Power Draw telemetry & 2D oscilloscope (`Canvas`)
  - 4 adaptive power presets (`BatteryEco`, `BalancedDaily`, `PerformanceGaming`, `OverclockSustained`), custom AC tuning, preset editor/override, thermal ceiling clamp, dynamic Intel DPST toggle
  - Native NT Memory Engine (all 8 flags, exclusion list, Safe Auto-Clean SSD mode)
  - Vendor Tier-2 adapters:
    - **Intel**: optional external `ThrottleStop.exe` (`ThrottleStop.ini` + `.bak`, graceful restart, honest download link)
    - **AMD Ryzen (NEW)**: optional external `ryzenadj.exe` adapter (`--stapm-limit`, `--fast-limit`, `--slow-limit`, `--tctl-temp`) with hardware-clamped safety bounds & clean execution — **no bundled Ring-0 kernel driver**
    - **ThinkPad OEM**: battery charge threshold (`PWRMGRV` / WMI)
  - System Tweaks (`DiagTrack`, `SysMain`, `PowerThrottlingOff`, TCP Nagle/Autotuning, Game Mode, Auto-Run via Task Scheduler) + complete `RestoreDefaults()` with initial snapshot backup
  - Hardware Health Engine & scoring (battery wear/cycles via IOCTL, storage reliability, adaptive AC throttle threshold)
  - Privacy-first Screen Time tracker (`GetForegroundWindow`/`GetLastInputInfo`)
  - Gemini AI Advisor (BYOK encrypted via Windows DPAPI `CryptProtectData`/`CryptUnprotectData`, structured JSON output, safety clamping, **"Terapkan Saran AI"** actually applies `SuggestedPl1Watts`/`PL2`/`EPP` + profile + RAM threshold)
  - Clean Slate Modern Dark UI, 5-step Spotlight Tour, System Tray (`iced::daemon` hide/show, single-instance IPC focus), Update Checker
- **Must-Fix 13 Audit Bugs from [NEX-5](/NEX/issues/NEX-5#document-report)**:
  - Eliminate 4.5s `powercfg.exe` loop & 15× per-profile spawns
  - Fix pipe deadlock risk, CPU delta race condition, broken AI apply (`PL1`/`PL2`/`EPP`), incomplete `RestoreDefaults()`, hardcoded DPST `\0000`, silent `--self-test`/`--clean`, non-atomic config in `BaseDirectory`, startup UI thread blocking, hardcoded 1.85 GHz throttle threshold, version/legacy naming drift, fake ThrottleStop ZIP auto-download.

## 3. Hard Constraints
- **Zero Background CLI**: Eliminate 100% of `powercfg.exe`, `sc.exe`, `schtasks.exe`, `netsh.exe` background/tweak spawns via native Win32/COM/IOCTL/PDH (`windows` crate). Dedicated MTA worker thread for COM (`ITaskService`, `IWbemServices`).
- **Clean External Binary Execution**: For optional `ThrottleStop.exe` and `ryzenadj.exe` only: `CREATE_NO_WINDOW`, explicit absolute path + argv array (no shell), concurrent stdout/stderr drain with buffer cap, hard timeout, Win32 Job Object (`KILL_ON_JOB_CLOSE`).
- **Persistence & Migration**: Atomic JSON writes in `%APPDATA%\ATunnerCode\` (`version: 2`) + one-time legacy migrator from `ATunnerCode.settings.json` / `T480sTuner.settings.json` / `ATunnerCode.screentime.json` (DPAPI compatible). Rotating logs in `%LOCALAPPDATA%\ATunnerCode\logs`.
- **Quality Bar**: Unit tests for `atunner-core` & mocked OS traits + NT struct size assertions, `cargo clippy -- -D warnings`, MIT license compliance, GitHub Actions CI building portable `ATunnerCode.exe` + `SHA256SUMS.txt`.

## 4. Out of Scope (v1)
- Migrating `ATunnerCode-macOS/` to Rust
- MSI/NSIS installer or Windows Service privilege separation
- Bundling third-party Ring-0 kernel drivers (e.g., WinRing0)

## 5. Execution Pipeline
- **Stage 1 Research**: Done ([NEX-5](/NEX/issues/NEX-5#document-report) — Venta). Do not repeat.
- **Stage 2 Architecture**: **Celoz** (`docs/02-architecture.md` + crate/module/trait/UI contracts + RyzenAdj adapter spec).
- **Stage 3 Implementation**: **Carlo** (Backend: `atunner-core`, `atunner-sys-win`, `atunner-cli`, RyzenAdj/ThrottleStop, CI) + **Astra** (Frontend: `atunner-app` Iced UI, widgets, tray, toast).
- **Stage 4 QA**: **Kennedy** (build, tests, clippy, parity/security/CLI-elimination audit) → report verdict to **Gekko**.
