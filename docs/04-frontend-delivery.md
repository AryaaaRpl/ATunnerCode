# 04-frontend-delivery — ATunnerCode Windows Iced GUI (Stage 3B)

- **Owner**: Astra (Frontend Engineer)
- **Blueprint**: `docs/02-architecture.md` | **Backend Delivery**: `docs/03-backend-delivery.md` (commit `22d507e`) | **Issue**: NEX-9
- **Binary**: `crates/atunner-app` (`[[bin]] name = "ATunnerCode"`, version `2.2.0`, MIT)
- **Legacy Cleanup**: Removed legacy C# `ATunnerCode/` (`Program.cs`, `Core/*.cs`, `UI/*.cs`, `build.bat`, duplicate assets now in `assets/windows/`). `ATunnerCode-macOS/` untouched.

---

## 1. Delivered Architecture & Modules (`crates/atunner-app`)

| File | Responsibility |
|---|---|
| `Cargo.toml` + root `Cargo.toml` | Pinned `iced 0.14.0` (`wgpu` + `tiny-skia` + `crisp` + `canvas` + `tokio` + `svg`), `tray-icon 0.28.0`, `muda 0.22.2`, `rodio 0.23.0` (`playback`, `mp3`), `rfd 0.18.0`, `winresource 0.1.34`. |
| `build.rs` | Embeds `assets/windows/app.ico`, `ProductName`, `ProductVersion`/`FileVersion` (`2.2.0`), and `assets/windows/app.manifest` (`requireAdministrator` + `PerMonitorV2`) on `release` builds (or `ATUNNER_EMBED_ADMIN_MANIFEST=1`), while embedding `PerMonitorV2` without `requireAdministrator` on `debug`/`test` builds so `cargo test --workspace` runs without UAC elevation (`os error 740`). |
| `src/main.rs` | CLI fast-path (`atunner_cli::try_handle_cli` for `--self-test`/`--clean`) → `SingleInstanceGuard` mutex + focus event wake → `init_logging` rotating logs → `WinPlatform` + `AppService` → `iced::daemon`. `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`. |
| `src/theme.rs` | Exact Clean Slate Dark palette (`#11151C`/`#151B24`/`#19202B`/`#222B3A`/`#10141B`/`#3B82F6`/`#38BDF8`/`#10B981`/`#F59E0B`/`#F43F5E`) & Iced widget styles + WCAG AA contrast unit test. |
| `src/state.rs` & `src/app.rs` | Unidirectional `UiState` + `Message`, `iced::daemon` multi-window lifecycle (`1160×760` min `960×640` main window with minimize-to-tray close + `388×114` borderless topmost Toast with 4.5s auto-dismiss & fullscreen suppression), non-blocking startup probes, AC/DC auto-switch, background RAM auto-clean, smart battery care alert, `Esc` modal close, `Tab`/`Shift+Tab` keyboard focus traversal. |
| `src/tray.rs` | `tray-icon` + `muda` exact C# menu parity (`Buka ATunnerCode`, `Bersihkan RAM Sekarang`, 4 power modes, `Keluar`), live tooltip updates, embedded resource icon with procedural RGBA fallback. |
| `src/audio.rs` | In-memory `include_bytes!("../../../assets/windows/notify.mp3")` played via `rodio 0.23` (`DeviceSinkBuilder` + `Player`) on dedicated non-blocking thread (zero `%TEMP%` extraction; suppressed in fullscreen). |
| `src/win_window.rs` | `DWMWA_USE_IMMERSIVE_DARK_MODE` dark titlebar + `SPI_GETWORKAREA` primary work-area bottom-right Toast positioning. |
| `src/widgets/` | `icons.rs` (brand SVG logo + 10 Lucide-style icons), `oscilloscope.rs` (60-sample `Canvas` 2D CPU load/GHz/temp plot, `wgpu` + `tiny-skia` safe + unit test), `spotlight_tour.rs` (5-step onboarding overlay), `preset_editor.rs` (Intel PL1/PL2/SST/EPP + AMD STAPM/FAST/TCTL modal), `toast_view.rs`, `log_drawer.rs` (collapsible 250-line monospace viewer). |
| `src/pages/` | All 7 pages wired to `Arc<AppService>`: `dashboard.rs`, `memory.rs` (8 NT flags, Safe SSD Auto-Clean, exclusions, notif toggles), `cpu_display.rs` (Custom AC, 15s calibration, dynamic Intel DPST), `power_boost.rs` (adaptive Intel ThrottleStop OR AMD RyzenAdj with allowlisted official URLs + 3-step guide + `rfd` picker), `tweaks.rs` (native SCM/Reg/COM + snapshot `RestoreDefaults`), `health.rs` (score, Battery IOCTL, SSD SMART, repasta checklist, ThinkPad/OEM threshold, service audit), `activity_ai.rs` (Screen Time 7d/categories/top apps + BYOK DPAPI Gemini AI Advisor & working **Terapkan Saran AI ke Sistem**). |

---

## 2. Verification Results

