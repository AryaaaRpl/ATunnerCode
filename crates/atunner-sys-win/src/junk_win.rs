//! Native Win32 Deep Junk & Cache Scanner/Cleaner.
//! Covers %TEMP%, GPU Shader Caches (DirectX/NVIDIA/AMD), Browser Caches (Chrome/Edge/Brave,
//! strictly excluding cookies/logins/passwords), Windows Update Cache, and Recycle Bin.

use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_HANDLE,
    SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
};
use windows::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
    SHERB_NOSOUND, SHQUERYRBINFO,
};

use crate::win_util::to_wide_null;

const TEMP_MIN_FILE_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JunkCategory {
    TempFiles,
    GpuShaderCache,
    BrowserCache,
    WindowsUpdateCache,
    RecycleBin,
}

impl JunkCategory {
    pub const ALL: [Self; 5] = [
        Self::TempFiles,
        Self::GpuShaderCache,
        Self::BrowserCache,
        Self::WindowsUpdateCache,
        Self::RecycleBin,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::TempFiles => "File Sementara (%TEMP%)",
            Self::GpuShaderCache => "Cache Shader GPU",
            Self::BrowserCache => "Cache Browser",
            Self::WindowsUpdateCache => "Cache Windows Update",
            Self::RecycleBin => "Recycle Bin",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::TempFiles => "Berkas sementara pengguna dan sistem Windows",
            Self::GpuShaderCache => "Cache shader DirectX, NVIDIA, dan AMD yang menumpuk",
            Self::BrowserCache => "Cache Chrome, Edge, dan Brave (aman, tidak menghapus akun/login)",
            Self::WindowsUpdateCache => "Sisa berkas unduhan pembaruan Windows (jika layanan Update tidak aktif)",
            Self::RecycleBin => "Berkas terhapus yang masih tersimpan di Tempat Sampah",
        }
    }
}

#[derive(Debug, Clone)]
pub struct JunkCategoryScan {
    pub category: JunkCategory,
    pub bytes: u64,
    pub files: u64,
}

impl JunkCategoryScan {
    pub fn mb(&self) -> f64 {
        self.bytes as f64 / 1_048_576.0
    }
}

#[derive(Debug, Clone, Default)]
pub struct JunkScanReport {
    pub items: Vec<JunkCategoryScan>,
    pub total_bytes: u64,
}

impl JunkScanReport {
    pub fn total_mb(&self) -> f64 {
        self.total_bytes as f64 / 1_048_576.0
    }

