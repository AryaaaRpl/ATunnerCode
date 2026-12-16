use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::error::Result;
use crate::ports::{MemoryBackend, MemoryListCommand};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub struct MemoryArea: u32 {
        const WORKING_SET = 1 << 0;
        const STANDBY_LIST = 1 << 1;
        const STANDBY_LIST_LOW_PRIORITY = 1 << 2;
        const MODIFIED_PAGE_LIST = 1 << 3;
        const COMBINED_PAGE_LIST = 1 << 4;
        const SYSTEM_FILE_CACHE = 1 << 5;
        const MODIFIED_FILE_CACHE = 1 << 6;
        const REGISTRY_CACHE = 1 << 7;
    }
}

impl MemoryArea {
    /// Exact C# default: WorkingSet(1) | StandbyList(2) | ModifiedPageList(8) | CombinedPageList(16) | SystemFileCache(32) = 59.
    pub const DEFAULT_MASK: u32 = 59;

    pub fn default_areas() -> Self {
        Self::from_bits_truncate(Self::DEFAULT_MASK)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub load_percent: u32,
    pub total_page_file_bytes: u64,
    pub available_page_file_bytes: u64,
}

impl MemorySnapshot {
    pub fn total_gb(&self) -> f64 {
        self.total_bytes as f64 / 1_073_741_824.0
    }

    pub fn used_gb(&self) -> f64 {
        self.used_bytes as f64 / 1_073_741_824.0
    }

