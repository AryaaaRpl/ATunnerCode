use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::config::atomic_write_json;
use crate::error::Result;
use crate::ports::ActivityBackend;

pub const CAT_WORK: &str = "Work / Coding";
pub const CAT_GAMING: &str = "Gaming / 3D";
pub const CAT_MEDIA: &str = "Media / Browsing";
pub const CAT_IDLE: &str = "Idle";
pub const CAT_OTHER: &str = "System / Lainnya";

const WORK_APPS: &[&str] = &[
    "code",
    "devenv",
    "idea64",
    "rider64",
    "pycharm64",
    "clion64",
    "webstorm64",
    "sublime_text",
    "notepad++",
    "notepad",
    "winword",
    "excel",
    "powerpnt",
    "onenote",
    "windowsterminal",
    "cmd",
    "powershell",
    "pwsh",
    "figma",
    "antigravity",
    "cursor",
];

const GAMING_APPS: &[&str] = &[
    "valorant",
    "valorant-win64-shipping",
    "cs2",
    "dota2",
    "genshinimpact",
    "minecraft",
    "javaw",
    "gta5",
    "steam",
    "epicgameslauncher",
    "robloxplayerbeta",
    "blender",
    "unity",
    "unrealeditor",
    "hl2",
    "league of legends",
    "riotclientservices",
];

