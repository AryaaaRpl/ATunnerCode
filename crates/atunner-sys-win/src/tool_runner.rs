use std::ffi::c_void;
use std::io::Read;
use std::mem::size_of;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use atunner_core::error::{AppError, Result};
use atunner_core::ports::{ExternalToolRunner, ToolExecOutput, ToolExecSpec};
use atunner_core::security::{validate_external_args, validate_external_exe_path};
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};

use crate::win_util::from_wide_slice;

pub const CREATE_NO_WINDOW_FLAG: u32 = 0x0800_0000;
const WAIT_OBJECT_0_U32: u32 = 0;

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

struct JobObjectGuard(HANDLE);
impl JobObjectGuard {
    fn create_kill_on_close() -> Result<Self> {
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }
            .map_err(|e| AppError::platform("CreateJobObjectW", e.to_string()))?;

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if let Err(e) = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast::<c_void>(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } {
            unsafe {
                let _ = CloseHandle(job);
            }
            return Err(AppError::platform("SetInformationJobObject", e.to_string()));
        }
        Ok(Self(job))
    }

    fn assign_process(&self, proc_handle: HANDLE) {
        let _ = unsafe { AssignProcessToJobObject(self.0, proc_handle) };
    }

    fn terminate(&self, exit_code: u32) {
        let _ = unsafe { TerminateJobObject(self.0, exit_code) };
    }
}

