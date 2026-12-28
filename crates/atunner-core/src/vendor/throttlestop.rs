use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::ports::ExternalToolRunner;
use crate::security::{validate_external_exe_path, THROTTLESTOP_OFFICIAL_URL};

pub const THROTTLESTOP_EXE_NAME: &str = "ThrottleStop.exe";
pub const THROTTLESTOP_EXTRACT_GUIDE: &str = "1) Buka halaman resmi TechPowerUp dan pilih mirror download.\n2) Ekstrak arsip ZIP ke folder (mis. C:\\ThrottleStop).\n3) Klik 'Pilih ThrottleStop.exe...' lalu arahkan ke file tersebut.";

const LEGACY_REMOVE_KEYS: &[&str] = &[
    "PL1",
    "PL2",
    "EPP",
    "BDPROCHOT",
    "C1E",
    "DisableTurbo",
    "TPL_Enable",
    "TurboTimeLimit",
    "FIVR_CoreOffsetMv",
    "FIVR_CacheOffsetMv",
    "FIVR_IGpuOffsetMv",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThrottleStopParams {
    pub pl1_watts: u32,
    pub pl2_watts: u32,
    pub sst_min: u32,
    pub sst_max: u32,
    pub epp_value: u32,
    pub sync_mmio: bool,
    pub clamp_pl: bool,
}

impl ThrottleStopParams {
    pub fn clamped(self) -> Self {
        let pl1 = self.pl1_watts.clamp(10, 120);
        let pl2 = self.pl2_watts.clamp(pl1.max(15), 160);
        let sst_min = self.sst_min.clamp(1, 60);
        let sst_max = self.sst_max.clamp(sst_min, 60);
        Self {
            pl1_watts: pl1,
            pl2_watts: pl2,
            sst_min,
            sst_max,
            epp_value: self.epp_value.min(255),
            sync_mmio: self.sync_mmio,
            clamp_pl: self.clamp_pl,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Msr0x610Encoded {
    pub pl1_raw: u32,
    pub pl2_raw: u32,
    pub payload: u32,
}

/// Exact MSR 0x610 bit encoding matching legacy C# ThrottleStopHelper.
pub fn encode_msr_0x610(params: ThrottleStopParams) -> Msr0x610Encoded {
    let p = params.clamped();
    let clamp_bit = if p.clamp_pl { 0x0001_0000u32 } else { 0 };
    let pl1_raw = 0x00DD_8000u32 | clamp_bit | ((p.pl1_watts * 8) & 0x7FFF);
    let pl2_raw = 0x0042_8000u32 | clamp_bit | ((p.pl2_watts * 8) & 0x7FFF);
    let payload = (p.sst_max & 0xFF) << 8;
    Msr0x610Encoded {
        pl1_raw,
        pl2_raw,
        payload,
    }
}

pub fn discover_throttlestop(
    configured_path: &str,
    exe_dir: &Path,
    user_profile: Option<&Path>,
) -> Option<PathBuf> {
    if !configured_path.trim().is_empty() {
        let p = Path::new(configured_path.trim());
        if let Ok(valid) = validate_external_exe_path(p, Some(THROTTLESTOP_EXE_NAME)) {
            return Some(valid);
        }
    }

    let mut candidates = vec![
        exe_dir.join(THROTTLESTOP_EXE_NAME),
        exe_dir.join("ThrottleStop").join(THROTTLESTOP_EXE_NAME),
        PathBuf::from(r"C:\ThrottleStop\ThrottleStop.exe"),
        PathBuf::from(r"C:\Program Files\ThrottleStop\ThrottleStop.exe"),
        PathBuf::from(r"C:\Program Files (x86)\ThrottleStop\ThrottleStop.exe"),
    ];

    if let Some(profile) = user_profile {
        let downloads = profile.join("Downloads");
        candidates.push(downloads.join("ThrottleStop").join(THROTTLESTOP_EXE_NAME));
        if let Ok(entries) = fs::read_dir(&downloads) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_s = name.to_string_lossy();
                if name_s.to_ascii_lowercase().starts_with("throttlestop")
                    && entry.path().is_dir()
                {
                    candidates.push(entry.path().join(THROTTLESTOP_EXE_NAME));
                }
            }
        }
    }

    for candidate in candidates {
        if let Ok(valid) = validate_external_exe_path(&candidate, Some(THROTTLESTOP_EXE_NAME)) {
            return Some(valid);
        }
    }
    None
}

pub fn write_throttlestop_ini(exe_path: &Path, params: ThrottleStopParams) -> Result<String> {
    let valid_exe = validate_external_exe_path(exe_path, Some(THROTTLESTOP_EXE_NAME))?;
    let dir = valid_exe.parent().ok_or_else(|| {
        AppError::external_tool("ThrottleStop", "Cannot resolve ThrottleStop directory")
    })?;
    let ini_path = dir.join("ThrottleStop.ini");
    let backup_path = dir.join("ThrottleStop.ini.bak");

    if ini_path.exists() && !backup_path.exists() {
        fs::copy(&ini_path, &backup_path)?;
    }

    let p = params.clamped();
    let enc = encode_msr_0x610(p);
    let ordered_updates: Vec<(&str, String)> = vec![
        ("Profile", "0".into()),
        ("NoSetPL", "0".into()),
        ("SyncMMIO", if p.sync_mmio { "1" } else { "0" }.into()),
        ("LockPowerLimits", "0".into()),
        ("POWERLIMITEAX", format!("0x{:08X}", enc.pl1_raw)),
        ("POWERLIMITEDX", format!("0x{:08X}", enc.pl2_raw)),
        ("SpeedShift", "1".into()),
        ("SSTMin", p.sst_min.to_string()),
        ("SSTMax", p.sst_max.to_string()),
        ("SSTEPP", "1".into()),
        ("EnPerfPref0", p.epp_value.to_string()),
        ("EnPerfPref1", p.epp_value.to_string()),
        ("EnPerfPref2", p.epp_value.to_string()),
        ("EnPerfPref3", p.epp_value.to_string()),
        ("Payload1", format!("0x{:04X}", enc.payload)),
        ("Payload2", format!("0x{:04X}", enc.payload)),
        ("Payload3", format!("0x{:04X}", enc.payload)),
        ("Payload4", format!("0x{:04X}", enc.payload)),
        ("StopMonitoring", "0".into()),
        ("StartMinimized", "1".into()),
    ];

    let update_map: HashMap<String, (&str, String)> = ordered_updates
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), (*k, v.clone())))
        .collect();
    let remove_set: HashSet<String> = LEGACY_REMOVE_KEYS
        .iter()
        .map(|k| k.to_ascii_lowercase())
        .collect();

    let source_lines: Vec<String> = if ini_path.exists() {
        fs::read_to_string(&ini_path)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    } else if backup_path.exists() {
        fs::read_to_string(&backup_path)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    } else {
        vec!["[ThrottleStop]".into()]
    };

    let mut out_lines = Vec::with_capacity(source_lines.len() + ordered_updates.len());
    let mut applied = HashSet::new();

    for line in source_lines {
        if let Some(eq_idx) = line.find('=') {
            if eq_idx > 0 {
                let key = line[..eq_idx].trim();
                let key_lower = key.to_ascii_lowercase();
                if remove_set.contains(&key_lower) {
                    continue;
                }
                if let Some((canonical_k, val)) = update_map.get(&key_lower) {
                    out_lines.push(format!("{}={}", canonical_k, val));
                    applied.insert(key_lower);
                    continue;
                }
            }
        }
        out_lines.push(line);
    }

    for (k, v) in &ordered_updates {
        if !applied.contains(&k.to_ascii_lowercase()) {
            out_lines.push(format!("{}={}", k, v));
        }
    }

    let content = format!("{}\r\n", out_lines.join("\r\n"));
    let tmp_path = dir.join(format!("ThrottleStop.ini.tmp.{}", std::process::id()));
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }

    if let Err(e) = fs::rename(&tmp_path, &ini_path) {
        if ini_path.exists() {
            let _ = fs::remove_file(&ini_path);
            fs::rename(&tmp_path, &ini_path)?;
        } else {
            let _ = fs::remove_file(&tmp_path);
            return Err(AppError::Io(e));
        }
    }

    Ok(format!(
        "ThrottleStop.ini diperbarui: PL1={}W (0x{:08X}), PL2={}W (0x{:08X}), SyncMMIO={}, Multiplier={}-{}x, EPP={}.",
        p.pl1_watts,
        enc.pl1_raw,
        p.pl2_watts,
        enc.pl2_raw,
        if p.sync_mmio { "On" } else { "Off" },
        p.sst_min,
        p.sst_max,
        p.epp_value
    ))
}

