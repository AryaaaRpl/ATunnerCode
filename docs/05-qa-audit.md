# 05-qa-audit — ATunnerCode Pre-Release `alpha-010` Final QA Re-Check

- **Auditor**: Kennedy (QA Auditor) | **Issue**: NEX-21 (re-check of NEX-16 & NEX-17)
- **Audited Commits on `main`**:
  - Backend: `0ac6b60` (`NEX-18`, Carlo)
  - Frontend: `34df7c6` (`NEX-19`, Astra)
  - CI / Release / Docs: `16c162f` (`NEX-20`, Han)
- **Verdict**: **PASS** (Ready for `alpha-010` release; **0 P0 / 0 P1 / 0 P2** blockers open; minor P3 residual notes documented below)

---

## 1. Gate & Verification Matrix (Verified on `16c162f`)

| Gate | Command / Check | Result | Evidence |
|---|---|---|---|
| **Clippy (Deny Warnings)** | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | `EXIT:0`, 0 warnings, 0 errors |
| **Workspace Unit & ABI Tests** | `cargo test --workspace` | **PASS** | `EXIT:0`, **44/44 passed** (`atunner-app`: 4, `atunner-cli`: 2, `atunner-core`: 31, `atunner-sys-win`: 7; +7 new regression tests) |
| **Release Build & Metadata** | `cargo build --workspace --release` | **PASS** | `EXIT:0`, `target/release/ATunnerCode.exe` (`11,932,672 B`), `ProductName=ATunnerCode`, `ProductVersion=2.2.0-alpha.10`, `FileVersion=2.2.0-alpha.10`, SHA256 `649e4744220f94cf89cb1300756a7bf5b1d10e971c366b94d1d7991be3d82c02` |
| **CLI `--self-test` (Debug)** | `.\target\debug\ATunnerCode.exe --self-test` | **PASS** | `EXIT:0`; prints `App: ATunnerCode v2.2.0-alpha.10`, CPU `i7-8650U`, GPU `UHD 620`, RAM, `DetectedPowerMode`, `VendorTier2: Intel ThrottleStop Bridge (Connected)` |
| **macOS Script LF Check** | Raw byte check `ATunnerCode-macOS/build_macos.sh` + `.gitattributes` | **PASS** | `0` CR (`0x0D`) bytes (`3,595 B`, LF-only), `CFBundleShortVersionString=2.2.0`; `.gitattributes` enforces `*.sh text eol=lf` |
| **Zero Background CLI & Secrets** | Regex scan `crates/**/*.rs` | **PASS** | 0 spawns of `powercfg`/`sc.exe`/`schtasks`/`netsh`; 0 hardcoded secrets; 0 non-test `.unwrap()` |
| **Docs & Relative Links** | Link existence check `README.md`, `CONTRIBUTING.md`, `ROADMAP.md` | **PASS** | All relative links resolve (`exists=True`); dead `showcase-video/README.md` & `HardwareProfiler.cs` links resolved; `CONTRIBUTING.md` updated for Rust `1.92+` |

---

## 2. Defect Resolution Matrix (`NEX-16` QA-01..QA-22 & `NEX-17` #1..#12)

