use std::mem::size_of;

use atunner_core::error::{AppError, Result};
use atunner_core::ports::NotificationEnv;
use atunner_core::security::validate_allowlisted_https_url;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowThreadProcessId,
    SW_SHOWNORMAL,
};

use crate::win_util::to_wide_null;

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

pub struct WinNotificationEnv;

impl NotificationEnv for WinNotificationEnv {
    fn is_user_in_fullscreen(&self) -> bool {
        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            if state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE
            {
                return true;
            }
        }

        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return false;
        }
        let shell = unsafe { GetShellWindow() };
        let desktop = unsafe { GetDesktopWindow() };
        if hwnd == shell || hwnd == desktop {
            return false;
        }

        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 || pid == std::process::id() {
            return false;
        }

        // Ignore explorer.exe shell desktop/taskbar windows
        if let Ok(handle) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
            let _guard = HandleGuard(handle);
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            if unsafe {
                QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
            }
            .is_ok()
            {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                let is_explorer = std::path::Path::new(&full)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("explorer"));
                if is_explorer {
                    return false;
                }
            }
        }

        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return false;
        }
        let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        if hmon.0.is_null() {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
            return false;
        }

        let win_w = rect.right - rect.left;
        let win_h = rect.bottom - rect.top;
        let mon_w = mi.rcMonitor.right - mi.rcMonitor.left;
        let mon_h = mi.rcMonitor.bottom - mi.rcMonitor.top;
        win_w >= mon_w && win_h >= mon_h && mon_w > 0 && mon_h > 0
    }

    fn open_allowlisted_url(&self, raw_url: &str) -> Result<()> {
        let validated = validate_allowlisted_https_url(raw_url)?;
        let wverb = to_wide_null("open");
        let wurl = to_wide_null(validated.as_str());
        let hinst = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(wverb.as_ptr()),
                PCWSTR(wurl.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (hinst.0 as isize) <= 32 {
            return Err(AppError::platform(
                "ShellExecuteW",
                format!("Failed to open URL (code {})", hinst.0 as isize),
            ));
        }
        Ok(())
    }
}
