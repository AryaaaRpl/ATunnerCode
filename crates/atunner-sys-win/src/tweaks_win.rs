use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atunner_core::error::{AppError, Result};
use atunner_core::ports::{RegHive, ServiceStartMode, ServiceState, TweaksBackend};
use windows::core::PCWSTR;
use windows::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ControlService, OpenSCManagerW, OpenServiceW,
    QueryServiceConfigW, QueryServiceStatus, StartServiceW, ENUM_SERVICE_TYPE,
    QUERY_SERVICE_CONFIGW, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_AUTO_START,
    SERVICE_CHANGE_CONFIG, SERVICE_CONTROL_STOP, SERVICE_DEMAND_START, SERVICE_DISABLED,
    SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED,
};

use crate::com_mta::ComMtaWorker;
use crate::win_util::{
    reg_delete_value, reg_enum_subkeys, reg_read_dword, reg_read_string, reg_write_dword,
    to_wide_null,
};

const TCP_INTERFACES_BASE: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";

struct ScHandleGuard(SC_HANDLE);
impl Drop for ScHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }
}

pub struct WinTweaksBackend {
    com: Arc<ComMtaWorker>,
}

impl WinTweaksBackend {
    pub fn new(com: Arc<ComMtaWorker>) -> Self {
        Self { com }
    }

    pub fn restart_service_if_running(name: &str) -> bool {
        let Ok(scm) = (unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) })
        else {
            return false;
        };
        let _scm_guard = ScHandleGuard(scm);

        let wname = to_wide_null(name);
        let Ok(svc) = (unsafe {
            OpenServiceW(
                scm,
                PCWSTR(wname.as_ptr()),
                SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START,
            )
        }) else {
            return false;
        };
        let _svc_guard = ScHandleGuard(svc);

        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(svc, &mut status) }.is_err()
            || status.dwCurrentState != SERVICE_RUNNING
        {
            return false;
        }

        let _ = unsafe { ControlService(svc, SERVICE_CONTROL_STOP, &mut status) };
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            if unsafe { QueryServiceStatus(svc, &mut status) }.is_ok()
                && status.dwCurrentState == SERVICE_STOPPED
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }

        if unsafe { StartServiceW(svc, None) }.is_err() {
            return false;
        }
        let start_deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < start_deadline {
            if unsafe { QueryServiceStatus(svc, &mut status) }.is_ok()
                && status.dwCurrentState == SERVICE_RUNNING
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
        false
    }
}

impl TweaksBackend for WinTweaksBackend {
    fn get_service_state(&self, name: &str) -> Result<ServiceState> {
        let scm = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
            .map_err(|e| AppError::platform("OpenSCManagerW", e.to_string()))?;
        let _scm_guard = ScHandleGuard(scm);

        let wname = to_wide_null(name);
        let Ok(svc) = (unsafe {
            OpenServiceW(
                scm,
                PCWSTR(wname.as_ptr()),
                SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG,
            )
        }) else {
            return Ok(ServiceState {
                exists: false,
                running: false,
                start_mode: None,
                display_status: "Unavailable".into(),
            });
        };
        let _svc_guard = ScHandleGuard(svc);

        let mut status = SERVICE_STATUS::default();
        let running = unsafe { QueryServiceStatus(svc, &mut status) }.is_ok()
            && status.dwCurrentState == SERVICE_RUNNING;

        let display_status = if status.dwCurrentState == SERVICE_RUNNING {
            "Running"
        } else if status.dwCurrentState == SERVICE_STOPPED {
            "Stopped"
        } else {
            "Pending"
        }
        .to_string();

        let mut needed = 0u32;
        let _ = unsafe { QueryServiceConfigW(svc, None, 0, &mut needed) };
        let start_mode = if needed > 0 && needed < 65_536 {
            let mut buf = vec![0u64; (needed as usize).div_ceil(std::mem::size_of::<u64>()).max(1)];
            let buf_bytes = (buf.len() * std::mem::size_of::<u64>()) as u32;
            let cfg_ptr = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            if unsafe { QueryServiceConfigW(svc, Some(cfg_ptr), buf_bytes, &mut needed) }.is_ok()
            {
                let start_type = unsafe { (*cfg_ptr).dwStartType };
                if start_type == SERVICE_DISABLED {
                    Some(ServiceStartMode::Disabled)
                } else if start_type == SERVICE_DEMAND_START {
                    Some(ServiceStartMode::Manual)
                } else {
                    Some(ServiceStartMode::Auto)
                }
            } else {
                None
            }
        } else {
            None
        };

        Ok(ServiceState {
            exists: true,
            running,
            start_mode,
            display_status,
        })
    }

