use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;

use atunner_core::error::{AppError, Result};
use atunner_core::memory::MemorySnapshot;
use atunner_core::ports::{MemoryBackend, MemoryListCommand, PrivilegeReport};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, GetDriveTypeW, GetLogicalDriveStringsW, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Memory::SetSystemFileCacheSize;
use windows::Win32::System::ProcessStatus::{EmptyWorkingSet, EnumProcesses};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_QUOTA,
};

use crate::win_util::to_wide_null;

const SYSTEM_FILECACHE_INFORMATION_CLASS: i32 = 21;
const SYSTEM_MEMORY_LIST_INFORMATION_CLASS: i32 = 80;
const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION_CLASS: i32 = 130;
const SYSTEM_REGISTRY_RECONCILIATION_INFORMATION_CLASS: i32 = 155;
const DRIVE_FIXED_TYPE: u32 = 3;

/// Class 21: `SYSTEM_FILECACHE_INFORMATION` (natural C alignment, x64 size = 64 bytes).
/// Fixes legacy C# `Pack = 1` (52B) `STATUS_INFO_LENGTH_MISMATCH` bug.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemFileCacheInformation {
    pub current_size: usize,
    pub peak_size: usize,
    pub page_fault_count: u32,
    pub minimum_working_set: usize,
    pub maximum_working_set: usize,
    pub current_size_including_transition_in_pages: usize,
    pub peak_size_including_transition_in_pages: usize,
    pub transition_repurpose_count: u32,
    pub flags: u32,
}

/// Class 130: `MEMORY_COMBINE_INFORMATION_EX` (natural C alignment, x64 size = 24 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MemoryCombineInformationEx {
    pub handle: *mut c_void,
    pub pages_combined: usize,
    pub flags: u32,
}

impl Default for MemoryCombineInformationEx {
    fn default() -> Self {
        Self {
            handle: null_mut(),
            pages_combined: 0,
            flags: 0,
        }
    }
}

/// Class 80: `SYSTEM_MEMORY_LIST_COMMAND` (size = 4 bytes).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemMemoryListCommand {
    EmptyWorkingSets = 2,
    FlushModifiedList = 3,
    PurgeStandbyList = 4,
    PurgeLowPriorityStandbyList = 5,
}

/// `PROCESSOR_POWER_INFORMATION` used by `CallNtPowerInformation` (x64 size = 24 bytes).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessorPowerInformation {
    pub number: u32,
    pub max_mhz: u32,
    pub current_mhz: u32,
    pub mhz_limit: u32,
    pub max_idle_state: u32,
    pub current_idle_state: u32,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtSetSystemInformation(
        system_information_class: i32,
        system_information: *mut c_void,
        system_information_length: u32,
    ) -> i32;
}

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

pub struct WinMemoryBackend;

impl WinMemoryBackend {
    fn enable_single_privilege(name: &str) -> bool {
        let mut token = HANDLE::default();
        if unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            )
        }
        .is_err()
        {
            return false;
        }
        let _guard = HandleGuard(token);

        let wname = to_wide_null(name);
        let mut luid = LUID::default();
        if unsafe { LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(wname.as_ptr()), &mut luid) }
            .is_err()
        {
            return false;
        }

        let mut tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            ..Default::default()
        };
        tp.Privileges[0].Luid = luid;
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;

        if unsafe { AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None) }.is_err() {
            return false;
        }
        unsafe { GetLastError().0 == 0 }
    }

    fn query_process_stem_lower(pid: u32) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let _guard = HandleGuard(handle);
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
            .unwrap_or(&full);
        Some(stem.to_ascii_lowercase())
    }
}

impl MemoryBackend for WinMemoryBackend {
    fn snapshot(&self) -> Result<MemorySnapshot> {
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe { GlobalMemoryStatusEx(&mut status) }
            .map_err(|e| AppError::platform("GlobalMemoryStatusEx", e.to_string()))?;

        Ok(MemorySnapshot {
            total_bytes: status.ullTotalPhys,
            available_bytes: status.ullAvailPhys,
            used_bytes: status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
            load_percent: status.dwMemoryLoad,
            total_page_file_bytes: status.ullTotalPageFile,
            available_page_file_bytes: status.ullAvailPageFile,
        })
    }

    fn enable_privileges(&self) -> PrivilegeReport {
        PrivilegeReport {
            profile_single_process: Self::enable_single_privilege(
                "SeProfileSingleProcessPrivilege",
            ),
            increase_quota: Self::enable_single_privilege("SeIncreaseQuotaPrivilege"),
            debug: Self::enable_single_privilege("SeDebugPrivilege"),
        }
    }

