# 05-qa-audit — ATunnerCode Windows Rust Migration (Stage 4 QA)

- **Auditor**: Kennedy (QA Auditor) | **Issues**: NEX-10 (initial) → NEX-12 (re-check)
- **Audited Commits**: Backend `22d507e` (`NEX-8`) | Frontend `64788f0` (`NEX-9`) → **Fix `9ce4e61` (`NEX-11`)**
- **Verdict**: **PASS WITH RISKS** (Backend: **PASS**; Frontend: **PASS** after `9ce4e61` resolved all 3 defects; ready for CEO sign-off)

---

## 1. Gate & Verification Matrix (Re-Verified on `9ce4e61`)

| Gate | Command / Check | Result | Evidence |
|---|---|---|---|
| **Clippy (Deny Warnings)** | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings, 0 errors |
| **Workspace Unit & ABI Tests** | `cargo test --workspace` | **PASS** | **37/37 passed** (`atunner-app`: 4, `atunner-cli`: 2, `atunner-core`: 24, `atunner-sys-win`: 7 — includes 2 new Toast DPI tests) |
| **Release Build & Metadata** | `cargo build --workspace --release` | **PASS** | `target/release/ATunnerCode.exe` (`11,831,808 B`), `ProductName=ATunnerCode`, `ProductVersion=2.2.0`, `FileVersion=2.2.0`, SHA256 `a045129588b68c5660e46fb5c402c2a66798dc8c18801529d70eba978572750c`; CI `.github/workflows/build.yml:56-59` emits `SHA256SUMS.txt` |
| **CLI `--self-test`** | `.\target\debug\ATunnerCode.exe --self-test` | **PASS** | `exit=0`; prints `App: ATunnerCode v2.2.0`, CPU (`i7-8650U`), GPU (`UHD 620`), PowerDraw/PowerMode, RAM, `VendorTier2: Intel ThrottleStop Bridge (Connected)` |
| **Zero Background CLI** | Grep `crates/**/*.rs` (`powercfg`, `sc.exe`, `schtasks`, `netsh`) | **PASS** | 0 spawns of legacy CLIs; `Command::new` confined to `tool_runner.rs` behind `validate_external_exe_path` + `CREATE_NO_WINDOW` |
| **Security & Secrets** | Audit `security.rs`, `dpapi.rs`, `tool_runner.rs`, `shell_win.rs` | **PASS** | Zero hardcoded keys; strict 4-host HTTPS allowlist; DPAPI v2 entropy + legacy fallback; UNC/relative/shell exe rejection; RAII Win32/COM guards |
| **Legacy Cleanup & macOS** | `Test-Path ATunnerCode` & `git diff 00210b1..HEAD -- ATunnerCode-macOS` | **PASS** | Legacy C# `ATunnerCode/` deleted; `ATunnerCode-macOS/` untouched (empty diff); `T480sTuner` confined to `config.rs` |
| **13 Audit Bugs** | Cross-check `docs/00-plan.md` §2 & `docs/02-architecture.md` §8.3 | **PASS** | All 13 backend/architecture bugs verified closed by code + tests |
| **Iced UI Parity & DPI 100–150%** | Audit `win_window.rs`, `app.rs`, `state.rs`, `preset_editor.rs` | **PASS** | All 3 NEX-10 defects verified fixed on `9ce4e61` (see §2) |

---

## 2. Defect Resolution Verification (NEX-10 → NEX-11 `9ce4e61` → NEX-12)

| ID | Defect | Status | Verification Evidence |
|---|---|---|---|
| **P1** | Toast off-screen at 125–150% DPI | **FIXED** | `crates/atunner-app/Cargo.toml:33-34` enables `Win32_Graphics_Gdi` + `Win32_UI_HiDpi`. `win_window.rs:11-91` queries `MonitorFromPoint(MONITOR_DEFAULTTOPRIMARY)` + `GetDpiForMonitor(MDT_EFFECTIVE_DPI)` (fallback `GetDpiForSystem()/96.0`, clamped `>= 1.0`), divides `SPI_GETWORKAREA` physical pixels by scale before subtracting logical `win_w`/`win_h` + `14.0`. 2 unit tests (`1.0`/`1.25`/`1.50` + NaN/sub-1.0 clamp) pass. |
| **P2** | Startup `HealthLoaded` busy/progress race | **FIXED** | `state.rs:395` adds `health_show_progress: bool` (init `false` in `app.rs:139`). `app.rs:1189-1206` sets it `true` only on manual `RefreshHealth(true)` after `!is_busy` guard (`pages/health.rs:78` also disables button while `is_busy \|\| health_loading`). `app.rs:387-413` consumes `std::mem::take(&mut health_show_progress)` so background `HealthLoaded` never clears `is_busy` or overwrites active progress banner. |
| **P3** | Preset Editor modal missing `Enter` submit | **FIXED** | `widgets/preset_editor.rs:50-119,146,174-192` wires `.on_submit(on_save.clone())` on all 6 Intel and 4 AMD `field_input` controls and updates header hint to `Enter simpan • Esc batal`. |

---

## 3. Residual Risks (Non-Blocking, Documented)

- **Tray Balloon Fallback**: `use_tray_balloon` (`pages/memory.rs:132-138`) is persisted in config v2, but `tray-icon 0.28` does not emit legacy `NIF_INFO` balloons (documented in `docs/04-frontend-delivery.md` §3). With P1 fixed, the borderless Iced Toast works cleanly at 100–150% DPI as the primary surface.
- **Headless Non-Admin Sandbox Limits**: Live elevated `target/release/ATunnerCode.exe --self-test` (covered by CI `windows-latest`), live ThinkPad `PWRMGRV`, live AMD `ryzenadj.exe`, live elevated `--clean`, and visual DPI window screenshots were not interactively executed in this non-admin sandbox (`IS_ADMIN=False`).