    pub fn available_gb(&self) -> f64 {
        self.available_bytes as f64 / 1_073_741_824.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanTrigger {
    Manual,
    AutoThreshold,
    Cli,
}

impl CleanTrigger {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::AutoThreshold => "Auto-Threshold",
            Self::Cli => "CLI",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskProgress {
    pub percent: u8,
    pub message: String,
}

impl TaskProgress {
    pub fn new(percent: u8, message: impl Into<String>) -> Self {
        Self {
            percent: percent.min(100),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryCleanResult {
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    pub details: Vec<String>,
    pub errors: Vec<String>,
    pub duration_ms: u64,
    pub effective_areas: u32,
    pub trigger: CleanTrigger,
}

impl MemoryCleanResult {
    pub fn freed_mb(&self) -> f64 {
        let diff = self.after.available_bytes as i128 - self.before.available_bytes as i128;
        diff as f64 / 1_048_576.0
    }

    pub fn duration(&self) -> Duration {
        Duration::from_millis(self.duration_ms)
    }
}

/// Applies Safe Auto-Clean SSD Mode rule: in background auto-clean, skips `WORKING_SET`
/// when RAM load is below 85% to prevent unnecessary SSD pagefile churn.
pub fn resolve_effective_areas(
    requested: MemoryArea,
    trigger: CleanTrigger,
    safe_ssd_mode: bool,
    current_load_pct: u32,
) -> MemoryArea {
    let mut areas = requested;
    if trigger == CleanTrigger::AutoThreshold
        && safe_ssd_mode
        && current_load_pct < 85
        && areas.contains(MemoryArea::WORKING_SET)
    {
        areas.remove(MemoryArea::WORKING_SET);
        if areas.is_empty() {
            areas = MemoryArea::STANDBY_LIST | MemoryArea::MODIFIED_PAGE_LIST;
        }
    }
    areas
}

pub struct MemoryService {
    backend: Arc<dyn MemoryBackend>,
}

impl MemoryService {
    pub fn new(backend: Arc<dyn MemoryBackend>) -> Self {
        Self { backend }
    }

    pub fn snapshot(&self) -> Result<MemorySnapshot> {
        self.backend.snapshot()
    }

    pub fn optimize(
        &self,
        requested_areas: MemoryArea,
        trigger: CleanTrigger,
        safe_ssd_mode: bool,
        excluded_processes: &[String],
        progress: Option<&mpsc::Sender<TaskProgress>>,
    ) -> Result<MemoryCleanResult> {
        let started = Instant::now();
        let before = self.backend.snapshot()?;
        let areas = resolve_effective_areas(requested_areas, trigger, safe_ssd_mode, before.load_percent);

        let excluded_lower: HashSet<String> = excluded_processes
            .iter()
            .map(|s| {
                let lower = s.trim().to_ascii_lowercase();
                lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
            })
            .filter(|s| !s.is_empty())
            .collect();

        let mut details = Vec::new();
        let mut errors = Vec::new();

        type StepFn = fn(&dyn MemoryBackend, &HashSet<String>, &mut Vec<String>, &mut Vec<String>);
        let mut planned_steps: Vec<(&'static str, StepFn)> =
            vec![("Mengaktifkan hak akses memori sistem...", |b, _, _, _| {
                let _ = b.enable_privileges();
            })];

        if areas.contains(MemoryArea::WORKING_SET) {
            planned_steps.push(("Memangkas Working Set aplikasi...", |b, excl, det, err| {
                match b.trim_working_sets(excl) {
                    Ok(trimmed) => det.push(format!("Working Set trimmed ({} processes)", trimmed)),
                    Err(e) => err.push(format!("Working Set trim: {}", e)),
                }
                match b.run_memory_list_cmd(MemoryListCommand::EmptyWorkingSets) {
                    Ok(()) => det.push("Working Set (System) cleaned".into()),
                    Err(e) => err.push(format!("Working Set (System): {}", e)),
                }
            }));
        }

        if areas.contains(MemoryArea::MODIFIED_PAGE_LIST) {
            planned_steps.push(("Membersihkan Modified Page List...", |b, _, det, err| {
                match b.run_memory_list_cmd(MemoryListCommand::FlushModifiedList) {
                    Ok(()) => det.push("Modified Page List cleaned".into()),
                    Err(e) => err.push(format!("Modified Page List: {}", e)),
                }
            }));
        }

        if areas.contains(MemoryArea::STANDBY_LIST) {
            planned_steps.push(("Mengosongkan Standby List cache...", |b, _, det, err| {
                match b.run_memory_list_cmd(MemoryListCommand::PurgeStandbyList) {
                    Ok(()) => det.push("Standby List cleaned".into()),
                    Err(e) => err.push(format!("Standby List: {}", e)),
                }
            }));
        } else if areas.contains(MemoryArea::STANDBY_LIST_LOW_PRIORITY) {
            planned_steps.push((
                "Membersihkan Standby List (Low Priority)...",
                |b, _, det, err| match b
                    .run_memory_list_cmd(MemoryListCommand::PurgeLowPriorityStandbyList)
                {
                    Ok(()) => det.push("Standby List (Low Priority) cleaned".into()),
                    Err(e) => err.push(format!("Standby List (Low Priority): {}", e)),
                },
            ));
        }

        if areas.contains(MemoryArea::COMBINED_PAGE_LIST) {
            planned_steps.push(("Menggabungkan Combined Page List...", |b, _, det, err| {
                match b.combine_physical_memory() {
                    Ok(pages) => det.push(format!("Combined Page List ({} pages)", pages)),
                    Err(e) => err.push(format!("Combined Page List: {}", e)),
                }
            }));
        }

        if areas.contains(MemoryArea::SYSTEM_FILE_CACHE) {
            planned_steps.push(("Membilas System File Cache...", |b, _, det, err| {
                match b.flush_system_file_cache() {
                    Ok(()) => det.push("System File Cache flushed".into()),
                    Err(e) => err.push(format!("System File Cache: {}", e)),
                }
            }));
        }

        if areas.contains(MemoryArea::MODIFIED_FILE_CACHE) {
            planned_steps.push((
                "Membilas Modified File Cache volume...",
                |b, _, det, err| match b.flush_fixed_volumes() {
                    Ok(drives) => {
                        det.push(format!("Modified File Cache flushed ({} drives)", drives))
                    }
                    Err(e) => err.push(format!("Modified File Cache: {}", e)),
                },
            ));
        }

        if areas.contains(MemoryArea::REGISTRY_CACHE) {
            planned_steps.push(("Merapikan Registry Cache...", |b, _, det, err| {
                match b.reconcile_registry_cache() {
                    Ok(()) => det.push("Registry Cache reconciled".into()),
                    Err(e) => err.push(format!("Registry Cache: {}", e)),
                }
            }));
        }

        let total = planned_steps.len().max(1);
        for (idx, (msg, step_fn)) in planned_steps.into_iter().enumerate() {
            let pct = (((idx as f64 + 0.5) / total as f64) * 100.0).round() as u8;
            if let Some(tx) = progress {
                let _ = tx.try_send(TaskProgress::new(pct, msg));
            }
            step_fn(self.backend.as_ref(), &excluded_lower, &mut details, &mut errors);
        }

        if let Some(tx) = progress {
            let _ = tx.try_send(TaskProgress::new(100, "Pembersihan RAM selesai!"));
        }

        let after = self.backend.snapshot()?;
        Ok(MemoryCleanResult {
            before,
            after,
            details,
            errors,
            duration_ms: started.elapsed().as_millis() as u64,
            effective_areas: areas.bits(),
            trigger,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::PrivilegeReport;
    use std::sync::Mutex;

    struct MockMemoryBackend {
        load_pct: u32,
        commands: Mutex<Vec<MemoryListCommand>>,
        trimmed_called: Mutex<bool>,
    }

    impl MemoryBackend for MockMemoryBackend {
        fn snapshot(&self) -> Result<MemorySnapshot> {
            Ok(MemorySnapshot {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: 4 * 1024 * 1024 * 1024,
                used_bytes: 12 * 1024 * 1024 * 1024,
                load_percent: self.load_pct,
                total_page_file_bytes: 20 * 1024 * 1024 * 1024,
                available_page_file_bytes: 10 * 1024 * 1024 * 1024,
            })
        }

        fn enable_privileges(&self) -> PrivilegeReport {
            PrivilegeReport {
                profile_single_process: true,
                increase_quota: true,
                debug: true,
            }
        }

        fn trim_working_sets(&self, _excluded_lower: &HashSet<String>) -> Result<usize> {
            *self.trimmed_called.lock().unwrap() = true;
            Ok(42)
        }

        fn run_memory_list_cmd(&self, cmd: MemoryListCommand) -> Result<()> {
            self.commands.lock().unwrap().push(cmd);
            Ok(())
        }

        fn combine_physical_memory(&self) -> Result<u64> {
            Ok(128)
        }

        fn flush_system_file_cache(&self) -> Result<()> {
            Ok(())
        }

        fn flush_fixed_volumes(&self) -> Result<usize> {
            Ok(1)
        }

        fn reconcile_registry_cache(&self) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn default_mask_matches_legacy_59() {
        let areas = MemoryArea::default_areas();
        assert_eq!(areas.bits(), 59);
        assert!(areas.contains(MemoryArea::WORKING_SET));
        assert!(areas.contains(MemoryArea::STANDBY_LIST));
        assert!(areas.contains(MemoryArea::MODIFIED_PAGE_LIST));
        assert!(areas.contains(MemoryArea::COMBINED_PAGE_LIST));
        assert!(areas.contains(MemoryArea::SYSTEM_FILE_CACHE));
    }

    #[test]
    fn safe_ssd_auto_clean_skips_working_set_below_85_percent() {
        let backend = Arc::new(MockMemoryBackend {
            load_pct: 78,
            commands: Mutex::new(Vec::new()),
            trimmed_called: Mutex::new(false),
        });
        let svc = MemoryService::new(backend.clone());
        let res = svc
            .optimize(
                MemoryArea::default_areas(),
                CleanTrigger::AutoThreshold,
                true,
                &[],
                None,
            )
            .unwrap();

        assert!(!*backend.trimmed_called.lock().unwrap());
        assert_eq!(res.effective_areas & MemoryArea::WORKING_SET.bits(), 0);
    }

    #[test]
    fn manual_clean_runs_working_set_even_below_85_percent() {
        let backend = Arc::new(MockMemoryBackend {
            load_pct: 60,
            commands: Mutex::new(Vec::new()),
            trimmed_called: Mutex::new(false),
        });
        let svc = MemoryService::new(backend.clone());
        let res = svc
            .optimize(
                MemoryArea::default_areas(),
                CleanTrigger::Manual,
                true,
                &[],
                None,
            )
            .unwrap();

        assert!(*backend.trimmed_called.lock().unwrap());
        assert_ne!(res.effective_areas & MemoryArea::WORKING_SET.bits(), 0);
    }
}
