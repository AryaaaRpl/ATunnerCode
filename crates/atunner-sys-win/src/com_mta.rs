use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::thread;

use atunner_core::error::{AppError, Result};
use windows::core::{BSTR, Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoInitializeSecurity, CoSetProxyBlanket, CoUninitialize,
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, ITaskService, TaskScheduler, TASK_ACTION_EXEC,
    TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST,
    TASK_TRIGGER_LOGON,
};
use windows::Win32::System::Variant::{
    VariantClear, VARIANT, VT_BSTR, VT_I1, VT_I2, VT_I4, VT_I8, VT_INT, VT_R4, VT_R8, VT_UI1,
    VT_UI2, VT_UI4, VT_UI8, VT_UINT,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_FLAG_UPDATE_ONLY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE,
};

const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;

#[derive(Debug, Clone, Default)]
pub struct WmiCpuInfo {
    pub physical_cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub max_clock_mhz: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct WmiStorageSmart {
    pub supported: bool,
    pub temp_c: u32,
    pub wear_pct: u32,
    pub power_on_hours: u32,
}

enum ComCommand {
    QueryThermal(mpsc::Sender<Result<Option<f64>>>),
    QueryCpuInfo(mpsc::Sender<Result<WmiCpuInfo>>),
    QueryGpuNames(mpsc::Sender<Result<Vec<String>>>),
    QueryRamSpeedMhz(mpsc::Sender<Result<u32>>),
    QueryStorageSmart(mpsc::Sender<Result<WmiStorageSmart>>),
    QueryLenovoBiosBattery(mpsc::Sender<Result<Option<String>>>),
    ReadTcpAutoTuning(mpsc::Sender<Result<Option<u32>>>),
    WriteTcpAutoTuning {
        level: u32,
        reply: mpsc::Sender<Result<()>>,
    },
    IsAutoStartEnabled {
        task_name: String,
        reply: mpsc::Sender<Result<bool>>,
    },
    SetAutoStart {
        task_name: String,
        exe_path: PathBuf,
        enable: bool,
        reply: mpsc::Sender<Result<()>>,
    },
}

/// Dedicated MTA COM worker thread (`COINIT_MULTITHREADED`) owning persistent `IWbemServices`
/// connections (4 namespaces) and lazy `ITaskService`. Never runs on the Iced UI thread.
pub struct ComMtaWorker {
    tx: mpsc::SyncSender<ComCommand>,
}

impl ComMtaWorker {
    pub fn spawn() -> Arc<Self> {
        let (tx, rx) = mpsc::sync_channel::<ComCommand>(64);
        let _ = thread::Builder::new()
            .name("atunner-com-mta".into())
            .spawn(move || mta_thread_main(rx));
        Arc::new(Self { tx })
    }

    fn call<T>(&self, make_cmd: impl FnOnce(mpsc::Sender<Result<T>>) -> ComCommand) -> Result<T> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(make_cmd(reply_tx))
            .map_err(|_| AppError::platform("ComMtaWorker", "COM worker thread disconnected"))?;
        reply_rx
            .recv()
            .map_err(|_| AppError::platform("ComMtaWorker", "COM worker reply dropped"))?
    }

    pub fn query_thermal(&self) -> Result<Option<f64>> {
        self.call(ComCommand::QueryThermal)
    }

    pub fn query_cpu_info(&self) -> Result<WmiCpuInfo> {
        self.call(ComCommand::QueryCpuInfo)
    }

    pub fn query_gpu_names(&self) -> Result<Vec<String>> {
        self.call(ComCommand::QueryGpuNames)
    }

    pub fn query_ram_speed_mhz(&self) -> Result<u32> {
        self.call(ComCommand::QueryRamSpeedMhz)
    }

    pub fn query_storage_smart(&self) -> Result<WmiStorageSmart> {
        self.call(ComCommand::QueryStorageSmart)
    }

    pub fn query_lenovo_bios_battery(&self) -> Result<Option<String>> {
        self.call(ComCommand::QueryLenovoBiosBattery)
    }

    pub fn read_tcp_autotuning(&self) -> Result<Option<u32>> {
        self.call(ComCommand::ReadTcpAutoTuning)
    }

    pub fn write_tcp_autotuning(&self, level: u32) -> Result<()> {
        self.call(|reply| ComCommand::WriteTcpAutoTuning { level, reply })
    }

    pub fn is_autostart_enabled(&self, task_name: &str) -> Result<bool> {
        self.call(|reply| ComCommand::IsAutoStartEnabled {
            task_name: task_name.to_string(),
            reply,
        })
    }