impl Drop for JobObjectGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Drains a child pipe completely while retaining at most `cap` bytes to prevent deadlocks
/// and unbounded memory growth (fixes Bug #3).
fn drain_stream_capped<R: Read>(mut reader: R, cap: usize) -> (String, bool) {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut chunk = [0u8; 4096];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if kept.len() < cap {
                    let take = (cap - kept.len()).min(n);
                    kept.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (String::from_utf8_lossy(&kept).into_owned(), truncated)
}

unsafe extern "system" fn enum_close_pid_windows(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let target_pid = lparam.0 as u32;
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == target_pid {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    BOOL(1)
}

fn find_pids_by_name(process_name: &str) -> Vec<u32> {
    let target = process_name.trim().to_ascii_lowercase();
    let target_exe = if target.ends_with(".exe") {
        target
    } else {
        format!("{}.exe", target)
    };

    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let _guard = HandleGuard(snap);

    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut pids = Vec::new();
    if unsafe { Process32FirstW(snap, &mut entry) }.is_ok() {
        loop {
            let name = from_wide_slice(&entry.szExeFile).to_ascii_lowercase();
            if name == target_exe {
                pids.push(entry.th32ProcessID);
            }
            if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
                break;
            }
        }
    }
    pids
}

pub struct WinExternalToolRunner;

impl ExternalToolRunner for WinExternalToolRunner {
    fn run(&self, spec: ToolExecSpec) -> Result<ToolExecOutput> {
        let valid_exe = validate_external_exe_path(&spec.exe_path, None)?;
        validate_external_args(&spec.args)?;

        let job = JobObjectGuard::create_kill_on_close()?;
        let cap = if spec.max_output_bytes == 0 {
            ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES
        } else {
            spec.max_output_bytes
        };

        let mut cmd = Command::new(&valid_exe);
        cmd.args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW_FLAG);
        if let Some(dir) = &spec.working_dir {
            cmd.current_dir(dir);
        } else if let Some(parent) = valid_exe.parent() {
            cmd.current_dir(parent);
        }

        let mut child = cmd.spawn().map_err(|e| {
            AppError::external_tool(
                valid_exe.display().to_string(),
                format!("Failed to spawn process: {}", e),
            )
        })?;

        let raw_handle = HANDLE(child.as_raw_handle());
        job.assign_process(raw_handle);

        let stdout_pipe = child.stdout.take();
        let stderr_pipe = child.stderr.take();

        let stdout_thread = thread::spawn(move || {
            stdout_pipe
                .map(|r| drain_stream_capped(r, cap))
                .unwrap_or_else(|| (String::new(), false))
        });
        let stderr_thread = thread::spawn(move || {
            stderr_pipe
                .map(|r| drain_stream_capped(r, cap))
                .unwrap_or_else(|| (String::new(), false))
        });

        let deadline = Instant::now() + spec.timeout;
        let mut timed_out = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        job.terminate(1);
                        let _ = child.kill();
                        let _ = child.wait();
                        break None;
                    }
                    thread::sleep(Duration::from_millis(20));
                }
                Err(e) => {
                    job.terminate(1);
                    let _ = child.kill();
                    return Err(AppError::external_tool(
                        valid_exe.display().to_string(),
                        format!("Wait error: {}", e),
                    ));
                }
            }
        };

        let (stdout, stdout_truncated) = stdout_thread
            .join()
            .unwrap_or_else(|_| (String::new(), false));
        let (stderr, stderr_truncated) = stderr_thread
            .join()
            .unwrap_or_else(|_| (String::new(), false));

        if timed_out {
            return Err(AppError::external_tool(
                valid_exe.display().to_string(),
                format!(
                    "Timed out after {}ms and terminated via Job Object",
                    spec.timeout.as_millis()
                ),
            ));
        }

        let exit_code = status.and_then(|s| s.code()).unwrap_or(-1);
        Ok(ToolExecOutput {
            exit_code,
            stdout,
            stderr,
            stdout_truncated,
            stderr_truncated,
        })
    }

    fn graceful_stop_by_name(&self, process_name: &str, grace_ms: u64) -> Result<usize> {
        let pids = find_pids_by_name(process_name);
        if pids.is_empty() {
            return Ok(0);
        }

        for &pid in &pids {
            let _ = unsafe { EnumWindows(Some(enum_close_pid_windows), LPARAM(pid as isize)) };
        }

        let mut stopped = 0usize;
        let wait_ms = grace_ms.min(5_000) as u32;
        for &pid in &pids {
            if let Ok(handle) =
                unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) }
            {
                let _guard = HandleGuard(handle);
                let waited = unsafe { WaitForSingleObject(handle, wait_ms) };
                if waited.0 != WAIT_OBJECT_0_U32 {
                    let _ = unsafe { TerminateProcess(handle, 0) };
                    let _ = unsafe { WaitForSingleObject(handle, 1_000) };
                }
                stopped += 1;
            }
        }
        Ok(stopped)
    }

    fn launch_detached(&self, exe: &Path, working_dir: &Path) -> Result<()> {
        let valid_exe = validate_external_exe_path(exe, None)?;
        Command::new(&valid_exe)
            .current_dir(working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW_FLAG)
            .spawn()
            .map_err(|e| {
                AppError::external_tool(
                    valid_exe.display().to_string(),
                    format!("Failed to launch detached: {}", e),
                )
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn rejects_relative_unc_and_shell_paths() {
        let runner = WinExternalToolRunner;
        for bad in [
            "ryzenadj.exe",
            r"\\server\share\ryzenadj.exe",
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        ] {
            let res = runner.run(ToolExecSpec {
                exe_path: PathBuf::from(bad),
                args: vec![],
                working_dir: None,
                timeout: Duration::from_secs(1),
                max_output_bytes: 1024,
            });
            assert!(res.is_err(), "Expected error for path {}", bad);
        }
    }

    #[test]
    fn enforces_512kb_cap_on_stream_drain() {
        let big = vec![b'A'; 700 * 1024];
        let (out, truncated) = drain_stream_capped(&big[..], ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES);
        assert!(truncated);
        assert_eq!(out.len(), ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES);
    }

    #[test]
    fn runs_safe_binary_and_enforces_timeout_kill_via_job_object() {
        let runner = WinExternalToolRunner;
        let whoami = PathBuf::from(r"C:\Windows\System32\whoami.exe");
        if whoami.exists() {
            let out = runner
                .run(ToolExecSpec {
                    exe_path: whoami,
                    args: vec![],
                    working_dir: None,
                    timeout: Duration::from_secs(3),
                    max_output_bytes: ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES,
                })
                .unwrap();
            assert_eq!(out.exit_code, 0);
            assert!(!out.stdout.trim().is_empty());
        }

        // Timeout + Job Object termination test using timeout.exe or ping.exe (non-shell native binary)
        let ping = PathBuf::from(r"C:\Windows\System32\PING.EXE");
        if ping.exists() {
            let res = runner.run(ToolExecSpec {
                exe_path: ping,
                args: vec!["-n".into(), "6".into(), "127.0.0.1".into()],
                working_dir: None,
                timeout: Duration::from_millis(250),
                max_output_bytes: ToolExecSpec::DEFAULT_MAX_OUTPUT_BYTES,
            });
            assert!(res.is_err());
            let err_msg = res.unwrap_err().to_string();
            assert!(err_msg.contains("Timed out"), "Unexpected error: {}", err_msg);
        }
    }
}