    fn trim_working_sets(&self, excluded_lower: &HashSet<String>) -> Result<usize> {
        let mut pids = vec![0u32; 4096];
        let mut bytes_returned = 0u32;
        unsafe {
            EnumProcesses(
                pids.as_mut_ptr(),
                (pids.len() * size_of::<u32>()) as u32,
                &mut bytes_returned,
            )
        }
        .map_err(|e| AppError::platform("EnumProcesses", e.to_string()))?;

        let count = (bytes_returned as usize) / size_of::<u32>();
        let self_pid = std::process::id();
        let mut trimmed = 0usize;

        for &pid in &pids[..count] {
            if pid == 0 || pid == 4 || pid == self_pid {
                continue;
            }
            if let Some(stem) = Self::query_process_stem_lower(pid) {
                if excluded_lower.contains(&stem)
                    || excluded_lower.contains(&format!("{}.exe", stem))
                {
                    continue;
                }
            }
            if let Ok(handle) =
                unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_SET_QUOTA, false, pid) }
            {
                let _guard = HandleGuard(handle);
                if unsafe { EmptyWorkingSet(handle) }.is_ok() {
                    trimmed += 1;
                }
            }
        }
        Ok(trimmed)
    }

    fn run_memory_list_cmd(&self, cmd: MemoryListCommand) -> Result<()> {
        let mut nt_cmd: SystemMemoryListCommand = match cmd {
            MemoryListCommand::EmptyWorkingSets => SystemMemoryListCommand::EmptyWorkingSets,
            MemoryListCommand::FlushModifiedList => SystemMemoryListCommand::FlushModifiedList,
            MemoryListCommand::PurgeStandbyList => SystemMemoryListCommand::PurgeStandbyList,
            MemoryListCommand::PurgeLowPriorityStandbyList => {
                SystemMemoryListCommand::PurgeLowPriorityStandbyList
            }
        };
        let status = unsafe {
            NtSetSystemInformation(
                SYSTEM_MEMORY_LIST_INFORMATION_CLASS,
                (&mut nt_cmd as *mut SystemMemoryListCommand).cast(),
                size_of::<SystemMemoryListCommand>() as u32,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(AppError::platform(
                "NtSetSystemInformation(MemoryList)",
                format!("NTSTATUS 0x{:08X}", status as u32),
            ))
        }
    }

    fn combine_physical_memory(&self) -> Result<u64> {
        let mut info = MemoryCombineInformationEx::default();
        let status = unsafe {
            NtSetSystemInformation(
                SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION_CLASS,
                (&mut info as *mut MemoryCombineInformationEx).cast(),
                size_of::<MemoryCombineInformationEx>() as u32,
            )
        };
        if status == 0 {
            Ok(info.pages_combined as u64)
        } else {
            Err(AppError::platform(
                "NtSetSystemInformation(CombinePhysicalMemory)",
                format!("NTSTATUS 0x{:08X}", status as u32),
            ))
        }
    }

    fn flush_system_file_cache(&self) -> Result<()> {
        let _ = unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0) };
        let mut info = SystemFileCacheInformation {
            minimum_working_set: usize::MAX,
            maximum_working_set: usize::MAX,
            ..Default::default()
        };
        let status = unsafe {
            NtSetSystemInformation(
                SYSTEM_FILECACHE_INFORMATION_CLASS,
                (&mut info as *mut SystemFileCacheInformation).cast(),
                size_of::<SystemFileCacheInformation>() as u32,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(AppError::platform(
                "NtSetSystemInformation(SystemFileCache)",
                format!("NTSTATUS 0x{:08X}", status as u32),
            ))
        }
    }

    fn flush_fixed_volumes(&self) -> Result<usize> {
        let mut buf = [0u16; 512];
        let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
        if len == 0 || len > buf.len() {
            return Ok(0);
        }

        let mut flushed = 0usize;
        let mut start = 0usize;
        while start < len {
            let end = buf[start..len]
                .iter()
                .position(|&c| c == 0)
                .map(|p| start + p)
                .unwrap_or(len);
            if end == start {
                break;
            }
            let drive = String::from_utf16_lossy(&buf[start..end]);
            let wdrive = to_wide_null(&drive);
            if unsafe { GetDriveTypeW(PCWSTR(wdrive.as_ptr())) } == DRIVE_FIXED_TYPE {
                let vol = format!(r"\\.\{}", drive.trim_end_matches('\\'));
                let wvol = to_wide_null(&vol);
                if let Ok(handle) = unsafe {
                    CreateFileW(
                        PCWSTR(wvol.as_ptr()),
                        FILE_GENERIC_WRITE.0,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAGS_AND_ATTRIBUTES(0),
                        None,
                    )
                } {
                    let _guard = HandleGuard(handle);
                    if unsafe { FlushFileBuffers(handle) }.is_ok() {
                        flushed += 1;
                    }
                }
            }
            start = end + 1;
        }
        Ok(flushed)
    }

    fn reconcile_registry_cache(&self) -> Result<()> {
        let status = unsafe {
            NtSetSystemInformation(SYSTEM_REGISTRY_RECONCILIATION_INFORMATION_CLASS, null_mut(), 0)
        };
        if status == 0 {
            Ok(())
        } else {
            Err(AppError::platform(
                "NtSetSystemInformation(RegistryReconciliation)",
                format!("NTSTATUS 0x{:08X}", status as u32),
            ))
        }
    }
}

#[cfg(all(test, target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn nt_struct_x64_sizes_match_windows_abi() {
        assert_eq!(size_of::<SystemFileCacheInformation>(), 64);
        assert_eq!(size_of::<MemoryCombineInformationEx>(), 24);
        assert_eq!(size_of::<SystemMemoryListCommand>(), 4);
        assert_eq!(size_of::<ProcessorPowerInformation>(), 24);
    }

    #[test]
    fn memory_snapshot_reads_live_ram() {
        let snap = WinMemoryBackend.snapshot().unwrap();
        assert!(snap.total_bytes > 0);
        assert!(snap.load_percent <= 100);
    }
}