pub fn apply_and_restart_throttlestop(
    runner: &dyn ExternalToolRunner,
    exe_path: &Path,
    params: ThrottleStopParams,
) -> Result<String> {
    let valid_exe = validate_external_exe_path(exe_path, Some(THROTTLESTOP_EXE_NAME))?;
    // Stop running ThrottleStop before writing INI so graceful exit does not overwrite new settings.
    let _ = runner.graceful_stop_by_name(THROTTLESTOP_EXE_NAME, 1_500);
    let ini_msg = write_throttlestop_ini(&valid_exe, params)?;
    let working_dir = valid_exe.parent().unwrap_or_else(|| Path::new("."));
    runner.launch_detached(&valid_exe, working_dir)?;
    Ok(format!(
        "{} ThrottleStop dijalankan ulang ({}).",
        ini_msg,
        valid_exe.display()
    ))
}

pub fn official_download_url() -> &'static str {
    THROTTLESTOP_OFFICIAL_URL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msr_0x610_encoding_matches_legacy_hex() {
        let enc = encode_msr_0x610(ThrottleStopParams {
            pl1_watts: 25,
            pl2_watts: 44,
            sst_min: 1,
            sst_max: 42,
            epp_value: 90,
            sync_mmio: true,
            clamp_pl: false,
        });
        assert_eq!(enc.pl1_raw, 0x00DD_8000 | (25 * 8));
        assert_eq!(enc.pl2_raw, 0x0042_8000 | (44 * 8));
        assert_eq!(enc.payload, 0x2A00);

        let clamped = encode_msr_0x610(ThrottleStopParams {
            pl1_watts: 25,
            pl2_watts: 44,
            sst_min: 1,
            sst_max: 42,
            epp_value: 90,
            sync_mmio: true,
            clamp_pl: true,
        });
        assert_eq!(clamped.pl1_raw & 0x0001_0000, 0x0001_0000);
        assert_eq!(clamped.pl2_raw & 0x0001_0000, 0x0001_0000);
    }

    #[test]
    fn writes_ini_atomically_creates_backup_and_strips_legacy_keys() {
        let dir = std::env::temp_dir().join(format!("atunner_ts_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fake_exe = dir.join("ThrottleStop.exe");
        fs::write(&fake_exe, b"MZ").unwrap();
        let ini_path = dir.join("ThrottleStop.ini");
        fs::write(&ini_path, "[ThrottleStop]\r\nPL1=15\r\nFIVR_CoreOffsetMv=-50\r\nCustomKey=1\r\n")
            .unwrap();

        let msg = write_throttlestop_ini(
            &fake_exe,
            ThrottleStopParams {
                pl1_watts: 25,
                pl2_watts: 44,
                sst_min: 1,
                sst_max: 42,
                epp_value: 90,
                sync_mmio: true,
                clamp_pl: false,
            },
        )
        .unwrap();

        assert!(msg.contains("PL1=25W"));
        assert!(dir.join("ThrottleStop.ini.bak").exists());

        let content = fs::read_to_string(&ini_path).unwrap();
        assert!(content.contains("POWERLIMITEAX=0x00DD80C8"));
        assert!(content.contains("POWERLIMITEDX=0x00428160"));
        assert!(content.contains("Payload1=0x2A00"));
        assert!(content.contains("CustomKey=1"));
        assert!(!content.contains("PL1=15"));
        assert!(!content.contains("FIVR_CoreOffsetMv"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_and_restart_stops_before_writing_ini_and_launching() {
        use crate::ports::{ToolExecOutput, ToolExecSpec};
        use std::sync::Mutex;

        struct OrderMockRunner {
            ini_path: std::path::PathBuf,
            events: Mutex<Vec<String>>,
        }

        impl ExternalToolRunner for OrderMockRunner {
            fn run(&self, _spec: ToolExecSpec) -> Result<ToolExecOutput> {
                unreachable!("not used by ThrottleStop restart")
            }

            fn graceful_stop_by_name(&self, name: &str, _timeout_ms: u64) -> Result<usize> {
                let ini = fs::read_to_string(&self.ini_path).unwrap_or_default();
                assert!(
                    !ini.contains("POWERLIMITEAX="),
                    "INI must not be written before ThrottleStop stops"
                );
                self.events.lock().unwrap().push(format!("stop:{}", name));
                Ok(1)
            }

            fn launch_detached(&self, exe_path: &Path, _working_dir: &Path) -> Result<()> {
                let ini = fs::read_to_string(&self.ini_path).unwrap_or_default();
                assert!(
                    ini.contains("POWERLIMITEAX="),
                    "INI must be written before ThrottleStop relaunches"
                );
                self.events
                    .lock()
                    .unwrap()
                    .push(format!("launch:{}", exe_path.file_name().unwrap().to_string_lossy()));
                Ok(())
            }
        }

        let dir = std::env::temp_dir().join(format!("atunner_ts_order_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let fake_exe = dir.join("ThrottleStop.exe");
        fs::write(&fake_exe, b"MZ").unwrap();
        let ini_path = dir.join("ThrottleStop.ini");
        fs::write(&ini_path, "[ThrottleStop]\r\nPL1=15\r\n").unwrap();

        let runner = OrderMockRunner {
            ini_path: ini_path.clone(),
            events: Mutex::new(Vec::new()),
        };

        apply_and_restart_throttlestop(
            &runner,
            &fake_exe,
            ThrottleStopParams {
                pl1_watts: 28,
                pl2_watts: 44,
                sst_min: 1,
                sst_max: 42,
                epp_value: 90,
                sync_mmio: true,
                clamp_pl: false,
            },
        )
        .unwrap();

        let events = runner.events.lock().unwrap().clone();
        assert_eq!(
            events,
            vec!["stop:ThrottleStop.exe", "launch:ThrottleStop.exe"]
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
