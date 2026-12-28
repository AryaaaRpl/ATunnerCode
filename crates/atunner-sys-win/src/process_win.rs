//! Native Win32 Task Manager backend: live process enumeration, real per-process CPU %
//! & Disk MB/s deltas, Working Set RAM, Efficiency Mode (EcoQoS), End Task, and Run New Task.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::Instant;

use atunner_core::error::{AppError, Result};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::System::ProcessStatus::{
    EmptyWorkingSet, EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetPriorityClass, GetProcessIoCounters, GetProcessTimes, OpenProcess,
    ProcessPowerThrottling, QueryFullProcessImageNameW, SetPriorityClass, SetProcessInformation,
    TerminateProcess, IDLE_PRIORITY_CLASS, IO_COUNTERS, NORMAL_PRIORITY_CLASS,
    PROCESS_NAME_WIN32, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, ShellExecuteW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, DrawIconEx, DI_NORMAL, HICON, SW_SHOWNORMAL,
};

use crate::win_util::to_wide_null;

const PROTECTED_STEMS: &[&str] = &[
    "system",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "services",
    "lsass",
    "lsaiso",
    "winlogon",
    "fontdrvhost",
    "memory compression",
    "dwm",
    "svchost",
    "sihost",
    "ctfmon",
    "audiodg",
    "spoolsv",
    "conhost",
    "wudfhost",
    "dllhost",
    "taskhostw",
    "searchindexer",
    "securityhealthservice",
    "msmpeng",
    "dashost",
];

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub exe_key: String,
    pub exe_path: Option<String>,
    pub cpu_pct: f32,
    pub memory_mb: f64,
    pub disk_mbs: f64,
    pub efficiency_mode: bool,
}

/// Returns true if the process is a protected OS process or ATunnerCode itself.
pub fn is_protected_process(pid: u32, exe_key: &str) -> bool {
    if pid == 0 || pid == 4 || pid == std::process::id() {
        return true;
    }
    let lower = exe_key.to_ascii_lowercase();
    PROTECTED_STEMS.iter().any(|&p| p == lower)
}

#[derive(Debug, Clone)]
pub struct ProcessSnapshot {
    pub processes: Vec<ProcessEntry>,
    pub total_disk_mbs: f64,
}

#[derive(Debug, Clone, Copy)]
struct PrevSample {
    cpu_100ns: u64,
    io_bytes: u64,
}

/// Stateful per-PID sampler computing real CPU % and Disk MB/s deltas between refreshes.
#[derive(Debug)]
pub struct ProcessSampler {
    prev: HashMap<u32, PrevSample>,
    last_time: Option<Instant>,
    logical_cpus: f64,
}

impl Default for ProcessSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessSampler {
    pub fn new() -> Self {
        let logical_cpus = std::thread::available_parallelism()
            .map(|n| n.get() as f64)
            .unwrap_or(4.0)
            .max(1.0);
        Self {
            prev: HashMap::new(),
            last_time: None,
            logical_cpus,
        }
    }

    pub fn sample(&mut self) -> ProcessSnapshot {
        let now = Instant::now();
        let elapsed_secs = self
            .last_time
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);
        let elapsed_100ns = elapsed_secs * 10_000_000.0;

        let mut pids = vec![0u32; 4096];
        let mut bytes_returned = 0u32;
        if unsafe {
            EnumProcesses(
                pids.as_mut_ptr(),
                (pids.len() * size_of::<u32>()) as u32,
                &mut bytes_returned,
            )
        }
        .is_err()
        {
            return ProcessSnapshot {
                processes: Vec::new(),
                total_disk_mbs: 0.0,
            };
        }

        let count = (bytes_returned as usize) / size_of::<u32>();
        let mut next_prev = HashMap::with_capacity(count);
        let mut processes = Vec::with_capacity(count);
        let mut total_disk_mbs = 0.0;

