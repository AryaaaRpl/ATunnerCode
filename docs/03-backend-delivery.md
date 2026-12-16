# 03-backend-delivery — ATunnerCode Windows Rust Backend (Stage 3A)

- **Owner**: Carlo (Backend Engineer)
- **Blueprint**: `docs/02-architecture.md` | **Issue**: NEX-8
- **Workspace Version**: `2.2.0` (`edition = "2021"`, MSRV `1.92`, MIT)
- **macOS Codebase**: `ATunnerCode-macOS/` untouched (`git status` verified).

---

## 1. Delivered Artifacts

| Path | Role |
|---|---|
| `Cargo.toml` + `Cargo.lock` | Root Cargo workspace (`atunner-core`, `atunner-sys-win`, `atunner-cli`) with pinned deps & release profile (`opt-level = "s"`, `lto = "thin"`, `strip = "symbols"`, `panic = "abort"`). Frontend crate pins (`iced`, `tray-icon`, `muda`, `rodio`, `rfd`, `winresource`) documented inline for Stage 3B (`atunner-app`). |
| `assets/windows/{app.ico,app.manifest,notify.mp3}` | Relocated Windows resources; `app.manifest` updated to `version="2.2.0.0"` (`requireAdministrator` + `PerMonitorV2`). |
| `crates/atunner-core/` | Pure domain, traits (`ports.rs`), `hardware`, `power`, `memory`, `telemetry`, `health`, `tweaks`, `battery_threshold`, `screentime`, `vendor/{throttlestop,ryzenadj}`, `ai`, `updater`, `config` v2 + legacy migrator + `snapshot.json`, `security` HTTPS allowlist, and `AppService` facade (`service.rs`). |
| `crates/atunner-sys-win/` | 100% native Win32/NT/COM/IOCTL/PDH/SCM/DPAPI implementations (`com_mta.rs`, `power_win.rs`, `memory_win.rs`, `telemetry_win.rs`, `battery_ioctl.rs`, `hardware_win.rs`, `tweaks_win.rs`, `battery_win.rs`, `activity_win.rs`, `dpapi.rs`, `tool_runner.rs`, `ipc.rs`, `shell_win.rs`, `win_util.rs`) + rotating file & UI ring-buffer logging (`init_logging`). |
| `crates/atunner-cli/` | CLI fast-path (`--self-test`, `--clean`) with `AttachConsole(ATTACH_PARENT_PROCESS)`. |
| `.github/workflows/build.yml` | Windows CI pipeline: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --workspace --release`, `--self-test` verification, `ATunnerCode.exe` + `SHA256SUMS.txt` artifact upload. |

---

## 2. 13-Bug Audit Closure Matrix (Backend)

| # | Bug | Resolution & Evidence |
|---|---|---|
| 1 | 4.5s `powercfg /getactivescheme` loop | Replaced with `PowerGetActiveScheme` + `PowerReadFriendlyName` (`power_win.rs`). Verified by `reads_active_power_scheme_natively_without_powercfg`. |
| 2 | 15× `powercfg` spawns per profile | Replaced with `PowerWriteACValueIndex`/`PowerWriteDCValueIndex`/`PowerSetActiveScheme`. Verified by `apply_profile_writes_all_7_ac_dc_settings_and_detects_back`. |
| 3 | Pipe deadlock & ignored timeout | `WinExternalToolRunner` (`tool_runner.rs`) uses `CREATE_NO_WINDOW`, abs `.exe` + argv validation, 2 concurrent 512 KiB-capped pipe reader threads, hard timeout + Win32 Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`). Verified by 3 `tool_runner` tests. |
| 4 | 2s WMI polling (`BatteryStatus`) | Native `IOCTL_BATTERY_QUERY_STATUS` (`battery_ioctl.rs`) + persistent MTA COM WMI with adaptive cadence (`1500ms` visible / `5000ms` tray skipping thermal/PDH). |
| 5 | CPU delta race & unsynced cache | Single-owner `TelemetryEngine` (`telemetry.rs`) publishing via `tokio::sync::watch`. Verified by `single_owner_engine_concurrent_reads_and_adaptive_cadence`. |
| 6 | "Terapkan Saran AI" ignores PL1/PL2/EPP | `AppService::apply_ai_recommendation()` clamps via `clamp_to_safe_bounds`, saves preset override (`PL1`/`PL2`/`EPP`), sets `auto_clean_threshold_percent`, and applies both Tier-1 Windows power scheme & Tier-2 adapter (`ThrottleStop` or `RyzenAdj`). Verified by `apply_ai_recommendation_applies_pl1_pl2_epp_ram_and_ryzenadj`. |
| 7 | Incomplete `RestoreDefaults()` | `TweaksService::ensure_initial_snapshot()` persists `%APPDATA%\ATunnerCode\snapshot.json` before first mutation; `restore_defaults()` restores services, `AllowTelemetry`, `PowerThrottlingOff`, `GameBar`, Nagle keys, DPST, power values, and `AutoTuningLevelLocal` (deleting keys originally absent). Verified by `snapshot_and_restore_defaults_round_trip`. |
| 8 | Broken ThrottleStop ZIP auto-download | Removed fake download; uses allowlisted `https://www.techpowerup.com/download/techpowerup-throttlestop/` + 3-step extract guide + file picker validation. |
| 9 | Hardcoded Intel DPST `\0000` | Dynamically enumerates Display Class `0000..0015` filtering `ProviderName` containing `"Intel"`. Verified by `dynamic_intel_dpst_targets_0001_when_0000_is_nvidia`. |
| 10 | Silent `--self-test` / `--clean` | `atunner-cli::try_handle_cli()` calls `AttachConsole(ATTACH_PARENT_PROCESS)` before writing to stdout/stderr. |
| 11 | Non-atomic `BaseDirectory` config writes | Atomic `.tmp.<pid>` → `sync_all()` → replace in `%APPDATA%\ATunnerCode\`, plus one-time legacy C# (`ATunnerCode.settings.json` / `T480sTuner.settings.json` / `ATunnerCode.screentime.json`) migrator with DPAPI v2 entropy re-encryption. Verified by `migrates_legacy_settings_screentime_and_reencrypts_dpapi_key` & `dpapi_round_trip_and_legacy_no_entropy_fallback`. |
| 12 | Startup UI thread blocking (`schtasks`) | Task Scheduler 2.0 COM runs on dedicated MTA COM thread (`com_mta.rs`) via async facade methods (`query_autostart`/`set_autostart`). |
| 13 | Hardcoded `1.85 GHz` throttle & version/T480s drift | Adaptive `0.85 * base_clock_ghz` threshold (`health.rs`); unified workspace version `2.2.0`; zero `T480sTuner` references outside legacy migrator & process exclusion list. |

---

## 3. Verification Results

- **`cargo clippy --workspace --all-targets -- -D warnings`**: **PASS** (0 warnings, 0 errors).
- **`cargo test --workspace`**: **PASS — 33/33 tests passed**:
  - `atunner-core`: 24/24 passed (hardware, power, DPST multi-GPU, memory SSD safe mode, telemetry concurrency/cadence, adaptive health threshold, battery threshold clamp, screentime, AI JSON parse/clamp & full apply, semver updater, ThrottleStop MSR `0x610` + atomic INI, RyzenAdj SKU clamps + mW argv, snapshot/restore round-trip, config v2 + legacy migrator, URL/exe security allowlist).
  - `atunner-sys-win`: 7/7 passed (x64 NT `size_of` `64/24/4/24B`, live RAM snapshot, live native `powrprof` active scheme, live DPAPI v2 + legacy no-entropy fallback, `ExternalToolRunner` path validation + 512 KiB pipe cap + Job Object timeout kill).
  - `atunner-cli`: 2/2 passed (CLI flag parsing + live `run_self_test`).
- **Zero-Background-CLI Grep Audit (`crates/**/*.rs`)**: 0 spawns of `powercfg`, `sc.exe`, `schtasks`, `netsh`.

---

## 4. Skipped Items, Untested Areas & Risks

- **Legacy C# `ATunnerCode/` directory retained temporarily**: Left in place so Stage 3B (`atunner-app` by Astra) can reference `ATunnerCode/UI/*.cs` while building Iced pages. Delete legacy `.cs` / `build.bat` once `crates/atunner-app` joins the workspace.
- **No `.env.example`**: Desktop utility uses Windows DPAPI BYOK for the optional Gemini API key (`settings.json`), not server `.env` files.
- **Not tested on physical target hardware in this sandbox**:
  - ThinkPad `PWRMGRV` registry write + `IBMPMSVC`/`PowerMgr` restart (requires Lenovo ThinkPad hardware/driver).
  - Live `ThrottleStop.exe` / `ryzenadj.exe` invocation (tested via unit tests + `WinExternalToolRunner` against native Windows binaries; requires user-supplied binaries + Ring-0 vendor driver).
  - Elevated UAC `NtSetSystemInformation` purge (`--clean`) and SCM `DiagTrack`/`SysMain` mutations (not executed destructively against host OS; ABI struct sizes verified via `size_of` tests).
  - End-to-end `target/release/ATunnerCode.exe` build & CI run depend on Stage 3B (`crates/atunner-app`) adding the `[[bin]] name = "ATunnerCode"` crate to `Cargo.toml` workspace members.
- **Risk**: `atunner-app` (`NEX-7`) runs concurrently in this shared workspace; Astra should add `"crates/atunner-app"` to root `Cargo.toml` `members` and uncomment the pinned frontend `[workspace.dependencies]`.
