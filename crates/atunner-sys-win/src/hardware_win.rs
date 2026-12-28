use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use atunner_core::error::Result;
use atunner_core::hardware::{classify_chip, sanitize_oem_name, HardwareProfile};
use atunner_core::ports::{
    BatteryHealth, HardwareBackend, MemoryBackend, OsHygiene, RegHive, StorageHealth,
};
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::EventLog::{
    EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EVT_HANDLE,
};
use windows::Win32::System::SystemInformation::GetTickCount64;

use crate::battery_ioctl::query_battery_health;
use crate::com_mta::ComMtaWorker;
use crate::memory_win::WinMemoryBackend;
use crate::win_util::{reg_key_exists, reg_read_string, to_wide_null};

const EVENT_QUERY_THROTTLE_7D: &str = "*[System[Provider[@Name='Microsoft-Windows-Kernel-Processor-Power'] and (EventID=37) and TimeCreated[timediff(@SystemTime) <= 604800000]]]";

struct EvtGuard(EVT_HANDLE);
impl Drop for EvtGuard {
    fn drop(&mut self) {
        if self.0 .0 != 0 {
            unsafe {
                let _ = EvtClose(self.0);
            }
        }
    }
}

pub struct WinHardwareBackend {
    com: Arc<ComMtaWorker>,
}

impl WinHardwareBackend {
    pub fn new(com: Arc<ComMtaWorker>) -> Self {
        Self { com }
    }

    fn temp_dirs() -> Vec<PathBuf> {
        let user_temp = std::env::temp_dir();
        let win_dir = std::env::var("SystemRoot")
            .or_else(|_| std::env::var("WINDIR"))
            .unwrap_or_else(|_| r"C:\Windows".into());
        let win_temp = PathBuf::from(win_dir).join("Temp");
        let mut dirs = vec![user_temp.clone()];
        if !win_temp
            .to_string_lossy()
            .eq_ignore_ascii_case(&user_temp.to_string_lossy())
        {
            dirs.push(win_temp);
        }
        dirs
    }

    fn dir_recursive_bytes(dir: &Path, depth: usize, visited: &mut usize) -> u64 {
        const MAX_DEPTH: usize = 8;
        const MAX_ENTRIES: usize = 25_000;
        if depth > MAX_DEPTH || *visited >= MAX_ENTRIES {
            return 0;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return 0;
        };
        let mut sum = 0u64;
        for entry in entries.flatten() {
            if *visited >= MAX_ENTRIES {
                break;
            }
            *visited += 1;
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                sum = sum.saturating_add(meta.len());
            } else if meta.is_dir() {
                sum = sum.saturating_add(Self::dir_recursive_bytes(&path, depth + 1, visited));
            }
        }
        sum
    }

    fn clean_dir_recursive(dir: &Path, depth: usize, remove_self: bool) -> u64 {
        const MAX_DEPTH: usize = 8;
        if depth > MAX_DEPTH {
            return 0;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return 0;
        };
        let mut freed = 0u64;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                let len = meta.len();
                if fs::remove_file(&path).is_ok() {
                    freed = freed.saturating_add(len);
                }
            } else if meta.is_dir() {
                freed = freed.saturating_add(Self::clean_dir_recursive(&path, depth + 1, true));
            }
        }
        if remove_self {
            let _ = fs::remove_dir(dir);
        }
        freed
    }
}

impl HardwareBackend for WinHardwareBackend {
    fn detect_hardware(&self) -> Result<HardwareProfile> {
        let logical = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4);
        let ram_gb = WinMemoryBackend
            .snapshot()
            .map(|s| (s.total_gb() * 10.0).round() / 10.0)
            .unwrap_or(8.0);

        let manufacturer = sanitize_oem_name(
            &reg_read_string(
                RegHive::LocalMachine,
                r"HARDWARE\DESCRIPTION\System\BIOS",
                "SystemManufacturer",
            )
            .ok()
            .flatten()
            .unwrap_or_default(),
            "Custom",
        );

        let model = sanitize_oem_name(
            &reg_read_string(
                RegHive::LocalMachine,
                r"HARDWARE\DESCRIPTION\System\BIOS",
                "SystemProductName",
            )
            .ok()
            .flatten()
            .unwrap_or_default(),
            "Windows PC",
        );

        let bios_version = reg_read_string(
            RegHive::LocalMachine,
            r"HARDWARE\DESCRIPTION\System\BIOS",
            "BIOSVersion",
        )
        .ok()
        .flatten()
        .unwrap_or_default();