        for &pid in &pids[..count] {
            if pid == 0 {
                continue;
            }
            let Ok(handle) =
                (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
            else {
                continue;
            };
            let _guard = HandleGuard(handle);

            // Process name & full executable path
            let Some((name, exe_path)) = query_process_info(handle, pid) else {
                continue;
            };
            let exe_key = name.to_ascii_lowercase();

            // Memory (Working Set MB)
            let mut mem_counters = PROCESS_MEMORY_COUNTERS {
                cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                ..Default::default()
            };
            let memory_mb = if unsafe {
                GetProcessMemoryInfo(
                    handle,
                    &mut mem_counters,
                    size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                )
            }
            .is_ok()
            {
                mem_counters.WorkingSetSize as f64 / 1_048_576.0
            } else {
                0.0
            };

            // CPU times
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let cpu_100ns = if unsafe {
                GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
            }
            .is_ok()
            {
                ft_u64(kernel).saturating_add(ft_u64(user))
            } else {
                0
            };

            // Disk I/O bytes
            let mut io = IO_COUNTERS::default();
            let io_bytes = if unsafe { GetProcessIoCounters(handle, &mut io) }.is_ok() {
                io.ReadTransferCount.saturating_add(io.WriteTransferCount)
            } else {
                0
            };

            // Efficiency Mode check
            let prio = unsafe { GetPriorityClass(handle) };
            let efficiency_mode = prio == IDLE_PRIORITY_CLASS.0;

            let (cpu_pct, disk_mbs) = if elapsed_secs >= 0.1 {
                if let Some(old) = self.prev.get(&pid) {
                    let d_cpu = cpu_100ns.saturating_sub(old.cpu_100ns) as f64;
                    let cpu = ((d_cpu / (elapsed_100ns * self.logical_cpus)) * 100.0)
                        .clamp(0.0, 100.0) as f32;
                    let d_io = io_bytes.saturating_sub(old.io_bytes) as f64;
                    let disk = (d_io / (elapsed_secs * 1_048_576.0)).max(0.0);
                    (cpu, disk)
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };

            total_disk_mbs += disk_mbs;
            next_prev.insert(
                pid,
                PrevSample {
                    cpu_100ns,
                    io_bytes,
                },
            );
            processes.push(ProcessEntry {
                pid,
                name,
                exe_key,
                exe_path,
                cpu_pct,
                memory_mb,
                disk_mbs,
                efficiency_mode,
            });
        }

        self.prev = next_prev;
        self.last_time = Some(now);

        ProcessSnapshot {
            processes,
            total_disk_mbs,
        }
    }
}

/// Trims ATunnerCode's own Working Set (called when minimizing to System Tray to stay featherweight).
pub fn trim_self_working_set() {
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Terminates the given PIDs via native `TerminateProcess`, refusing critical OS & self PIDs.
pub fn terminate_pids(pids: &[u32]) -> Result<usize> {
    let self_pid = std::process::id();
    let mut terminated = 0usize;
    let mut last_err: Option<String> = None;

    for &pid in pids {
        if pid == 0 || pid == 4 || pid == self_pid {
            return Err(AppError::Validation(
                "Proses sistem inti / ATunnerCode tidak dapat dihentikan.".into(),
            ));
        }
        if let Ok(q_handle) =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        {
            let _q_guard = HandleGuard(q_handle);
            if let Some((name, _)) = query_process_info(q_handle, pid) {
                let lower = name.to_ascii_lowercase();
                if PROTECTED_STEMS.iter().any(|&p| p == lower) {
                    return Err(AppError::Validation(format!(
                        "Proses sistem kritis '{name}' dilindungi dan tidak boleh dihentikan."
                    )));
                }
            }
        }

        match unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            Ok(handle) => {
                let _guard = HandleGuard(handle);
                if unsafe { TerminateProcess(handle, 1) }.is_ok() {
                    terminated += 1;
                } else {
                    last_err = Some(format!("Gagal menghentikan PID {pid}"));
                }
            }
            Err(e) => {
                last_err = Some(format!("Akses ditolak PID {pid} ({e})"));
            }
        }
    }

    if terminated == 0 {
        return Err(AppError::platform(
            "TerminateProcess",
            last_err.unwrap_or_else(|| "Tidak ada proses yang berhasil dihentikan (butuh Admin).".into()),
        ));
    }
    Ok(terminated)
}

/// Toggles Windows 11 Efficiency Mode (EcoQoS `ProcessPowerThrottling` + `IDLE_PRIORITY_CLASS`).
pub fn set_efficiency_mode_pids(pids: &[u32], enable: bool) -> Result<usize> {
    let self_pid = std::process::id();
    let mut updated = 0usize;
    let mut last_err: Option<String> = None;

    for &pid in pids {
        if pid == 0 || pid == 4 || pid == self_pid {
            continue;
        }
        if let Ok(q_handle) =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        {
            let _q_guard = HandleGuard(q_handle);
            if let Some((name, _)) = query_process_info(q_handle, pid) {
                let lower = name.to_ascii_lowercase();
                if lower == "explorer" || PROTECTED_STEMS.iter().any(|&p| p == lower) {
                    last_err = Some(format!(
                        "Proses sistem kritis '{name}' dilindungi dari Efficiency Mode."
                    ));
                    continue;
                }
            }
        }
        match unsafe { OpenProcess(PROCESS_SET_INFORMATION, false, pid) } {
            Ok(handle) => {
                let _guard = HandleGuard(handle);
                let prio = if enable {
                    IDLE_PRIORITY_CLASS
                } else {
                    NORMAL_PRIORITY_CLASS
                };
                let ok_prio = unsafe { SetPriorityClass(handle, prio) }.is_ok();

                let mut throttling = PROCESS_POWER_THROTTLING_STATE {
                    Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    StateMask: if enable {
                        PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                    } else {
                        0
                    },
                };
                let ok_eco = unsafe {
                    SetProcessInformation(
                        handle,
                        ProcessPowerThrottling,
                        (&mut throttling as *mut PROCESS_POWER_THROTTLING_STATE).cast::<c_void>(),
                        size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                    )
                }
                .is_ok();

                if ok_prio || ok_eco {
                    updated += 1;
                } else {
                    last_err = Some(format!("Gagal mengubah Efficiency Mode PID {pid}"));
                }
            }
            Err(e) => {
                last_err = Some(format!("Akses ditolak PID {pid} ({e})"));
            }
        }
    }

    if updated == 0 {
        return Err(AppError::platform(
            "SetEfficiencyMode",
            last_err.unwrap_or_else(|| "Gagal menerapkan Efficiency Mode (coba Run as Admin).".into()),
        ));
    }
    Ok(updated)
}

/// Launches a command or executable via native `ShellExecuteW` (Task Manager "Run new task").
pub fn run_new_task(raw_cmd: &str) -> Result<()> {
    let trimmed = raw_cmd.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Masukkan nama aplikasi atau perintah.".into()));
    }