### Backend (`0ac6b60` — Carlo, `NEX-18`)
| ID | Severity | Status | Evidence |
|---|---|---|---|
| **QA-01** | P1 | **FIXED** | `vendor/throttlestop.rs:256-263` calls `graceful_stop_by_name` before `write_throttlestop_ini` and `launch_detached`; unit test passes. |
| **QA-02** | P1 | **FIXED** | `com_mta.rs:408-411` writes `VARIANT::from(level.min(255) as u8)` (`VT_UI1`) with `lType = 0` matching `MSFT_NetTCPSetting.AutoTuningLevelLocal` (`UInt8`). |
| **QA-03** | P1 | **FIXED** | `ipc.rs:48,80-135` stores listener `Mutex<Option<JoinHandle<()>>>` and joins before `CloseHandle` in `Drop`. |
| **QA-04** | P1 | **FIXED** | `tweaks_win.rs:137-143` & `battery_ioctl.rs:147-166` use `u64`-aligned buffers (`div_ceil`) and `offset_of!`. |
| **NEX-17 #1** | P1 | **FIXED** | `power.rs:258-490` treats optional/vendor GUIDs (`SUB_INTEL_GFX`, `PCIE_ASPM`, `SYS_COOL_POL`, missing GUIDs) as non-fatal warnings and fixes `detect_live_state` for non-Intel, DC OC, and custom `win_epp`; unit test passes. |
| **QA-05 / NEX-17 #6** | P2 | **FIXED** | `service.rs:378-420` adds RAII `CalibrationGuard` (`Drop`) to stop/join stress threads, clear high-priority probe, and restore prior profile; cancellation test passes. |
| **QA-06** | P2 | **FIXED** | `battery_win.rs:58-70` marks read-only `Lenovo_BiosSetting` WMI fallback `hardware_supported: false` (requires `PWRMGRV`). |
| **QA-07** | P2 | **FIXED** | `ports.rs:46`, `telemetry.rs:22-23,215-220`, `telemetry_win.rs:76-86` add `has_battery: bool` and report `0%` on AC-only desktops. |
| **QA-08** | P2 | **FIXED** | `config.rs:50-160,411-430` & `tweaks.rs:300-440` quarantine corrupt JSON to `*.corrupt.<ts>.<nonce>` with default fallback and unique `ATOMIC_NONCE` temp/backup names; unit tests pass. |
| **QA-09** | P2 | **FIXED** | `com_mta.rs:443-453` & `win_util.rs:262-282` ignore only `ERROR_FILE_NOT_FOUND`; `tweaks.rs:300-492` runs all 6 restore phases best-effort; unit test passes. |
| **QA-10 / NEX-17 #4** | P1/P2 | **FIXED** | `updater.rs` stamps `last_update_check_utc` only after 2xx JSON parse, guards negative clock skew, adds `/releases?per_page=10` fallback and SemVer/`alpha-010` prerelease comparison; 3 unit tests pass. |
| **QA-11 / NEX-17 #7** | P2/P3 | **FIXED** | `service.rs` offloads blocking calls via `spawn_blocking`; `telemetry_win.rs` uses `GetSystemInfo`; `.exe` stripped in `memory.rs`/`memory_win.rs`; build `>= 22000` mapped to `Windows 11` (`hardware_win.rs`); `AppError::Security` reworded; empty/`0.0.0.0`/`::` TCP interfaces filtered (`tweaks_win.rs`/`win_util.rs`); `LogRingBuffer` helpers added; `atunner-cli` asserts dynamically against `APP_VERSION`. |

### Frontend (`34df7c6` — Astra, `NEX-19`)
| ID | Severity | Status | Evidence |
|---|---|---|---|
| **QA-12** | P1 | **FIXED** | `state.rs:391`, `app.rs:373-381,530,884,994` track `cpu_form_dirty` so 4.5s `LivePowerLoaded` poll never overwrites unsaved edits. |
| **QA-13 / NEX-17 #10** | P1/P2 | **FIXED** | `widgets/preset_editor.rs:166-174` & `widgets/spotlight_tour.rs:113-121` wrap backdrops in `iced::widget::opaque(...)`; `modal_focus.rs` scopes `Tab`/`Shift+Tab` inside the active modal. |
| **QA-14 / NEX-17 #3** | P1 | **FIXED** | `app.rs:214,540-555,924-965,1318-1356,1419-1421` isolate startup auto-apply (`StartupAutoApplied`), guard `ApplyBatteryThreshold` with `is_busy`, and decouple `DpstToggled`/`AutoStartToggled` with rollback on `Err`. |
| **QA-15** | P2 | **FIXED** | `app.rs:1110-1193` offloads `write_throttlestop_ini` to `spawn_blocking` and persists `ThrottleStopParams` on success. |
| **QA-16 / NEX-17 #2** | P1/P2 | **FIXED** | `app.rs:408-417` hydrates `battery_form` from `BatteryThresholdStatus` only when `hardware_supported == true`. |
| **QA-17** | P2 | **FIXED** | `app.rs:169,789-796,853-857,2010-2019,2062` defer AC/DC switch while busy, pass live `is_on_ac` at startup, and drive `AutoThreshold` clean strictly from saved `settings`. |
| **QA-07 / NEX-17 #8** | P2 | **FIXED** | `app.rs:2020-2045` gates Battery Care alerts on `has_battery` and suppresses AC upper-limit toast when hardware threshold active; `pages/dashboard.rs:155-162` formats desktop AC cleanly; `pages/memory.rs:138-143` disables unimplemented tray balloon toggle (`Belum Tersedia`). |
| **QA-18 / NEX-17 #9/#10** | P2 | **FIXED** | `pages/health.rs:247-273` splits Battery Care row; `pages/power_boost.rs:13-75,177-240,451-525` uses 2×2 preset grid, aligns AMD TCTL labels, and adds `view_tier1_only` for `CpuVendor::Unknown`; `pages/cpu_display.rs:151-166` disables DPST when `None`; `pages/dashboard.rs:20-45,350-395` interpolates `win_epp` and opens `up.release_url` via allowlist. |
| **QA-19 / NEX-17 #11** | P3 | **FIXED** | `main.rs` wires `LogRingBuffer` into Log Drawer (newest-first, 1s sync, clearable); memory range copy (`1–240 menit`, `40–95%`) & TCP label updated; `AutoApplyStartup` syncs settings; `UpdateChecked` logs errors; `minimize_to_tray` & `check_updates_on_startup` toggles added (`pages/tweaks.rs:82-103`); `widgets/icons.rs` uses static SVG byte slices. |

