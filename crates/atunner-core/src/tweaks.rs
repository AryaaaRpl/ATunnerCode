use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::config::atomic_write_json;
use crate::error::{AppError, Result};
use crate::ports::{PowerBackend, RegHive, ServiceStartMode, TweaksBackend};
use crate::power::ALL_MANAGED_POWER_SETTINGS;

pub const AUTOSTART_TASK_NAME: &str = "ATunnerCode_AutoStart";

const REG_DATA_COLLECTION: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
const REG_POWER_THROTTLING: &str = r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling";
const REG_GAME_BAR: &str = r"Software\Microsoft\GameBar";
const REG_TCP_INTERFACES_BASE: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TweaksSelection {
    pub disable_telemetry: bool,
    pub disable_sysmain: bool,
    pub disable_power_throttling: bool,
    pub optimize_network_tcp: bool,
    pub enable_game_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerValueSnapshot {
    pub subgroup: String,
    pub setting: String,
    pub ac: u32,
    pub dc: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpstSnapshotEntry {
    pub subkey: String,
    pub feature_test_control: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpInterfaceSnapshot {
    pub guid: String,
    pub tcp_ack_frequency: Option<u32>,
    pub tcp_no_delay: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegistrySnapshot {
    pub allow_telemetry: Option<u32>,
    pub power_throttling_off: Option<u32>,
    pub allow_auto_game_mode: Option<u32>,
    pub auto_game_mode_enabled: Option<u32>,
    pub intel_dpst: Vec<DpstSnapshotEntry>,
    pub tcp_interfaces: Vec<TcpInterfaceSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub version: u32,
    pub captured_utc: String,
    pub active_scheme_guid: String,
    pub power_values: Vec<PowerValueSnapshot>,
    pub services: HashMap<String, String>,
    pub registry: RegistrySnapshot,
    pub tcp_autotuning_level: Option<u32>,
}

pub struct TweaksService {
    tweaks_backend: Arc<dyn TweaksBackend>,
    power_backend: Arc<dyn PowerBackend>,
    snapshot_path: PathBuf,
    exe_path: PathBuf,
}

impl TweaksService {
    pub fn new(
        tweaks_backend: Arc<dyn TweaksBackend>,
        power_backend: Arc<dyn PowerBackend>,
        snapshot_path: PathBuf,
        exe_path: PathBuf,
    ) -> Self {
        Self {
            tweaks_backend,
            power_backend,
            snapshot_path,
            exe_path,
        }
    }

    /// Captures the initial Windows System Snapshot once before the first system mutation (Bug #7 fix).
    pub fn ensure_initial_snapshot(&self) -> Result<()> {
        if self.snapshot_path.exists() {
            return Ok(());
        }

        let active = self.power_backend.get_active_scheme()?;
        let mut power_values = Vec::new();
        for &(sub, setting) in ALL_MANAGED_POWER_SETTINGS {
            let ac = self
                .power_backend
                .read_value(&active.guid, sub, setting, true)
                .unwrap_or(0);
            let dc = self
                .power_backend
                .read_value(&active.guid, sub, setting, false)
                .unwrap_or(0);
            power_values.push(PowerValueSnapshot {
                subgroup: sub.to_string(),
                setting: setting.to_string(),
                ac,
                dc,
            });
        }

        let mut services = HashMap::new();
        for svc_name in ["DiagTrack", "SysMain"] {
            if let Ok(state) = self.tweaks_backend.get_service_state(svc_name) {
                if let Some(mode) = state.start_mode {
                    services.insert(svc_name.to_string(), mode.as_str().to_string());
                }
            }
        }

        let allow_telemetry = self
            .tweaks_backend
            .read_reg_dword(RegHive::LocalMachine, REG_DATA_COLLECTION, "AllowTelemetry")
            .ok()
            .flatten();
        let power_throttling_off = self
            .tweaks_backend
            .read_reg_dword(
                RegHive::LocalMachine,
                REG_POWER_THROTTLING,
                "PowerThrottlingOff",
            )
            .ok()
            .flatten();
        let allow_auto_game_mode = self
            .tweaks_backend
            .read_reg_dword(RegHive::CurrentUser, REG_GAME_BAR, "AllowAutoGameMode")
            .ok()
            .flatten();
        let auto_game_mode_enabled = self
            .tweaks_backend
            .read_reg_dword(RegHive::CurrentUser, REG_GAME_BAR, "AutoGameModeEnabled")
            .ok()
            .flatten();

        let intel_dpst = self
            .power_backend
            .read_intel_dpst()
            .unwrap_or_default()
            .into_iter()
            .map(|a| DpstSnapshotEntry {
                subkey: a.subkey,
                feature_test_control: a.feature_test_control,
            })
            .collect();

        let mut tcp_interfaces = Vec::new();
        if let Ok(ifaces) = self.tweaks_backend.list_active_tcp_interfaces() {
            for guid in ifaces {
                let path = format!(r"{}\{}", REG_TCP_INTERFACES_BASE, guid);
                let ack = self
                    .tweaks_backend
                    .read_reg_dword(RegHive::LocalMachine, &path, "TcpAckFrequency")
                    .ok()
                    .flatten();
                let nodelay = self
                    .tweaks_backend
                    .read_reg_dword(RegHive::LocalMachine, &path, "TCPNoDelay")
                    .ok()
                    .flatten();
                tcp_interfaces.push(TcpInterfaceSnapshot {
                    guid,
                    tcp_ack_frequency: ack,
                    tcp_no_delay: nodelay,
                });
            }
        }

        let tcp_autotuning_level = self.tweaks_backend.read_tcp_autotuning().ok().flatten();

        let snap = SystemSnapshot {
            version: 1,
            captured_utc: Utc::now().to_rfc3339(),
            active_scheme_guid: active.guid,
            power_values,
            services,
            registry: RegistrySnapshot {
                allow_telemetry,
                power_throttling_off,
                allow_auto_game_mode,
                auto_game_mode_enabled,
                intel_dpst,
                tcp_interfaces,
            },
            tcp_autotuning_level,
        };

        atomic_write_json(&self.snapshot_path, &snap)?;
        info!(path = %self.snapshot_path.display(), "Captured initial Windows System Snapshot");
        Ok(())
    }

    pub fn apply_tweaks(&self, sel: TweaksSelection) -> Result<Vec<String>> {
        self.ensure_initial_snapshot()?;
        let mut log = Vec::new();

        if sel.disable_telemetry {
            match self
                .tweaks_backend
                .set_service_startup("DiagTrack", ServiceStartMode::Disabled, false)
            {
                Ok(()) => log.push("Service DiagTrack -> disabled".into()),
                Err(e) => log.push(format!("Service DiagTrack warning: {}", e)),
            }
            self.tweaks_backend.write_reg_dword(
                RegHive::LocalMachine,
                REG_DATA_COLLECTION,
                "AllowTelemetry",
                0,
            )?;
            log.push("Registry: Telemetry Policy=0".into());
        }

        if sel.disable_sysmain {
            match self
                .tweaks_backend
                .set_service_startup("SysMain", ServiceStartMode::Disabled, false)
            {
                Ok(()) => log.push("Service SysMain -> disabled".into()),
                Err(e) => log.push(format!("Service SysMain warning: {}", e)),
            }
        }

        if sel.disable_power_throttling {
            self.tweaks_backend.write_reg_dword(
                RegHive::LocalMachine,
                REG_POWER_THROTTLING,
                "PowerThrottlingOff",
                1,
            )?;
            log.push("Registry: PowerThrottlingOff=1".into());
        }

        if sel.optimize_network_tcp {
            let ifaces = self.tweaks_backend.list_active_tcp_interfaces()?;
            let mut count = 0usize;
            for guid in ifaces {
                let path = format!(r"{}\{}", REG_TCP_INTERFACES_BASE, guid);
                self.tweaks_backend
                    .write_reg_dword(RegHive::LocalMachine, &path, "TcpAckFrequency", 1)?;
                self.tweaks_backend
                    .write_reg_dword(RegHive::LocalMachine, &path, "TCPNoDelay", 1)?;
                count += 1;
            }
            log.push(format!("TCP Nagle disabled (low latency) on {} interface(s)", count));

            // MSFT_NetTCPSetting AutoTuningLevelLocal = 4 (normal). Non-fatal on debloated Windows.
            match self.tweaks_backend.write_tcp_autotuning(4) {
                Ok(()) => log.push("TCP AutoTuningLevelLocal -> 4 (normal via WMI)".into()),
                Err(e) => {
                    warn!(error = %e, "Non-fatal TCP AutoTuning WMI warning");
                    log.push(format!("TCP AutoTuning WMI skipped (non-fatal): {}", e));
                }
            }
        }

        if sel.enable_game_mode {
            self.tweaks_backend.write_reg_dword(
                RegHive::CurrentUser,
                REG_GAME_BAR,
                "AllowAutoGameMode",
                1,
            )?;
            self.tweaks_backend.write_reg_dword(
                RegHive::CurrentUser,
                REG_GAME_BAR,
                "AutoGameModeEnabled",
                1,
            )?;
            log.push("Registry: GameMode=1, AutoGameMode=1".into());
        }

        Ok(log)
    }

    /// Restores every setting recorded in `snapshot.json` (deleting registry values that were originally `null`),
    /// or restores safe Windows defaults if no snapshot exists yet (Bug #7 fix).
    pub fn restore_defaults(&self) -> Result<Vec<String>> {
        let mut log = Vec::new();

        if self.snapshot_path.exists() {
            match fs::read_to_string(&self.snapshot_path)
                .map_err(AppError::from)
                .and_then(|raw| serde_json::from_str::<SystemSnapshot>(&raw).map_err(AppError::from))
            {
                Ok(snap) => {
                    // 1. Restore services (best-effort)
                    for (svc_name, mode_str) in &snap.services {
                        let (mode, desired_running) = match mode_str.as_str() {
                            "disabled" => (ServiceStartMode::Disabled, false),
                            "manual" => (ServiceStartMode::Manual, false),
                            _ => (ServiceStartMode::Auto, true),
                        };
                        match self
                            .tweaks_backend
                            .set_service_startup(svc_name, mode, desired_running)
                        {
                            Ok(()) => {
                                log.push(format!("Service {} restored -> {}", svc_name, mode.as_str()))
                            }
                            Err(e) => {
                                warn!(service = svc_name, error = %e, "Service restore warning");
                                log.push(format!("Service {} restore warning: {}", svc_name, e));
                            }
                        }
                    }

                    // 2. Restore AllowTelemetry, PowerThrottlingOff, GameBar (best-effort)
                    self.restore_optional_dword(
                        RegHive::LocalMachine,
                        REG_DATA_COLLECTION,
                        "AllowTelemetry",
                        snap.registry.allow_telemetry,
                        &mut log,
                    );
                    self.restore_optional_dword(
                        RegHive::LocalMachine,
                        REG_POWER_THROTTLING,
                        "PowerThrottlingOff",
                        snap.registry.power_throttling_off,
                        &mut log,
                    );
                    self.restore_optional_dword(
                        RegHive::CurrentUser,
                        REG_GAME_BAR,
                        "AllowAutoGameMode",
                        snap.registry.allow_auto_game_mode,
                        &mut log,
                    );
                    self.restore_optional_dword(
                        RegHive::CurrentUser,
                        REG_GAME_BAR,
                        "AutoGameModeEnabled",
                        snap.registry.auto_game_mode_enabled,
                        &mut log,
                    );

                    // 3. Restore TCP Nagle keys per interface (best-effort)
                    for iface in &snap.registry.tcp_interfaces {
                        let path = format!(r"{}\{}", REG_TCP_INTERFACES_BASE, iface.guid);
                        self.restore_optional_dword(
                            RegHive::LocalMachine,
                            &path,
                            "TcpAckFrequency",
                            iface.tcp_ack_frequency,
                            &mut log,
                        );
                        self.restore_optional_dword(
                            RegHive::LocalMachine,
                            &path,
                            "TCPNoDelay",
                            iface.tcp_no_delay,
                            &mut log,
                        );
                    }

                    // 4. Restore TCP AutoTuning via WMI if captured (best-effort)
                    if let Some(level) = snap.tcp_autotuning_level {
                        match self.tweaks_backend.write_tcp_autotuning(level) {
                            Ok(()) => log.push(format!("TCP AutoTuning restored -> {}", level)),
                            Err(e) => {
                                warn!(error = %e, "TCP AutoTuning restore warning");
                                log.push(format!("TCP AutoTuning restore warning: {}", e));
                            }
                        }
                    }

                    // 5. Restore Intel DPST raw FeatureTestControl values (best-effort)
                    for dpst in &snap.registry.intel_dpst {
                        match self
                            .power_backend
                            .write_intel_dpst_raw(&dpst.subkey, dpst.feature_test_control)
                        {
                            Ok(()) => log.push(format!(
                                "Intel DPST [{}] restored -> 0x{:X}",
                                dpst.subkey, dpst.feature_test_control
                            )),
                            Err(e) => {
                                warn!(subkey = %dpst.subkey, error = %e, "Intel DPST restore warning");
                                log.push(format!(
                                    "Intel DPST [{}] restore warning: {}",
                                    dpst.subkey, e
                                ));
                            }
                        }
                    }

                    // 6. Restore Power Plan AC/DC values and active scheme (best-effort)
                    for pv in &snap.power_values {
                        if let Err(e) = self.power_backend.write_value(
                            &snap.active_scheme_guid,
                            &pv.subgroup,
                            &pv.setting,
                            true,
                            pv.ac,
                        ) {
                            warn!(setting = %pv.setting, error = %e, "Power AC restore warning");
                            log.push(format!("Power AC [{}] restore warning: {}", pv.setting, e));
                        }
                        if let Err(e) = self.power_backend.write_value(
                            &snap.active_scheme_guid,
                            &pv.subgroup,
                            &pv.setting,
                            false,
                            pv.dc,
                        ) {
                            warn!(setting = %pv.setting, error = %e, "Power DC restore warning");
                            log.push(format!("Power DC [{}] restore warning: {}", pv.setting, e));
                        }
                    }
                    if let Err(e) = self
                        .power_backend
                        .set_active_scheme(&snap.active_scheme_guid)
                    {
                        warn!(scheme = %snap.active_scheme_guid, error = %e, "Active scheme restore warning");
                        log.push(format!("Active power scheme restore warning: {}", e));
                    }
                    log.push("Seluruh pengaturan Windows dipulihkan dari snapshot awal.".into());
                    return Ok(log);
                }
                Err(e) => {
                    warn!(
                        path = %self.snapshot_path.display(),
                        error = %e,
                        "Corrupt snapshot.json detected; quarantining and falling back to Windows defaults"
                    );
                    crate::config::quarantine_corrupt_file(&self.snapshot_path);
                    log.push(format!(
                        "snapshot.json rusak dikarantina ({}); memulihkan default aman Windows.",
                        e
                    ));
                }
            }
        }

        // Fallback when no snapshot exists yet
        let _ = self
            .tweaks_backend
            .set_service_startup("DiagTrack", ServiceStartMode::Auto, true);
        let _ = self
            .tweaks_backend
            .set_service_startup("SysMain", ServiceStartMode::Auto, true);
        let _ = self
            .tweaks_backend
            .delete_reg_value(RegHive::LocalMachine, REG_DATA_COLLECTION, "AllowTelemetry");
        let _ = self.tweaks_backend.write_reg_dword(
            RegHive::LocalMachine,
            REG_POWER_THROTTLING,
            "PowerThrottlingOff",
            0,
        );
        let _ = self.tweaks_backend.delete_reg_value(
            RegHive::CurrentUser,
            REG_GAME_BAR,
            "AllowAutoGameMode",
        );
        let _ = self.tweaks_backend.delete_reg_value(
            RegHive::CurrentUser,
            REG_GAME_BAR,
            "AutoGameModeEnabled",
        );
        if let Ok(ifaces) = self.tweaks_backend.list_active_tcp_interfaces() {
            for guid in ifaces {
                let path = format!(r"{}\{}", REG_TCP_INTERFACES_BASE, guid);
                let _ = self
                    .tweaks_backend
                    .delete_reg_value(RegHive::LocalMachine, &path, "TcpAckFrequency");
                let _ = self
                    .tweaks_backend
                    .delete_reg_value(RegHive::LocalMachine, &path, "TCPNoDelay");
            }
        }
        let _ = self.tweaks_backend.write_tcp_autotuning(4);
        log.push("Default Windows services, registry, GameMode & TCP dipulihkan.".into());
        Ok(log)
    }

    fn restore_optional_dword(
        &self,
        hive: RegHive,
        path: &str,
        name: &str,
        original: Option<u32>,
        log: &mut Vec<String>,
    ) {
        match original {
            Some(v) => match self.tweaks_backend.write_reg_dword(hive, path, name, v) {
                Ok(()) => log.push(format!("Registry {} restored -> {}", name, v)),
                Err(e) => {
                    warn!(name = name, error = %e, "Registry restore warning");
                    log.push(format!("Registry {} restore warning: {}", name, e));
                }
            },
            None => match self.tweaks_backend.delete_reg_value(hive, path, name) {
                Ok(()) => log.push(format!("Registry {} deleted (originally absent)", name)),
                Err(e) => {
                    warn!(name = name, error = %e, "Registry delete restore warning");
                    log.push(format!("Registry {} restore warning: {}", name, e));
                }
            },
        }
    }

    pub fn query_autostart(&self) -> Result<bool> {
        self.tweaks_backend.is_autostart_enabled(AUTOSTART_TASK_NAME)
    }

    pub fn set_autostart(&self, enable: bool) -> Result<String> {
        self.tweaks_backend
            .set_autostart(AUTOSTART_TASK_NAME, &self.exe_path, enable)?;
        if enable {
            Ok("Auto-Run on Startup diaktifkan (Task Scheduler COM / Highest Privileges).".into())
        } else {
            Ok("Auto-Run on Startup dinonaktifkan.".into())
        }
    }

    pub fn snapshot_path(&self) -> &Path {
        &self.snapshot_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{ActivePowerScheme, DpstAdapterState, ServiceState};
    use std::sync::Mutex;

    struct MockTweaks {
        services: Mutex<HashMap<String, ServiceStartMode>>,
        regs: Mutex<HashMap<(RegHive, String, String), u32>>,
        tcp_level: Mutex<Option<u32>>,
        ifaces: Vec<String>,
    }

    impl MockTweaks {
        fn new() -> Self {
            let mut services = HashMap::new();
            services.insert("DiagTrack".into(), ServiceStartMode::Auto);
            services.insert("SysMain".into(), ServiceStartMode::Auto);

            let mut regs = HashMap::new();
            regs.insert(
                (RegHive::CurrentUser, REG_GAME_BAR.into(), "AutoGameModeEnabled".into()),
                0,
            );

            Self {
                services: Mutex::new(services),
                regs: Mutex::new(regs),
                tcp_level: Mutex::new(Some(3)),
                ifaces: vec!["{IFACE-1}".into()],
            }
        }
    }

    impl TweaksBackend for MockTweaks {
        fn get_service_state(&self, name: &str) -> Result<ServiceState> {
            let mode = self.services.lock().unwrap().get(name).copied();
            Ok(ServiceState {
                exists: mode.is_some(),
                running: mode == Some(ServiceStartMode::Auto),
                start_mode: mode,
                display_status: "Running".into(),
            })
        }

        fn set_service_startup(&self, name: &str, mode: ServiceStartMode, _: bool) -> Result<()> {
            self.services.lock().unwrap().insert(name.to_string(), mode);
            Ok(())
        }

        fn read_reg_dword(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<u32>> {
            Ok(self
                .regs
                .lock()
                .unwrap()
                .get(&(hive, path.to_string(), name.to_string()))
                .copied())
        }

        fn write_reg_dword(&self, hive: RegHive, path: &str, name: &str, val: u32) -> Result<()> {
            self.regs
                .lock()
                .unwrap()
                .insert((hive, path.to_string(), name.to_string()), val);
            Ok(())
        }

        fn delete_reg_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
            self.regs
                .lock()
                .unwrap()
                .remove(&(hive, path.to_string(), name.to_string()));
            Ok(())
        }

        fn list_active_tcp_interfaces(&self) -> Result<Vec<String>> {
            Ok(self.ifaces.clone())
        }

        fn read_tcp_autotuning(&self) -> Result<Option<u32>> {
            Ok(*self.tcp_level.lock().unwrap())
        }

        fn write_tcp_autotuning(&self, level: u32) -> Result<()> {
            *self.tcp_level.lock().unwrap() = Some(level);
            Ok(())
        }

        fn is_autostart_enabled(&self, _: &str) -> Result<bool> {
            Ok(false)
        }

        fn set_autostart(&self, _: &str, _: &Path, _: bool) -> Result<()> {
            Ok(())
        }
    }

    struct MockPower {
        dpst: Mutex<u32>,
        values: Mutex<HashMap<(String, String, bool), u32>>,
    }

    impl PowerBackend for MockPower {
        fn get_active_scheme(&self) -> Result<ActivePowerScheme> {
            Ok(ActivePowerScheme {
                guid: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
                friendly_name: "Balanced".into(),
            })
        }
        fn read_value(&self, _: &str, sub: &str, set: &str, ac: bool) -> Result<u32> {
            Ok(*self
                .values
                .lock()
                .unwrap()
                .get(&(sub.into(), set.into(), ac))
                .unwrap_or(&2))
        }
        fn write_value(&self, _: &str, sub: &str, set: &str, ac: bool, v: u32) -> Result<()> {
            self.values
                .lock()
                .unwrap()
                .insert((sub.into(), set.into(), ac), v);
            Ok(())
        }
        fn set_active_scheme(&self, _: &str) -> Result<()> {
            Ok(())
        }
        fn read_intel_dpst(&self) -> Result<Vec<DpstAdapterState>> {
            let v = *self.dpst.lock().unwrap();
            Ok(vec![DpstAdapterState {
                subkey: "0001".into(),
                provider_name: "Intel".into(),
                feature_test_control: v,
                dpst_enabled: (v & 0x10) == 0,
            }])
        }
        fn write_intel_dpst(&self, enable: bool) -> Result<Vec<DpstAdapterState>> {
            let mut g = self.dpst.lock().unwrap();
            *g = if enable { *g & !0x10 } else { *g | 0x10 };
            Ok(vec![])
        }
        fn write_intel_dpst_raw(&self, _: &str, v: u32) -> Result<()> {
            *self.dpst.lock().unwrap() = v;
            Ok(())
        }
    }

    #[test]
    fn snapshot_and_restore_defaults_round_trip() {
        let dir = std::env::temp_dir().join(format!("atunner_snap_{}", std::process::id()));
        let snap_path = dir.join("snapshot.json");
        let _ = fs::remove_dir_all(&dir);

        let tw = Arc::new(MockTweaks::new());
        let pw = Arc::new(MockPower {
            dpst: Mutex::new(0x9200),
            values: Mutex::new(HashMap::new()),
        });
        let svc = TweaksService::new(
            tw.clone(),
            pw.clone(),
            snap_path.clone(),
            PathBuf::from(r"C:\ATunnerCode.exe"),
        );

        svc.apply_tweaks(TweaksSelection {
            disable_telemetry: true,
            disable_sysmain: true,
            disable_power_throttling: true,
            optimize_network_tcp: true,
            enable_game_mode: true,
        })
        .unwrap();
        pw.write_intel_dpst(false).unwrap();

        assert!(snap_path.exists());
        assert_eq!(tw.services.lock().unwrap()["DiagTrack"], ServiceStartMode::Disabled);
        assert_eq!(
            tw.read_reg_dword(RegHive::LocalMachine, REG_DATA_COLLECTION, "AllowTelemetry")
                .unwrap(),
            Some(0)
        );
        assert_eq!(*tw.tcp_level.lock().unwrap(), Some(4));
        assert_eq!(*pw.dpst.lock().unwrap(), 0x9210);

        // Restore defaults -> restores every field including deleting originally-absent keys!
        svc.restore_defaults().unwrap();

        assert_eq!(tw.services.lock().unwrap()["DiagTrack"], ServiceStartMode::Auto);
        assert_eq!(tw.services.lock().unwrap()["SysMain"], ServiceStartMode::Auto);
        assert_eq!(
            tw.read_reg_dword(RegHive::LocalMachine, REG_DATA_COLLECTION, "AllowTelemetry")
                .unwrap(),
            None
        );
        assert_eq!(
            tw.read_reg_dword(RegHive::LocalMachine, REG_POWER_THROTTLING, "PowerThrottlingOff")
                .unwrap(),
            None
        );
        assert_eq!(
            tw.read_reg_dword(RegHive::CurrentUser, REG_GAME_BAR, "AutoGameModeEnabled")
                .unwrap(),
            Some(0)
        );
        assert_eq!(
            tw.read_reg_dword(RegHive::CurrentUser, REG_GAME_BAR, "AllowAutoGameMode")
                .unwrap(),
            None
        );
        assert_eq!(
            tw.read_reg_dword(
                RegHive::LocalMachine,
                r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{IFACE-1}",
                "TcpAckFrequency"
            )
            .unwrap(),
            None
        );
        assert_eq!(*tw.tcp_level.lock().unwrap(), Some(3));
        assert_eq!(*pw.dpst.lock().unwrap(), 0x9200);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_snapshot_is_quarantined_and_best_effort_restore_runs_all_phases() {
        use crate::error::AppError;

        let dir = std::env::temp_dir().join(format!("atunner_snap_corrupt_{}", std::process::id()));
        let snap_path = dir.join("snapshot.json");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(&snap_path, "{ corrupt json").unwrap();

        let tw = Arc::new(MockTweaks::new());
        let pw = Arc::new(MockPower {
            dpst: Mutex::new(0x9200),
            values: Mutex::new(HashMap::new()),
        });
        let svc = TweaksService::new(
            tw.clone(),
            pw.clone(),
            snap_path.clone(),
            PathBuf::from(r"C:\ATunnerCode.exe"),
        );

        let log = svc.restore_defaults().unwrap();
        assert!(log.iter().any(|l| l.contains("snapshot.json rusak dikarantina")));
        assert!(!snap_path.exists());
        assert!(fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with("snapshot.json.corrupt.")));
        assert_eq!(*tw.tcp_level.lock().unwrap(), Some(4));

        // Now verify single registry failure does not abort phases 3..6
        struct FailingRegTweaks {
            inner: MockTweaks,
        }
        impl TweaksBackend for FailingRegTweaks {
            fn get_service_state(&self, name: &str) -> Result<ServiceState> {
                self.inner.get_service_state(name)
            }
            fn set_service_startup(&self, name: &str, mode: ServiceStartMode, r: bool) -> Result<()> {
                self.inner.set_service_startup(name, mode, r)
            }
            fn read_reg_dword(&self, hive: RegHive, path: &str, name: &str) -> Result<Option<u32>> {
                self.inner.read_reg_dword(hive, path, name)
            }
            fn write_reg_dword(&self, hive: RegHive, path: &str, name: &str, val: u32) -> Result<()> {
                if name == "AutoGameModeEnabled" {
                    return Err(AppError::platform("RegSetValueExW", "ACCESS_DENIED"));
                }
                self.inner.write_reg_dword(hive, path, name, val)
            }
            fn delete_reg_value(&self, hive: RegHive, path: &str, name: &str) -> Result<()> {
                if name == "AllowTelemetry" {
                    return Err(AppError::platform("RegDeleteValueW", "ACCESS_DENIED"));
                }
                self.inner.delete_reg_value(hive, path, name)
            }
            fn list_active_tcp_interfaces(&self) -> Result<Vec<String>> {
                self.inner.list_active_tcp_interfaces()
            }
            fn read_tcp_autotuning(&self) -> Result<Option<u32>> {
                self.inner.read_tcp_autotuning()
            }
            fn write_tcp_autotuning(&self, level: u32) -> Result<()> {
                self.inner.write_tcp_autotuning(level)
            }
            fn is_autostart_enabled(&self, t: &str) -> Result<bool> {
                self.inner.is_autostart_enabled(t)
            }
            fn set_autostart(&self, t: &str, e: &Path, en: bool) -> Result<()> {
                self.inner.set_autostart(t, e, en)
            }
        }

        let failing_tw = Arc::new(FailingRegTweaks {
            inner: MockTweaks::new(),
        });
        let svc2 = TweaksService::new(
            failing_tw.clone(),
            pw.clone(),
            snap_path.clone(),
            PathBuf::from(r"C:\ATunnerCode.exe"),
        );
        svc2.ensure_initial_snapshot().unwrap();
        failing_tw.inner.write_tcp_autotuning(4).unwrap();
        pw.write_intel_dpst(false).unwrap();

        let log2 = svc2.restore_defaults().unwrap();
        assert!(log2.iter().any(|l| l.contains("AllowTelemetry restore warning")));
        assert!(log2.iter().any(|l| l.contains("AutoGameModeEnabled restore warning")));
        // Phases 4 and 5 still executed despite phase 2 failures
        assert_eq!(*failing_tw.inner.tcp_level.lock().unwrap(), Some(3));
        assert_eq!(*pw.dpst.lock().unwrap(), 0x9200);

        let _ = fs::remove_dir_all(&dir);
    }
}
