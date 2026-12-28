#![cfg(windows)]

pub mod activity_win;
pub mod battery_ioctl;
pub mod battery_win;
pub mod com_mta;
pub mod dpapi;
pub mod hardware_win;
pub mod ipc;
pub mod junk_win;
pub mod legacy_win;
pub mod memory_win;
pub mod power_win;
pub mod process_win;
pub mod shell_win;
pub mod startup_win;
pub mod storage_win;
pub mod telemetry_win;
pub mod tool_runner;
pub mod tweaks_win;
pub mod win_util;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atunner_core::ports::PlatformBundle;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

use crate::activity_win::WinActivityBackend;
use crate::battery_win::WinBatteryThresholdBackend;
use crate::com_mta::ComMtaWorker;
use crate::dpapi::WinDpapiSecretStore;
use crate::hardware_win::WinHardwareBackend;
use crate::memory_win::WinMemoryBackend;
use crate::power_win::WinPowerBackend;
use crate::shell_win::WinNotificationEnv;
use crate::telemetry_win::WinTelemetryBackend;
use crate::tool_runner::WinExternalToolRunner;
use crate::tweaks_win::WinTweaksBackend;

pub use ipc::{attach_parent_console, signal_existing_instance_focus, InstanceAcquire, SingleInstanceGuard};

/// Thread-safe ring buffer of recent log lines for the UI Log Drawer.
#[derive(Clone)]
pub struct LogRingBuffer {
    inner: Arc<Mutex<VecDeque<String>>>,
    capacity: usize,
}

impl LogRingBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            capacity: capacity.max(16),
        }
    }

    pub fn push(&self, line: String) {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.len() >= self.capacity {
            guard.pop_front();
        }
        guard.push_back(line);
    }

    pub fn snapshot(&self) -> Vec<String> {
        let guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.iter().cloned().collect()
    }

    pub fn clear(&self) {
        self.inner.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

struct RingBufferLayer {
    ring: LogRingBuffer,
}

impl<S: tracing::Subscriber> Layer<S> for RingBufferLayer {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        struct MsgVisitor(String);
        impl tracing::field::Visit for MsgVisitor {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "message" {
                    self.0 = format!("{:?}", value);
                } else {
                    if !self.0.is_empty() {
                        self.0.push(' ');
                    }
                    self.0.push_str(&format!("{}={:?}", field.name(), value));
                }
            }
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if field.name() == "message" {
                    self.0 = value.to_string();
                } else {
                    if !self.0.is_empty() {
                        self.0.push(' ');
                    }
                    self.0.push_str(&format!("{}={}", field.name(), value));
                }
            }
        }

        let mut visitor = MsgVisitor(String::new());
        event.record(&mut visitor);
        let level = event.metadata().level();
        let line = format!("[{}] {}", level, visitor.0);
        self.ring.push(line);
    }
}

/// Initializes daily rotating log files in `%LOCALAPPDATA%\ATunnerCode\logs` (7-file rotation)
/// plus the live UI `LogRingBuffer`.
pub fn init_logging(logs_dir: &Path) -> (LogRingBuffer, Option<WorkerGuard>) {
    let ring = LogRingBuffer::new(250);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let _ = std::fs::create_dir_all(logs_dir);
    let file_guard = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("atunner")
        .filename_suffix("log")
        .max_log_files(7)
        .build(logs_dir)
        .ok()
        .map(|appender| {
            let (non_blocking, guard) = tracing_appender::non_blocking(appender);
            let file_layer = tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(non_blocking);
            let ring_layer = RingBufferLayer { ring: ring.clone() };
            let _ = tracing_subscriber::registry()
                .with(filter)
                .with(file_layer)
                .with(ring_layer)
                .try_init();
            guard
        });

    if file_guard.is_none() {
        let ring_layer = RingBufferLayer { ring: ring.clone() };
        let _ = tracing_subscriber::registry()
            .with(EnvFilter::new("info"))
            .with(ring_layer)
            .try_init();
    }

    (ring, file_guard)
}

/// Factory assembling all native Windows backends backed by a single dedicated MTA COM thread.
pub struct WinPlatform;

impl WinPlatform {
    pub fn create_bundle() -> PlatformBundle {
        let com = ComMtaWorker::spawn();
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("ATunnerCode.exe"));
        PlatformBundle {
            power: Arc::new(WinPowerBackend),
            memory: Arc::new(WinMemoryBackend),
            telemetry: Arc::new(WinTelemetryBackend::new(Arc::clone(&com))),
            hardware: Arc::new(WinHardwareBackend::new(Arc::clone(&com))),
            tweaks: Arc::new(WinTweaksBackend::new(Arc::clone(&com))),
            battery_threshold: Arc::new(WinBatteryThresholdBackend::new(com)),
            activity: Arc::new(WinActivityBackend),
            secrets: Arc::new(WinDpapiSecretStore),
            tool_runner: Arc::new(WinExternalToolRunner),
            notification: Arc::new(WinNotificationEnv),
            exe_path,
        }
    }
}
