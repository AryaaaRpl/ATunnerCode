use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::memory::MemorySnapshot;
use crate::ports::{MemoryBackend, PowerDrawSource, SystemTimes, TelemetryBackend};

pub const CADENCE_VISIBLE: Duration = Duration::from_millis(1500);
pub const CADENCE_TRAY: Duration = Duration::from_millis(5000);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub current_mhz: f64,
    pub max_mhz: f64,
    pub limit_mhz: f64,
    pub load_percent: f64,
    pub is_on_ac: bool,
    pub battery_percent: u8,
    #[serde(default)]
    pub has_battery: bool,
    pub temp_celsius: Option<f64>,
    pub power_draw_watts: f64,
    pub power_draw_source: PowerDrawSource,
    pub memory: MemorySnapshot,
    pub sample_seq: u64,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            current_mhz: 0.0,
            max_mhz: 2100.0,
            limit_mhz: 2100.0,
            load_percent: 0.0,
            is_on_ac: true,
            battery_percent: 0,
            has_battery: false,
            temp_celsius: None,
            power_draw_watts: 8.5,
            power_draw_source: PowerDrawSource::LoadEstimate,
            memory: MemorySnapshot::default(),
            sample_seq: 0,
        }
    }
}

impl TelemetrySnapshot {
    pub fn current_ghz(&self) -> f64 {
        self.current_mhz / 1000.0
    }

    pub fn max_ghz(&self) -> f64 {
        self.max_mhz / 1000.0
    }
}

struct SamplerState {
    prev_times: Option<SystemTimes>,
    last_thermal_poll: Option<Instant>,
    cached_temp_c: Option<f64>,
    seq: u64,
}

/// Single-owner telemetry sampler & publisher (fixes Bug #4 & Bug #5).
/// Callers read via `watch::Receiver<TelemetrySnapshot>` instead of racing CPU delta state.
pub struct TelemetryEngine {
    telemetry_backend: Arc<dyn TelemetryBackend>,
    memory_backend: Arc<dyn MemoryBackend>,
    state: Mutex<SamplerState>,
    tx: watch::Sender<TelemetrySnapshot>,
    window_visible: Arc<AtomicBool>,
    high_priority_probe: Arc<AtomicBool>,
}

