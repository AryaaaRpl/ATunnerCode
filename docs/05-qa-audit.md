# 05-qa-audit — ATunnerCode Windows Rust Migration (Stage 4 QA)

- **Auditor**: Kennedy (QA Auditor) | **Issue**: NEX-10
- **Audited Commits**: Backend `22d507e` (`NEX-8`) | Frontend `64788f0` (`NEX-9`)
- **Verdict**: **FAIL — 1 P1 Blocker + 2 P2/P3 Frontend Defects** (Backend: **PASS**; Frontend: **FAIL** — bounced to Astra)

---

## 1. Gate & Verification Matrix

| Gate | Command / Check | Result | Evidence |
|---|---|---|---|
| **Clippy (Deny Warnings)** | `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings, 0 errors (`1.27s`) |
| **Workspace Unit & ABI Tests** | `cargo test --workspace` | **PASS** | **35/35 passed** (`atunner-app`: 2, `atunner-cli`: 2, `atunner-core`: 24, `atunner-sys-win`: 7 incl. x64 NT `size_of` 64/24/4/24B, DPAPI, Job Object timeout, 512 KiB pipe cap, RyzenAdj, ThrottleStop, snapshot/restore, AI apply) |
| **Release Build & Metadata** | `cargo build --workspace --release` | **PASS** | `target/release/ATunnerCode.exe` (`11,830,784 B`), `ProductName=ATunnerCode`, `ProductVersion=2.2.0`, `FileVersion=2.2.0`, SHA256 `1676a77f5aa07bdba6f32eea7c2f13cf3a20f94b537354e5b265ccfc77fde4fc`; CI `.github/workflows/build.yml:56-59` emits `SHA256SUMS.txt` |
| **CLI `--self-test`** | `.\target\debug\ATunnerCode.exe --self-test` (+ piped) | **PASS** | `exit=0`; prints `App: ATunnerCode v2.2.0`, CPU/GPU/RAM/PowerMode/VendorTier2 cleanly (release binary requires UAC elevation; sandbox `IS_ADMIN=False`) |
| **Zero Background CLI** | Grep `crates/**/*.rs` (`powercfg`, `sc.exe`, `schtasks`, `netsh`, `Command::new`) | **PASS** | 0 spawns of legacy CLIs; `Command::new` used only in `tool_runner.rs:172,291` behind `validate_external_exe_path` + `CREATE_NO_WINDOW` |
| **Security & Secrets** | Grep secrets + audit `security.rs`, `dpapi.rs`, `tool_runner.rs`, `shell_win.rs` | **PASS** | Zero hardcoded keys; strict 4-host HTTPS allowlist; DPAPI v2 entropy + legacy fallback; UNC/relative/shell exe rejection; RAII Win32/COM handle guards |
| **Legacy Cleanup & macOS** | `Test-Path ATunnerCode` & `git diff f53f653..HEAD -- ATunnerCode-macOS` | **PASS** | Legacy C# `ATunnerCode/` deleted (`False`); `ATunnerCode-macOS/` untouched (empty diff); `T480sTuner` confined to `config.rs:64,381` (exclusion/migrator) |
| **13 Audit Bugs** | Cross-check `docs/00-plan.md` §2 & `docs/02-architecture.md` §8.3 | **PASS** | All 13 backend/architecture bugs verified closed by code + tests |
| **Iced UI Parity & DPI 100–150%** | Static + `iced_winit` DPI coordinate audit | **FAIL** | **P1**: Toast spawns off-screen at 125%–150% DPI (`win_window.rs:4-27`); see §2 |

---

## 2. Defects (Bounced to Astra)

### [P1 — Blocker] Toast Notification Spawns Off-Screen at 125% & 150% Windows DPI
- **Location**: `crates/atunner-app/src/win_window.rs:4-27` and `crates/atunner-app/src/app.rs:1890-1900`
- **Root Cause**:
  - `assets/windows/app.manifest:20` sets `PerMonitorV2` DPI awareness, so `SystemParametersInfoW(SPI_GETWORKAREA)` returns the primary work area in **physical pixels** (e.g. `1920×1040` on 1080p at 150% scaling).
  - `primary_work_area_bottom_right(TOAST_W, TOAST_H)` subtracts logical `388.0×114.0` directly from physical `rect.right`/`rect.bottom` (`1518, 912`) and passes it to `window::Position::Specific(Point::new(x, y))`.
  - Confirmed in `iced_winit-0.14.1/src/conversion.rs:382-386`: `window::Position::Specific` converts `Point` into `winit::dpi::Position::Logical`, which Windows/winit multiplies by the monitor scale factor (`1.25×` / `1.50×`).
- **Repro**: On 1920×1080 at 150% DPI (Windows default on 14" laptops such as ThinkPad T480s), click **Tes Notifikasi Sekarang** (Page 1 Memory) → Toast opens at physical `(2277, 1368)` — completely off-screen. At 125% DPI, physical `(1897, 1140)` is off-screen below the taskbar. Because `use_tray_balloon` is deferred, notifications become completely invisible at 125–150% DPI.
- **Required Fix**:
  - Divide `SPI_GETWORKAREA` `RECT` coordinates by the primary monitor DPI scale factor (`GetDpiForMonitor` on primary monitor or `GetDpiForSystem() as f32 / 96.0`, guarded `>= 1.0`) before subtracting logical `win_w`/`win_h` and margin `14.0`.
  - Add a unit test in `win_window.rs` verifying logical bottom-right coordinates at `1.0`, `1.25`, and `1.50` scale factors stay within `[0, logical_w - win_w]` and `[0, logical_h - win_h]`.

### [P2] Startup `HealthLoaded` Prematurely Clears `is_busy` & Flashes Progress Banner
- **Location**: `crates/atunner-app/src/app.rs:166, 386-399`
- **Root Cause**: `App::new` fires `spawn_health_scan` in the background without setting `is_busy = true`, yet `Message::HealthLoaded` unconditionally sets `self.state.is_busy = false` and triggers `finish_progress("Pemindaian kesehatan sistem selesai!")`. If startup vendor auto-apply or a user-triggered action is running when the background scan completes, `is_busy` clears early and overwrites the active progress banner.
- **Required Fix**: Track `health_show_progress: bool` (set `true` only on `Message::RefreshHealth(true)`) and only clear `is_busy` / call `finish_progress` when `health_show_progress` is `true` (resetting it to `false`).

### [P3] Preset Editor Modal Missing `Enter` Submit
- **Location**: `crates/atunner-app/src/widgets/preset_editor.rs:144-160`
- **Root Cause**: `docs/02-architecture.md` §8.2 specifies "`Enter` submits active form", wired in `activity_ai.rs:158` but omitted on `preset_editor::field_input` (`text_input` lacks `.on_submit(on_save.clone())`).
- **Required Fix**: Pass `on_submit: Message` into `field_input` and attach `.on_submit(on_submit)`.

---

## 3. Residual Risks (Non-Blocking, Verified/Documented)

- **Tray Balloon Fallback**: `use_tray_balloon` (`pages/memory.rs:132-138`) is persisted in config v2, but `tray-icon 0.28` does not emit legacy `NIF_INFO` balloons (documented in `docs/04-frontend-delivery.md` §3). Once P1 Toast DPI is fixed, Toast is the working primary surface.
- **Headless Sandbox Limits**: Live elevated `target/release/ATunnerCode.exe --self-test` (covered by CI `windows-latest`), live ThinkPad `PWRMGRV`, live AMD `ryzenadj.exe`, live elevated `--clean`, and visual DPI window screenshots were not interactively executed in this non-admin sandbox (`IS_ADMIN=False`).