    pub fn bytes_for(&self, cat: JunkCategory) -> u64 {
        self.items
            .iter()
            .find(|i| i.category == cat)
            .map(|i| i.bytes)
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct JunkCleanCategoryResult {
    pub category: JunkCategory,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct JunkCleanReport {
    pub per_category: Vec<JunkCleanCategoryResult>,
    pub total_freed_bytes: u64,
}

impl JunkCleanReport {
    pub fn total_freed_mb(&self) -> f64 {
        self.total_freed_bytes as f64 / 1_048_576.0
    }
}

/// Scans all 5 junk categories safely (symlink-safe, depth-capped, non-destructive).
pub fn scan_all_junk() -> JunkScanReport {
    let mut items = Vec::with_capacity(JunkCategory::ALL.len());
    let mut total_bytes = 0u64;

    for cat in JunkCategory::ALL {
        let (bytes, files) = match cat {
            JunkCategory::RecycleBin => query_recycle_bin(),
            _ => {
                let mut visited = 0usize;
                let mut sum_bytes = 0u64;
                let mut sum_files = 0u64;
                for dir in dirs_for_category(cat) {
                    let (b, f) = scan_dir_recursive(&dir, 0, &mut visited);
                    sum_bytes = sum_bytes.saturating_add(b);
                    sum_files = sum_files.saturating_add(f);
                }
                (sum_bytes, sum_files)
            }
        };
        total_bytes = total_bytes.saturating_add(bytes);
        items.push(JunkCategoryScan {
            category: cat,
            bytes,
            files,
        });
    }

    JunkScanReport { items, total_bytes }
}

/// Cleans the selected junk categories and invokes `on_step` after each category finishes.
pub fn clean_selected_junk(
    selected: &HashSet<JunkCategory>,
    mut on_step: impl FnMut(JunkCategory, u64),
) -> JunkCleanReport {
    let mut per_category = Vec::new();
    let mut total_freed_bytes = 0u64;

    for cat in JunkCategory::ALL {
        if !selected.contains(&cat) {
            continue;
        }
        let freed = match cat {
            JunkCategory::RecycleBin => empty_recycle_bin(),
            _ => {
                let min_age = if cat == JunkCategory::TempFiles {
                    Some(TEMP_MIN_FILE_AGE)
                } else {
                    None
                };
                let mut sum = 0u64;
                for dir in dirs_for_category(cat) {
                    sum = sum.saturating_add(clean_dir_recursive(&dir, 0, false, min_age));
                }
                sum
            }
        };
        total_freed_bytes = total_freed_bytes.saturating_add(freed);
        per_category.push(JunkCleanCategoryResult {
            category: cat,
            freed_bytes: freed,
        });
        on_step(cat, freed);
    }

    JunkCleanReport {
        per_category,
        total_freed_bytes,
    }
}

pub fn format_size_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else if mb >= 0.1 {
        format!("{mb:.1} MB")
    } else if bytes > 0 {
        format!("{:.0} KB", (bytes as f64 / 1024.0).max(1.0))
    } else {
        "0 MB".into()
    }
}

fn dirs_for_category(cat: JunkCategory) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push_unique = |p: PathBuf| {
        if !p.is_dir() {
            return;
        }
        let key = p.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) {
            out.push(p);
        }
    };

    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let win_dir = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));

    match cat {
        JunkCategory::TempFiles => {
            push_unique(std::env::temp_dir());
            if let Some(v) = std::env::var_os("TEMP") {
                push_unique(PathBuf::from(v));
            }
            if let Some(v) = std::env::var_os("TMP") {
                push_unique(PathBuf::from(v));
            }
            if let Some(ref la) = local_app {
                push_unique(la.join("Temp"));
            }
            push_unique(win_dir.join("Temp"));
        }
        JunkCategory::GpuShaderCache => {
            if let Some(ref la) = local_app {
                push_unique(la.join("D3DSCache"));
                push_unique(la.join("NVIDIA").join("DXCache"));
                push_unique(la.join("NVIDIA").join("GLCache"));
                push_unique(la.join("AMD").join("DxCache"));
                push_unique(la.join("AMD").join("GLCache"));
                push_unique(la.join("Intel").join("ShaderCache"));
            }
        }
        JunkCategory::BrowserCache => {
            if let Some(ref la) = local_app {
                let user_data_roots = [
                    la.join("Google").join("Chrome").join("User Data"),
                    la.join("Microsoft").join("Edge").join("User Data"),
                    la.join("BraveSoftware")
                        .join("Brave-Browser")
                        .join("User Data"),
                ];
                for root in user_data_roots {
                    if !root.is_dir() {
                        continue;
                    }
                    let Ok(entries) = std::fs::read_dir(&root) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name == "Default" || name.starts_with("Profile ") {
                            let p = entry.path();
                            // Strictly cache-only subdirectories — NEVER cookies/logins/history!
                            push_unique(p.join("Cache").join("Cache_Data"));
                            push_unique(p.join("Code Cache"));
                            push_unique(p.join("GPUCache"));
                        }
                    }
                }
            }
        }
        JunkCategory::WindowsUpdateCache => {
            // Never delete Prefetch (slows boot/app launches on HDD & older CPUs).
            // Only touch SoftwareDistribution\Download when Windows Update service is stopped.
            if !is_windows_service_running("wuauserv") {
                push_unique(win_dir.join("SoftwareDistribution").join("Download"));
            }
        }
        JunkCategory::RecycleBin => {}
    }

    out
}

