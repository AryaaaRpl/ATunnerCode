//! Native Win32 helpers for Mode Lancar Harian / Legacy Rescue:
//! - User-scoped HKCU visual effect & transparency snapshot/apply/restore (zero Admin required).
//! - Read-only HDD vs SSD detection (`IOCTL_STORAGE_QUERY_PROPERTY` / `StorageDeviceSeekPenaltyProperty`).

use std::ffi::c_void;
use std::mem::size_of;

use atunner_core::error::{AppError, Result};
use atunner_core::legacy_mode::{LegacyModePlan, LegacyVisualSnapshot};
use atunner_core::ports::RegHive;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::IO::DeviceIoControl;

use crate::win_util::{reg_delete_value, reg_read_dword, reg_read_string, reg_write_dword, to_wide_null};

const REG_VISUAL_EFFECTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects";
const REG_THEMES_PERSONALIZE: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const REG_CONTROL_DESKTOP: &str = r"Control Panel\Desktop";

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct RegKeyGuard(HKEY);
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

fn reg_write_hkcu_string(subkey: &str, name: &str, val: &str) -> Result<()> {
    let wpath = to_wide_null(subkey);
    let wname = to_wide_null(name);
    let wval = to_wide_null(val);
    let mut hkey = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wpath.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    }
    .ok()
    .map_err(|e| AppError::platform("RegCreateKeyExW", format!("{subkey}: {e}")))?;
    let _guard = RegKeyGuard(hkey);

    let bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(wval.as_ptr().cast::<u8>(), wval.len() * 2) };
    unsafe { RegSetValueExW(hkey, PCWSTR(wname.as_ptr()), Some(0), REG_SZ, Some(bytes)) }
        .ok()
        .map_err(|e| AppError::platform("RegSetValueExW", format!("{subkey}\\{name}: {e}")))?;
    Ok(())
}

/// Captures the user's current HKCU visual effect & transparency values before modifying them.
pub fn read_visual_snapshot() -> LegacyVisualSnapshot {
    LegacyVisualSnapshot {
        visual_fx_setting: reg_read_dword(
            RegHive::CurrentUser,
            REG_VISUAL_EFFECTS,
            "VisualFXSetting",
        )
        .ok()
        .flatten(),
        enable_transparency: reg_read_dword(
            RegHive::CurrentUser,
            REG_THEMES_PERSONALIZE,
            "EnableTransparency",
        )
        .ok()
        .flatten(),
        font_smoothing: reg_read_string(
            RegHive::CurrentUser,
            REG_CONTROL_DESKTOP,
            "FontSmoothing",
        )
        .ok()
        .flatten(),
    }
}

/// Applies safe, user-scoped (non-Admin) visual simplifications for smoother rendering on old GPUs.
pub fn apply_legacy_visuals(plan: &LegacyModePlan) -> Result<Vec<String>> {
    let mut log = Vec::new();
    if plan.lightweight_visual_fx {
        // 2 = Adjust for best performance (keeps text crisp when paired with FontSmoothing = "2").
        reg_write_dword(RegHive::CurrentUser, REG_VISUAL_EFFECTS, "VisualFXSetting", 2)?;
        log.push("Efek visual Windows disetel ke mode ringan (VisualFXSetting = 2).".into());
    }
    if plan.preserve_font_smoothing {
        reg_write_hkcu_string(REG_CONTROL_DESKTOP, "FontSmoothing", "2")?;
        log.push("Font Smoothing tetap aktif agar teks tetap tajam.".into());
    }
    if plan.disable_transparency {
        reg_write_dword(
            RegHive::CurrentUser,
            REG_THEMES_PERSONALIZE,
            "EnableTransparency",
            0,
        )?;
        log.push("Transparansi Windows dimatikan (EnableTransparency = 0).".into());
    }
    Ok(log)
}

/// Restores HKCU visual effect & transparency settings back to the captured snapshot.
pub fn restore_legacy_visuals(snap: &LegacyVisualSnapshot) -> Result<Vec<String>> {
    let mut log = Vec::new();
    match snap.visual_fx_setting {
        Some(v) => {
            reg_write_dword(RegHive::CurrentUser, REG_VISUAL_EFFECTS, "VisualFXSetting", v)?;
            log.push(format!("VisualFXSetting dikembalikan ke {v}."));
        }
        None => {
            let _ = reg_delete_value(RegHive::CurrentUser, REG_VISUAL_EFFECTS, "VisualFXSetting");
            log.push("VisualFXSetting dikembalikan ke default Windows.".into());
        }
    }
    match snap.enable_transparency {
        Some(v) => {
            reg_write_dword(
                RegHive::CurrentUser,
                REG_THEMES_PERSONALIZE,
                "EnableTransparency",
                v,
            )?;
            log.push(format!("EnableTransparency dikembalikan ke {v}."));
        }
        None => {
            let _ = reg_delete_value(
                RegHive::CurrentUser,
                REG_THEMES_PERSONALIZE,
                "EnableTransparency",
            );
            log.push("EnableTransparency dikembalikan ke default Windows.".into());
        }
    }
    if let Some(ref fs) = snap.font_smoothing {
        reg_write_hkcu_string(REG_CONTROL_DESKTOP, "FontSmoothing", fs)?;
        log.push(format!("FontSmoothing dikembalikan ke '{fs}'."));
    }
    Ok(log)
}

/// Read-only probe for whether `\\.\PhysicalDrive0` incurs seek penalty (HDD vs SSD).
/// Uses desired access `0` so it works cleanly without Administrator privileges on most systems.
/// Returns `None` if unavailable (e.g. restricted VM or non-standard controller).
pub fn detect_system_drive_is_hdd() -> Option<bool> {
    let path = to_wide_null(r"\\.\PhysicalDrive0");
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        )
    }
    .ok()?;
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let _guard = HandleGuard(handle);

    let mut query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut returned = 0u32;

    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&mut query as *mut STORAGE_PROPERTY_QUERY).cast::<c_void>()),
            size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast::<c_void>()),
            size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
    };
    if ok.is_ok() && returned >= size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32 {
        Some(desc.IncursSeekPenalty != 0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_visual_snapshot_without_panic() {
        let _snap = read_visual_snapshot();
    }

    #[test]
    fn probes_hdd_vs_ssd_without_panic() {
        let _is_hdd = detect_system_drive_is_hdd();
    }
}