    pub fn set_autostart(&self, task_name: &str, exe_path: &std::path::Path, enable: bool) -> Result<()> {
        self.call(|reply| ComCommand::SetAutoStart {
            task_name: task_name.to_string(),
            exe_path: exe_path.to_path_buf(),
            enable,
            reply,
        })
    }
}

struct MtaState {
    locator: Option<IWbemLocator>,
    namespaces: HashMap<&'static str, IWbemServices>,
    task_service: Option<ITaskService>,
}

impl MtaState {
    fn new() -> Self {
        Self {
            locator: None,
            namespaces: HashMap::new(),
            task_service: None,
        }
    }

    fn connect_wmi(&mut self, ns: &'static str) -> Result<IWbemServices> {
        if let Some(svc) = self.namespaces.get(ns) {
            return Ok(svc.clone());
        }
        let locator = match &self.locator {
            Some(l) => l.clone(),
            None => {
                let l: IWbemLocator =
                    unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }
                        .map_err(|e| AppError::platform("CoCreateInstance(WbemLocator)", e.to_string()))?;
                self.locator = Some(l.clone());
                l
            }
        };

        let svc = unsafe {
            locator.ConnectServer(
                &BSTR::from(ns),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )
        }
        .map_err(|e| AppError::platform(format!("WMI ConnectServer({})", ns), e.to_string()))?;

        let _ = unsafe {
            CoSetProxyBlanket(
                &svc,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        };

        self.namespaces.insert(ns, svc.clone());
        Ok(svc)
    }

    fn exec_wql(&mut self, ns: &'static str, wql: &str) -> Result<Vec<IWbemClassObject>> {
        match self.exec_wql_once(ns, wql) {
            Ok(rows) => Ok(rows),
            Err(first_err) => {
                // Evict cached namespace connection on transport/disconnect error and retry once
                self.namespaces.remove(ns);
                self.exec_wql_once(ns, wql).or(Err(first_err))
            }
        }
    }

    fn exec_wql_once(&mut self, ns: &'static str, wql: &str) -> Result<Vec<IWbemClassObject>> {
        let svc = self.connect_wmi(ns)?;
        let enumerator = unsafe {
            svc.ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from(wql),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
        }
        .map_err(|e| AppError::platform(format!("WMI ExecQuery({})", ns), e.to_string()))?;

        let mut results = Vec::new();
        loop {
            let mut objects: [Option<IWbemClassObject>; 1] = [None];
            let mut returned = 0u32;
            let hr = unsafe { enumerator.Next(WBEM_INFINITE, &mut objects, &mut returned) };
            if hr.is_err() || returned == 0 {
                break;
            }
            if let Some(obj) = objects[0].take() {
                results.push(obj);
            }
        }
        Ok(results)
    }

