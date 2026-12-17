//! `iced::daemon` application controller: multi-window lifecycle, tray bridge,
//! background task orchestration, and Clean Slate Dark layout shell (§7.2–§7.5).

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use atunner_core::config::AppSettings;
use atunner_core::memory::{CleanTrigger, MemoryArea, TaskProgress};
use atunner_core::power::{CustomAcTuning, PowerProfile, PresetOverride};
use atunner_core::security::OfficialUrl;
use atunner_core::service::AppService;
use atunner_core::telemetry::TelemetrySnapshot;
use atunner_core::tweaks::TweaksSelection;
use atunner_core::vendor::throttlestop::{write_throttlestop_ini, ThrottleStopParams};
use atunner_core::vendor::VendorTuningRequest;
use chrono::Local;
use atunner_sys_win::LogRingBuffer;
use iced::keyboard::{self, key::Named};
use iced::widget::{button, column, container, operation, row, scrollable, space, stack, text};
use iced::{event, window, Alignment, Color, Element, Length, Point, Size, Subscription, Task, Theme};
use tokio::sync::{mpsc, watch};
use tracing::{error, info, warn};

use crate::audio::AudioPlayer;
use crate::modal_focus;
use crate::pages;
use crate::pages::common;
use crate::state::{
    ActivityAiForm, BatteryField, BatteryForm, CpuField, CpuForm, MemoryField, MemoryForm, Message,
    ModalState, OverlayMetricsKind, OverlayPhase, OverlayStep, Page, ProgressBanner, TweaksField,
    TweaksForm, UiState, VendorField, VendorForm,
};
use crate::theme;
use crate::tray::{TrayCmd, TrayController};
use crate::widgets::icons;
use crate::widgets::log_drawer::{self, MAX_LOG_LINES};
use crate::widgets::oscilloscope::{OscSample, OscilloscopeData};
use crate::widgets::preset_editor::{self, PresetEditorDraft, PresetField};
use crate::widgets::progress_overlay;
use crate::widgets::spotlight_tour;
use crate::widgets::toast_view::{self, ToastContent};
use crate::win_window;

pub const MAIN_WINDOW_TITLE: &str = "ATunnerCode — Hardware & RAM Optimizer";
const TOAST_WINDOW_TITLE: &str = "ATunnerCode Notification";
const TOAST_W: f32 = 388.0;
const TOAST_H: f32 = 114.0;

pub struct App {
    service: Arc<AppService>,
    wake_flag: Arc<AtomicBool>,
    tray: TrayController,
    audio: AudioPlayer,
    telemetry_rx: watch::Receiver<TelemetrySnapshot>,
    progress_tx: mpsc::Sender<TaskProgress>,
    progress_rx: mpsc::Receiver<TaskProgress>,
    last_power_sync: Instant,
    last_screen_time_ui: Instant,
    /// Shared tracing ring buffer (backend + UI log lines) feeding the Log Drawer.
    log_ring: Option<LogRingBuffer>,
    ring_tail: Option<String>,
    last_log_sync: Instant,
    state: UiState,
}

impl App {
    pub fn new(
        service: Arc<AppService>,
        wake_flag: Arc<AtomicBool>,
        log_ring: Option<LogRingBuffer>,
    ) -> (Self, Task<Message>) {
        // Start single-owner background telemetry & 5s screen-time loop on Tokio runtime.
        let _bg = service.spawn_background_loops();

        let hardware = service.hardware().clone();
        let settings = service.settings();
        let telemetry_rx = service.telemetry_rx();
        let telemetry = service.telemetry_latest();
        let vendor_status = service.vendor_status();
        let screen_time_today = service.screen_time_today();
        let screen_time_7d = service.screen_time_7d_summary();
        let has_key = service.has_gemini_api_key();

        let effective_presets = collect_effective_presets(&service);
        let modal = if !settings.has_completed_tour {
            ModalState::Tour(0)
        } else {
            ModalState::None
        };

        let mut logs = VecDeque::with_capacity(MAX_LOG_LINES);
        let startup_banner = format!(
            "ATunnerCode v{} aktif. Terdeteksi: {} {} | {} ({}C/{}T) | {} | RAM {:.1} GB {} MHz.",
            atunner_core::APP_VERSION,
            hardware.manufacturer,
            hardware.model,
            hardware.cpu_name,
            hardware.physical_cores,
            hardware.logical_processors,
            hardware.gpu_summary,
            hardware.total_ram_gb,
            hardware.ram_speed_mhz
        );
        info!("{startup_banner}");
        if log_ring.is_none() {
            push_log(&mut logs, startup_banner);
        }

        let memory_form = MemoryForm::from_settings(&settings);
        let vendor_form = VendorForm::from_settings(&settings, &hardware);
        let battery_form = BatteryForm::from_settings(&settings);
        let activity_ai = ActivityAiForm::from_settings(&settings, has_key);
        let oscilloscope = OscilloscopeData::new(hardware.max_turbo_ghz() as f32);

        let (progress_tx, progress_rx) = mpsc::channel(32);

        let (main_id, open_main_task) = open_main_window();
        service.set_window_visible(true);

        let state = UiState {
            active_page: Page::Dashboard,
            main_window: Some(main_id),
            toast_window: None,
            toast_content: None,
            toast_generation: 0,
            hardware,
            settings,
            telemetry,
            oscilloscope,
            live_power: None,
            effective_presets,
            measured_profile_ghz: HashMap::new(),
            before_compare: String::new(),
            prev_is_on_ac: None,
            last_auto_clean_label: "Belum berjalan".into(),
            last_auto_clean_instant: None,
            last_battery_alert_instant: None,
            is_busy: false,
            progress: ProgressBanner::default(),
            modal,
            update_result: None,
            vendor_status,
            memory_form,
            cpu_form: CpuForm::default(),
            cpu_form_dirty: false,
            vendor_form,
            tweaks_form: TweaksForm::default(),
            battery_form,
            health_report: None,
            health_loading: true,
            health_show_progress: false,
            screen_time_today,
            screen_time_7d,
            activity_ai,
            logs,
            log_expanded: false,
        };

        let mut app = Self {
            service: Arc::clone(&service),
            wake_flag,
            tray: TrayController::init(),
            audio: AudioPlayer::spawn(),
            telemetry_rx,
            progress_tx,
            progress_rx,
            last_power_sync: Instant::now() - Duration::from_secs(10),
            last_screen_time_ui: Instant::now(),
            log_ring,
            ring_tail: None,
            last_log_sync: Instant::now(),
            state,
        };
        app.sync_logs_from_ring();

        // Non-blocking startup probes (live power, DPST, TaskScheduler COM autostart, battery threshold, health, updates)
        let mut startup_list = vec![
            open_main_task.map(Message::WindowOpened),
            spawn_live_power(Arc::clone(&service), app.state.telemetry.is_on_ac),
            spawn_dpst_read(Arc::clone(&service)),
            spawn_autostart_query(Arc::clone(&service)),
            spawn_battery_threshold_detect(Arc::clone(&service)),
            spawn_health_scan(Arc::clone(&service)),
            spawn_update_check(Arc::clone(&service)),
        ];

        // Non-blocking startup vendor auto-apply (Intel ThrottleStop or AMD RyzenAdj) if binary is available
        let should_auto_apply = app.state.vendor_status.available
            && (app.state.hardware.is_amd() || app.state.hardware.is_intel())
            && if app.state.hardware.is_amd() {
                app.state.settings.auto_apply_ryzenadj_on_startup
            } else {
                app.state.settings.auto_apply_throttlestop_on_startup
            };
        if should_auto_apply {
            let last_prof = PowerProfile::parse_loose(&app.state.settings.last_profile);
            let svc = Arc::clone(&service);
            startup_list.push(Task::perform(
                async move {
                    match svc.apply_power_profile(last_prof).await {
                        Ok(rep) => Ok((
                            rep.messages,
                            format!(
                                "Auto-apply startup aktif: {} (PL1 {}W / PL2 {}W).",
                                last_prof.display_label(),
                                rep.effective_preset.pl1_watts,
                                rep.effective_preset.pl2_watts
                            ),
                        )),
                        Err(e) => Err(e.to_string()),
                    }
                },
                Message::StartupAutoApplied,
            ));
        }

        (app, Task::batch(startup_list))
    }

    pub fn title(&self, window: window::Id) -> String {
        if self.state.toast_window == Some(window) {
            TOAST_WINDOW_TITLE.to_string()
        } else {
            MAIN_WINDOW_TITLE.to_string()
        }
    }

