//! WizTree-class Fast Windows Storage Analyzer Engine (native Win32 `FindFirstFileExW` large-fetch
//! parallel scanner + Extension breakdown + Top 150 Largest Files + Safe Recycle Bin deletion).

use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use atunner_core::error::{AppError, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FindClose, FindFirstFileExW, FindNextFileW, FindExInfoBasic, FindExSearchNameMatch,
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH, WIN32_FIND_DATAW,
};
use windows::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FO_DELETE,
    SHFILEOPSTRUCTW,
};

use crate::win_util::to_wide_null;

const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub root: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

impl DriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn used_pct(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64 * 100.0) as f32
        }
    }
}

#[derive(Debug, Clone)]
pub struct StorageNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    /// Last write time as Unix seconds (0 if unavailable).
    pub modified_unix: i64,
    /// Cached child directories/files up to depth 3 for instant zero-latency drill-down.
    pub children: Vec<StorageNode>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LargeFileEntry {
    pub bytes: u64,
    pub name: String,
    pub path: String,
    pub ext: String,
    pub modified_unix: i64,
}

impl Ord for LargeFileEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Min-heap by bytes so BinaryHeap keeps Top N largest files
        other
            .bytes
            .cmp(&self.bytes)
            .then_with(|| self.path.cmp(&other.path))
    }
}

impl PartialOrd for LargeFileEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone)]
pub struct ExtensionStat {
    pub ext: String,
    pub bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone)]
pub struct StorageScanResult {
    pub root: StorageNode,
    pub largest_files: Vec<LargeFileEntry>,
    pub extensions: Vec<ExtensionStat>,
    pub elapsed_secs: f32,
}

struct FindGuard(HANDLE);
impl Drop for FindGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = FindClose(self.0);
            }
        }
    }
}

/// Lists all fixed local drives (C:\, D:\, etc.) with real total & free capacities.
pub fn list_fixed_drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for bit in 0..26u32 {
        if (mask & (1 << bit)) == 0 {
            continue;
        }
        let letter = (b'A' + bit as u8) as char;
        let root = format!("{letter}:\\");
        let wroot = to_wide_null(&root);
        let dtype = unsafe { GetDriveTypeW(PCWSTR(wroot.as_ptr())) };
        if dtype != DRIVE_FIXED {
            continue;
        }
        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        if unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wroot.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
        }
        .is_ok()
            && total_bytes > 0
        {
            drives.push(DriveInfo {
                root,
                total_bytes,
                free_bytes: free_avail,
            });
        }
    }
    drives
}

/// Safely moves a file or folder to the Windows Recycle Bin (`FO_DELETE` + `FOF_ALLOWUNDO`).
/// Refuses root drives, `%SystemRoot%` (and all subdirectories), boot/recovery folders, and
/// critical top-level OS directories to prevent catastrophic deletion.
pub fn move_to_recycle_bin(target_path: &str) -> Result<()> {
    let trimmed = target_path.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() || trimmed.len() <= 3 {
        return Err(AppError::Validation(
            "Drive root tidak boleh dihapus.".into(),
        ));
    }
    if trimmed.contains('"') || trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation(
            "Path mengandung karakter tidak valid.".into(),
        ));
    }

    let path = Path::new(trimmed);
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let norm = normalize_win_path_lower(&canonical);

    if norm.len() <= 3 || !path.exists() {
        if norm.len() <= 3 {
            return Err(AppError::Validation(
                "Drive root tidak boleh dihapus.".into(),
            ));
        }
        return Err(AppError::Validation("File atau folder tidak ditemukan.".into()));
    }

    if is_protected_delete_path(&norm) {
        return Err(AppError::Validation(format!(
            "Folder sistem kritis '{trimmed}' dilindungi dan tidak dapat dihapus."
        )));
    }

    // SHFileOperationW requires double-null-terminated UTF-16 path string.
    // Omit FOF_NOERRORUI so Windows can warn if a file exceeds Recycle Bin size.
    let mut wide: Vec<u16> = trimmed.encode_utf16().collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 || op.fAnyOperationsAborted.as_bool() {
        return Err(AppError::platform(
            "SHFileOperationW",
            format!("Gagal memindahkan '{trimmed}' ke Recycle Bin (kode {rc})."),
        ));
    }
    Ok(())
}