    fn connect_task_service(&mut self) -> Result<ITaskService> {
        if let Some(ts) = &self.task_service {
            return Ok(ts.clone());
        }
        let ts: ITaskService =
            unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| AppError::platform("CoCreateInstance(TaskScheduler)", e.to_string()))?;
        let empty = VARIANT::default();
        unsafe { ts.Connect(&empty, &empty, &empty, &empty) }
            .map_err(|e| AppError::platform("ITaskService::Connect", e.to_string()))?;
        self.task_service = Some(ts.clone());
        Ok(ts)
    }

    fn query_thermal(&mut self) -> Result<Option<f64>> {
        let mut max_temp: Option<f64> = None;

        // Layer 1: root\WMI MSAcpi_ThermalZoneTemperature
        if let Ok(rows) = self.exec_wql(
            r"root\WMI",
            "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
        ) {
            for obj in rows {
                if let Some(dk) = get_wmi_f64(&obj, "CurrentTemperature") {
                    let c = (dk / 10.0) - 273.15;
                    if c > 15.0 && c < 115.0 && max_temp.is_none_or(|m| c > m) {
                        max_temp = Some(c);
                    }
                }
            }
        }

        // Layer 2: root\CIMV2 Win32_PerfFormattedData_Counters_ThermalZoneInformation
        if max_temp.is_none() {
            if let Ok(rows) = self.exec_wql(
                r"root\CIMV2",
                "SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation",
            ) {
                for obj in rows {
                    if let Some(k) = get_wmi_f64(&obj, "Temperature") {
                        let c = if k > 2000.0 {
                            (k / 10.0) - 273.15
                        } else {
                            k - 273.15
                        };
                        if c > 15.0 && c < 115.0 && max_temp.is_none_or(|m| c > m) {
                            max_temp = Some(c);
                        }
                    }
                }
            }
        }

        Ok(max_temp)
    }

    fn query_cpu_info(&mut self) -> Result<WmiCpuInfo> {
        let mut info = WmiCpuInfo::default();
        if let Ok(rows) = self.exec_wql(
            r"root\CIMV2",
            "SELECT NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed FROM Win32_Processor",
        ) {
            if let Some(obj) = rows.first() {
                info.physical_cores = get_wmi_u32(obj, "NumberOfCores");
                info.logical_processors = get_wmi_u32(obj, "NumberOfLogicalProcessors");
                info.max_clock_mhz = get_wmi_u32(obj, "MaxClockSpeed");
            }
        }
        Ok(info)
    }

    fn query_gpu_names(&mut self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        if let Ok(rows) = self.exec_wql(r"root\CIMV2", "SELECT Name FROM Win32_VideoController") {
            for obj in rows {
                if let Some(n) = get_wmi_string(&obj, "Name") {
                    let trimmed = n.trim();
                    if !trimmed.is_empty() {
                        names.push(trimmed.to_string());
                    }
                }
            }
        }
        Ok(names)
    }

    fn query_ram_speed_mhz(&mut self) -> Result<u32> {
        if let Ok(rows) = self.exec_wql(
            r"root\CIMV2",
            "SELECT ConfiguredClockSpeed, Speed FROM Win32_PhysicalMemory",
        ) {
            for obj in rows {
                if let Some(spd) = get_wmi_u32(&obj, "ConfiguredClockSpeed")
                    .filter(|&v| v > 0)
                    .or_else(|| get_wmi_u32(&obj, "Speed").filter(|&v| v > 0))
                {
                    return Ok(spd);
                }
            }
        }
        Ok(0)
    }

    fn query_storage_smart(&mut self) -> Result<WmiStorageSmart> {
        let mut smart = WmiStorageSmart::default();
        if let Ok(rows) = self.exec_wql(
            r"root\Microsoft\Windows\Storage",
            "SELECT Temperature, Wear, PowerOnHours FROM MSFT_StorageReliabilityCounter",
        ) {
            for obj in rows {
                let temp = get_wmi_u32(&obj, "Temperature").unwrap_or(0);
                let wear = get_wmi_u32(&obj, "Wear");
                let poh = get_wmi_u32(&obj, "PowerOnHours").unwrap_or(0);
                if temp > 0 || wear.is_some() || poh > 0 {
                    smart.supported = true;
                    smart.temp_c = temp;
                    smart.wear_pct = wear.unwrap_or(0);
                    smart.power_on_hours = poh;
                    break;
                }
            }
        }
        Ok(smart)
    }

    fn query_lenovo_bios_battery(&mut self) -> Result<Option<String>> {
        if let Ok(rows) = self.exec_wql(
            r"root\WMI",
            "SELECT CurrentSetting FROM Lenovo_BiosSetting",
        ) {
            for obj in rows {
                if let Some(val) = get_wmi_string(&obj, "CurrentSetting") {
                    let lower = val.to_ascii_lowercase();
                    if lower.contains("battery") || lower.contains("conservation") {
                        return Ok(Some(val));
                    }
                }
            }
        }
        Ok(None)
    }

    fn read_tcp_autotuning(&mut self) -> Result<Option<u32>> {
        let rows = match self.exec_wql(
            r"root\StandardCimv2",
            "SELECT AutoTuningLevelLocal FROM MSFT_NetTCPSetting WHERE SettingName='Internet'",
        ) {
            Ok(r) => r,
            Err(_) => return Ok(None),
        };
        Ok(rows
            .first()
            .and_then(|obj| get_wmi_u32(obj, "AutoTuningLevelLocal")))
    }

    fn write_tcp_autotuning(&mut self, level: u32) -> Result<()> {
        let svc = self.connect_wmi(r"root\StandardCimv2")?;
        let rows = self.exec_wql(
            r"root\StandardCimv2",
            "SELECT * FROM MSFT_NetTCPSetting WHERE SettingName='Internet'",
        )?;
        let Some(obj) = rows.into_iter().next() else {
            return Err(AppError::platform(
                "MSFT_NetTCPSetting",
                "Internet TCP setting instance not found",
            ));
        };
        let prop_name = crate::win_util::to_wide_null("AutoTuningLevelLocal");
        let val = VARIANT::from(level.min(255) as u8);
        unsafe { obj.Put(PCWSTR(prop_name.as_ptr()), 0, &val, 0) }
            .map_err(|e| AppError::platform("MSFT_NetTCPSetting::Put", e.to_string()))?;
        unsafe {
            svc.PutInstance(
                &obj,
                WBEM_GENERIC_FLAG_TYPE(WBEM_FLAG_UPDATE_ONLY.0),
                None,
                None,
            )
        }
            .map_err(|e| AppError::platform("IWbemServices::PutInstance", e.to_string()))?;
        Ok(())
    }

    fn is_autostart_enabled(&mut self, task_name: &str) -> Result<bool> {
        let ts = self.connect_task_service()?;
        let folder = unsafe { ts.GetFolder(&BSTR::from(r"\")) }
            .map_err(|e| AppError::platform("ITaskService::GetFolder", e.to_string()))?;
        let exists = unsafe { folder.GetTask(&BSTR::from(task_name)) }.is_ok();
        Ok(exists)
    }

    fn set_autostart(
        &mut self,
        task_name: &str,
        exe_path: &std::path::Path,
        enable: bool,
    ) -> Result<()> {
        let ts = self.connect_task_service()?;
        let folder = unsafe { ts.GetFolder(&BSTR::from(r"\")) }
            .map_err(|e| AppError::platform("ITaskService::GetFolder", e.to_string()))?;

        if !enable {
            match unsafe { folder.DeleteTask(&BSTR::from(task_name), 0) } {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let code = e.code().0 as u32;
                    if code == 0x8007_0002 || code == 2 {
                        return Ok(());
                    }
                    return Err(AppError::platform("ITaskFolder::DeleteTask", e.to_string()));
                }
            }
        }

        let def = unsafe { ts.NewTask(0) }
            .map_err(|e| AppError::platform("ITaskService::NewTask", e.to_string()))?;

        let principal = unsafe { def.Principal() }
            .map_err(|e| AppError::platform("ITaskDefinition::Principal", e.to_string()))?;
        unsafe { principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST) }
            .map_err(|e| AppError::platform("IPrincipal::SetRunLevel", e.to_string()))?;

        let triggers = unsafe { def.Triggers() }
            .map_err(|e| AppError::platform("ITaskDefinition::Triggers", e.to_string()))?;
        let trigger = unsafe { triggers.Create(TASK_TRIGGER_LOGON) }
            .map_err(|e| AppError::platform("ITriggerCollection::Create", e.to_string()))?;
        if let Ok(logon) = trigger.cast::<ILogonTrigger>() {
            let _ = unsafe { logon.SetId(&BSTR::from("ATunnerCodeLogonTrigger")) };
        }

        let actions = unsafe { def.Actions() }
            .map_err(|e| AppError::platform("ITaskDefinition::Actions", e.to_string()))?;
        let action = unsafe { actions.Create(TASK_ACTION_EXEC) }
            .map_err(|e| AppError::platform("IActionCollection::Create", e.to_string()))?;
        let exec: IExecAction = action
            .cast()
            .map_err(|e| AppError::platform("IAction::cast<IExecAction>", e.to_string()))?;
        unsafe { exec.SetPath(&BSTR::from(exe_path.to_string_lossy().as_ref())) }
            .map_err(|e| AppError::platform("IExecAction::SetPath", e.to_string()))?;
        if let Some(dir) = exe_path.parent() {
            let _ = unsafe { exec.SetWorkingDirectory(&BSTR::from(dir.to_string_lossy().as_ref())) };
        }

        let empty = VARIANT::default();
        unsafe {
            folder.RegisterTaskDefinition(
                &BSTR::from(task_name),
                &def,
                TASK_CREATE_OR_UPDATE.0,
                &empty,
                &empty,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &empty,
            )
        }
        .map_err(|e| AppError::platform("ITaskFolder::RegisterTaskDefinition", e.to_string()))?;

        Ok(())
    }
}

struct VariantGuard(VARIANT);
impl Drop for VariantGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = VariantClear(&mut self.0);
        }
    }
}

