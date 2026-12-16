use std::ffi::c_void;
use std::mem::size_of;

use atunner_core::ports::{BatteryHealth, PowerDrawSource};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;

use crate::win_util::from_wide_slice;

/// `GUID_DEVICE_BATTERY` (`{72631e54-78a4-11d0-bcf7-00aa00b7b32a}`)
const GUID_DEVICE_BATTERY: GUID = GUID::from_values(
    0x7263_1e54,
    0x78a4,
    0x11d0,
    [0xbc, 0xf7, 0x00, 0xaa, 0x00, 0xb7, 0xb3, 0x2a],
);

// Battery IOCTL codes from WinSDK <batclass.h>
const IOCTL_BATTERY_QUERY_TAG: u32 = 0x0029_4040;
const IOCTL_BATTERY_QUERY_INFORMATION: u32 = 0x0029_4044;
const IOCTL_BATTERY_QUERY_STATUS: u32 = 0x0029_404C;

const BATTERY_POWER_ON_LINE: u32 = 0x0000_0001;
const BATTERY_DISCHARGING: u32 = 0x0000_0002;
const BATTERY_CHARGING: u32 = 0x0000_0004;
const BATTERY_UNKNOWN_RATE: i32 = i32::MIN; // 0x80000000

const BATTERY_INFORMATION_LEVEL: i32 = 0;
const BATTERY_DEVICE_NAME_LEVEL: i32 = 4;

#[repr(C)]
#[derive(Default)]
struct BatteryQueryInformation {
    battery_tag: u32,
    information_level: i32,
    at_rate: i32,
}

#[repr(C)]
#[derive(Default)]
struct BatteryInformation {
    capabilities: u32,
    technology: u8,
    reserved: [u8; 3],
    chemistry: [u8; 4],
    designed_capacity: u32,
    full_charged_capacity: u32,
    default_alert1: u32,
    default_alert2: u32,
    critical_bias: u32,
    cycle_count: u32,
}

#[repr(C)]
#[derive(Default)]
struct BatteryWaitStatus {
    battery_tag: u32,
    timeout: u32,
    power_state: u32,
    low_capacity: u32,
    high_capacity: u32,
}

#[repr(C)]
#[derive(Default)]
struct BatteryStatus {
    power_state: u32,
    capacity: u32,
    voltage: u32,
    rate: i32,
}

struct DevInfoGuard(HDEVINFO);
impl Drop for DevInfoGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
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

fn enumerate_battery_device_paths() -> Vec<Vec<u16>> {
    let Ok(hdev) = (unsafe {
        SetupDiGetClassDevsW(
            Some(&GUID_DEVICE_BATTERY),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    }) else {
        return Vec::new();
    };
    let _guard = DevInfoGuard(hdev);

    let mut paths = Vec::new();
    let mut index = 0u32;
    loop {
        let mut iface = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        if unsafe {
            SetupDiEnumDeviceInterfaces(hdev, None, &GUID_DEVICE_BATTERY, index, &mut iface)
        }
        .is_err()
        {
            break;
        }
        index += 1;

        let mut required_size = 0u32;
        let _ = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &iface,
                None,
                0,
                Some(&mut required_size),
                None,
            )
        };
        if required_size == 0 || required_size > 8192 {
            continue;
        }

        let mut buf = vec![0u64; (required_size as usize).div_ceil(size_of::<u64>()).max(1)];
        let detail = buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        unsafe {
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                hdev,
                &iface,
                Some(detail),
                required_size,
                None,
                None,
            )
            .is_ok()
            {
                let offset = std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
                let path_ptr = buf.as_ptr().cast::<u8>().add(offset).cast::<u16>();
                let max_u16 = (required_size as usize).saturating_sub(offset) / 2;
                let slice = std::slice::from_raw_parts(path_ptr, max_u16);
                let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let mut wide = slice[..len].to_vec();
                wide.push(0);
                paths.push(wide);
            }
        }
    }
    paths
}

fn open_battery_handle(wide_path: &[u16]) -> Option<HandleGuard> {
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide_path.as_ptr()),
            (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    Some(HandleGuard(handle))
}

fn query_battery_tag(handle: HANDLE) -> Option<u32> {
    let wait: u32 = 0;
    let mut tag: u32 = 0;
    let mut bytes = 0u32;
    unsafe {
        DeviceIoControl(
            handle,
            IOCTL_BATTERY_QUERY_TAG,
            Some((&wait as *const u32).cast::<c_void>()),
            size_of::<u32>() as u32,
            Some((&mut tag as *mut u32).cast::<c_void>()),
            size_of::<u32>() as u32,
            Some(&mut bytes),
            None,
        )
    }
    .ok()?;
    if tag == 0 {
        None
    } else {
        Some(tag)
    }
}

