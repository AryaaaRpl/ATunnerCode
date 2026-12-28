//! Native Win32 Startup Apps Manager (HKCU & HKLM Run + official Windows StartupApproved\Run).
//! Toggling apps OFF writes the standard Windows 10/11 StartupApproved disabled marker instead
//! of deleting registry entries, staying 100% in sync with Windows Task Manager -> Startup apps.

use atunner_core::error::{AppError, Result};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE,
    REG_BINARY, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};

use crate::win_util::to_wide_null;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupScope {
    CurrentUser,
    LocalMachine,
    LocalMachineWow64,
}

impl StartupScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentUser => "Pengguna",
            Self::LocalMachine | Self::LocalMachineWow64 => "Sistem",
        }
    }

    pub fn requires_admin(self) -> bool {
        !matches!(self, Self::CurrentUser)
    }

    fn hive(self) -> HKEY {
        match self {
            Self::CurrentUser => HKEY_CURRENT_USER,
            Self::LocalMachine | Self::LocalMachineWow64 => HKEY_LOCAL_MACHINE,
        }
    }

    fn run_subkey(self) -> &'static str {
        match self {
            Self::CurrentUser | Self::LocalMachine => {
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run"
            }
            Self::LocalMachineWow64 => {
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"
            }
        }
    }

    fn approved_subkey(self) -> &'static str {
        match self {
            Self::CurrentUser | Self::LocalMachine => {
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
            }
            Self::LocalMachineWow64 => {
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32"
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct StartupAppEntry {
    pub name: String,
    pub command: String,
    pub scope: StartupScope,
    pub enabled: bool,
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

/// Lists all Windows Registry startup applications across HKCU, HKLM, and HKLM WOW6432Node.
pub fn list_startup_apps() -> Vec<StartupAppEntry> {
    let mut out = Vec::new();
    for scope in [
        StartupScope::CurrentUser,
        StartupScope::LocalMachine,
        StartupScope::LocalMachineWow64,
    ] {
        enumerate_scope(scope, &mut out);
    }

    // Sort: enabled first, then alphabetically by name
    out.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    out
}

/// Enables or disables a startup app via Windows' official `StartupApproved\Run` binary flag.
pub fn set_startup_app_enabled(entry: &StartupAppEntry, enable: bool) -> Result<()> {
    let w_subkey = to_wide_null(entry.scope.approved_subkey());
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            entry.scope.hive(),
            PCWSTR(w_subkey.as_ptr()),
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(AppError::platform(
            "RegCreateKeyExW",
            if entry.scope.requires_admin() {
                format!(
                    "Gagal mengubah '{}' (aplikasi sistem memerlukan Run as Administrator).",
                    entry.name
                )
            } else {
                format!("Gagal membuka StartupApproved untuk '{}': {:?}", entry.name, status)
            },
        ));
    }
    let _guard = RegKeyGuard(hkey);

    // Official Windows 10/11 12-byte StartupApproved format:
    // byte 0 = 0x02 (enabled) or 0x03 (disabled), remaining bytes 0 (or timestamp)
    let mut data = [0u8; 12];
    data[0] = if enable { 0x02 } else { 0x03 };

    let w_name = to_wide_null(&entry.name);
    let set_status = unsafe {
        RegSetValueExW(
            hkey,
            PCWSTR(w_name.as_ptr()),
            Some(0),
            REG_BINARY,
            Some(&data),
        )
    };
    if set_status != ERROR_SUCCESS {
        return Err(AppError::platform(
            "RegSetValueExW",
            format!("Gagal menyimpan status startup '{}': {:?}", entry.name, set_status),
        ));
    }
    Ok(())
}

fn enumerate_scope(scope: StartupScope, out: &mut Vec<StartupAppEntry>) {
    let w_subkey = to_wide_null(scope.run_subkey());
    let mut hkey = HKEY::default();
    let open_status = unsafe {
        RegOpenKeyExW(
            scope.hive(),
            PCWSTR(w_subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    };
    if open_status != ERROR_SUCCESS {
        return;
    }
    let _guard = RegKeyGuard(hkey);

    let mut index = 0u32;
    let mut name_buf = [0u16; 260];
    let mut data_buf = [0u8; 2048];

    loop {
        let mut name_len = name_buf.len() as u32;
        let mut data_len = data_buf.len() as u32;
        let mut val_type = 0u32;

        let status = unsafe {
            RegEnumValueW(
                hkey,
                index,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut val_type),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        index += 1;

        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status != ERROR_SUCCESS {
            continue;
        }
        if val_type != REG_SZ.0 && val_type != REG_EXPAND_SZ.0 {
            continue;
        }

        let name = String::from_utf16_lossy(&name_buf[..name_len as usize])
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }

        let u16_count = (data_len as usize) / 2;
        let u16_slice: Vec<u16> = data_buf[..u16_count * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&ch| ch != 0)
            .collect();
        let command = String::from_utf16_lossy(&u16_slice).trim().to_string();
        let enabled = query_startup_approved(scope, &name).unwrap_or(true);

        out.push(StartupAppEntry {
            name,
            command,
            scope,
            enabled,
        });
    }
}

fn query_startup_approved(scope: StartupScope, name: &str) -> Option<bool> {
    let w_subkey = to_wide_null(scope.approved_subkey());
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            scope.hive(),
            PCWSTR(w_subkey.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let _guard = RegKeyGuard(hkey);

    let w_name = to_wide_null(name);
    let mut val_type = REG_VALUE_TYPE::default();
    let mut buf = [0u8; 32];
    let mut len = buf.len() as u32;
    let q_status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(w_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut len),
        )
    };
    if q_status != ERROR_SUCCESS || val_type != REG_BINARY || len == 0 {
        return None;
    }

    // Windows convention: 0x02 or 0x06 (even first byte) = enabled; 0x03 or 0x07 (odd) = disabled
    Some((buf[0] & 1) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_windows_startup_apps_without_panic() {
        let apps = list_startup_apps();
        // Should cleanly enumerate current machine's startup apps (may be empty in minimal CI, never panics)
        for app in &apps {
            assert!(!app.name.is_empty());
        }
    }
}