fn get_wmi_variant(obj: &IWbemClassObject, prop: &str) -> Option<VariantGuard> {
    let wprop = crate::win_util::to_wide_null(prop);
    let mut val = VARIANT::default();
    unsafe { obj.Get(PCWSTR(wprop.as_ptr()), 0, &mut val, None, None) }.ok()?;
    Some(VariantGuard(val))
}

fn variant_to_string(val: &VARIANT) -> Option<String> {
    unsafe {
        let inner = &val.Anonymous.Anonymous;
        if inner.vt == VT_BSTR {
            let bstr: &BSTR = &inner.Anonymous.bstrVal;
            let s = String::from_utf16_lossy(bstr);
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        } else {
            None
        }
    }
}

fn get_wmi_string(obj: &IWbemClassObject, prop: &str) -> Option<String> {
    let guard = get_wmi_variant(obj, prop)?;
    variant_to_string(&guard.0)
}

fn get_wmi_u32(obj: &IWbemClassObject, prop: &str) -> Option<u32> {
    let guard = get_wmi_variant(obj, prop)?;
    unsafe {
        let inner = &guard.0.Anonymous.Anonymous;
        match inner.vt {
            VT_UI1 => Some(u32::from(inner.Anonymous.bVal)),
            VT_UI2 => Some(u32::from(inner.Anonymous.uiVal)),
            VT_UI4 => Some(inner.Anonymous.ulVal),
            VT_UI8 => u32::try_from(inner.Anonymous.ullVal).ok(),
            VT_UINT => Some(inner.Anonymous.uintVal),
            VT_I1 => u32::try_from(inner.Anonymous.cVal).ok(),
            VT_I2 => u32::try_from(inner.Anonymous.iVal).ok(),
            VT_I4 => u32::try_from(inner.Anonymous.lVal).ok(),
            VT_I8 => u32::try_from(inner.Anonymous.llVal).ok(),
            VT_INT => u32::try_from(inner.Anonymous.intVal).ok(),
            VT_BSTR => variant_to_string(&guard.0)
                .and_then(|s| s.trim().parse::<u32>().ok()),
            _ => None,
        }
    }
}