    fn set_service_startup(
        &self,
        name: &str,
        mode: ServiceStartMode,
        desired_running: bool,
    ) -> Result<()> {
        let scm = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) }
            .map_err(|e| AppError::platform("OpenSCManagerW", e.to_string()))?;
        let _scm_guard = ScHandleGuard(scm);

        let wname = to_wide_null(name);
        let svc = unsafe {
            OpenServiceW(
                scm,
                PCWSTR(wname.as_ptr()),
                SERVICE_CHANGE_CONFIG | SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START,
            )
        }
        .map_err(|e| AppError::platform(format!("OpenServiceW({})", name), e.to_string()))?;
        let _svc_guard = ScHandleGuard(svc);

        let start_type = match mode {
            ServiceStartMode::Auto => SERVICE_AUTO_START,
            ServiceStartMode::Manual => SERVICE_DEMAND_START,
            ServiceStartMode::Disabled => SERVICE_DISABLED,
        };

        unsafe {
            ChangeServiceConfigW(
                svc,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                start_type,
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                PCWSTR::null(),
                PCWSTR::null(),
                None,
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
                PCWSTR::null(),
            )
        }
        .map_err(|e| AppError::platform(format!("ChangeServiceConfigW({})", name), e.to_string()))?;

        let mut status = SERVICE_STATUS::default();
        if unsafe { QueryServiceStatus(svc, &mut status) }.is_ok() {
            if !desired_running && status.dwCurrentState == SERVICE_RUNNING {
                let _ = unsafe { ControlService(svc, SERVICE_CONTROL_STOP, &mut status) };
            } else if desired_running && status.dwCurrentState == SERVICE_STOPPED {
                let _ = unsafe { StartServiceW(svc, None) };
            }
        }
        Ok(())
    }

    fn read_reg_dword(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<u32>> {
        reg_read_dword(hive, path, name)
    }

    fn write_reg_dword(&self, hive: RegHive, path: &str, name: &str, val: u32) -> Result<()> {
        reg_write_dword(hive, path, name, val)
    }

    fn delete_reg_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
        reg_delete_value(hive, path, name)
    }

    fn list_active_tcp_interfaces(&self) -> Result<Vec<String>> {
        fn has_active_ip(val: Option<String>) -> bool {
            val.is_some_and(|raw| {
                raw.split(|c: char| c == ',' || c.is_whitespace() || c == '\0')
                    .map(str::trim)
                    .any(|ip| !ip.is_empty() && ip != "0.0.0.0" && ip != "::")
            })
        }

        let subkeys = reg_enum_subkeys(RegHive::LocalMachine, TCP_INTERFACES_BASE)?;
        let mut active = Vec::new();
        for sub in subkeys {
            let full = format!(r"{}\{}", TCP_INTERFACES_BASE, sub);
            let has_dhcp = has_active_ip(
                reg_read_string(RegHive::LocalMachine, &full, "DhcpIPAddress")
                    .ok()
                    .flatten(),
            );
            let has_static = has_active_ip(
                reg_read_string(RegHive::LocalMachine, &full, "IPAddress")
                    .ok()
                    .flatten(),
            );
            if has_dhcp || has_static {
                active.push(sub);
            }
        }
        Ok(active)
    }

    fn read_tcp_autotuning(&self) -> Result<Option<u32>> {
        self.com.read_tcp_autotuning()
    }

    fn write_tcp_autotuning(&self, level: u32) -> Result<()> {
        self.com.write_tcp_autotuning(level)
    }

    fn is_autostart_enabled(&self, task_name: &str) -> Result<bool> {
        self.com.is_autostart_enabled(task_name)
    }

    fn set_autostart(&self, task_name: &str, exe_path: &Path, enable: bool) -> Result<()> {
        self.com.set_autostart(task_name, exe_path, enable)
    }
}
