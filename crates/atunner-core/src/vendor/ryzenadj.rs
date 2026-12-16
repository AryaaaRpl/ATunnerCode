use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::hardware::{HardwareProfile, RyzenSkuClass};
use crate::ports::{ExternalToolRunner, ToolExecSpec};
use crate::power::EffectivePreset;
use crate::security::{validate_external_exe_path, RYZENADJ_RELEASES_URL};

pub const RYZENADJ_EXE_NAME: &str = "ryzenadj.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RyzenAdjLimits {
    pub stapm_watts: u32,
    pub slow_watts: u32,
    pub fast_watts: u32,
    pub tctl_temp_c: u32,
}

/// Clamps RyzenAdj power/thermal limits against SKU safety bounds, optional thermal ceiling,
/// and enforces the monotonic invariant `stapm_watts <= slow_watts <= fast_watts`.
pub fn clamp_ryzen_limits(
    sku: RyzenSkuClass,
    thermal_ceiling_watts: u32,
    stapm_w: u32,
    slow_w: u32,
    fast_w: u32,
    tctl_c: u32,
) -> RyzenAdjLimits {
    let b = sku.safe_bounds();
    let (stapm_min, stapm_max) = b.stapm;
    let (slow_min, slow_max) = b.slow;
    let (fast_min, fast_max) = b.fast;
    let (tctl_min, tctl_max) = b.tctl;

    let mut stapm = stapm_w.clamp(stapm_min, stapm_max);
    let mut slow = slow_w.clamp(slow_min, slow_max);
    let mut fast = fast_w.clamp(fast_min, fast_max);

    if thermal_ceiling_watts >= 12 {
        stapm = stapm.min(thermal_ceiling_watts).max(stapm_min);
        slow = slow.min(thermal_ceiling_watts + 8).max(slow_min);
        fast = fast.min(thermal_ceiling_watts + 12).max(fast_min);
    }

    // Re-enforce SKU bounds and monotonic invariant: stapm <= slow <= fast
    stapm = stapm.clamp(stapm_min, stapm_max);
    slow = slow.clamp(slow_min, slow_max).max(stapm);
    fast = fast.clamp(fast_min, fast_max).max(slow);
    // Keep upper SKU caps authoritative if stapm exceeded slow/fast caps (cannot happen with SKU bounds, but defensive)
    slow = slow.min(fast);
    stapm = stapm.min(slow);

    RyzenAdjLimits {
        stapm_watts: stapm,
        slow_watts: slow,
        fast_watts: fast,
        tctl_temp_c: tctl_c.clamp(tctl_min, tctl_max),
    }
}

/// Maps an `EffectivePreset` (`pl1_watts`, `pl2_watts`, `tctl_temp_c`) into hardware-clamped `RyzenAdjLimits`.
pub fn limits_from_preset(
    hw: &HardwareProfile,
    preset: &EffectivePreset,
    thermal_ceiling_watts: u32,
) -> RyzenAdjLimits {
    let sku = hw.ryzen_sku.unwrap_or(RyzenSkuClass::RyzenU);
    let stapm_w = preset.pl1_watts;
    let fast_w = preset.pl2_watts;
    let slow_w = (stapm_w + fast_w) / 2;
    clamp_ryzen_limits(
        sku,
        thermal_ceiling_watts,
        stapm_w,
        slow_w,
        fast_w,
        preset.tctl_temp_c,
    )
}

/// Builds the exact argv vector for `ryzenadj.exe` (watts converted to milliwatts).
pub fn build_ryzenadj_argv(limits: RyzenAdjLimits) -> Vec<String> {
    vec![
        "--stapm-limit".into(),
        (limits.stapm_watts * 1000).to_string(),
        "--fast-limit".into(),
        (limits.fast_watts * 1000).to_string(),
        "--slow-limit".into(),
        (limits.slow_watts * 1000).to_string(),
        "--tctl-temp".into(),
        limits.tctl_temp_c.to_string(),
    ]
}