- **`cargo clippy --workspace --all-targets -- -D warnings`**: **PASS** (0 warnings, 0 errors).
- **`cargo test --workspace`**: **PASS — 35/35 tests passed** (`atunner-app`: 2, `atunner-cli`: 2, `atunner-core`: 24, `atunner-sys-win`: 7).
- **`cargo build --workspace --release`**: **PASS** → `target/release/ATunnerCode.exe` (`11,830,784` bytes / ~11.3 MB, `ProductName=ATunnerCode`, `ProductVersion=2.2.0`, `FileVersion=2.2.0`).
  - SHA256: `1676a77f5aa07bdba6f32eea7c2f13cf3a20f94b537354e5b265ccfc77fde4fc`
- **Live CLI `--self-test` (`target/debug/ATunnerCode.exe --self-test`)**: **PASS** — printed device, CPU (`i7-8650U`), GPU (`UHD 620`), live GHz/load, detected power mode (`Harian Seimbang`), RAM, and `VendorTier2: Intel ThrottleStop Bridge (Connected)`.
- **Legacy String & Zero-CLI Audit**: 0 `T480sTuner` strings in `crates/atunner-app/src/**`; 0 `powercfg`/`sc.exe`/`schtasks`/`netsh` spawns anywhere in `crates/`.
- **`ATunnerCode-macOS/`**: Confirmed untouched (`git status --short ATunnerCode-macOS` empty).

---

## 3. Skipped Items, Untested Areas & Risks

- **Skipped / Deferred**:
  - Windows Tray Balloon fallback (`use_tray_balloon` setting is persisted & toggleable, but modern borderless Iced Toast is the primary notification surface; Win32 `Shell_NotifyIconW` NIF_INFO balloon tip is not separately emitted since `tray-icon 0.28` does not expose legacy balloon notifications).
- **Untested in Headless Agent Session**:
  - Interactive visual inspection of the live Iced GUI window at 100%, 125%, and 150% Windows DPI scaling, tray right-click menu interaction, fullscreen toast suppression in a DirectX/borderless-fullscreen game, and `rfd` native file dialog click-through (layout uses scrollable containers, proportional `FillPortion` bars, and `PerMonitorV2` manifest to prevent clipping).
  - Live `target/release/ATunnerCode.exe --self-test` invocation requires an elevated terminal because the release binary embeds `requireAdministrator` (CI `windows-latest` runs elevated; debug binary verified live).
  - Live AMD Ryzen hardware UI branch (`power_boost.rs` AMD RyzenAdj controls + `PresetEditorDraft` TCTL field) verified statically & via backend unit tests; tested live only on Intel host.
- **Risks**:
  - `win_window::apply_dark_titlebar_by_title` looks up the window HWND by exact title (`MAIN_WINDOW_TITLE`) on `WindowOpened`; if another window shares that exact title, it could receive the DWM dark-mode attribute instead (harmless visual-only attribute).
  - Release build LTO compile time is ~10 min cold on 4C/8T laptops; GitHub Actions `Swatinem/rust-cache@v2` mitigates subsequent CI runs.

---

## 4. Stage 4 QA Fix Addendum (NEX-11)

Addressed all 3 defects from `docs/05-qa-audit.md` (`NEX-10`):

1. **[P1] Toast DPI 125–150% Off-Screen** (`crates/atunner-app/src/win_window.rs`, `crates/atunner-app/Cargo.toml`):
   - Enabled `Win32_Graphics_Gdi` + `Win32_UI_HiDpi` features; queried primary monitor DPI via `MonitorFromPoint(MONITOR_DEFAULTTOPRIMARY)` + `GetDpiForMonitor(MDT_EFFECTIVE_DPI)` (fallback `GetDpiForSystem() / 96.0`, clamped `>= 1.0`).
   - Added pure `work_area_bottom_right_logical(...)` dividing `SPI_GETWORKAREA` physical px by DPI scale before subtracting logical `win_w`/`win_h` + `14.0` margin.
   - Added 2 unit tests covering `1.0`, `1.25`, `1.50` scaling bounds, exact logical coordinates, and invalid-scale clamping.
2. **[P2] Startup `HealthLoaded` Busy Race** (`crates/atunner-app/src/state.rs`, `crates/atunner-app/src/app.rs`):
   - Added `UiState::health_show_progress: bool` (default `false`, set `true` only on manual `Message::RefreshHealth(true)` after busy guard).
   - `Message::HealthLoaded` only clears `is_busy` and calls `finish_progress(...)` when `health_show_progress` was `true`.
3. **[P3] Preset Editor Modal Enter Submit** (`crates/atunner-app/src/widgets/preset_editor.rs`):
   - Wired `.on_submit(on_save.clone())` on every `field_input` and updated header hint to `Enter simpan • Esc batal`.

### Re-Verification
- `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings, 0 errors).
- `cargo test --workspace`: **PASS — 37/37 tests passed** (`atunner-app`: 4, `atunner-cli`: 2, `atunner-core`: 24, `atunner-sys-win`: 7).
- `cargo build --workspace --release`: **PASS** → `target/release/ATunnerCode.exe` (`11,831,808` bytes), SHA256 `a045129588b68c5660e46fb5c402c2a66798dc8c18801529d70eba978572750c`.