fn get_wmi_f64(obj: &IWbemClassObject, prop: &str) -> Option<f64> {
    let guard = get_wmi_variant(obj, prop)?;
    unsafe {
        let inner = &guard.0.Anonymous.Anonymous;
        match inner.vt {
            VT_R4 => Some(f64::from(inner.Anonymous.fltVal)),
            VT_R8 => Some(inner.Anonymous.dblVal),
            VT_UI1 => Some(f64::from(inner.Anonymous.bVal)),
            VT_UI2 => Some(f64::from(inner.Anonymous.uiVal)),
            VT_UI4 => Some(f64::from(inner.Anonymous.ulVal)),
            VT_UI8 => Some(inner.Anonymous.ullVal as f64),
            VT_UINT => Some(f64::from(inner.Anonymous.uintVal)),
            VT_I1 => Some(f64::from(inner.Anonymous.cVal)),
            VT_I2 => Some(f64::from(inner.Anonymous.iVal)),
            VT_I4 => Some(f64::from(inner.Anonymous.lVal)),
            VT_I8 => Some(inner.Anonymous.llVal as f64),
            VT_INT => Some(f64::from(inner.Anonymous.intVal)),
            VT_BSTR => variant_to_string(&guard.0)
                .and_then(|s| s.trim().parse::<f64>().ok()),
            _ => None,
        }
    }
}

fn mta_thread_main(rx: mpsc::Receiver<ComCommand>) {
    let co_init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if co_init.is_ok() {
        let _ = unsafe {
            CoInitializeSecurity(
                None,
                -1,
                None,
                None,
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
                None,
            )
        };
    }

    let mut state = MtaState::new();
    while let Ok(cmd) = rx.recv() {
        match cmd {
            ComCommand::QueryThermal(reply) => {
                let _ = reply.send(state.query_thermal());
            }
            ComCommand::QueryCpuInfo(reply) => {
                let _ = reply.send(state.query_cpu_info());
            }
            ComCommand::QueryGpuNames(reply) => {
                let _ = reply.send(state.query_gpu_names());
            }
            ComCommand::QueryRamSpeedMhz(reply) => {
                let _ = reply.send(state.query_ram_speed_mhz());
            }
            ComCommand::QueryStorageSmart(reply) => {
                let _ = reply.send(state.query_storage_smart());
            }
            ComCommand::QueryLenovoBiosBattery(reply) => {
                let _ = reply.send(state.query_lenovo_bios_battery());
            }
            ComCommand::ReadTcpAutoTuning(reply) => {
                let _ = reply.send(state.read_tcp_autotuning());
            }
            ComCommand::WriteTcpAutoTuning { level, reply } => {
                let _ = reply.send(state.write_tcp_autotuning(level));
            }
            ComCommand::IsAutoStartEnabled { task_name, reply } => {
                let _ = reply.send(state.is_autostart_enabled(&task_name));
            }
            ComCommand::SetAutoStart {
                task_name,
                exe_path,
                enable,
                reply,
            } => {
                let _ = reply.send(state.set_autostart(&task_name, &exe_path, enable));
            }
        }
    }

    drop(state);
    if co_init.is_ok() {
        unsafe { CoUninitialize() };
    }
}
