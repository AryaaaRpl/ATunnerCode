#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod modal_focus;
mod pages;
mod state;
mod theme;
mod tray;
mod widgets;
mod win_window;

use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use atunner_core::config::ConfigPaths;
use atunner_core::service::AppService;
use atunner_sys_win::{init_logging, InstanceAcquire, SingleInstanceGuard, WinPlatform};
use tracing::{error, info};

use crate::app::App;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();

    // 1. CLI fast-path (--self-test | --clean) before GUI or single-instance lock.
    if let Some(exit_code) = atunner_cli::try_handle_cli(&args) {
        return ExitCode::from(exit_code as u8);
    }

    // 2. Single-instance guard + focus wake event (restores existing window instead of spawning duplicate).
    let instance_guard = match SingleInstanceGuard::acquire() {
        Ok(InstanceAcquire::Primary(guard)) => guard,
        Ok(InstanceAcquire::AlreadyRunning { .. }) => return ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ATunnerCode single-instance error: {err}");
            return ExitCode::FAILURE;
        }
    };

    // 3. Daily rotating file logs (%LOCALAPPDATA%\ATunnerCode\logs) + tracing ring buffer.
    let (log_ring, _log_guard) = match ConfigPaths::resolve_default() {
        Ok(paths) => {
            let (ring, guard) = init_logging(&paths.logs_dir);
            (Some(ring), guard)
        }
        Err(_) => (None, None),
    };

    // 4. Initialize native Windows platform bundle & AppService facade.
    let bundle = WinPlatform::create_bundle();
    let service = match AppService::initialize(bundle) {
        Ok(svc) => svc,
        Err(err) => {
            error!("Failed to initialize ATunnerCode service: {err}");
            return ExitCode::FAILURE;
        }
    };

    // 5. Start IPC focus wake listener thread.
    let wake_flag = Arc::new(AtomicBool::new(false));
    let wake_flag_cb = Arc::clone(&wake_flag);
    instance_guard.start_focus_listener(move || {
        wake_flag_cb.store(true, Ordering::Release);
    });

    info!(
        version = atunner_core::APP_VERSION,
        "Launching ATunnerCode Iced daemon"
    );

    // Keep instance_guard alive for the lifetime of the daemon.
    let _keep_alive = instance_guard;

    let run_result = iced::daemon(
        move || App::new(Arc::clone(&service), Arc::clone(&wake_flag), log_ring.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .theme(App::theme)
    .subscription(App::subscription)
    .run();

    match run_result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!("ATunnerCode GUI exited with error: {err}");
            ExitCode::FAILURE
        }
    }
}