### CI / Release / Docs (`16c162f` — Han, `NEX-20`)
| ID | Severity | Status | Evidence |
|---|---|---|---|
| **QA-20** | P1 | **FIXED** | `ATunnerCode-macOS/build_macos.sh` converted to LF (`0` CR bytes) with `CFBundleShortVersionString=2.2.0`; `.gitattributes` enforces `*.sh text eol=lf`. |
| **QA-21 / NEX-17 #5/#12** | P1/P2/P3 | **FIXED** | `.github/workflows/build.yml` adds `alpha-*`/`v*` tag triggers, `permissions: contents: write`, `2>&1` on `--self-test`, and tag-triggered GitHub Release asset publishing (`ATunnerCode.exe` + `SHA256SUMS.txt` with `--prerelease` flag); `Cargo.toml` set to `2.2.0-alpha.10` while keeping 4-part `2.2.0.0` in `app.manifest` & `build.rs`. |
| **QA-22 / NEX-17 #5** | P1/P3 | **FIXED** | `CONTRIBUTING.md`, `README.md`, and `ROADMAP.md` updated for Rust `1.92+` with 0 broken relative links. |

---

## 3. Non-Blocking Residual Notes (Post-`alpha-010` Backlog)

- **ThinkPad Hardware Threshold State Refresh (`crates/atunner-app/src/app.rs:1439-1453`)**: `Message::BatteryThresholdApplied(Ok)` saves settings without triggering `spawn_battery_threshold_detect`, so `battery_form.status.threshold_enabled` won't refresh mid-session after toggling a ThinkPad hardware threshold until app restart.
- **Minor Form/Banner Polish (`crates/atunner-app/src/app.rs:2030,2165,2228`)**: Battery Care alert checks `memory_form.use_toast` instead of `settings.use_modern_toast`; `persist_memory_form` skips clearing `excluded_processes` when input is blank (`if !exclusions.is_empty()`); `report_idle` from standalone `DpstToggled`/`AutoStartToggled` can overwrite progress banner text during an unrelated busy task (does not clear `is_busy`).
- **Environment Scope**: Interactive GUI visual check at `960px`/125–150% DPI, elevated release `--self-test` (covered by CI `windows-latest`), live ThinkPad `PWRMGRV`, and live AMD `ryzenadj.exe` were not executed in this non-admin Intel sandbox.

---

## 4. Prior Stage History
- **Stage 4 (NEX-10 → NEX-11 `9ce4e61` → NEX-12 `09ecec2`)**: Initial Rust migration QA (`PASS WITH RISKS`, 37/37 tests, P1 Toast DPI / P2 `HealthLoaded` race / P3 Preset Editor Enter all fixed).
- **Pre-`alpha-010` Audit (NEX-16 & NEX-17 on `9bb8490`)**: Identified 22 QA defects + 12 PM items across BE/FE/CI/Docs, all verified closed in `0ac6b60`, `34df7c6`, and `16c162f`.