impl TelemetryEngine {
    pub fn new(
        telemetry_backend: Arc<dyn TelemetryBackend>,
        memory_backend: Arc<dyn MemoryBackend>,
    ) -> Self {
        let (tx, _rx) = watch::channel(TelemetrySnapshot::default());
        Self {
            telemetry_backend,
            memory_backend,
            state: Mutex::new(SamplerState {
                prev_times: None,
                last_thermal_poll: None,
                cached_temp_c: None,
                seq: 0,
            }),
            tx,
            window_visible: Arc::new(AtomicBool::new(true)),
            high_priority_probe: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn subscribe(&self) -> watch::Receiver<TelemetrySnapshot> {
        self.tx.subscribe()
    }

    pub fn latest(&self) -> TelemetrySnapshot {
        self.tx.borrow().clone()
    }

    pub fn set_window_visible(&self, visible: bool) {
        self.window_visible.store(visible, Ordering::Relaxed);
    }

    pub fn set_high_priority_probe(&self, active: bool) {
        self.high_priority_probe.store(active, Ordering::Relaxed);
    }

    pub fn current_cadence(&self) -> Duration {
        if self.window_visible.load(Ordering::Relaxed)
            || self.high_priority_probe.load(Ordering::Relaxed)
        {
            CADENCE_VISIBLE
        } else {
            CADENCE_TRAY
        }
    }

    /// Takes a single serialized telemetry sample and broadcasts it to all `watch` subscribers.
    /// When `allow_heavy_sensors` is `false` (minimized to tray), skips thermal WMI and PDH queries.
    pub fn sample_once(&self, allow_heavy_sensors: bool) -> TelemetrySnapshot {
        let mut st = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let power_status = self
            .telemetry_backend
            .system_power_status()
            .unwrap_or_default();

        let mut load_percent = 0.0;
        if let Ok(times) = self.telemetry_backend.system_times() {
            if let Some(prev) = st.prev_times {
                let idle_diff = times.idle.saturating_sub(prev.idle);
                let total_diff = times
                    .kernel
                    .saturating_sub(prev.kernel)
                    .saturating_add(times.user.saturating_sub(prev.user));
                if total_diff > 0 {
                    let busy = total_diff.saturating_sub(idle_diff) as f64 / total_diff as f64
                        * 100.0;
                    load_percent = busy.clamp(0.0, 100.0);
                }
            }
            st.prev_times = Some(times);
        }

        let proc_info = self
            .telemetry_backend
            .processor_power_info()
            .unwrap_or_default();
        let max_mhz = if proc_info.max_mhz > 0.0 {
            proc_info.max_mhz
        } else {
            2100.0
        };
        let mut current_mhz = proc_info.current_mhz;
        let limit_mhz = if proc_info.limit_mhz > 0.0 {
            proc_info.limit_mhz
        } else {
            max_mhz
        };

        if allow_heavy_sensors {
            if let Ok(Some(perf_pct)) = self.telemetry_backend.pdh_processor_perf_pct() {
                if perf_pct > 1.0 && perf_pct < 500.0 {
                    current_mhz = max_mhz * (perf_pct / 100.0);
                }
            }

            let thermal_due = st
                .last_thermal_poll
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
            if thermal_due {
                st.last_thermal_poll = Some(Instant::now());
                if let Ok(Some(temp)) = self.telemetry_backend.thermal_celsius() {
                    if temp > 15.0 && temp < 115.0 {
                        st.cached_temp_c = Some(temp);
                    }
                }
            }
        }

        let (power_draw_watts, power_draw_source) = match self
            .telemetry_backend
            .battery_power_draw_w()
            .ok()
            .flatten()
        {
            Some((w, src)) if w > 0.3 => (w, src),
            _ => {
                let base_idle = if power_status.is_on_ac { 8.5 } else { 6.5 };
                let span = if power_status.is_on_ac { 24.0 } else { 16.0 };
                let est = base_idle + span * (load_percent.clamp(0.0, 100.0) / 100.0).powf(0.85);
                (est, PowerDrawSource::LoadEstimate)
            }
        };

        let memory = self.memory_backend.snapshot().unwrap_or_default();
        st.seq = st.seq.saturating_add(1);

        let snap = TelemetrySnapshot {
            current_mhz,
            max_mhz,
            limit_mhz,
            load_percent,
            is_on_ac: power_status.is_on_ac,
            battery_percent: if power_status.has_battery {
                power_status.battery_percent.min(100)
            } else {
                0
            },
            has_battery: power_status.has_battery,
            temp_celsius: st.cached_temp_c,
            power_draw_watts,
            power_draw_source,
            memory,
            sample_seq: st.seq,
        };

        let _ = self.tx.send(snap.clone());
        snap
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Result;
    use crate::ports::{MemoryListCommand, PrivilegeReport, ProcessorPowerInfo, SystemPowerStatus};
    use std::collections::HashSet;
    use std::sync::atomic::AtomicU64;

    struct MockTel {
        tick: AtomicU64,
        thermal_calls: AtomicU64,
        pdh_calls: AtomicU64,
    }

    impl TelemetryBackend for MockTel {
        fn system_power_status(&self) -> Result<SystemPowerStatus> {
            Ok(SystemPowerStatus {
                is_on_ac: true,
                battery_percent: 82,
                has_battery: true,
            })
        }

        fn system_times(&self) -> Result<SystemTimes> {
            let t = self.tick.fetch_add(1, Ordering::SeqCst) + 1;
            // 50% busy each step: total = 200*t, idle = 100*t
            Ok(SystemTimes {
                idle: 100 * t,
                kernel: 150 * t,
                user: 50 * t,
            })
        }

        fn processor_power_info(&self) -> Result<ProcessorPowerInfo> {
            Ok(ProcessorPowerInfo {
                current_mhz: 2000.0,
                max_mhz: 2000.0,
                limit_mhz: 2000.0,
            })
        }

        fn pdh_processor_perf_pct(&self) -> Result<Option<f64>> {
            self.pdh_calls.fetch_add(1, Ordering::SeqCst);
            Ok(Some(150.0))
        }

        fn battery_power_draw_w(&self) -> Result<Option<(f64, PowerDrawSource)>> {
            Ok(Some((14.2, PowerDrawSource::BatteryLive)))
        }

        fn thermal_celsius(&self) -> Result<Option<f64>> {
            self.thermal_calls.fetch_add(1, Ordering::SeqCst);
            Ok(Some(54.5))
        }
    }

    struct DummyMem;
    impl MemoryBackend for DummyMem {
        fn snapshot(&self) -> Result<MemorySnapshot> {
            Ok(MemorySnapshot {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: 8 * 1024 * 1024 * 1024,
                used_bytes: 8 * 1024 * 1024 * 1024,
                load_percent: 50,
                total_page_file_bytes: 0,
                available_page_file_bytes: 0,
            })
        }
        fn enable_privileges(&self) -> PrivilegeReport {
            PrivilegeReport::default()
        }
        fn trim_working_sets(&self, _: &HashSet<String>) -> Result<usize> {
            Ok(0)
        }
        fn run_memory_list_cmd(&self, _: MemoryListCommand) -> Result<()> {
            Ok(())
        }
        fn combine_physical_memory(&self) -> Result<u64> {
            Ok(0)
        }
        fn flush_system_file_cache(&self) -> Result<()> {
            Ok(())
        }
        fn flush_fixed_volumes(&self) -> Result<usize> {
            Ok(0)
        }
        fn reconcile_registry_cache(&self) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn single_owner_engine_concurrent_reads_and_adaptive_cadence() {
        let mock = Arc::new(MockTel {
            tick: AtomicU64::new(0),
            thermal_calls: AtomicU64::new(0),
            pdh_calls: AtomicU64::new(0),
        });
        let engine = Arc::new(TelemetryEngine::new(mock.clone(), Arc::new(DummyMem)));

        // Prime + sample visible
        let _ = engine.sample_once(true);
        let s2 = engine.sample_once(true);
        assert!((s2.load_percent - 50.0).abs() < 0.1);
        assert!((s2.current_ghz() - 3.0).abs() < 0.01);
        assert_eq!(s2.temp_celsius, Some(54.5));
        assert_eq!(s2.power_draw_source, PowerDrawSource::BatteryLive);

        // Tray mode skips heavy sensors
        let before_pdh = mock.pdh_calls.load(Ordering::SeqCst);
        engine.set_window_visible(false);
        assert_eq!(engine.current_cadence(), CADENCE_TRAY);
        let _ = engine.sample_once(false);
        assert_eq!(mock.pdh_calls.load(Ordering::SeqCst), before_pdh);

        // Concurrent readers never race or corrupt state
        let mut handles = Vec::new();
        for _ in 0..8 {
            let rx = engine.subscribe();
            let eng = engine.clone();
            handles.push(std::thread::spawn(move || {
                for _ in 0..25 {
                    let snap = rx.borrow().clone();
                    assert!(snap.load_percent >= 0.0 && snap.load_percent <= 100.0);
                    let _ = eng.latest();
                }
            }));
        }
        for _ in 0..25 {
            let s = engine.sample_once(true);
            assert!((s.load_percent - 50.0).abs() < 0.1);
        }
        for h in handles {
            h.join().unwrap();
        }
    }
}