/// Reads live battery charge/discharge power draw in Watts via native `IOCTL_BATTERY_QUERY_STATUS`
/// (zero WMI `BatteryStatus` wakeups; fixes Bug #4).
pub fn query_battery_power_draw_w() -> Option<(f64, PowerDrawSource)> {
    for path in enumerate_battery_device_paths() {
        let Some(guard) = open_battery_handle(&path) else {
            continue;
        };
        let Some(tag) = query_battery_tag(guard.0) else {
            continue;
        };

        let wait = BatteryWaitStatus {
            battery_tag: tag,
            ..Default::default()
        };
        let mut status = BatteryStatus::default();
        let mut bytes = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                guard.0,
                IOCTL_BATTERY_QUERY_STATUS,
                Some((&wait as *const BatteryWaitStatus).cast::<c_void>()),
                size_of::<BatteryWaitStatus>() as u32,
                Some((&mut status as *mut BatteryStatus).cast::<c_void>()),
                size_of::<BatteryStatus>() as u32,
                Some(&mut bytes),
                None,
            )
        };
        if ok.is_err() || status.rate == BATTERY_UNKNOWN_RATE || status.rate == 0 {
            continue;
        }

        let abs_mw = (status.rate as i64).unsigned_abs();
        if abs_mw == 0 || abs_mw >= 250_000 {
            continue;
        }
        let watts = abs_mw as f64 / 1000.0;
        if (status.power_state & BATTERY_DISCHARGING) != 0 || status.rate < 0 {
            return Some((watts, PowerDrawSource::BatteryLive));
        }
        if (status.power_state & (BATTERY_CHARGING | BATTERY_POWER_ON_LINE)) != 0 || status.rate > 0 {
            return Some((watts, PowerDrawSource::ChargingAc));
        }
    }
    None
}

/// Reads battery health (`DesignedCapacity`, `FullChargedCapacity`, `CycleCount`, `BatteryDeviceName`)
/// directly via SetupAPI + `IOCTL_BATTERY_QUERY_INFORMATION` (eliminates `powercfg /batteryreport`).
pub fn query_battery_health() -> Option<BatteryHealth> {
    for path in enumerate_battery_device_paths() {
        let Some(guard) = open_battery_handle(&path) else {
            continue;
        };
        let Some(tag) = query_battery_tag(guard.0) else {
            continue;
        };

        let req_info = BatteryQueryInformation {
            battery_tag: tag,
            information_level: BATTERY_INFORMATION_LEVEL,
            at_rate: 0,
        };
        let mut info = BatteryInformation::default();
        let mut bytes = 0u32;
        if unsafe {
            DeviceIoControl(
                guard.0,
                IOCTL_BATTERY_QUERY_INFORMATION,
                Some((&req_info as *const BatteryQueryInformation).cast::<c_void>()),
                size_of::<BatteryQueryInformation>() as u32,
                Some((&mut info as *mut BatteryInformation).cast::<c_void>()),
                size_of::<BatteryInformation>() as u32,
                Some(&mut bytes),
                None,
            )
        }
        .is_err()
        {
            continue;
        }

        let req_name = BatteryQueryInformation {
            battery_tag: tag,
            information_level: BATTERY_DEVICE_NAME_LEVEL,
            at_rate: 0,
        };
        let mut name_buf = [0u16; 128];
        let mut name_bytes = 0u32;
        let battery_id = if unsafe {
            DeviceIoControl(
                guard.0,
                IOCTL_BATTERY_QUERY_INFORMATION,
                Some((&req_name as *const BatteryQueryInformation).cast::<c_void>()),
                size_of::<BatteryQueryInformation>() as u32,
                Some(name_buf.as_mut_ptr().cast::<c_void>()),
                (name_buf.len() * 2) as u32,
                Some(&mut name_bytes),
                None,
            )
        }
        .is_ok()
        {
            let s = from_wide_slice(&name_buf).trim().to_string();
            if s.is_empty() {
                "Battery".into()
            } else {
                s
            }
        } else {
            "Battery".into()
        };

        let wear_pct = if info.designed_capacity > 0 && info.full_charged_capacity > 0 {
            let w = (1.0 - f64::from(info.full_charged_capacity) / f64::from(info.designed_capacity))
                * 100.0;
            (w * 10.0).round().max(0.0) / 10.0
        } else {
            0.0
        };

        return Some(BatteryHealth {
            battery_id,
            design_capacity_mwh: info.designed_capacity,
            full_charge_capacity_mwh: info.full_charged_capacity,
            cycle_count: info.cycle_count,
            wear_pct,
        });
    }
    None
}