    pub fn theme(&self, _window: window::Id) -> Theme {
        theme::app_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick_ms = if self.state.progress.visible { 16 } else { 50 };
        Subscription::batch([
            window::close_requests().map(Message::WindowCloseRequested),
            iced::time::every(Duration::from_millis(tick_ms)).map(|_| Message::PollPlatformTick),
            event::listen_with(|ev, _status, _id| match ev {
                event::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(Named::Escape),
                    ..
                }) => Some(Message::KeyboardEscape),
                event::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(Named::Tab),
                    modifiers,
                    ..
                }) => Some(Message::KeyboardTab {
                    shift: modifiers.shift(),
                }),
                _ => None,
            }),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectPage(page) => {
                self.state.active_page = page;
                if page == Page::ActivityAi {
                    self.refresh_screen_time_state();
                }
                Task::none()
            }

            Message::WindowOpened(id) => {
                if self.state.main_window == Some(id) {
                    win_window::apply_dark_titlebar_by_title(MAIN_WINDOW_TITLE);
                    self.service.set_window_visible(true);
                }
                Task::none()
            }

            Message::WindowCloseRequested(id) => {
                if self.state.toast_window == Some(id) {
                    self.state.toast_window = None;
                    self.state.toast_content = None;
                    return window::close(id);
                }
                if self.state.main_window == Some(id) {
                    if self.state.settings.minimize_to_tray {
                        self.state.main_window = None;
                        self.service.set_window_visible(false);
                        self.log("ATunnerCode diminimalkan ke System Tray (hemat RAM di background).");
                        return window::close(id);
                    }
                    return iced::exit();
                }
                window::close(id)
            }

            Message::KeyboardEscape => {
                match self.state.modal {
                    ModalState::Tour(_) => return self.update(Message::FinishTour),
                    ModalState::PresetEditor { .. } => {
                        self.state.modal = ModalState::None;
                    }
                    ModalState::None => {}
                }
                Task::none()
            }

            Message::KeyboardTab { shift } => {
                if !matches!(self.state.modal, ModalState::None) {
                    // Keep Tab/Shift+Tab inside the open modal; never reach widgets behind it.
                    return modal_focus::step(!shift);
                }
                if shift {
                    operation::focus_previous()
                } else {
                    operation::focus_next()
                }
            }

            Message::PollPlatformTick => self.handle_platform_poll(),

            Message::TrayAction(cmd) => match cmd {
                TrayCmd::OpenApp => self.show_or_focus_main_window(),
                TrayCmd::CleanMemory => self.update(Message::RunMemoryClean(CleanTrigger::Manual)),
                TrayCmd::ApplyProfile(p) => self.update(Message::ApplyProfile(p)),
                TrayCmd::Quit => iced::exit(),
            },

            Message::SingleInstanceWake => {
                self.log("Instance baru mendeteksi ATunnerCode sudah aktif — menampilkan jendela utama.");
                self.show_or_focus_main_window()
            }

            Message::ToggleLogDrawer => {
                self.state.log_expanded = !self.state.log_expanded;
                self.sync_logs_from_ring();
                Task::none()
            }

            Message::ClearLogs => {
                if let Some(ring) = &self.log_ring {
                    ring.clear();
                }
                self.ring_tail = None;
                self.state.logs.clear();
                Task::none()
            }

            Message::OpenFromToast => {
                let mut tasks = vec![self.show_or_focus_main_window()];
                if let Some(tid) = self.state.toast_window.take() {
                    self.state.toast_content = None;
                    tasks.push(window::close(tid));
                }
                Task::batch(tasks)
            }

            Message::DismissToast(gen) => {
                if gen == 0 || gen == self.state.toast_generation {
                    if let Some(tid) = self.state.toast_window.take() {
                        self.state.toast_content = None;
                        return window::close(tid);
                    }
                }
                Task::none()
            }

            Message::HideProgressIfIdle => {
                if !self.state.is_busy && self.state.progress.finished && self.state.progress.display_percent >= 99.5 {
                    self.state.progress.visible = false;
                }
                Task::none()
            }

            Message::TelemetryTick(snap) => self.handle_telemetry_tick(snap),

            Message::LivePowerLoaded(res) => {
                match res {
                    Ok(lp) => {
                        // Never overwrite CPU & Layar edits the user has not applied yet.
                        if !self.state.cpu_form_dirty {
                            self.state.cpu_form.boost_mode =
                                crate::state::BoostModeOption::from_code(lp.boost_mode);
                            self.state.cpu_form.epp_val = lp.epp_value.min(100);
                            self.state.cpu_form.min_cpu_text = lp.min_cpu_pct.to_string();
                            self.state.cpu_form.max_cpu_text = lp.max_cpu_pct.to_string();
                            self.state.cpu_form.igpu_mode =
                                crate::state::IgpuModeOption::from_code(lp.uhd_mode);
                        }
                        self.state.live_power = Some(lp);
                    }
                    Err(e) => {
                        warn!("live power sync failed: {e}");
                    }
                }
                Task::none()
            }

            Message::DpstStateLoaded(res) => {
                if let Ok(val) = res {
                    self.state.cpu_form.dpst_enabled = val;
                }
                Task::none()
            }

            Message::AutoStartLoaded(res) => {
                self.state.tweaks_form.auto_start_loading = false;
                match res {
                    Ok(enabled) => self.state.tweaks_form.auto_start_windows = enabled,
                    Err(e) => self.log(format!("Cek Auto-Start Task Scheduler: {e}")),
                }
                Task::none()
            }

            Message::BatteryThresholdLoaded(res) => {
                if let Ok(status) = res {
                    // Only OEM hardware (ThinkPad etc.) owns these values; on other machines the
                    // saved Battery Care alert settings stay authoritative.
                    if status.hardware_supported {
                        self.state.battery_form.enabled = status.threshold_enabled;
                        self.state.battery_form.start_pct_text = status.start_percent.to_string();
                        self.state.battery_form.stop_pct_text = status.stop_percent.to_string();
                    }
                    self.state.battery_form.status = status;
                }
                Task::none()
            }

            Message::HealthLoaded(res) => {
                self.state.health_loading = false;
                let show_progress = std::mem::take(&mut self.state.health_show_progress);
                if show_progress {
                    self.state.is_busy = false;
                }
                match res {
                    Ok(rep) => {
                        self.state.health_report = Some(rep);
                        if show_progress {
                            self.finish_progress(
                                "Pemindaian kesehatan sistem selesai!",
                                theme::ACCENT_GREEN,
                            )
                        } else {
                            Task::none()
                        }
                    }
                    Err(e) => {
                        self.log(format!("Gagal memindai kesehatan sistem: {e}"));
                        if show_progress {
                            self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                        } else {
                            Task::none()
                        }
                    }
                }
            }

            Message::UpdateChecked(res) => {
                match res {
                    Ok(u) => {
                        if u.update_available {
                            self.log(format!(
                                "Update tersedia: v{} (saat ini v{}).",
                                u.latest_version, u.current_version
                            ));
                        }
                        self.state.update_result = Some(u);
                    }
                    Err(e) => self.log(format!("Cek update gagal: {e}")),
                }
                Task::none()
            }

            Message::TaskProgress(tp) => {
                // Record genuine backend progress step; never reset `finished` or reopen
                // the overlay from a late queued message after the task already completed.
                if self.state.progress.visible {
                    self.push_real_step(tp.message.clone(), "Dibersihkan", false);
                    if !self.state.progress.finished {
                        self.state.progress.message = tp.message;
                    }
                    self.state.progress.percent = self.state.progress.percent.max(tp.percent).min(98);
                } else if self.state.is_busy {
                    self.start_overlay_curtain(tp.message.clone(), theme::ACCENT_PHANTOM);
                    self.push_real_step(tp.message, "Dibersihkan", false);
                    self.state.progress.percent = tp.percent.min(98);
                }
                Task::none()
            }

            // ==================== DASHBOARD & PROFILES ====================
            Message::ApplyProfile(profile) => {
                if self.state.is_busy {
                    self.log("Proses lain sedang berjalan, harap tunggu sebentar...");
                    return Task::none();
                }
                let cur_mode = self
                    .state
                    .live_power
                    .as_ref()
                    .map(|p| p.detected_mode_label.as_str())
                    .unwrap_or("Unknown");
                self.state.before_compare =
                    format!("{cur_mode} ({:.2} GHz)", self.state.telemetry.current_ghz());

                let accent = match profile {
                    PowerProfile::BatteryEco => theme::ACCENT_GREEN,
                    PowerProfile::BalancedDaily => theme::ACCENT_BLUE,
                    PowerProfile::PerformanceGaming => theme::ACCENT_AMBER,
                    PowerProfile::OverclockSustained => theme::ACCENT_RED,
                };
                self.begin_progress(
                    format!("Menerapkan profil {}...", profile.display_label()),
                    accent,
                );

                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move {
                        match svc.apply_power_profile(profile).await {
                            Ok(rep) => {
                                let summary = format!(
                                    "Profil [{}] aktif (PL1 {}W / PL2 {}W, EPP {})!",
                                    profile.display_label(),
                                    rep.effective_preset.pl1_watts,
                                    rep.effective_preset.pl2_watts,
                                    rep.effective_preset.ts_epp
                                );
                                Ok((rep.messages, summary))
                            }
                            Err(e) => Err(e.to_string()),
                        }
                    },
                    move |r| Message::ProfileApplied(profile, r),
                )
            }

            Message::ProfileApplied(_profile, res) => {
                self.state.is_busy = false;
                self.sync_settings_from_service();
                match res {
                    Ok((msgs, summary)) => {
                        for m in msgs {
                            self.push_real_step(m.clone(), "OK", false);
                            self.log(m);
                        }
                        let is_ac = self.state.telemetry.is_on_ac;
                        self.state.cpu_form_dirty = false;
                        Task::batch([
                            self.finish_progress(summary, theme::ACCENT_GREEN),
                            spawn_live_power(Arc::clone(&self.service), is_ac),
                        ])
                    }
                    Err(e) => {
                        self.log(format!("Gagal menerapkan profil daya: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            // Startup auto-apply runs outside the busy/progress flow, so it must not clear
            // `is_busy` owned by a user-started operation.
            Message::StartupAutoApplied(res) => match res {
                Ok((msgs, summary)) => {
                    for m in msgs {
                        self.log(m);
                    }
                    self.log(summary);
                    self.sync_settings_from_service();
                    spawn_live_power(Arc::clone(&self.service), self.state.telemetry.is_on_ac)
                }
                Err(e) => {
                    self.log(format!("Auto-apply startup gagal: {e}"));
                    Task::none()
                }
            },

            Message::OpenUpdateUrl(url) => {
                match self.service.open_allowlisted_url(&url) {
                    Ok(()) => self.log(format!("Membuka halaman rilis: {url}")),
                    Err(e) => {
                        self.log(format!("URL rilis ditolak ({e}); membuka halaman rilis resmi."));
                        if let Err(e2) = self.service.open_official_url(OfficialUrl::AtunnerReleases) {
                            self.log(format!("Gagal membuka URL resmi: {e2}"));
                        }
                    }
                }
                Task::none()
            }

            Message::ToggleAutoSwitchBattery(enabled) => {
                if let Err(e) = self.service.update_settings(|s| {
                    s.auto_switch_on_battery = enabled;
                }) {
                    self.log(format!("Gagal menyimpan Auto-Switch AC/DC: {e}"));
                } else {
                    self.sync_settings_from_service();
                    self.log(format!(
                        "Auto-Switch AC/DC saat cabut charger: {}",
                        if enabled { "Aktif" } else { "Nonaktif" }
                    ));
                }
                Task::none()
            }

            Message::RunQuickOptimize => {
                if self.state.is_busy {
                    return Task::none();
                }
                self.persist_memory_form();
                let mut areas = self.state.memory_form.areas;
                if areas.is_empty() {
                    areas = MemoryArea::default_areas();
                }
                self.begin_progress("Menjalankan Optimasi Instan 1-Klik...", theme::ACCENT_RED);
                let svc = Arc::clone(&self.service);
                let tx = self.progress_tx.clone();
                Task::perform(
                    async move {
                        let mem_res = svc
                            .clean_memory(areas, CleanTrigger::Manual, tx)
                            .await
                            .map_err(|e| e.to_string())?;
                        let prof_rep = svc
                            .apply_power_profile(PowerProfile::BalancedDaily)
                            .await
                            .map_err(|e| e.to_string())?;
                        let mut msgs = mem_res.details.clone();
                        msgs.push(format!(
                            "[Optimasi Cepat] RAM Dibebaskan: {:.1} MB ({}% -> {}%)",
                            mem_res.freed_mb(),
                            mem_res.before.load_percent,
                            mem_res.after.load_percent
                        ));
                        msgs.extend(prof_rep.messages);
                        let summary = format!(
                            "Optimasi selesai — {:.1} MB dibebaskan & Mode Seimbang aktif!",
                            mem_res.freed_mb()
                        );
                        Ok((msgs, summary))
                    },
                    |r| Message::ProfileApplied(PowerProfile::BalancedDaily, r),
                )
            }

            Message::RunSafeAutoSetup => {
                if self.state.is_busy {
                    return Task::none();
                }
                self.begin_progress("Menjalankan Auto-Setup Aman (1-Klik Pemula)...", theme::ACCENT_GREEN);
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || svc.run_safe_auto_setup())
                            .await
                            .map_err(|e| e.to_string())?
                            .map(|rep| {
                                (
                                    rep.messages,
                                    "Auto-Setup Aman selesai! Mode Harian Seimbang & proteksi aktif."
                                        .to_string(),
                                )
                            })
                            .map_err(|e| e.to_string())
                    },
                    |r| Message::ProfileApplied(PowerProfile::BalancedDaily, r),
                )
            }

            Message::OpenPresetEditor(profile) => {
                let eff = self.service.effective_preset(profile);
                self.state.modal = ModalState::PresetEditor {
                    profile,
                    draft: PresetEditorDraft {
                        profile_title: profile.display_label().to_string(),
                        is_amd: self.state.hardware.is_amd(),
                        pl1: eff.pl1_watts.to_string(),
                        pl2: eff.pl2_watts.to_string(),
                        sst_min: eff.sst_min.to_string(),
                        sst_max: eff.sst_max.to_string(),
                        tctl_c: eff.tctl_temp_c.to_string(),
                        ts_epp: eff.ts_epp.to_string(),
                        win_epp: eff.win_epp.to_string(),
                    },
                };
                // Move focus into the editor and drop any focus left on inputs behind it.
                modal_focus::step(true)
            }

            Message::PresetEditorChanged(field, val) => {
                if let ModalState::PresetEditor { ref mut draft, .. } = self.state.modal {
                    match field {
                        PresetField::Pl1 => draft.pl1 = val,
                        PresetField::Pl2 => draft.pl2 = val,
                        PresetField::SstMin => draft.sst_min = val,
                        PresetField::SstMax => draft.sst_max = val,
                        PresetField::TctlC => draft.tctl_c = val,
                        PresetField::TsEpp => draft.ts_epp = val,
                        PresetField::WinEpp => draft.win_epp = val,
                    }
                }
                Task::none()
            }

            Message::SavePresetOverride => {
                if let ModalState::PresetEditor { profile, draft } = self.state.modal.clone() {
                    let cur = self.service.effective_preset(profile);
                    let ov = PresetOverride {
                        pl1_watts: parse_u32(&draft.pl1, cur.pl1_watts),
                        pl2_watts: parse_u32(&draft.pl2, cur.pl2_watts),
                        sst_min: parse_u32(&draft.sst_min, cur.sst_min),
                        sst_max: parse_u32(&draft.sst_max, cur.sst_max),
                        ts_epp: parse_u32(&draft.ts_epp, cur.ts_epp),
                        win_epp: parse_u32(&draft.win_epp, cur.win_epp),
                        tctl_temp_c: parse_u32(&draft.tctl_c, cur.tctl_temp_c),
                    }
                    .clamped();
                    match self.service.update_settings(|s| {
                        s.custom_presets
                            .insert(profile.key().to_string(), ov.clone());
                    }) {
                        Ok(_) => {
                            self.sync_settings_from_service();
                            self.log(format!(
                                "Preset [{}] disimpan: PL1={}W, PL2={}W, SST={}-{}x, TCTL={}°C, EPP={}, WinEPP={}%.",
                                profile.display_label(),
                                ov.pl1_watts,
                                ov.pl2_watts,
                                ov.sst_min,
                                ov.sst_max,
                                ov.tctl_temp_c,
                                ov.ts_epp,
                                ov.win_epp
                            ));
                        }
                        Err(e) => self.log(format!("Gagal menyimpan preset: {e}")),
                    }
                    self.state.modal = ModalState::None;
                }
                Task::none()
            }

            Message::ResetPresetOverride => {
                if let ModalState::PresetEditor { profile, .. } = self.state.modal.clone() {
                    if let Err(e) = self.service.update_settings(|s| {
                        s.custom_presets.remove(profile.key());
                    }) {
                        self.log(format!("Gagal mereset preset: {e}"));
                    } else {
                        self.sync_settings_from_service();
                        self.log(format!(
                            "Preset [{}] dikembalikan ke default chipset.",
                            profile.display_label()
                        ));
                    }
                    self.state.modal = ModalState::None;
                }
                Task::none()
            }

            Message::CloseModal => {
                self.state.modal = ModalState::None;
                Task::none()
            }

            // ==================== MEMORY PAGE ====================
            Message::MemoryChanged(field) => {
                let f = &mut self.state.memory_form;
                match field {
                    MemoryField::ToggleArea(flag, on) => f.areas.set(flag, on),
                    MemoryField::AutoClean(v) => f.auto_clean_enabled = v,
                    MemoryField::SafeSsd(v) => f.safe_ssd_mode = v,
                    MemoryField::Interval(v) => f.interval_text = v,
                    MemoryField::Threshold(v) => f.threshold_text = v,
                    MemoryField::Exclusions(v) => f.exclusions_csv = v,
                    MemoryField::NotifyAuto(v) => f.notify_auto = v,
                    MemoryField::NotifyManual(v) => f.notify_manual = v,
                    MemoryField::UseToast(v) => f.use_toast = v,
                    MemoryField::SelectRecommendedSafe => {
                        f.areas = MemoryArea::default_areas();
                        self.log("Memilih area pembersihan RAM yang aman & direkomendasikan.");
                    }
                }
                Task::none()
            }

            Message::SaveMemorySettings => {
                self.persist_memory_form();
                self.log("Pengaturan Auto-Clean & Notifikasi berhasil disimpan.");
                Task::none()
            }

            Message::TestNotification => {
                self.persist_memory_form();
                self.log("Notifikasi tes dikirim sesuai pengaturan Anda.");
                self.show_toast(
                    "ATunnerCode • Tes Notifikasi",
                    "RAM dibebaskan 384.5 MB (76% -> 58%)",
                    "Pemicu: Tes Notifikasi • Selesai dalam 120 ms",
                    theme::ACCENT_GREEN,
                )
            }

            Message::RunMemoryClean(trigger) => {
                if self.state.is_busy {
                    self.log("Proses lain sedang berjalan, harap tunggu sebentar...");
                    return Task::none();
                }
                // Background auto-clean runs from the saved settings only; it must not persist
                // (and thereby commit) unsaved edits in the Memory form.
                let areas = if trigger == CleanTrigger::AutoThreshold {
                    MemoryArea::from_bits_truncate(self.state.settings.selected_memory_areas)
                } else {
                    self.persist_memory_form();
                    self.state.memory_form.areas
                };
                if areas.is_empty() {
                    self.log("Pilih minimal satu area memori di menu Pembersih RAM.");
                    return Task::none();
                }
                self.begin_progress("Memulai pembersihan RAM...", theme::ACCENT_RED);
                let svc = Arc::clone(&self.service);
                let tx = self.progress_tx.clone();
                Task::perform(
                    async move {
                        svc.clean_memory(areas, trigger, tx)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::MemoryCleanFinished,
                )
            }

            Message::MemoryCleanFinished(res) => {
                self.state.is_busy = false;
                match res {
                    Ok(r) => {
                        let now_str = Local::now().format("%H:%M:%S").to_string();
                        let freed = r.freed_mb();
                        self.state.last_auto_clean_instant = Some(Instant::now());
                        self.state.last_auto_clean_label =
                            format!("Terakhir {} (-{:.0} MB)", &now_str[..5], freed.max(0.0));
                        self.state.memory_form.last_clean_summary = format!(
                            "Terakhir dibersihkan: {} ({}) — Bebas {:.1} MB ({}% -> {}%)",
                            now_str,
                            r.trigger.label(),
                            freed,
                            r.before.load_percent,
                            r.after.load_percent
                        );
                        self.log(format!(
                            "[{}] Selesai {}ms | RAM Dibebaskan: {:.1} MB ({}% -> {}%)",
                            r.trigger.label(),
                            r.duration_ms,
                            freed,
                            r.before.load_percent,
                            r.after.load_percent
                        ));
                        for d in &r.details {
                            self.push_real_step(d.clone(), "Dibersihkan", false);
                        }
                        for err_line in &r.errors {
                            self.push_real_step(err_line.clone(), "Catatan", true);
                        }
                        if !r.errors.is_empty() {
                            self.log(format!("Catatan: {}", r.errors.join("; ")));
                        }

                        let mut tasks = vec![self.finish_progress(
                            format!(
                                "Pembersihan RAM selesai — {:.1} MB dibebaskan ({}% -> {}%)",
                                freed, r.before.load_percent, r.after.load_percent
                            ),
                            theme::ACCENT_GREEN,
                        )];

                        let is_auto = r.trigger == CleanTrigger::AutoThreshold;
                        let should_notify = (is_auto && self.state.settings.notify_on_auto_clean)
                            || (!is_auto && self.state.settings.notify_on_manual_clean);

                        if should_notify && self.state.settings.use_modern_toast {
                            let title = if is_auto {
                                "ATunnerCode • Auto-Clean Background"
                            } else {
                                "ATunnerCode • Pembersihan RAM"
                            };
                            let msg = format!(
                                "RAM dibebaskan {:.1} MB ({}% -> {}%)",
                                freed, r.before.load_percent, r.after.load_percent
                            );
                            let meta = format!(
                                "Pemicu: {} • Selesai dalam {} ms",
                                r.trigger.label(),
                                r.duration_ms
                            );
                            tasks.push(self.show_toast(title, &msg, &meta, theme::ACCENT_GREEN));
                        }
                        Task::batch(tasks)
                    }
                    Err(e) => {
                        self.log(format!("Gagal membersihkan RAM: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            // ==================== CPU & DISPLAY ====================
            Message::CpuChanged(field) => {
                self.state.cpu_form_dirty = true;
                let f = &mut self.state.cpu_form;
                match field {
                    CpuField::BoostMode(m) => f.boost_mode = m,
                    CpuField::Epp(v) => f.epp_val = v,
                    CpuField::MinCpu(v) => f.min_cpu_text = v,
                    CpuField::MaxCpu(v) => f.max_cpu_text = v,
                    CpuField::IgpuMode(m) => f.igpu_mode = m,
                    CpuField::ActiveCooling(v) => f.active_cooling = v,
                }
                Task::none()
            }

            Message::ApplyCustomAc => {
                if self.state.is_busy {
                    return Task::none();
                }
                let f = &self.state.cpu_form;
                let cfg = CustomAcTuning {
                    boost_mode_ac: f.boost_mode.code(),
                    epp_ac: f.epp_val,
                    min_cpu_ac: parse_u32(&f.min_cpu_text, 5),
                    max_cpu_ac: parse_u32(&f.max_cpu_text, 100),
                    uhd_mode_ac: f.igpu_mode.code(),
                    active_cooling_ac: f.active_cooling,
                }
                .clamped();
                self.state.cpu_form.min_cpu_text = cfg.min_cpu_ac.to_string();
                self.state.cpu_form.max_cpu_text = cfg.max_cpu_ac.to_string();

                self.begin_progress("Menerapkan pengaturan CPU & iGPU...", theme::ACCENT_BLUE);
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.apply_custom_ac(cfg).await.map_err(|e| e.to_string()) },
                    |r| Message::SimpleActionFinished("CPU & iGPU".into(), r),
                )
            }

            Message::ToggleDpst(enable) => {
                self.state.cpu_form.dpst_enabled = Some(enable);
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.set_intel_dpst(enable).await.map_err(|e| e.to_string()) },
                    move |r| Message::DpstToggled(enable, r),
                )
            }

            // DPST is a standalone toggle: it never owns `is_busy`, and a failure rolls the
            // optimistic switch back to the previous state.
            Message::DpstToggled(enable, res) => match res {
                Ok(msg) => {
                    self.log(msg.clone());
                    Task::batch([
                        self.report_idle(msg, true),
                        spawn_dpst_read(Arc::clone(&self.service)),
                    ])
                }
                Err(e) => {
                    self.state.cpu_form.dpst_enabled = Some(!enable);
                    self.log(format!("[Intel DPST] Gagal: {e}"));
                    Task::batch([
                        self.report_idle(format!("Gagal: {e}"), false),
                        spawn_dpst_read(Arc::clone(&self.service)),
                    ])
                }
            },

            Message::SimpleActionFinished(label, res) => {
                self.state.is_busy = false;
                match res {
                    Ok(msg) => {
                        self.sync_settings_from_service();
                        self.push_real_step(msg.clone(), "Selesai", false);
                        self.log(msg.clone());
                        let is_ac = self.state.telemetry.is_on_ac;
                        let mut tasks = vec![self.finish_progress(msg, theme::ACCENT_GREEN)];
                        if label == "CPU & iGPU" {
                            self.state.cpu_form_dirty = false;
                            tasks.push(spawn_live_power(Arc::clone(&self.service), is_ac));
                        }
                        Task::batch(tasks)
                    }
                    Err(e) => {
                        self.log(format!("[{label}] Gagal: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            // ==================== POWER & BOOST (INTEL / AMD) ====================
            Message::VendorChanged(field) => {
                let f = &mut self.state.vendor_form;
                match field {
                    VendorField::Path(v) => f.path_text = v,
                    VendorField::Pl1(v) => f.pl1_text = v,
                    VendorField::Pl2(v) => f.pl2_text = v,
                    VendorField::Slow(v) => f.slow_text = v,
                    VendorField::SstMin(v) => f.sst_min_text = v,
                    VendorField::SstMax(v) => f.sst_max_text = v,
                    VendorField::Tctl(v) => f.tctl_text = v,
                    VendorField::TsEpp(v) => f.ts_epp_text = v,
                    VendorField::SyncMmio(v) => f.sync_mmio = v,
                    VendorField::ClampPl(v) => f.clamp_pl = v,
                    VendorField::AutoApplyStartup(v) => {
                        f.auto_apply_startup = v;
                        let is_amd = self.state.hardware.is_amd();
                        match self.service.update_settings(|s| {
                            if is_amd {
                                s.auto_apply_ryzenadj_on_startup = v;
                            } else {
                                s.auto_apply_throttlestop_on_startup = v;
                            }
                        }) {
                            Ok(saved) => self.state.settings = saved,
                            Err(e) => self.log(format!("Gagal menyimpan auto-apply startup: {e}")),
                        }
                    }
                    VendorField::LoadQuickPreset {
                        pl1,
                        pl2,
                        slow,
                        sst_min,
                        sst_max,
                        tctl,
                        epp,
                    } => {
                        f.pl1_text = pl1.to_string();
                        f.pl2_text = pl2.to_string();
                        f.slow_text = slow.to_string();
                        f.sst_min_text = sst_min.to_string();
                        f.sst_max_text = sst_max.to_string();
                        f.tctl_text = tctl.to_string();
                        f.ts_epp_text = epp.to_string();
                    }
                }
                Task::none()
            }

            Message::PickVendorBinary => {
                let is_amd = self.state.hardware.is_amd();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let (title, filter_name) = if is_amd {
                                ("Pilih ryzenadj.exe", "RyzenAdj (ryzenadj.exe)")
                            } else {
                                ("Pilih ThrottleStop.exe", "ThrottleStop (ThrottleStop.exe)")
                            };
                            rfd::FileDialog::new()
                                .set_title(title)
                                .add_filter(filter_name, &["exe"])
                                .pick_file()
                                .map(|p| p.display().to_string())
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    Message::VendorBinaryPicked,
                )
            }

            Message::VendorBinaryPicked(Some(path)) => {
                let is_amd = self.state.hardware.is_amd();
                self.state.vendor_form.path_text = path.clone();
                if let Err(e) = self.service.update_settings(|s| {
                    if is_amd {
                        s.ryzenadj_path = path.clone();
                    } else {
                        s.throttlestop_path = path.clone();
                    }
                }) {
                    self.log(format!("Gagal menyimpan path vendor binary: {e}"));
                } else {
                    self.sync_settings_from_service();
                    self.log(format!("Path vendor binary diperbarui: {path}"));
                }
                Task::none()
            }

            Message::VendorBinaryPicked(None) => Task::none(),

            Message::ApplyVendorTuning { restart_tool } => {
                if self.state.is_busy {
                    return Task::none();
                }
                let is_amd = self.state.hardware.is_amd();
                let path_trim = self.state.vendor_form.path_text.trim().to_string();
                let _ = self.service.update_settings(|s| {
                    if is_amd {
                        s.ryzenadj_path = path_trim.clone();
                        s.auto_apply_ryzenadj_on_startup =
                            self.state.vendor_form.auto_apply_startup;
                    } else {
                        s.throttlestop_path = path_trim.clone();
                        s.auto_apply_throttlestop_on_startup =
                            self.state.vendor_form.auto_apply_startup;
                    }
                });
                self.state.vendor_status = self.service.vendor_status();

                let pl1 = parse_u32(&self.state.vendor_form.pl1_text, 25);
                let pl2 = parse_u32(&self.state.vendor_form.pl2_text, 44);
                let slow = parse_u32(&self.state.vendor_form.slow_text, (pl1 + pl2) / 2);
                let sst_min = parse_u32(&self.state.vendor_form.sst_min_text, 1);
                let sst_max = parse_u32(&self.state.vendor_form.sst_max_text, 42);
                let tctl = parse_u32(&self.state.vendor_form.tctl_text, 85);
                let epp = parse_u32(&self.state.vendor_form.ts_epp_text, 90);
                let sync_mmio = self.state.vendor_form.sync_mmio;
                let clamp_pl = self.state.vendor_form.clamp_pl;

                if !is_amd && !restart_tool {
                    // Save ThrottleStop.ini only without restarting
                    let exe_opt = self
                        .state
                        .vendor_status
                        .executable_path
                        .clone()
                        .or_else(|| (!path_trim.is_empty()).then(|| PathBuf::from(&path_trim)));
                    let params = ThrottleStopParams {
                        pl1_watts: pl1,
                        pl2_watts: pl2,
                        sst_min,
                        sst_max,
                        epp_value: epp,
                        sync_mmio,
                        clamp_pl,
                    };
                    let Some(exe) = exe_opt else {
                        self.log("Pilih file ThrottleStop.exe terlebih dahulu.");
                        return self.finish_progress(
                            "Gagal: pilih file ThrottleStop.exe terlebih dahulu.",
                            theme::ACCENT_RED,
                        );
                    };
                    self.begin_progress("Menyimpan ThrottleStop.ini...", theme::ACCENT_BLUE);
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                write_throttlestop_ini(&exe, params).map_err(|e| e.to_string())
                            })
                            .await
                            .map_err(|e| e.to_string())?
                        },
                        move |r| Message::ThrottleStopIniSaved(params, r),
                    );
                }

                let req = if is_amd {
                    VendorTuningRequest::AmdRyzenAdj {
                        stapm_watts: pl1,
                        slow_watts: slow,
                        fast_watts: pl2,
                        tctl_temp_c: tctl,
                    }
                } else {
                    VendorTuningRequest::IntelThrottleStop {
                        pl1_watts: pl1,
                        pl2_watts: pl2,
                        sst_min,
                        sst_max,
                        epp_value: epp,
                        sync_mmio,
                        clamp_pl,
                    }
                };

                self.begin_progress(
                    if is_amd {
                        "Menerapkan batas daya AMD RyzenAdj..."
                    } else {
                        "Menerapkan ThrottleStop PL1/PL2 & Restart..."
                    },
                    theme::ACCENT_RED,
                );
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.apply_vendor_tuning(req).await.map_err(|e| e.to_string()) },
                    |r| Message::SimpleActionFinished("Power & Boost".into(), r),
                )
            }

            Message::ThrottleStopIniSaved(p, res) => {
                self.state.is_busy = false;
                match res {
                    Ok(msg) => {
                        match self.service.update_settings(|s| {
                            s.last_pl1_watts = p.pl1_watts;
                            s.last_pl2_watts = p.pl2_watts;
                            s.last_sst_min = p.sst_min;
                            s.last_sst_max = p.sst_max;
                            s.last_ts_epp = p.epp_value;
                            s.last_sync_mmio = p.sync_mmio;
                            s.last_clamp_pl = p.clamp_pl;
                        }) {
                            Ok(saved) => self.state.settings = saved,
                            Err(e) => {
                                self.log(format!("Gagal menyimpan parameter ThrottleStop: {e}"));
                            }
                        }
                        self.log(msg.clone());
                        self.finish_progress(msg, theme::ACCENT_GREEN)
                    }
                    Err(e) => {
                        self.log(format!("[ThrottleStop INI] Gagal: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            Message::StartCalibration => {
                if self.state.is_busy {
                    return Task::none();
                }
                self.begin_progress(
                    "Menjalankan Kalibrasi Pendingin (15 Detik)...",
                    theme::ACCENT_GREEN,
                );
                let svc = Arc::clone(&self.service);
                let tx = self.progress_tx.clone();
                Task::perform(
                    async move {
                        svc.run_thermal_calibration(tx)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::CalibrationFinished,
                )
            }

            Message::CalibrationFinished(res) => {
                self.state.is_busy = false;
                self.sync_settings_from_service();
                match res {
                    Ok(watts) => {
                        let msg = format!(
                            "Kalibrasi selesai — ThermalCeiling optimal terdeteksi: {watts}W!"
                        );
                        self.log(msg.clone());
                        self.finish_progress(msg, theme::ACCENT_GREEN)
                    }
                    Err(e) => {
                        self.log(format!("Kalibrasi pendingin gagal: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            Message::OpenOfficialUrl(target) => {
                if let Err(e) = self.service.open_official_url(target) {
                    self.log(format!("Gagal membuka URL resmi: {e}"));
                } else {
                    self.log(format!("Membuka halaman resmi: {}", target.as_str()));
                }
                Task::none()
            }

            // ==================== SYSTEM TWEAKS ====================
            Message::TweaksChanged(field) => {
                let f = &mut self.state.tweaks_form;
                match field {
                    TweaksField::Telemetry(v) => f.disable_telemetry = v,
                    TweaksField::SysMain(v) => f.disable_sysmain = v,
                    TweaksField::PowerThrottling(v) => f.disable_power_throttling = v,
                    TweaksField::TcpNagle(v) => f.optimize_tcp_nagle = v,
                    TweaksField::GameMode(v) => f.enable_game_mode = v,
                }
                Task::none()
            }

            Message::ApplyTweaks => {
                if self.state.is_busy {
                    return Task::none();
                }
                let sel = TweaksSelection {
                    disable_telemetry: self.state.tweaks_form.disable_telemetry,
                    disable_sysmain: self.state.tweaks_form.disable_sysmain,
                    disable_power_throttling: self.state.tweaks_form.disable_power_throttling,
                    optimize_network_tcp: self.state.tweaks_form.optimize_tcp_nagle,
                    enable_game_mode: self.state.tweaks_form.enable_game_mode,
                };
                self.begin_progress(
                    "Menerapkan optimasi sistem & jaringan (Native Win32/COM)...",
                    theme::ACCENT_RED,
                );
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.apply_tweaks(sel).await.map_err(|e| e.to_string()) },
                    |r| {
                        Message::TweaksBatchFinished(
                            "Optimasi sistem & jaringan berhasil diterapkan!".into(),
                            r,
                        )
                    },
                )
            }

            Message::RestoreDefaults => {
                if self.state.is_busy {
                    return Task::none();
                }
                self.begin_progress(
                    "Memulihkan pengaturan default Windows dari snapshot...",
                    theme::ACCENT_BLUE,
                );
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.restore_defaults().await.map_err(|e| e.to_string()) },
                    |r| {
                        Message::TweaksBatchFinished(
                            "Pengaturan default Windows dipulihkan!".into(),
                            r,
                        )
                    },
                )
            }

            Message::TweaksBatchFinished(done_msg, res) => {
                self.state.is_busy = false;
                match res {
                    Ok(lines) => {
                        for line in lines {
                            self.log(line);
                        }
                        self.finish_progress(done_msg, theme::ACCENT_GREEN)
                    }
                    Err(e) => {
                        self.log(format!("Optimasi OS gagal: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            Message::ToggleAutoStart(enable) => {
                self.state.tweaks_form.auto_start_windows = enable;
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.set_autostart(enable).await.map_err(|e| e.to_string()) },
                    move |r| Message::AutoStartToggled(enable, r),
                )
            }

            // Auto-start is a standalone toggle: it never owns `is_busy`, and a failure rolls
            // the optimistic switch back.
            Message::AutoStartToggled(enable, res) => match res {
                Ok(msg) => {
                    self.log(msg.clone());
                    self.report_idle(msg, true)
                }
                Err(e) => {
                    self.state.tweaks_form.auto_start_windows = !enable;
                    self.log(format!("[Auto-Start] Gagal: {e}"));
                    self.report_idle(format!("Gagal: {e}"), false)
                }
            },

            Message::ToggleMinimizeToTray(v) => {
                match self.service.update_settings(|s| s.minimize_to_tray = v) {
                    Ok(saved) => self.state.settings = saved,
                    Err(e) => self.log(format!("Gagal menyimpan pengaturan tray: {e}")),
                }
                Task::none()
            }

            Message::ToggleCheckUpdates(v) => {
                match self.service.update_settings(|s| s.check_updates_on_startup = v) {
                    Ok(saved) => self.state.settings = saved,
                    Err(e) => self.log(format!("Gagal menyimpan pengaturan update: {e}")),
                }
                Task::none()
            }

            // ==================== HEALTH & BATTERY ====================
            Message::RefreshHealth(show_progress) => {
                if show_progress {
                    if self.state.is_busy {
                        self.log("Proses lain sedang berjalan, harap tunggu sebentar...");
                        return Task::none();
                    }
                    self.state.health_show_progress = true;
                    self.begin_progress(
                        "Memindai kesehatan hardware, Battery IOCTL, SMART & service...",
                        theme::ACCENT_BLUE,
                    );
                }
                self.state.health_loading = true;
                Task::batch([
                    spawn_health_scan(Arc::clone(&self.service)),
                    spawn_battery_threshold_detect(Arc::clone(&self.service)),
                ])
            }

            Message::CleanTemp => {
                if self.state.is_busy {
                    return Task::none();
                }
                self.begin_progress(
                    "Membersihkan folder %TEMP% & Windows\\Temp...",
                    theme::ACCENT_RED,
                );
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move { svc.clean_temp_folders().await.map_err(|e| e.to_string()) },
                    Message::TempCleaned,
                )
            }

            Message::TempCleaned(res) => {
                self.state.is_busy = false;
                match res {
                    Ok(freed) => {
                        let msg = format!("Sampah Temp dibersihkan: {freed:.1} MB!");
                        self.log(msg.clone());
                        Task::batch([
                            self.finish_progress(msg, theme::ACCENT_GREEN),
                            spawn_health_scan(Arc::clone(&self.service)),
                        ])
                    }
                    Err(e) => {
                        self.log(format!("Gagal membersihkan folder Temp: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            Message::BatteryChanged(field) => {
                let bf = &mut self.state.battery_form;
                match field {
                    BatteryField::Enabled(v) => bf.enabled = v,
                    BatteryField::StartPct(v) => bf.start_pct_text = v,
                    BatteryField::StopPct(v) => bf.stop_pct_text = v,
                }
                Task::none()
            }

            Message::ApplyBatteryThreshold => {
                if self.state.is_busy {
                    return Task::none();
                }
                let enable = self.state.battery_form.enabled;
                let start = parse_u32(&self.state.battery_form.start_pct_text, 25).min(100) as u8;
                let stop = parse_u32(&self.state.battery_form.stop_pct_text, 80).min(100) as u8;
                self.begin_progress("Menerapkan batas baterai...", theme::ACCENT_GREEN);
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move {
                        svc.apply_battery_threshold(enable, start, stop)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |r| Message::BatteryThresholdApplied(enable, start, stop, r),
                )
            }

            // Settings are persisted only after the hardware call succeeds; on failure the form
            // is restored from the last saved values.
            Message::BatteryThresholdApplied(enable, start, stop, res) => {
                self.state.is_busy = false;
                match res {
                    Ok(msg) => {
                        match self.service.update_settings(|s| {
                            s.battery_care_alert_enabled = enable;
                            s.battery_care_start_pct = start;
                            s.battery_care_stop_pct = stop;
                        }) {
                            Ok(saved) => self.state.settings = saved,
                            Err(e) => self.log(format!("Gagal menyimpan Battery Care: {e}")),
                        }
                        self.log(msg.clone());
                        self.finish_progress(msg, theme::ACCENT_GREEN)
                    }
                    Err(e) => {
                        if self.state.battery_form.status.hardware_supported {
                            let s = &self.state.settings;
                            self.state.battery_form.enabled = s.battery_care_alert_enabled;
                            self.state.battery_form.start_pct_text = s.battery_care_start_pct.to_string();
                            self.state.battery_form.stop_pct_text = s.battery_care_stop_pct.to_string();
                        } else if let Ok(saved) = self.service.update_settings(|s| {
                            s.battery_care_alert_enabled = enable;
                            s.battery_care_start_pct = start;
                            s.battery_care_stop_pct = stop;
                        }) {
                            // No OEM hardware: the thresholds act as alert-only settings.
                            self.state.settings = saved;
                        }
                        self.log(format!("[Battery Care] Gagal: {e}"));
                        self.finish_progress(format!("Gagal: {e}"), theme::ACCENT_RED)
                    }
                }
            }

            // ==================== ACTIVITY & GEMINI AI ====================
            Message::ToggleScreenTime(enabled) => {
                self.state.activity_ai.screen_time_enabled = enabled;
                if let Err(e) = self.service.update_settings(|s| {
                    s.screen_time_enabled = enabled;
                }) {
                    self.log(format!("Gagal menyimpan status Screen Time: {e}"));
                } else {
                    self.log(if enabled {
                        "Screen Time Tracker diaktifkan."
                    } else {
                        "Screen Time Tracker dijeda."
                    });
                }
                Task::none()
            }

            Message::RefreshActivity => {
                self.refresh_screen_time_state();
                Task::none()
            }

            Message::ResetScreenTime => {
                if let Err(e) = self.service.reset_screen_time_today() {
                    self.log(format!("Gagal mereset Screen Time hari ini: {e}"));
                } else {
                    self.refresh_screen_time_state();
                    self.log("Data Screen Time hari ini direset.");
                }
                Task::none()
            }

            Message::GeminiKeyChanged(val) => {
                self.state.activity_ai.gemini_key_input = val;
                Task::none()
            }

            Message::SaveGeminiKey => {
                let key = self.state.activity_ai.gemini_key_input.clone();
                match self.service.save_gemini_api_key(&key) {
                    Ok(()) => {
                        let has_key = self.service.has_gemini_api_key();
                        self.state.activity_ai.has_saved_key = has_key;
                        self.state.activity_ai.gemini_key_input.clear();
                        self.log(if has_key {
                            "Gemini API Key disimpan terenkripsi dengan Windows DPAPI (v2 entropy)."
                        } else {
                            "Gemini API Key dihapus."
                        });
                    }
                    Err(e) => self.log(format!("Gagal menyimpan Gemini API Key: {e}")),
                }
                Task::none()
            }

            Message::RequestAiAdvice => {
                if self.state.is_busy {
                    return Task::none();
                }
                if !self.state.activity_ai.gemini_key_input.trim().is_empty() {
                    let key = self.state.activity_ai.gemini_key_input.clone();
                    if let Err(e) = self.service.save_gemini_api_key(&key) {
                        self.log(format!("Gagal mengenkripsi Gemini API Key: {e}"));
                        return Task::none();
                    }
                    self.state.activity_ai.has_saved_key = self.service.has_gemini_api_key();
                    self.state.activity_ai.gemini_key_input.clear();
                }
                self.begin_progress(
                    "Meminta rekomendasi preset dari Gemini AI...",
                    theme::ACCENT_VOLT,
                );
                let svc = Arc::clone(&self.service);
                Task::perform(
                    async move {
                        svc.request_ai_recommendation()
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::AiAdviceLoaded,
                )
            }

            Message::AiAdviceLoaded(res) => {
                self.state.is_busy = false;
                match res {
                    Ok(rec) => {
                        self.log(format!(
                            "Rekomendasi Gemini AI diterima: {} (PL1={}W, PL2={}W, EPP={}, RAM>={}%).",
                            rec.recommended_mode,
                            rec.suggested_pl1_watts,
                            rec.suggested_pl2_watts,
                            rec.suggested_epp,
                            rec.ram_auto_clean_threshold_pct
                        ));
                        self.state.activity_ai.ai_error = false;
                        self.state.activity_ai.latest_rec = Some(rec);
                        self.finish_progress("Rekomendasi Gemini AI siap diterapkan!", theme::ACCENT_GREEN)
                    }
                    Err(e) => {
                        self.log(format!("Gemini AI Advisor: {e}"));
                        self.state.activity_ai.ai_error = true;
                        self.state.activity_ai.latest_rec = None;
                        self.state.activity_ai.ai_status_text = format!("Gagal: {e}");
                        self.finish_progress("Permintaan Gemini AI selesai dengan catatan.", theme::ACCENT_AMBER)
                    }
                }
            }

            Message::ApplyAiAdvice => {
                if self.state.is_busy {
                    return Task::none();
                }
                let Some(rec) = self.state.activity_ai.latest_rec.clone() else {
                    return Task::none();
                };
                self.begin_progress(
                    "Menerapkan rekomendasi AI (PL1/PL2/EPP + Preset + RAM Threshold)...",
                    theme::ACCENT_VOLT,
                );
                let svc = Arc::clone(&self.service);
                let profile = rec.parsed_profile();
                Task::perform(
                    async move {
                        match svc.apply_ai_recommendation(&rec).await {
                            Ok(rep) => Ok((
                                rep.messages,
                                format!(
                                    "Saran AI aktif: {} (PL1 {}W / PL2 {}W, EPP {})!",
                                    rep.profile.display_label(),
                                    rep.effective_preset.pl1_watts,
                                    rep.effective_preset.pl2_watts,
                                    rep.effective_preset.ts_epp
                                ),
                            )),
                            Err(e) => Err(e.to_string()),
                        }
                    },
                    move |r| Message::ProfileApplied(profile, r),
                )
            }

            // ==================== SPOTLIGHT TOUR ====================
            Message::StartTour(step) => {
                self.state.active_page = Page::Dashboard;
                self.state.modal = ModalState::Tour(step.min(4));
                Task::none()
            }

            Message::PrevTourStep => {
                if let ModalState::Tour(step) = self.state.modal {
                    self.state.modal = ModalState::Tour(step.saturating_sub(1));
                }
                Task::none()
            }

            Message::NextTourStep => {
                if let ModalState::Tour(step) = self.state.modal {
                    if step < 4 {
                        self.state.modal = ModalState::Tour(step + 1);
                    } else {
                        return self.update(Message::FinishTour);
                    }
                }
                Task::none()
            }

            Message::FinishTour => {
                self.state.modal = ModalState::None;
                if !self.state.settings.has_completed_tour {
                    let _ = self.service.update_settings(|s| {
                        s.has_completed_tour = true;
                    });
                    self.sync_settings_from_service();
                }
                self.log("Panduan pemula selesai. Klik '? Panduan' di bar atas kapan saja untuk mengulang.");
                Task::none()
            }
        }
    }

    pub fn view(&self, window: window::Id) -> Element<'_, Message> {
        if self.state.toast_window == Some(window) {
            if let Some(ref toast) = self.state.toast_content {
                return toast_view::view(
                    toast,
                    Message::OpenFromToast,
                    Message::DismissToast(self.state.toast_generation),
                );
            }
            return container(text("")).into();
        }

        let shell = row![self.view_sidebar(), self.view_right_shell()]
            .width(Length::Fill)
            .height(Length::Fill);

        let base = container(shell)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_style);

        let with_modal: Element<'_, Message> = match &self.state.modal {
            ModalState::None => base.into(),
            ModalState::Tour(step) => stack![
                base,
                spotlight_tour::view(
                    *step,
                    Message::PrevTourStep,
                    Message::NextTourStep,
                    Message::FinishTour,
                )
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
            ModalState::PresetEditor { draft, .. } => stack![
                base,
                preset_editor::view(
                    draft,
                    Message::PresetEditorChanged,
                    Message::ResetPresetOverride,
                    Message::CloseModal,
                    Message::SavePresetOverride,
                )
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into(),
        };

        if self.state.progress.visible {
            stack![with_modal, progress_overlay::view(&self.state)]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            with_modal
        }
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            icons::brand_logo(32.0),
            column![
                text("ATunnerCode").size(14.5).color(theme::TEXT_PRIMARY),
                text(format!("v{}", atunner_core::APP_VERSION))
                    .size(10.5)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(1),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut nav = column![].spacing(6).width(Length::Fill);
        for page in Page::ALL {
            let active = self.state.active_page == page;
            let ic_color = if active {
                theme::ACCENT_PHANTOM
            } else {
                theme::TEXT_SECONDARY
            };
            let btn = button(
                row![
                    icons::icon(page.icon(), ic_color, 17.0),
                    text(page.title()).size(13.0),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(theme::nav_item_button(active))
            .on_press(Message::SelectPage(page));
            nav = nav.push(btn);
        }

        let mem = &self.state.telemetry.memory;
        let bottom_card = container(
            column![
                row![
                    text("RAM").size(12.0).color(theme::TEXT_SECONDARY),
                    space::horizontal(),
                    common::tabular_text(
                        format!("{}%", mem.load_percent),
                        13.0,
                        theme::ACCENT_PHANTOM,
                    ),
                ]
                .align_y(Alignment::Center),
                common::tabular_text(
                    format!("{:.1} / {:.1} GB", mem.used_gb(), mem.total_gb()),
                    11.0,
                    theme::TEXT_MUTED,
                ),
                common::progress_bar(mem.load_percent as f32 / 100.0, theme::ACCENT_PHANTOM, 7.0),
                button(
                    container(text("Bersihkan RAM").size(12.0))
                        .width(Length::Fill)
                        .center_x(Length::Fill),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(theme::phantom_primary_button)
                .on_press_maybe(
                    (!self.state.is_busy)
                        .then_some(Message::RunMemoryClean(CleanTrigger::Manual))
                ),
            ]
            .spacing(9),
        )
        .width(Length::Fill)
        .padding(14)
        .style(theme::card_style);

        container(
            column![brand, nav, space::vertical(), bottom_card]
                .spacing(16)
                .height(Length::Fill),
        )
        .width(Length::Fixed(232.0))
        .height(Length::Fill)
        .padding([18, 14])
        .style(theme::sidebar_style)
        .into()
    }

    fn view_right_shell(&self) -> Element<'_, Message> {
        let hw = &self.state.hardware;
        let short_cpu = hw
            .cpu_name
            .replace("Intel(R) Core(TM) ", "")
            .replace(" with Radeon Graphics", "")
            .trim()
            .to_string();

        let top_bar = container(
            row![
                text(format!(
                    "{}  •  {} ({}C/{}T)  •  {:.1} GB RAM",
                    hw.model, short_cpu, hw.physical_cores, hw.logical_processors, hw.total_ram_gb
                ))
                .size(12.0)
                .color(theme::TEXT_MUTED),
                space::horizontal(),
                button(text("Panduan").size(12.0))
                    .padding([7, 13])
                    .style(theme::phantom_ghost_link)
                    .on_press(Message::StartTour(0)),
                row![
                    container(text("").size(1))
                        .width(Length::Fixed(7.0))
                        .height(Length::Fixed(7.0))
                        .style(theme::fill_bar_style(theme::ACCENT_PHANTOM)),
                    text("LIVE").size(11.5).color(theme::ACCENT_PHANTOM),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([16, 32])
        .style(theme::topbar_style);

        let page_view = match self.state.active_page {
            Page::Dashboard => pages::dashboard::view(&self.state),
            Page::Memory => pages::memory::view(&self.state),
            Page::CpuDisplay => pages::cpu_display::view(&self.state),
            Page::PowerBoost => pages::power_boost::view(&self.state),
            Page::SystemTweaks => pages::tweaks::view(&self.state),
            Page::Health => pages::health::view(&self.state),
            Page::ActivityAi => pages::activity_ai::view(&self.state),
        };

        let page_scroll = scrollable(
            container(page_view)
                .width(Length::Fill)
                .padding([8, 32]),
        )
        .height(Length::Fill)
        .style(theme::dark_scrollable);

        let logs_bar = log_drawer::view(
            &self.state.logs,
            self.state.log_expanded,
            Message::ToggleLogDrawer,
            Message::ClearLogs,
        );

        let shell = column![top_bar, page_scroll, logs_bar]
            .width(Length::Fill)
            .height(Length::Fill);
        shell.into()
    }

    // ==================== INTERNAL HELPERS ====================

    fn handle_platform_poll(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();

        // 1. Single-instance IPC focus wake
        if self.wake_flag.swap(false, Ordering::AcqRel) {
            tasks.push(self.update(Message::SingleInstanceWake));
        }

        // 2. Tray menu & icon click events
        for cmd in self.tray.poll_events() {
            tasks.push(self.update(Message::TrayAction(cmd)));
        }

        // 3. Background task progress updates
        while let Ok(tp) = self.progress_rx.try_recv() {
            tasks.push(self.update(Message::TaskProgress(tp)));
        }

        // 4. Single-owner telemetry watch channel (lock-free change check)
        if self.telemetry_rx.has_changed().unwrap_or(false) {
            let snap = self.telemetry_rx.borrow_and_update().clone();
            tasks.push(self.update(Message::TelemetryTick(snap)));
        }

        // 5. Refresh Screen Time UI every 5s when on Activity & AI page
        if self.state.active_page == Page::ActivityAi
            && self.last_screen_time_ui.elapsed() >= Duration::from_secs(5)
        {
            self.last_screen_time_ui = Instant::now();
            self.refresh_screen_time_state();
        }

        // 6. Mirror the shared tracing ring into the Log Drawer (1s cadence)
        if self.last_log_sync.elapsed() >= Duration::from_secs(1) {
            self.sync_logs_from_ring();
        }

        // 7. Smooth 20fps progress ring & live telemetry odometer animation
        if self.state.progress.visible {
            self.tick_progress_animation();
        }

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    fn handle_telemetry_tick(&mut self, snap: TelemetrySnapshot) -> Task<Message> {
        let mut tasks = Vec::new();

        self.state.oscilloscope.push(OscSample {
            load_pct: snap.load_percent as f32,
            freq_ghz: snap.current_ghz() as f32,
            temp_c: snap.temp_celsius.map(|t| t as f32),
        });

        // Record measured GHz on active mode card
        if let Some(active_prof) = self.state.live_power.as_ref().and_then(|p| p.matched_profile) {
            self.state
                .measured_profile_ghz
                .insert(active_prof, (snap.current_ghz(), snap.load_percent));
        }

        // Update tray tooltip
        let mode_label = self
            .state
            .live_power
            .as_ref()
            .map(|p| p.detected_mode_label.as_str())
            .unwrap_or("Active");
        self.tray
            .update_tooltip(mode_label, snap.current_ghz(), snap.memory.load_percent);

        // AC <-> DC Auto-Switch
        if let Some(prev_ac) = self.state.prev_is_on_ac {
            if prev_ac != snap.is_on_ac
                && self.state.settings.auto_switch_on_battery
                && !self.state.is_busy
            {
                if !snap.is_on_ac {
                    self.log("Charger dicabut -> otomatis beralih ke Hemat Baterai.");
                    tasks.push(self.update(Message::ApplyProfile(PowerProfile::BatteryEco)));
                    if self.state.memory_form.use_toast {
                        tasks.push(self.show_toast(
                            "ATunnerCode • Charger Dicabut",
                            "Otomatis beralih ke Hemat Baterai",
                            "Menjaga suhu & umur sel baterai.",
                            theme::ACCENT_GREEN,
                        ));
                    }
                } else {
                    let ac_prof = PowerProfile::parse_loose(&self.state.settings.last_ac_profile);
                    if ac_prof != PowerProfile::BatteryEco {
                        self.log(format!(
                            "Charger terhubung -> kembali ke mode AC: {}",
                            ac_prof.display_label()
                        ));
                        tasks.push(self.update(Message::ApplyProfile(ac_prof)));
                        if self.state.memory_form.use_toast {
                            tasks.push(self.show_toast(
                                "ATunnerCode • Charger Terhubung",
                                &format!("Kembali ke mode {}", ac_prof.display_label()),
                                "Daya AC aktif.",
                                theme::ACCENT_BLUE,
                            ));
                        }
                    }
                }
            }
        }
        // A pending AC/DC switch is retried on the next tick while another task owns `is_busy`.
        let ac_switch_pending = self
            .state
            .prev_is_on_ac
            .is_some_and(|prev| prev != snap.is_on_ac)
            && self.state.settings.auto_switch_on_battery
            && self.state.is_busy;
        if !ac_switch_pending {
            self.state.prev_is_on_ac = Some(snap.is_on_ac);
        }

        // Smart Battery Care Alert (max 1x per 10 minutes). Desktops without a battery and
        // machines whose hardware threshold is active never get these alerts.
        let hw_threshold_active = self.state.battery_form.status.hardware_supported
            && self.state.battery_form.status.threshold_enabled;
        if self.state.settings.battery_care_alert_enabled
            && snap.has_battery
            && snap.battery_percent > 0
            && snap.battery_percent <= 100
        {
            let due = self
                .state
                .last_battery_alert_instant
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(600));
            if due && self.state.memory_form.use_toast {
                if snap.is_on_ac
                    && !hw_threshold_active
                    && snap.battery_percent >= self.state.settings.battery_care_stop_pct
                {
                    self.state.last_battery_alert_instant = Some(Instant::now());
                    tasks.push(self.show_toast(
                        "ATunnerCode • Battery Care",
                        &format!(
                            "Baterai mencapai {}% (Batas {}%)",
                            snap.battery_percent, self.state.settings.battery_care_stop_pct
                        ),
                        "Cabut charger atau gunakan Charge Threshold untuk menjaga umur sel.",
                        theme::ACCENT_GREEN,
                    ));
                } else if !snap.is_on_ac
                    && snap.battery_percent <= self.state.settings.battery_care_start_pct
                {
                    self.state.last_battery_alert_instant = Some(Instant::now());
                    tasks.push(self.show_toast(
                        "ATunnerCode • Battery Care",
                        &format!("Baterai tersisa {}%", snap.battery_percent),
                        "Segera colok charger agar sel baterai tidak stres di bawah batas aman.",
                        theme::ACCENT_AMBER,
                    ));
                }
            }
        }

        // Background RAM Auto-Clean threshold check
        if self.state.settings.auto_clean_enabled && !self.state.is_busy {
            let thr = self.state.settings.auto_clean_threshold_percent;
            let interval = Duration::from_secs(
                u64::from(self.state.settings.auto_clean_interval_minutes.max(1)) * 60,
            );
            let due = self
                .state
                .last_auto_clean_instant
                .is_none_or(|t| t.elapsed() >= interval);
            if snap.memory.load_percent >= thr && due {
                self.state.last_auto_clean_instant = Some(Instant::now());
                tasks.push(self.update(Message::RunMemoryClean(CleanTrigger::AutoThreshold)));
            }
        }

        // Periodic native powrprof state sync (every 4.5s — zero CLI spawns!)
        if self.last_power_sync.elapsed() >= Duration::from_millis(4500) {
            self.last_power_sync = Instant::now();
            tasks.push(spawn_live_power(Arc::clone(&self.service), snap.is_on_ac));
        }

        self.state.telemetry = snap;

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    fn show_or_focus_main_window(&mut self) -> Task<Message> {
        if let Some(id) = self.state.main_window {
            self.service.set_window_visible(true);
            window::gain_focus(id)
        } else {
            let (id, task) = open_main_window();
            self.state.main_window = Some(id);
            self.service.set_window_visible(true);
            task.map(Message::WindowOpened)
        }
    }

    fn show_toast(
        &mut self,
        title: &str,
        message: &str,
        meta: &str,
        accent: Color,
    ) -> Task<Message> {
        // Fullscreen suppression for BOTH toast window and embedded audio (§7.2)
        if self.service.is_user_in_fullscreen() {
            self.log("Mode fullscreen terdeteksi: Toast & audio notifikasi disembunyikan.");
            return Task::none();
        }

        self.audio.play_notify();
        self.state.toast_generation = self.state.toast_generation.wrapping_add(1);
        let gen = self.state.toast_generation;
        self.state.toast_content = Some(ToastContent {
            title: title.to_string(),
            message: message.to_string(),
            meta: meta.to_string(),
            accent,
        });

        let mut tasks = Vec::new();
        if let Some(old_id) = self.state.toast_window.take() {
            tasks.push(window::close(old_id));
        }

        let (x, y) = win_window::primary_work_area_bottom_right(TOAST_W, TOAST_H);
        let (toast_id, open_task) = window::open(window::Settings {
            size: Size::new(TOAST_W, TOAST_H),
            position: window::Position::Specific(Point::new(x, y)),
            resizable: false,
            decorations: false,
            transparent: true,
            level: window::Level::AlwaysOnTop,
            exit_on_close_request: false,
            ..Default::default()
        });
        self.state.toast_window = Some(toast_id);
        tasks.push(open_task.map(Message::WindowOpened));

        // Auto-dismiss after 4.5s
        tasks.push(Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(4500)).await;
                gen
            },
            Message::DismissToast,
        ));

        Task::batch(tasks)
    }

    fn snapshot_progress_baseline(&mut self) {
        let snap = &self.state.telemetry;
        let p = &mut self.state.progress;
        p.start_ram_gb = snap.memory.used_gb();
        p.start_ram_pct = snap.memory.load_percent;
        p.display_ram_gb = snap.memory.used_gb();
        p.display_ram_pct = snap.memory.load_percent as f32;
        p.display_cpu_load = snap.load_percent as f32;
        p.display_ghz = snap.current_ghz() as f32;
        p.display_temp_c = snap.temp_celsius.map(|t| t as f32);
        p.display_watts = snap.power_draw_watts as f32;
    }

    fn push_real_step(&mut self, label: impl Into<String>, status: impl Into<String>, is_error: bool) {
        let lbl = label.into().trim().to_string();
        if lbl.is_empty() {
            return;
        }
        if self.state.progress.real_steps.iter().any(|s| s.label == lbl) {
            return;
        }
        self.state.progress.real_steps.push(OverlayStep {
            label: lbl,
            status: status.into(),
            is_error,
        });
    }

    fn start_overlay_curtain(&mut self, msg: String, accent: Color) {
        self.snapshot_progress_baseline();
        let lower = msg.to_lowercase();
        let metrics_kind = if lower.contains("pembersihan ram")
            || lower.contains("optimasi instan")
            || lower.contains("working set")
            || lower.contains("standby")
        {
            OverlayMetricsKind::RamClean
        } else if lower.contains("profil")
            || lower.contains("cpu")
            || lower.contains("throttlestop")
            || lower.contains("ryzenadj")
            || lower.contains("kalibrasi")
            || lower.contains("auto-setup")
            || lower.contains("mode ")
        {
            OverlayMetricsKind::PowerCpu
        } else {
            OverlayMetricsKind::None
        };

        let p = &mut self.state.progress;
        p.visible = true;
        p.phase = OverlayPhase::CurtainUp;
        p.metrics_kind = metrics_kind;
        p.curtain_t = 0.0;
        p.check_t = 0.0;
        p.percent = 10;
        p.display_percent = 1.0;
        p.finished = false;
        p.anim_tick = 0;
        p.phase_ticks = 0;
        p.message = msg;
        p.final_message = None;
        p.real_steps.clear();
        p.accent = accent;
    }

    fn tick_progress_animation(&mut self) {
        let snap = &self.state.telemetry;
        let p = &mut self.state.progress;
        p.anim_tick = p.anim_tick.wrapping_add(1);

        // Smoothly glide displayed telemetry toward live readings (satisfying 60fps odometer)
        let alpha = 0.12_f64;
        p.display_ram_gb += (snap.memory.used_gb() - p.display_ram_gb) * alpha;
        p.display_ram_pct += (snap.memory.load_percent as f32 - p.display_ram_pct) * 0.12;
        p.display_cpu_load += (snap.load_percent as f32 - p.display_cpu_load) * 0.12;
        p.display_ghz += (snap.current_ghz() as f32 - p.display_ghz) * 0.12;
        p.display_watts += (snap.power_draw_watts as f32 - p.display_watts) * 0.12;
        if let Some(live_t) = snap.temp_celsius {
            let target_t = live_t as f32;
            p.display_temp_c = Some(match p.display_temp_c {
                Some(cur) => cur + (target_t - cur) * 0.12,
                None => target_t,
            });
        }

        match p.phase {
            OverlayPhase::Hidden => {
                p.visible = false;
            }
            OverlayPhase::CurtainUp => {
                // Solid #000000 rises smoothly bottom -> top (~380ms @ 60fps)
                p.curtain_t = (p.curtain_t + 0.042).min(1.0);
                if p.curtain_t >= 1.0 {
                    p.phase = OverlayPhase::Running;
                    p.phase_ticks = 0;
                }
            }
            OverlayPhase::Running => {
                // Failsafe: if no backend task is busy anymore, ensure `finished` is true
                // so the overlay can never get stuck in an infinite loop.
                if !self.state.is_busy {
                    p.finished = true;
                }

                // Minimum 8.0s (500 ticks @ 16ms) organic staged progression:
                // 1% -> 35% (pause) -> 66% (pause) -> 89% (pause) -> 100%
                p.phase_ticks = p.phase_ticks.saturating_add(1);
                let t = p.phase_ticks as f32;

                let staged_target = if t < 112.0 {
                    // Stage 1 (0.0s - 1.8s): smooth glide 1% -> 35%
                    let u = (t / 112.0).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - u).powi(3);
                    1.0 + 34.0 * eased
                } else if t < 148.0 {
                    // Brief natural hold at 35% (~0.58s)
                    35.0
                } else if t < 260.0 {
                    // Stage 2 (2.4s - 4.2s): smooth glide 35% -> 66%
                    let u = ((t - 148.0) / 112.0).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - u).powi(3);
                    35.0 + 31.0 * eased
                } else if t < 296.0 {
                    // Brief natural hold at 66% (~0.58s)
                    66.0
                } else if t < 408.0 {
                    // Stage 3 (4.7s - 6.5s): smooth glide 66% -> 89%
                    let u = ((t - 296.0) / 112.0).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - u).powi(3);
                    66.0 + 23.0 * eased
                } else if t < 440.0 {
                    // Brief natural hold at 89% (~0.51s)
                    89.0
                } else if p.finished {
                    // Stage 4 (7.0s - 8.0s): smooth glide 89% -> 100%
                    let u = ((t - 440.0) / 60.0).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - u).powi(2);
                    89.0 + 11.0 * eased
                } else {
                    // If backend task genuinely takes > 8s, wait gracefully at 94% until done
                    94.0
                };

                p.display_percent = staged_target.clamp(1.0, 100.0);

                if p.finished && p.phase_ticks >= 500 && p.display_percent >= 99.8 {
                    p.display_percent = 100.0;
                    p.phase = OverlayPhase::Checkmark;
                    p.check_t = 0.0;
                    p.phase_ticks = 0;
                }
            }
            OverlayPhase::Checkmark => {
                // Draw checkmark smoothly (~300ms), then hold cleanly (~850ms) before dropping curtain
                p.check_t = (p.check_t + 0.055).min(1.0);
                p.phase_ticks = p.phase_ticks.saturating_add(1);
                if p.phase_ticks >= 72 && !self.state.is_busy {
                    p.phase = OverlayPhase::CurtainDown;
                    p.curtain_t = 1.0;
                    p.phase_ticks = 0;
                }
            }
            OverlayPhase::CurtainDown => {
                // Solid #000000 glides smoothly back down top -> bottom (~380ms @ 60fps)
                p.curtain_t = (p.curtain_t - 0.042).max(0.0);
                if p.curtain_t <= 0.0 {
                    p.phase = OverlayPhase::Hidden;
                    p.visible = false;
                }
            }
        }
    }

    fn begin_progress(&mut self, msg: impl Into<String>, accent: Color) {
        // Drain any stale progress messages from a previous task before starting.
        while self.progress_rx.try_recv().is_ok() {}
        self.state.is_busy = true;
        self.start_overlay_curtain(msg.into(), accent);
    }

    /// Shows a result overlay for a standalone action that does not own `is_busy`.
    fn report_idle(&mut self, msg: impl Into<String>, ok: bool) -> Task<Message> {
        let accent = if ok { theme::ACCENT_PHANTOM } else { theme::ACCENT_RED };
        if !self.state.progress.visible {
            self.start_overlay_curtain(msg.into(), accent);
            self.state.progress.finished = true;
            self.state.progress.percent = 100;
            return Task::none();
        }
        self.finish_progress(msg, accent)
    }

    /// Copies new lines from the shared tracing ring into the Log Drawer (UI + backend lines).
    fn sync_logs_from_ring(&mut self) {
        self.last_log_sync = Instant::now();
        let Some(ring) = &self.log_ring else {
            return;
        };
        let snapshot = ring.snapshot();
        let last = snapshot.last().cloned();
        if last == self.ring_tail && self.state.logs.len() == snapshot.len() {
            return;
        }
        self.ring_tail = last;
        self.state.logs = snapshot.into_iter().collect();
    }

    fn finish_progress(&mut self, msg: impl Into<String>, accent: Color) -> Task<Message> {
        let final_msg = msg.into();
        if !self.state.progress.visible {
            self.start_overlay_curtain(final_msg.clone(), accent);
        } else {
            self.state.progress.accent = accent;
        }
        self.state.progress.final_message = Some(final_msg);
        self.state.progress.percent = 100;
        self.state.progress.finished = true;
        Task::none()
    }

    fn persist_memory_form(&mut self) {
        let f = &self.state.memory_form;
        let interval = parse_u32(&f.interval_text, 5).clamp(1, 240);
        let threshold = parse_u32(&f.threshold_text, 75).clamp(40, 95);
        let exclusions: Vec<String> = f
            .exclusions_csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let bits = f.areas.bits();
        let auto_on = f.auto_clean_enabled;
        let safe_ssd = f.safe_ssd_mode;
        let n_auto = f.notify_auto;
        let n_manual = f.notify_manual;
        let toast = f.use_toast;
        let balloon = f.use_tray_balloon;

        match self.service.update_settings(|s| {
            s.selected_memory_areas = bits;
            s.auto_clean_enabled = auto_on;
            s.safe_auto_clean_ssd_mode = safe_ssd;
            s.auto_clean_interval_minutes = interval;
            s.auto_clean_threshold_percent = threshold;
            if !exclusions.is_empty() {
                s.excluded_processes = exclusions;
            }
            s.notify_on_auto_clean = n_auto;
            s.notify_on_manual_clean = n_manual;
            s.use_modern_toast = toast;
            s.use_tray_balloon = balloon;
        }) {
            Ok(saved) => {
                self.state.memory_form.interval_text = saved.auto_clean_interval_minutes.to_string();
                self.state.memory_form.threshold_text =
                    saved.auto_clean_threshold_percent.to_string();
                self.state.settings = saved;
            }
            Err(e) => {
                error!("failed to save memory settings: {e}");
                self.log(format!("Gagal menyimpan pengaturan RAM: {e}"));
            }
        }
    }

    fn sync_settings_from_service(&mut self) {
        let s: AppSettings = self.service.settings();
        self.state.effective_presets = collect_effective_presets(&self.service);
        self.state.vendor_status = self.service.vendor_status();
        self.state.memory_form.auto_clean_enabled = s.auto_clean_enabled;
        self.state.memory_form.safe_ssd_mode = s.safe_auto_clean_ssd_mode;
        self.state.memory_form.interval_text = s.auto_clean_interval_minutes.to_string();
        self.state.memory_form.threshold_text = s.auto_clean_threshold_percent.to_string();
        self.state.vendor_form.pl1_text = s.last_pl1_watts.to_string();
        self.state.vendor_form.pl2_text = s.last_pl2_watts.to_string();
        self.state.vendor_form.slow_text = ((s.last_pl1_watts + s.last_pl2_watts) / 2).to_string();
        self.state.vendor_form.sst_min_text = s.last_sst_min.to_string();
        self.state.vendor_form.sst_max_text = s.last_sst_max.to_string();
        self.state.vendor_form.tctl_text = s.ryzen_tctl_temp_c.to_string();
        self.state.vendor_form.ts_epp_text = s.last_ts_epp.to_string();
        self.state.battery_form.enabled = s.battery_care_alert_enabled;
        self.state.battery_form.start_pct_text = s.battery_care_start_pct.to_string();
        self.state.battery_form.stop_pct_text = s.battery_care_stop_pct.to_string();
        self.state.activity_ai.screen_time_enabled = s.screen_time_enabled;
        self.state.settings = s;
    }

    fn refresh_screen_time_state(&mut self) {
        self.state.screen_time_today = self.service.screen_time_today();
        self.state.screen_time_7d = self.service.screen_time_7d_summary();
    }

    fn log(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        info!("{text}");
        // With a shared ring the tracing layer already captures this line.
        if self.log_ring.is_none() {
            push_log(&mut self.state.logs, text);
        }
    }
}

fn open_main_window() -> (window::Id, Task<window::Id>) {
    window::open(window::Settings {
        size: Size::new(1160.0, 760.0),
        min_size: Some(Size::new(960.0, 640.0)),
        position: window::Position::Centered,
        exit_on_close_request: false,
        ..Default::default()
    })
}

fn collect_effective_presets(
    service: &AppService,
) -> HashMap<PowerProfile, atunner_core::power::EffectivePreset> {
    PowerProfile::ALL
        .into_iter()
        .map(|p| (p, service.effective_preset(p)))
        .collect()
}

fn push_log(logs: &mut VecDeque<String>, msg: String) {
    let ts = Local::now().format("%H:%M:%S");
    if logs.len() >= MAX_LOG_LINES {
        logs.pop_front();
    }
    logs.push_back(format!("[{ts}] {msg}"));
}

fn parse_u32(s: &str, fallback: u32) -> u32 {
    s.trim().parse::<u32>().unwrap_or(fallback)
}

fn spawn_live_power(service: Arc<AppService>, is_on_ac: bool) -> Task<Message> {
    Task::perform(
        async move {
            service
                .detect_live_power_state(is_on_ac)
                .await
                .map_err(|e| e.to_string())
        },
        Message::LivePowerLoaded,
    )
}

fn spawn_dpst_read(service: Arc<AppService>) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || service.read_intel_dpst_enabled())
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())
        },
        Message::DpstStateLoaded,
    )
}

fn spawn_autostart_query(service: Arc<AppService>) -> Task<Message> {
    Task::perform(
        async move { service.query_autostart().await.map_err(|e| e.to_string()) },
        Message::AutoStartLoaded,
    )
}

fn spawn_battery_threshold_detect(service: Arc<AppService>) -> Task<Message> {
    Task::perform(
        async move {
            service
                .detect_battery_threshold()
                .await
                .map_err(|e| e.to_string())
        },
        Message::BatteryThresholdLoaded,
    )
}

fn spawn_health_scan(service: Arc<AppService>) -> Task<Message> {
    Task::perform(
        async move {
            service
                .collect_health_report()
                .await
                .map_err(|e| e.to_string())
        },
        Message::HealthLoaded,
    )
}

fn spawn_update_check(service: Arc<AppService>) -> Task<Message> {
    Task::perform(
        async move { service.check_updates().await.map_err(|e| e.to_string()) },
        Message::UpdateChecked,
    )
}