    let (file, params) = split_command(trimmed);
    let w_open = to_wide_null("open");
    let w_file = to_wide_null(&file);
    let w_params = params.as_deref().map(to_wide_null);

    let res = unsafe {
        ShellExecuteW(
            Some(HWND::default()),
            PCWSTR(w_open.as_ptr()),
            PCWSTR(w_file.as_ptr()),
            w_params
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(AppError::platform(
            "ShellExecuteW",
            format!("Tidak dapat menjalankan '{file}'."),
        ));
    }
    Ok(())
}

fn split_command(input: &str) -> (String, Option<String>) {
    if let Some(rest) = input.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            let file = rest[..end].to_string();
            let tail = rest[end + 1..].trim();
            return (file, (!tail.is_empty()).then(|| tail.to_string()));
        }
    }
    match input.split_once(char::is_whitespace) {
        Some((f, a)) => {
            let tail = a.trim();
            (f.to_string(), (!tail.is_empty()).then(|| tail.to_string()))
        }
        None => (input.to_string(), None),
    }
}

/// Opens Windows File Explorer directly inside the given folder path.
pub fn open_folder(folder_path: &str) -> Result<()> {
    let trimmed = folder_path.trim();
    if trimmed.is_empty()
        || trimmed.contains('"')
        || trimmed.chars().any(char::is_control)
        || !std::path::Path::new(trimmed).is_dir()
    {
        return Err(AppError::Validation(
            "Folder aplikasi tidak ditemukan di penyimpanan.".into(),
        ));
    }
    let w_open = to_wide_null("open");
    let w_folder = to_wide_null(trimmed);
    let res = unsafe {
        ShellExecuteW(
            Some(HWND::default()),
            PCWSTR(w_open.as_ptr()),
            PCWSTR(w_folder.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(AppError::platform(
            "ShellExecuteW",
            "Gagal membuka folder di File Explorer.",
        ));
    }
    Ok(())
}

/// Opens Windows File Explorer and highlights the target executable (`Go to file`).
pub fn open_file_location(exe_path: &str) -> Result<()> {
    let trimmed = exe_path.trim();
    if trimmed.is_empty()
        || trimmed.contains('"')
        || trimmed.chars().any(char::is_control)
        || !std::path::Path::new(trimmed).exists()
    {
        return Err(AppError::Validation(
            "Lokasi file executable tidak tersedia.".into(),
        ));
    }
    let w_open = to_wide_null("open");
    let w_explorer = to_wide_null("explorer.exe");
    let w_params = to_wide_null(&format!("/select,\"{trimmed}\""));
    let res = unsafe {
        ShellExecuteW(
            Some(HWND::default()),
            PCWSTR(w_open.as_ptr()),
            PCWSTR(w_explorer.as_ptr()),
            PCWSTR(w_params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(AppError::platform(
            "ShellExecuteW",
            "Gagal membuka lokasi file di File Explorer.",
        ));
    }
    Ok(())
}

/// Extracts a 16x16 RGBA8 icon for an executable path via `SHGetFileInfoW`.
/// Returns `None` if the file has no extractable icon.
pub fn extract_exe_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    if exe_path.is_empty() || !std::path::Path::new(exe_path).exists() {
        return None;
    }
    let wide = to_wide_null(exe_path);
    let mut shfi = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut shfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        )
    };
    if ok == 0 || shfi.hIcon.is_invalid() {
        return None;
    }
    let hicon = shfi.hIcon;
    let pixels = hicon_to_rgba(hicon, 16, 16);
    unsafe {
        let _ = DestroyIcon(hicon);
    }
    pixels
}

fn hicon_to_rgba(hicon: HICON, width: i32, height: i32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc);
            return None;
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(hdc);
            return None;
        }

        let byte_len = (width * height * 4) as usize;
        std::ptr::write_bytes(bits.cast::<u8>(), 0, byte_len);

        let old = SelectObject(hdc, HGDIOBJ(hbmp.0));
        let drawn = DrawIconEx(hdc, 0, 0, hicon, width, height, 0, None, DI_NORMAL).is_ok();
        let mut buf = if drawn {
            std::slice::from_raw_parts(bits.cast::<u8>(), byte_len).to_vec()
        } else {
            Vec::new()
        };

        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteDC(hdc);

        if buf.is_empty() {
            return None;
        }

        // Convert BGRA -> RGBA and handle legacy 24-bit icons where alpha stays 0.
        let mut any_alpha = false;
        let mut any_color = false;
        for px in buf.as_chunks_mut::<4>().0 {
            px.swap(0, 2); // B <-> R
            if px[3] > 0 {
                any_alpha = true;
            }
            if px[0] > 0 || px[1] > 0 || px[2] > 0 {
                any_color = true;
            }
        }
        if !any_color && !any_alpha {
            return None;
        }
        if !any_alpha {
            for px in buf.as_chunks_mut::<4>().0 {
                if px[0] > 0 || px[1] > 0 || px[2] > 0 {
                    px[3] = 255;
                }
            }
        }

        Some((width as u32, height as u32, buf))
    }
}

fn query_process_info(handle: HANDLE, pid: u32) -> Option<(String, Option<String>)> {
    if pid == 4 {
        return Some(("System".into(), None));
    }
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
    }
    .ok()?;
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    let stem = std::path::Path::new(&full)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&full)
        .trim();
    if stem.is_empty() {
        None
    } else {
        Some((stem.to_string(), Some(full)))
    }
}

fn ft_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_enumerates_live_windows_processes() {
        let mut sampler = ProcessSampler::new();
        let snap = sampler.sample();
        assert!(!snap.processes.is_empty());
        assert!(snap.processes.iter().any(|p| p.pid == std::process::id()));
    }

    #[test]
    fn refuses_terminating_self_or_system_pid() {
        assert!(terminate_pids(&[0]).is_err());
        assert!(terminate_pids(&[4]).is_err());
        assert!(terminate_pids(&[std::process::id()]).is_err());
    }

    #[test]
    fn rejects_invalid_path_quotes_in_explorer_helpers() {
        assert!(open_file_location(r#"C:\Windows\notepad.exe" /c calc"#).is_err());
        assert!(open_folder(r#"C:\Windows""#).is_err());
    }
}