const MEDIA_APPS: &[&str] = &[
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vlc",
    "spotify",
    "zoom",
    "teams",
    "ms-teams",
    "discord",
    "obs64",
    "whatsapp",
    "telegram",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyScreenTime {
    pub date: String,
    pub total_seconds: u32,
    pub ac_seconds: u32,
    pub battery_seconds: u32,
    pub category_seconds: HashMap<String, u32>,
    pub app_seconds: HashMap<String, u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenTimeStore {
    pub version: u32,
    pub days: Vec<DailyScreenTime>,
}

impl Default for ScreenTimeStore {
    fn default() -> Self {
        Self {
            version: 2,
            days: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppUsageEntry {
    pub process_name: String,
    pub category: String,
    pub seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenTimeTodayView {
    pub current_process: String,
    pub current_category: String,
    pub today: DailyScreenTime,
    pub top_apps: Vec<AppUsageEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenTimeSummary {
    pub text: String,
    pub dominant_category: String,
    pub mostly_on_battery: bool,
    pub total_seconds: u32,
}

pub fn categorize_process(proc_name: &str) -> &'static str {
    let lower = proc_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return CAT_OTHER;
    }
    if WORK_APPS.contains(&lower.as_str()) {
        CAT_WORK
    } else if GAMING_APPS.contains(&lower.as_str()) {
        CAT_GAMING
    } else if MEDIA_APPS.contains(&lower.as_str()) {
        CAT_MEDIA
    } else {
        CAT_OTHER
    }
}

pub fn format_duration(total_seconds: u32) -> String {
    if total_seconds < 60 {
        return format!("{} dtk", total_seconds);
    }
    let mins = total_seconds / 60;
    let hrs = mins / 60;
    let rem_mins = mins % 60;
    if hrs > 0 {
        format!("{}j {:02}m", hrs, rem_mins)
    } else {
        format!("{}m", rem_mins)
    }
}

struct ScreenTimeInner {
    store: ScreenTimeStore,
    current_process: String,
    current_category: String,
    unsaved_ticks: u32,
}

pub struct ScreenTimeEngine {
    backend: Arc<dyn ActivityBackend>,
    store_path: PathBuf,
    inner: Mutex<ScreenTimeInner>,
}

impl ScreenTimeEngine {
    pub fn new(backend: Arc<dyn ActivityBackend>, store_path: PathBuf) -> Self {
        let mut store = if store_path.exists() {
            fs::read_to_string(&store_path)
                .ok()
                .and_then(|s| serde_json::from_str::<ScreenTimeStore>(&s).ok())
                .unwrap_or_default()
        } else {
            ScreenTimeStore::default()
        };
        while store.days.len() > 14 {
            store.days.remove(0);
        }
        Self {
            backend,
            store_path,
            inner: Mutex::new(ScreenTimeInner {
                store,
                current_process: "Memantau...".into(),
                current_category: CAT_OTHER.into(),
                unsaved_ticks: 0,
            }),
        }
    }

    pub fn sample(&self, delta_seconds: u32, is_on_ac: bool) {
        if delta_seconds == 0 {
            return;
        }
        let idle = self.backend.idle_seconds();
        let proc_name = self.backend.foreground_process_name().unwrap_or_default();
        let category = if idle >= 180 {
            CAT_IDLE
        } else {
            categorize_process(&proc_name)
        };
        let today_key = Local::now().format("%Y-%m-%d").to_string();

        let should_save = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner.current_process = if proc_name.is_empty() {
                "System".into()
            } else {
                proc_name.clone()
            };
            inner.current_category = category.to_string();

            let day = match inner.store.days.iter_mut().find(|d| d.date == today_key) {
                Some(existing) => existing,
                None => {
                    inner.store.days.push(DailyScreenTime {
                        date: today_key,
                        ..Default::default()
                    });
                    while inner.store.days.len() > 14 {
                        inner.store.days.remove(0);
                    }
                    inner.store.days.last_mut().expect("just pushed day")
                }
            };

            day.total_seconds = day.total_seconds.saturating_add(delta_seconds);
            if is_on_ac {
                day.ac_seconds = day.ac_seconds.saturating_add(delta_seconds);
            } else {
                day.battery_seconds = day.battery_seconds.saturating_add(delta_seconds);
            }
            *day.category_seconds.entry(category.to_string()).or_insert(0) += delta_seconds;

            if category != CAT_IDLE && !proc_name.is_empty() {
                *day.app_seconds.entry(proc_name).or_insert(0) += delta_seconds;
            }

            inner.unsaved_ticks += 1;
            if inner.unsaved_ticks >= 6 {
                inner.unsaved_ticks = 0;
                true
            } else {
                false
            }
        };

        if should_save {
            if let Err(e) = self.save() {
                warn!(error = %e, "Failed to persist screentime.json");
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let snapshot = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            while inner.store.days.len() > 14 {
                inner.store.days.remove(0);
            }
            inner.store.clone()
        };
        atomic_write_json(&self.store_path, &snapshot)
    }

    pub fn today_view(&self, max_top_apps: usize) -> ScreenTimeTodayView {
        let today_key = Local::now().format("%Y-%m-%d").to_string();
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let today = inner
            .store
            .days
            .iter()
            .find(|d| d.date == today_key)
            .cloned()
            .unwrap_or_else(|| DailyScreenTime {
                date: today_key,
                ..Default::default()
            });

        let mut top_apps: Vec<AppUsageEntry> = today
            .app_seconds
            .iter()
            .map(|(proc_name, &seconds)| AppUsageEntry {
                process_name: proc_name.clone(),
                category: categorize_process(proc_name).to_string(),
                seconds,
            })
            .collect();
        top_apps.sort_by_key(|a| std::cmp::Reverse(a.seconds));
        top_apps.truncate(max_top_apps);

        ScreenTimeTodayView {
            current_process: inner.current_process.clone(),
            current_category: inner.current_category.clone(),
            today,
            top_apps,
        }
    }

    pub fn summary_7d(&self) -> ScreenTimeSummary {
        let cutoff = Local::now().date_naive() - Duration::days(6);
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut total = 0u32;
        let mut ac = 0u32;
        let mut batt = 0u32;
        let mut cats: HashMap<String, u32> = HashMap::new();

        for d in &inner.store.days {
            let Ok(dt) = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d") else {
                continue;
            };
            if dt < cutoff {
                continue;
            }
            total = total.saturating_add(d.total_seconds);
            ac = ac.saturating_add(d.ac_seconds);
            batt = batt.saturating_add(d.battery_seconds);
            for (k, &v) in &d.category_seconds {
                *cats.entry(k.clone()).or_insert(0) += v;
            }
        }

        if total == 0 {
            return ScreenTimeSummary {
                text: "Belum ada data 7 hari. Tracker sedang mengumpulkan aktivitas lokal (setiap 5 detik).".into(),
                dominant_category: CAT_WORK.into(),
                mostly_on_battery: false,
                total_seconds: 0,
            };
        }

        let mut sorted: Vec<(String, u32)> = cats.into_iter().collect();
        sorted.sort_by_key(|a| std::cmp::Reverse(a.1));
        let dominant = sorted
            .first()
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| CAT_WORK.into());

        let mut parts = Vec::new();
        for (cat, sec) in sorted.iter().take(3) {
            let pct = (f64::from(*sec) * 100.0 / f64::from(total)).round() as u32;
            if pct > 0 {
                parts.push(format!("{}% {}", pct, cat));
            }
        }
        let ac_pct = (f64::from(ac) * 100.0 / f64::from(total)).round() as u32;
        let batt_pct = (f64::from(batt) * 100.0 / f64::from(total)).round() as u32;
        let text = format!(
            "7 hari terakhir: {} • Daya: {}% AC / {}% Baterai",
            parts.join(", "),
            ac_pct,
            batt_pct
        );

        ScreenTimeSummary {
            text,
            dominant_category: dominant,
            mostly_on_battery: batt > ac,
            total_seconds: total,
        }
    }

    pub fn reset_today(&self) -> Result<()> {
        let today_key = Local::now().format("%Y-%m-%d").to_string();
        {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner.store.days.retain(|d| d.date != today_key);
        }
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct MockActivity {
        idle: AtomicU32,
        proc_name: Mutex<String>,
    }

    impl ActivityBackend for MockActivity {
        fn foreground_process_name(&self) -> Option<String> {
            Some(self.proc_name.lock().unwrap().clone())
        }
        fn idle_seconds(&self) -> u32 {
            self.idle.load(Ordering::SeqCst)
        }
    }

    #[test]
    fn categorizes_tracks_idle_and_summarizes_7d() {
        let dir = std::env::temp_dir().join(format!("atunner_st_{}", std::process::id()));
        let path = dir.join("screentime.json");
        let _ = fs::remove_dir_all(&dir);

        let act = Arc::new(MockActivity {
            idle: AtomicU32::new(10),
            proc_name: Mutex::new("Code".into()),
        });
        let eng = ScreenTimeEngine::new(act.clone(), path.clone());

        eng.sample(300, true);
        act.idle.store(200, Ordering::SeqCst);
        eng.sample(100, false);

        let today = eng.today_view(5);
        assert_eq!(today.today.total_seconds, 400);
        assert_eq!(today.today.ac_seconds, 300);
        assert_eq!(today.today.battery_seconds, 100);
        assert_eq!(today.today.category_seconds[CAT_WORK], 300);
        assert_eq!(today.today.category_seconds[CAT_IDLE], 100);
        assert_eq!(today.top_apps.len(), 1);
        assert_eq!(today.top_apps[0].process_name, "Code");

        let sum = eng.summary_7d();
        assert_eq!(sum.dominant_category, CAT_WORK);
        assert!(!sum.mostly_on_battery);
        assert!(sum.text.contains("Work / Coding"));

        eng.reset_today().unwrap();
        assert_eq!(eng.today_view(5).today.total_seconds, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
