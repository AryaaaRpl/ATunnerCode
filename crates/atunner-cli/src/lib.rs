use std::io::{self, Write};
use std::thread;
use std::time::Duration;

use atunner_core::memory::{CleanTrigger, MemoryArea};
use atunner_core::service::AppService;
use atunner_core::{APP_NAME, APP_VERSION};
use atunner_sys_win::{attach_parent_console, WinPlatform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliAction {
    None,
    SelfTest,
    Clean,
}

pub fn parse_cli_args(args: &[String]) -> CliAction {
    for arg in args.iter().skip(1) {
        if arg.eq_ignore_ascii_case("--self-test") {
            return CliAction::SelfTest;
        }
        if arg.eq_ignore_ascii_case("--clean") {
            return CliAction::Clean;
        }
    }
    CliAction::None
}

/// Handles `--self-test` and `--clean` before GUI startup.
/// Returns `Some(exit_code)` when a CLI flag was executed, or `None` to launch GUI mode.
pub fn try_handle_cli(args: &[String]) -> Option<i32> {
    let action = parse_cli_args(args);
    if action == CliAction::None {
        return None;
    }

    // Attach to parent console so stdout/stderr appear in PowerShell/cmd (fixes Bug #10).
    let _ = attach_parent_console();

    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();

    let bundle = WinPlatform::create_bundle();
    let service = match AppService::initialize(bundle) {
        Ok(svc) => svc,
        Err(e) => {
            let _ = writeln!(stderr, "ATunnerCode CLI init error: {}", e);
            return Some(1);
        }
    };

    match action {
        CliAction::SelfTest => {
            let code = run_self_test(&service, &mut stdout);
            let _ = stdout.flush();
            Some(code)
        }
        CliAction::Clean => {
            let code = run_clean(&service, &mut stdout, &mut stderr);
            let _ = stdout.flush();
            let _ = stderr.flush();
            Some(code)
        }
        CliAction::None => None,
    }
}

pub fn run_self_test(service: &AppService, out: &mut impl Write) -> i32 {
    let hw = service.hardware();
    let _ = service.sample_telemetry_once(true);
    thread::sleep(Duration::from_millis(200));
    let cpu = service.sample_telemetry_once(true);
    let live = service.detect_live_power_state_sync(cpu.is_on_ac);
    let vendor = service.vendor_status();

    let _ = writeln!(out, "App: {} v{}", APP_NAME, APP_VERSION);
    let _ = writeln!(
        out,
        "Device: {} {} (BIOS {})",
        hw.manufacturer, hw.model, hw.bios_version
    );
    let _ = writeln!(
        out,
        "CPU: {} ({}C/{}T) | Class: {} | Live: {:.2} GHz ({:.0}% load)",
        hw.cpu_name,
        hw.physical_cores,
        hw.logical_processors,
        hw.platform_class,
        cpu.current_ghz(),
        cpu.load_percent
    );
    let _ = writeln!(out, "GPU: {}", hw.gpu_summary);
    let _ = writeln!(
        out,
        "PowerDraw: {:.1} W ({}) | Source: {} ({}%)",
        cpu.power_draw_watts,
        cpu.power_draw_source.label(),
        if cpu.is_on_ac { "AC" } else { "Battery" },
        cpu.battery_percent
    );
    match live {
        Ok(state) => {
            let _ = writeln!(
                out,
                "DetectedPowerMode: {} ({})",
                state.detected_mode_label,
                state.summary_detail()
            );
        }
        Err(e) => {
            let _ = writeln!(out, "DetectedPowerMode: Unavailable ({})", e);
        }
    }
    let _ = writeln!(
        out,
        "RAM: {:.2}/{:.2} GB ({}%, {} MHz)",
        cpu.memory.used_gb(),
        cpu.memory.total_gb(),
        cpu.memory.load_percent,
        hw.ram_speed_mhz
    );
    let _ = writeln!(
        out,
        "VendorTier2: {} ({})",
        vendor.display_name,
        if vendor.available {
            "Connected"
        } else {
            "Not Found / Tier-1 Only"
        }
    );
    0
}

pub fn run_clean(service: &AppService, out: &mut impl Write, err: &mut impl Write) -> i32 {
    match service.clean_memory_sync(MemoryArea::default_areas(), CleanTrigger::Cli) {
        Ok(res) => {
            let _ = writeln!(
                out,
                "Cleaned in {}ms, Freed: {:.1} MB ({})",
                res.duration_ms,
                res.freed_mb(),
                res.details.join(", ")
            );
            if !res.errors.is_empty() {
                let _ = writeln!(err, "Warnings: {}", res.errors.join("; "));
            }
            0
        }
        Err(e) => {
            let _ = writeln!(err, "Clean failed: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags_case_insensitively() {
        assert_eq!(
            parse_cli_args(&["ATunnerCode.exe".into()]),
            CliAction::None
        );
        assert_eq!(
            parse_cli_args(&["ATunnerCode.exe".into(), "--self-test".into()]),
            CliAction::SelfTest
        );
        assert_eq!(
            parse_cli_args(&["ATunnerCode.exe".into(), "--CLEAN".into()]),
            CliAction::Clean
        );
    }

    #[test]
    fn live_self_test_prints_required_diagnostics() {
        let bundle = WinPlatform::create_bundle();
        let service = AppService::initialize(bundle).unwrap();
        let mut buf = Vec::new();
        let code = run_self_test(&service, &mut buf);
        assert_eq!(code, 0);
        let text = String::from_utf8(buf).unwrap();
        assert!(text.contains(&format!("App: ATunnerCode v{}", atunner_core::APP_VERSION)));
        assert!(text.contains("CPU:"));
        assert!(text.contains("DetectedPowerMode:"));
        assert!(text.contains("RAM:"));
    }
}