fn query_recycle_bin() -> (u64, u64) {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    let res = unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) };
    if res.is_ok() {
        (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64)
    } else {
        (0, 0)
    }
}

fn empty_recycle_bin() -> u64 {
    let (before_bytes, _) = query_recycle_bin();
    if before_bytes == 0 {
        return 0;
    }
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    let res = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) };
    if res.is_ok() {
        let (after_bytes, _) = query_recycle_bin();
        before_bytes.saturating_sub(after_bytes)
    } else {
        0
    }
}

fn is_windows_service_running(name: &str) -> bool {
    struct ScGuard(SC_HANDLE);
    impl Drop for ScGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                unsafe {
                    let _ = CloseServiceHandle(self.0);
                }
            }
        }
    }

    let Ok(scm) = (unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) })
    else {
        // Fail closed: assume running so we never corrupt an active update.
        return true;
    };
    let _scm_guard = ScGuard(scm);

    let wname = to_wide_null(name);
    let Ok(svc) = (unsafe { OpenServiceW(scm, PCWSTR(wname.as_ptr()), SERVICE_QUERY_STATUS) })
    else {
        return false;
    };
    let _svc_guard = ScGuard(svc);

    let mut status = SERVICE_STATUS::default();
    unsafe { QueryServiceStatus(svc, &mut status) }.is_ok()
        && status.dwCurrentState == SERVICE_RUNNING
}

fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0
}

fn scan_dir_recursive(dir: &Path, depth: usize, visited: &mut usize) -> (u64, u64) {
    const MAX_DEPTH: usize = 8;
    const MAX_ENTRIES: usize = 30_000;
    if depth > MAX_DEPTH || *visited >= MAX_ENTRIES {
        return (0, 0);
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut files = 0u64;
    for entry in entries.flatten() {
        if *visited >= MAX_ENTRIES {
            break;
        }
        *visited += 1;
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        if meta.is_file() {
            bytes = bytes.saturating_add(meta.len());
            files = files.saturating_add(1);
        } else if meta.is_dir() {
            let (b, f) = scan_dir_recursive(&entry.path(), depth + 1, visited);
            bytes = bytes.saturating_add(b);
            files = files.saturating_add(f);
        }
    }
    (bytes, files)
}

fn clean_dir_recursive(
    dir: &Path,
    depth: usize,
    remove_self: bool,
    min_age: Option<Duration>,
) -> u64 {
    const MAX_DEPTH: usize = 8;
    if depth > MAX_DEPTH {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let now = SystemTime::now();
    let mut freed = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        if meta.is_file() {
            if let Some(required_age) = min_age {
                let is_old_enough = meta
                    .modified()
                    .ok()
                    .and_then(|mtime| now.duration_since(mtime).ok())
                    .is_some_and(|age| age >= required_age);
                if !is_old_enough {
                    continue;
                }
            }
            let size = meta.len();
            if std::fs::remove_file(&path).is_ok() {
                freed = freed.saturating_add(size);
            }
        } else if meta.is_dir() {
            freed = freed.saturating_add(clean_dir_recursive(&path, depth + 1, true, min_age));
        }
    }
    if remove_self {
        let _ = std::fs::remove_dir(dir);
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_all_five_categories_safely() {
        let rep = scan_all_junk();
        assert_eq!(rep.items.len(), 5);
        assert_eq!(
            rep.total_bytes,
            rep.items.iter().map(|i| i.bytes).sum::<u64>()
        );
    }

    #[test]
    fn formats_sizes_cleanly() {
        assert_eq!(format_size_bytes(0), "0 MB");
        assert_eq!(format_size_bytes(512 * 1024), "0.5 MB");
        assert_eq!(format_size_bytes(25 * 1024 * 1024), "25 MB");
        assert_eq!(format_size_bytes(1610612736), "1.50 GB");
    }
}