fn normalize_win_path_lower(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn is_under_dir(path_lower: &str, dir_lower: &str) -> bool {
    if dir_lower.is_empty() {
        return false;
    }
    path_lower == dir_lower
        || path_lower
            .strip_prefix(dir_lower)
            .is_some_and(|rest| rest.starts_with('\\'))
}

fn is_protected_delete_path(norm_lower: &str) -> bool {
    let win_dir = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let win_lower = normalize_win_path_lower(&win_dir);
    if is_under_dir(norm_lower, &win_lower) {
        return true;
    }

    let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let sys_drive_lower = sys_drive.trim_end_matches('\\').to_ascii_lowercase();
    for rel in [
        r"\boot",
        r"\recovery",
        r"\efi",
        r"\system volume information",
        r"\$recycle.bin",
    ] {
        let protected_sub = format!("{sys_drive_lower}{rel}");
        if is_under_dir(norm_lower, &protected_sub) {
            return true;
        }
    }

    // Refuse deleting top-level OS / user roots outright (subfolders like Downloads stay allowed).
    let mut exact_protected = vec![
        format!(r"{sys_drive_lower}\program files"),
        format!(r"{sys_drive_lower}\program files (x86)"),
        format!(r"{sys_drive_lower}\users"),
        format!(r"{sys_drive_lower}\programdata"),
    ];
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "USERPROFILE"] {
        if let Some(val) = std::env::var_os(var) {
            exact_protected.push(normalize_win_path_lower(Path::new(&val)));
        }
    }
    exact_protected.iter().any(|p| norm_lower == p)
}

struct WorkerAcc {
    top_heap: BinaryHeap<LargeFileEntry>,
    ext_map: HashMap<String, (u64, u64)>,
}

impl WorkerAcc {
    fn new() -> Self {
        Self {
            top_heap: BinaryHeap::with_capacity(160),
            ext_map: HashMap::with_capacity(64),
        }
    }
}

/// Scans a drive or folder in parallel using Win32 `FindFirstFileExW` (`FindExInfoBasic` +
/// `FIND_FIRST_EX_LARGE_FETCH`) for WizTree-class scanning speed.
pub fn scan_storage_path(root_path: &Path, cancel: Option<Arc<AtomicBool>>) -> StorageScanResult {
    let start = Instant::now();
    let cancel_flag = cancel.unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
    let max_workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 4))
        .unwrap_or(2);

    let mut root_files: Vec<StorageNode> = Vec::new();
    let mut root_dirs: Vec<PathBuf> = Vec::new();
    let mut root_acc = WorkerAcc::new();
    let mut root_direct_bytes = 0u64;
    let mut root_direct_files = 0u64;

    for_each_win32_entry(root_path, |name, is_dir, size, modified| {
        let child_path = root_path.join(&name);
        let p_str = child_path.to_string_lossy().to_string();
        if !is_dir {
            root_direct_bytes = root_direct_bytes.saturating_add(size);
            root_direct_files += 1;
            let ext = extract_ext(&name);
            record_ext(&mut root_acc.ext_map, &ext, size);
            push_top_file(&mut root_acc.top_heap, size, &name, &p_str, &ext, modified);
            root_files.push(StorageNode {
                name,
                path: p_str,
                is_dir: false,
                bytes: size,
                file_count: 1,
                dir_count: 0,
                modified_unix: modified,
                children: Vec::new(),
            });
        } else {
            let lower = name.to_ascii_lowercase();
            if lower != "system volume information" && lower != "$recycle.bin" {
                root_dirs.push(child_path);
            }
        }
    });

    let next_idx = AtomicU64::new(0);
    let results: Mutex<Vec<(StorageNode, WorkerAcc)>> = Mutex::new(Vec::with_capacity(root_dirs.len()));

    std::thread::scope(|s| {
        for _ in 0..max_workers {
            let dirs_ref = &root_dirs;
            let idx_ref = &next_idx;
            let res_ref = &results;
            let cancel_ref = &cancel_flag;
            s.spawn(move || loop {
                if cancel_ref.load(Ordering::Relaxed) {
                    break;
                }
                let i = idx_ref.fetch_add(1, Ordering::Relaxed) as usize;
                if i >= dirs_ref.len() {
                    break;
                }
                let mut acc = WorkerAcc::new();
                let node = scan_dir_node(&dirs_ref[i], 1, &mut acc, cancel_ref);
                res_ref
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push((node, acc));
            });
        }
    });

    let mut children = root_files;
    let mut total_bytes = root_direct_bytes;
    let mut total_files = root_direct_files;
    let mut total_dirs = 0u64;

    for (node, mut acc) in results.into_inner().unwrap_or_default() {
        total_bytes = total_bytes.saturating_add(node.bytes);
        total_files = total_files.saturating_add(node.file_count);
        total_dirs = total_dirs.saturating_add(node.dir_count + 1);
        for item in acc.top_heap.drain() {
            push_top_file(
                &mut root_acc.top_heap,
                item.bytes,
                &item.name,
                &item.path,
                &item.ext,
                item.modified_unix,
            );
        }
        for (ext, (b, c)) in acc.ext_map {
            let entry = root_acc.ext_map.entry(ext).or_insert((0, 0));
            entry.0 = entry.0.saturating_add(b);
            entry.1 = entry.1.saturating_add(c);
        }
        children.push(node);
    }

    children.sort_by_key(|a| std::cmp::Reverse(a.bytes));

    let mut largest_files: Vec<LargeFileEntry> = root_acc.top_heap.into_vec();
    largest_files.sort_by_key(|a| std::cmp::Reverse(a.bytes));

    let mut extensions: Vec<ExtensionStat> = root_acc
        .ext_map
        .into_iter()
        .map(|(ext, (bytes, file_count))| ExtensionStat {
            ext,
            bytes,
            file_count,
        })
        .collect();
    extensions.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    extensions.truncate(40);

    let root_name = root_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(ToString::to_string)
        .unwrap_or_else(|| root_path.to_string_lossy().to_string());

    StorageScanResult {
        root: StorageNode {
            name: root_name,
            path: root_path.to_string_lossy().to_string(),
            is_dir: true,
            bytes: total_bytes,
            file_count: total_files,
            dir_count: total_dirs,
            modified_unix: 0,
            children,
        },
        largest_files,
        extensions,
        elapsed_secs: start.elapsed().as_secs_f32(),
    }
}

