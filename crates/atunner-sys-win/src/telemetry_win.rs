use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Arc, Mutex};

use atunner_core::error::{AppError, Result};
use atunner_core::ports::{
    PowerDrawSource, ProcessorPowerInfo, SystemPowerStatus, SystemTimes, TelemetryBackend,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::Win32::System::Power::{
    CallNtPowerInformation, GetSystemPowerStatus, ProcessorInformation, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::battery_ioctl::query_battery_power_draw_w;
use crate::com_mta::ComMtaWorker;
use crate::memory_win::ProcessorPowerInformation;
use crate::win_util::to_wide_null;

const PDH_PERF_COUNTER: &str = r"\Processor Information(_Total)\% Processor Performance";

struct PdhState {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    initialized: bool,
    primed: bool,
}

unsafe impl Send for PdhState {}

impl Drop for PdhState {
    fn drop(&mut self) {
        if !self.query.0.is_null() {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
            self.query = PDH_HQUERY::default();
        }
    }
}

pub struct WinTelemetryBackend {
    com: Arc<ComMtaWorker>,
    pdh: Mutex<PdhState>,
}

impl WinTelemetryBackend {
    pub fn new(com: Arc<ComMtaWorker>) -> Self {
        Self {
            com,
            pdh: Mutex::new(PdhState {
                query: PDH_HQUERY::default(),
                counter: PDH_HCOUNTER::default(),
                initialized: false,
                primed: false,
            }),
        }
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

impl TelemetryBackend for WinTelemetryBackend {
    fn system_power_status(&self) -> Result<SystemPowerStatus> {
        let mut sps = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut sps) }
            .map_err(|e| AppError::platform("GetSystemPowerStatus", e.to_string()))?;
        let has_battery = (sps.BatteryFlag & 128) == 0 && sps.BatteryLifePercent <= 100;
        Ok(SystemPowerStatus {
            is_on_ac: sps.ACLineStatus == 1,
            battery_percent: if has_battery {
                sps.BatteryLifePercent
            } else {
                0
            },
            has_battery,
        })
    }

    fn system_times(&self) -> Result<SystemTimes> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
            .map_err(|e| AppError::platform("GetSystemTimes", e.to_string()))?;
        Ok(SystemTimes {
            idle: filetime_to_u64(idle),
            kernel: filetime_to_u64(kernel),
            user: filetime_to_u64(user),
        })
    }

    fn processor_power_info(&self) -> Result<ProcessorPowerInfo> {
        let mut sys_info = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut sys_info) };
        let count = (sys_info.dwNumberOfProcessors as usize).max(1);
        let mut infos = vec![ProcessorPowerInformation::default(); count];
        let buf_len = (count * size_of::<ProcessorPowerInformation>()) as u32;

        let status = unsafe {
            CallNtPowerInformation(
                ProcessorInformation,
                None,
                0,
                Some(infos.as_mut_ptr().cast::<c_void>()),
                buf_len,
            )
        };
        if status.0 != 0 {
            return Err(AppError::platform(
                "CallNtPowerInformation",
                format!("NTSTATUS 0x{:08X}", status.0 as u32),
            ));
        }

        let mut sum_cur = 0.0;
        let mut sum_max = 0.0;
        let mut sum_lim = 0.0;
        for item in &infos {
            sum_cur += f64::from(item.current_mhz);
            sum_max += f64::from(item.max_mhz);
            sum_lim += f64::from(item.mhz_limit);
        }
        let denom = count as f64;
        Ok(ProcessorPowerInfo {
            current_mhz: sum_cur / denom,
            max_mhz: sum_max / denom,
            limit_mhz: sum_lim / denom,
        })
    }

    fn pdh_processor_perf_pct(&self) -> Result<Option<f64>> {
        let mut pdh = self
            .pdh
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if !pdh.initialized {
            pdh.initialized = true;
            let mut query = PDH_HQUERY::default();
            if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
                return Ok(None);
            }
            let wpath = to_wide_null(PDH_PERF_COUNTER);
            let mut counter = PDH_HCOUNTER::default();
            if unsafe { PdhAddEnglishCounterW(query, PCWSTR(wpath.as_ptr()), 0, &mut counter) } != 0
            {
                unsafe {
                    let _ = PdhCloseQuery(query);
                }
                return Ok(None);
            }
            pdh.query = query;
            pdh.counter = counter;
            let _ = unsafe { PdhCollectQueryData(pdh.query) };
            pdh.primed = true;
            return Ok(None);
        }

        if pdh.query.0.is_null() || pdh.counter.0.is_null() || !pdh.primed {
            return Ok(None);
        }

        if unsafe { PdhCollectQueryData(pdh.query) } != 0 {
            return Ok(None);
        }

        let mut val = PDH_FMT_COUNTERVALUE::default();
        if unsafe {
            PdhGetFormattedCounterValue(pdh.counter, PDH_FMT_DOUBLE, None, &mut val)
        } != 0
        {
            return Ok(None);
        }

        let pct = unsafe { val.Anonymous.doubleValue };
        if pct.is_finite() {
            Ok(Some(pct))
        } else {
            Ok(None)
        }
    }

    fn battery_power_draw_w(&self) -> Result<Option<(f64, PowerDrawSource)>> {
        Ok(query_battery_power_draw_w())
    }

    fn thermal_celsius(&self) -> Result<Option<f64>> {
        self.com.query_thermal()
    }
}