        let cpu_name = reg_read_string(
            RegHive::LocalMachine,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".into());

        let os_product = reg_read_string(
            RegHive::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "ProductName",
        )
        .ok()
        .flatten()
        .unwrap_or_else(|| "Windows".into());
        let os_build = reg_read_string(
            RegHive::LocalMachine,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuild",
        )
        .ok()
        .flatten()
        .unwrap_or_default();
        let build_num = os_build.trim().parse::<u32>().unwrap_or(0);
        let os_product = if build_num >= 22_000 {
            os_product.replacen("Windows 10", "Windows 11", 1)
        } else {
            os_product
        };
        let os_version = if os_build.is_empty() {
            os_product
        } else {
            format!("{} (Build {})", os_product, os_build)
        };

        let wmi_cpu = self.com.query_cpu_info().unwrap_or_default();
        let gpus = self.com.query_gpu_names().unwrap_or_default();
        let ram_speed_mhz = self.com.query_ram_speed_mhz().unwrap_or(0);

        let mut profile = HardwareProfile {
            manufacturer,
            model,
            bios_version,
            cpu_name,
            physical_cores: wmi_cpu.physical_cores.unwrap_or_else(|| (logical / 2).max(2)),
            logical_processors: wmi_cpu.logical_processors.unwrap_or(logical),
            max_clock_mhz: wmi_cpu.max_clock_mhz.unwrap_or(2100),
            gpu_summary: if gpus.is_empty() {
                "Integrated Graphics".into()
            } else {
                gpus.join(" + ")
            },
            total_ram_gb: ram_gb,
            ram_speed_mhz,
            os_version,
            ..Default::default()
        };

        classify_chip(&mut profile);
        Ok(profile)
    }

    fn read_battery_health(&self) -> Result<Option<BatteryHealth>> {
        Ok(query_battery_health())
    }

    fn read_storage_health(&self) -> Result<StorageHealth> {
        let mut out = StorageHealth::default();
        let sys_drive = std::env::var("SystemDrive")
            .map(|d| format!("{}\\", d.trim_end_matches('\\')))
            .unwrap_or_else(|_| r"C:\".into());
        let wdrive = to_wide_null(&sys_drive);

        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        if unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(wdrive.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
        }
        .is_ok()
            && total_bytes > 0
        {
            out.system_drive_total_gb = total_bytes as f64 / 1_073_741_824.0;
            out.system_drive_free_gb = free_avail as f64 / 1_073_741_824.0;
            out.system_drive_free_pct = (free_avail as f64 / total_bytes as f64) * 100.0;
        }

        if let Ok(smart) = self.com.query_storage_smart() {
            out.smart_supported = smart.supported;
            out.temp_c = smart.temp_c;
            out.wear_pct = smart.wear_pct;
            out.power_on_hours = smart.power_on_hours;
        }

        Ok(out)
    }

    fn count_throttle_events_7d(&self) -> Result<u32> {
        let wchannel = to_wide_null("System");
        let wquery = to_wide_null(EVENT_QUERY_THROTTLE_7D);
        let Ok(query_handle) = (unsafe {
            EvtQuery(
                None,
                PCWSTR(wchannel.as_ptr()),
                PCWSTR(wquery.as_ptr()),
                EvtQueryChannelPath.0,
            )
        }) else {
            return Ok(0);
        };
        let _guard = EvtGuard(query_handle);

        let mut total = 0u32;
        let mut batch = [0isize; 32];
        while total < 500 {
            let mut returned = 0u32;
            let res = unsafe { EvtNext(query_handle, &mut batch, 1000, 0, &mut returned) };
            for &raw_handle in &batch[..returned as usize] {
                if raw_handle != 0 {
                    unsafe {
                        let _ = EvtClose(EVT_HANDLE(raw_handle));
                    }
                }
            }
            total = total.saturating_add(returned);
            if res.is_err() || returned == 0 {
                break;
            }
        }
        Ok(total.min(500))
    }

    fn read_os_hygiene(&self) -> Result<OsHygiene> {
        let uptime_ms = unsafe { GetTickCount64() };
        let uptime_days = uptime_ms as f64 / 86_400_000.0;

        let mut visited = 0usize;
        let temp_bytes: u64 = Self::temp_dirs()
            .iter()
            .map(|d| Self::dir_recursive_bytes(d, 0, &mut visited))
            .sum();

        let reboot_required = reg_key_exists(
            RegHive::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired",
        );

        Ok(OsHygiene {
            uptime_days,
            temp_junk_mb: temp_bytes as f64 / 1_048_576.0,
            reboot_required,
        })
    }

    fn clean_temp_folders(&self) -> Result<f64> {
        let mut freed = 0u64;
        for dir in Self::temp_dirs() {
            freed = freed.saturating_add(Self::clean_dir_recursive(&dir, 0, false));
        }
        Ok(freed as f64 / 1_048_576.0)
    }
}