fn scan_dir_node(
    dir: &Path,
    depth: usize,
    acc: &mut WorkerAcc,
    cancel: &AtomicBool,
) -> StorageNode {
    const KEEP_TREE_DEPTH: usize = 3;
    const MAX_SCAN_DEPTH: usize = 24;

    let name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let path_str = dir.to_string_lossy().to_string();

    if depth > MAX_SCAN_DEPTH || cancel.load(Ordering::Relaxed) {
        return StorageNode {
            name,
            path: path_str,
            is_dir: true,
            bytes: 0,
            file_count: 0,
            dir_count: 0,
            modified_unix: 0,
            children: Vec::new(),
        };
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    let mut latest_mod = 0i64;
    let mut children = if depth <= KEEP_TREE_DEPTH {
        Vec::new()
    } else {
        Vec::with_capacity(0)
    };

    for_each_win32_entry(dir, |cname, is_dir, size, modified| {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if modified > latest_mod {
            latest_mod = modified;
        }
        let child_path = dir.join(&cname);
        if !is_dir {
            total_bytes = total_bytes.saturating_add(size);
            total_files += 1;
            let cpath = child_path.to_string_lossy().to_string();
            let ext = extract_ext(&cname);
            record_ext(&mut acc.ext_map, &ext, size);
            push_top_file(&mut acc.top_heap, size, &cname, &cpath, &ext, modified);
            if depth <= KEEP_TREE_DEPTH {
                children.push(StorageNode {
                    name: cname,
                    path: cpath,
                    is_dir: false,
                    bytes: size,
                    file_count: 1,
                    dir_count: 0,
                    modified_unix: modified,
                    children: Vec::new(),
                });
            }
        } else {
            let sub = scan_dir_node(&child_path, depth + 1, acc, cancel);
            total_bytes = total_bytes.saturating_add(sub.bytes);
            total_files = total_files.saturating_add(sub.file_count);
            total_dirs = total_dirs.saturating_add(sub.dir_count + 1);
            if sub.modified_unix > latest_mod {
                latest_mod = sub.modified_unix;
            }
            if depth <= KEEP_TREE_DEPTH {
                children.push(sub);
            }
        }
    });

    if !children.is_empty() {
        children.sort_by_key(|a| std::cmp::Reverse(a.bytes));
        children.truncate(80);
    }

    StorageNode {
        name,
        path: path_str,
        is_dir: true,
        bytes: total_bytes,
        file_count: total_files,
        dir_count: total_dirs,
        modified_unix: latest_mod,
        children,
    }
}

/// High-speed native Win32 directory enumerator using `FindFirstFileExW` (`FindExInfoBasic` +
/// `FIND_FIRST_EX_LARGE_FETCH`). Skips `.`, `..`, and reparse points (symlinks/junctions).
fn for_each_win32_entry(dir: &Path, mut cb: impl FnMut(String, bool, u64, i64)) {
    let mut pattern = dir.to_string_lossy().into_owned();
    if !pattern.ends_with('\\') {
        pattern.push('\\');
    }
    pattern.push('*');
    let w_pat = to_wide_null(&pattern);

    let mut data = WIN32_FIND_DATAW::default();
    let Ok(handle) = (unsafe {
        FindFirstFileExW(
            PCWSTR(w_pat.as_ptr()),
            FindExInfoBasic,
            (&mut data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    }) else {
        return;
    };
    let _guard = FindGuard(handle);

    loop {
        let attrs = data.dwFileAttributes;
        // Skip symlinks / junctions to prevent double-counting & infinite cycles
        if (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
            let name_len = data
                .cFileName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(data.cFileName.len());
            let name = String::from_utf16_lossy(&data.cFileName[..name_len]);
            if name != "." && name != ".." && !name.is_empty() {
                let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0;
                let size = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
                let modified = filetime_to_unix(data.ftLastWriteTime);
                cb(name, is_dir, size, modified);
            }
        }
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break;
        }
    }
}

fn filetime_to_unix(ft: FILETIME) -> i64 {
    let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    const EPOCH_DIFF_SECS: u64 = 11_644_473_600;
    let secs = ticks / 10_000_000;
    secs.saturating_sub(EPOCH_DIFF_SECS) as i64
}

fn extract_ext(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 10 => {
            format!(".{}", ext.to_ascii_lowercase())
        }
        _ => "(tanpa ekstensi)".to_string(),
    }
}

fn record_ext(map: &mut HashMap<String, (u64, u64)>, ext: &str, bytes: u64) {
    if let Some(entry) = map.get_mut(ext) {
        entry.0 = entry.0.saturating_add(bytes);
        entry.1 = entry.1.saturating_add(1);
    } else {
        map.insert(ext.to_string(), (bytes, 1));
    }
}

fn push_top_file(
    heap: &mut BinaryHeap<LargeFileEntry>,
    bytes: u64,
    name: &str,
    path: &str,
    ext: &str,
    modified_unix: i64,
) {
    const TOP_N: usize = 150;
    if bytes < 1_048_576 {
        return;
    }
    if heap.len() < TOP_N {
        heap.push(LargeFileEntry {
            bytes,
            name: name.to_string(),
            path: path.to_string(),
            ext: ext.to_string(),
            modified_unix,
        });
    } else if let Some(min_entry) = heap.peek() {
        if bytes > min_entry.bytes {
            heap.pop();
            heap.push(LargeFileEntry {
                bytes,
                name: name.to_string(),
                path: path.to_string(),
                ext: ext.to_string(),
                modified_unix,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_at_least_one_fixed_drive() {
        let drives = list_fixed_drives();
        assert!(!drives.is_empty());
        assert!(drives.iter().any(|d| d.total_bytes > 0));
    }

    #[test]
    fn scans_temp_dir_and_collects_extensions() {
        let tmp = std::env::temp_dir();
        let res = scan_storage_path(&tmp, None);
        for w in res.root.children.windows(2) {
            assert!(w[0].bytes >= w[1].bytes);
        }
        for w in res.extensions.windows(2) {
            assert!(w[0].bytes >= w[1].bytes);
        }
    }

    #[test]
    fn refuses_deleting_critical_windows_paths() {
        assert!(move_to_recycle_bin(r"C:\").is_err());
        assert!(move_to_recycle_bin(r"C:\Windows").is_err());
        assert!(move_to_recycle_bin(r"C:\Windows\System32").is_err());
        assert!(move_to_recycle_bin(r"\\?\C:\Windows\System32").is_err());
        assert!(move_to_recycle_bin(r"C:\Program Files").is_err());
        assert!(move_to_recycle_bin(r#"C:\bad\"path"#).is_err());
    }
}