pub fn discover_ryzenadj(
    configured_path: &str,
    exe_dir: &Path,
    user_profile: Option<&Path>,
) -> Option<PathBuf> {
    if !configured_path.trim().is_empty() {
        let p = Path::new(configured_path.trim());
        if let Ok(valid) = validate_external_exe_path(p, Some(RYZENADJ_EXE_NAME)) {
            return Some(valid);
        }
    }

    let mut candidates = vec![
        exe_dir.join(RYZENADJ_EXE_NAME),
        exe_dir.join("ryzenadj").join(RYZENADJ_EXE_NAME),
        PathBuf::from(r"C:\ryzenadj\ryzenadj.exe"),
    ];

    if let Some(profile) = user_profile {
        let downloads = profile.join("Downloads");
        candidates.push(downloads.join("ryzenadj").join(RYZENADJ_EXE_NAME));
        if let Ok(entries) = fs::read_dir(&downloads) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_s = name.to_string_lossy();
                if name_s.to_ascii_lowercase().starts_with("ryzenadj") && entry.path().is_dir() {
                    candidates.push(entry.path().join(RYZENADJ_EXE_NAME));
                }
            }
        }
    }

    for candidate in candidates {
        if let Ok(valid) = validate_external_exe_path(&candidate, Some(RYZENADJ_EXE_NAME)) {
            return Some(valid);
        }
    }
    None
}

pub fn apply_ryzenadj(
    runner: &dyn ExternalToolRunner,
    exe_path: &Path,
    limits: RyzenAdjLimits,
) -> Result<String> {
    let valid_exe = validate_external_exe_path(exe_path, Some(RYZENADJ_EXE_NAME))?;
    let args = build_ryzenadj_argv(limits);
    let spec = ToolExecSpec {
        working_dir: valid_exe.parent().map(Path::to_path_buf),
        exe_path: valid_exe,
        args,
        timeout: ToolExecSpec::DEFAULT_TIMEOUT,
        max_output_bytes: ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES,
    };

    let out = runner.run(spec)?;
    if out.exit_code != 0 {
        let detail = if !out.stderr.trim().is_empty() {
            out.stderr.trim()
        } else {
            out.stdout.trim()
        };
        return Err(AppError::external_tool(
            "RyzenAdj",
            format!("ryzenadj.exe exited with code {}: {}", out.exit_code, detail),
        ));
    }

    Ok(format!(
        "RyzenAdj diterapkan: STAPM={}W, SLOW={}W, FAST={}W, TCTL={}°C.",
        limits.stapm_watts, limits.slow_watts, limits.fast_watts, limits.tctl_temp_c
    ))
}

pub fn official_releases_url() -> &'static str {
    RYZENADJ_RELEASES_URL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_per_ryzen_sku_and_enforces_monotonic_and_ceiling() {
        // RyzenU caps: STAPM 10..=30, SLOW 12..=35, FAST 15..=45, TCTL 70..=95
        let u = clamp_ryzen_limits(RyzenSkuClass::RyzenU, 0, 60, 50, 100, 110);
        assert_eq!(u.stapm_watts, 30);
        assert_eq!(u.slow_watts, 35);
        assert_eq!(u.fast_watts, 45);
        assert_eq!(u.tctl_temp_c, 95);

        // Thermal ceiling = 20W on RyzenU -> stapm <= 20, slow <= 28, fast <= 32
        let u_ceil = clamp_ryzen_limits(RyzenSkuClass::RyzenU, 20, 30, 35, 45, 85);
        assert_eq!(u_ceil.stapm_watts, 20);
        assert_eq!(u_ceil.slow_watts, 28);
        assert_eq!(u_ceil.fast_watts, 32);

        // Monotonic invariant when caller passes stapm > slow > fast on RyzenH
        let h_mono = clamp_ryzen_limits(RyzenSkuClass::RyzenH, 0, 60, 30, 35, 80);
        assert!(h_mono.stapm_watts <= h_mono.slow_watts);
        assert!(h_mono.slow_watts <= h_mono.fast_watts);
        assert_eq!(h_mono.stapm_watts, 60);
        assert_eq!(h_mono.slow_watts, 60);
        assert_eq!(h_mono.fast_watts, 60);
    }

    #[test]
    fn builds_exact_milliwatt_argv() {
        let argv = build_ryzenadj_argv(RyzenAdjLimits {
            stapm_watts: 25,
            slow_watts: 34,
            fast_watts: 44,
            tctl_temp_c: 85,
        });
        assert_eq!(
            argv,
            vec![
                "--stapm-limit",
                "25000",
                "--fast-limit",
                "44000",
                "--slow-limit",
                "34000",
                "--tctl-temp",
                "85"
            ]
        );
    }
}
