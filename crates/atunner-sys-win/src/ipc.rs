use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use atunner_core::error::{AppError, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
};

use crate::win_util::to_wide_null;

const MUTEX_NAME: &str = "ATunnerCode_SingleInstance_Mutex";
const FOCUS_EVENT_NAME: &str = "ATunnerCode_SingleInstance_FocusEvent";

/// Attaches to the parent console (`cmd` / PowerShell) so CLI flags (`--self-test`, `--clean`)
/// print cleanly even when the binary uses `windows_subsystem = "windows"` (fixes Bug #10).
pub fn attach_parent_console() -> bool {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok()
}

/// Signals an already-running ATunnerCode instance to restore & focus its window.
pub fn signal_existing_instance_focus() -> bool {
    let wevent = to_wide_null(FOCUS_EVENT_NAME);
    if let Ok(evt) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wevent.as_ptr())) } {
        let ok = unsafe { SetEvent(evt) }.is_ok();
        unsafe {
            let _ = CloseHandle(evt);
        }
        return ok;
    }
    false
}

pub enum InstanceAcquire {
    Primary(SingleInstanceGuard),
    AlreadyRunning { focused_existing: bool },
}

pub struct SingleInstanceGuard {
    mutex_handle: HANDLE,
    event_handle: HANDLE,
    shutdown: Arc<AtomicBool>,
    listener: Mutex<Option<thread::JoinHandle<()>>>,
}

// Handles are kernel synchronization objects closed on Drop.
unsafe impl Send for SingleInstanceGuard {}
unsafe impl Sync for SingleInstanceGuard {}

impl SingleInstanceGuard {
    pub fn acquire() -> Result<InstanceAcquire> {
        let wmutex = to_wide_null(MUTEX_NAME);
        let mutex = unsafe { CreateMutexW(None, true, PCWSTR(wmutex.as_ptr())) }
            .map_err(|e| AppError::platform("CreateMutexW", e.to_string()))?;

        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(mutex);
            }
            let focused = signal_existing_instance_focus();
            return Ok(InstanceAcquire::AlreadyRunning {
                focused_existing: focused,
            });
        }

        let wevent = to_wide_null(FOCUS_EVENT_NAME);
        let event = unsafe { CreateEventW(None, false, false, PCWSTR(wevent.as_ptr())) }
            .map_err(|e| {
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                AppError::platform("CreateEventW", e.to_string())
            })?;

        Ok(InstanceAcquire::Primary(Self {
            mutex_handle: mutex,
            event_handle: event,
            shutdown: Arc::new(AtomicBool::new(false)),
            listener: Mutex::new(None),
        }))
    }

    /// Spawns the IPC wake listener thread that invokes `on_wake` whenever a second `.exe` launches.
    pub fn start_focus_listener(&self, on_wake: impl Fn() + Send + 'static) {
        let mut guard = self.listener.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return;
        }
        let raw_event = self.event_handle.0 as usize;
        let shutdown = Arc::clone(&self.shutdown);
        if let Ok(handle) = thread::Builder::new()
            .name("atunner-ipc-wake".into())
            .spawn(move || {
                let handle = HANDLE(raw_event as *mut core::ffi::c_void);
                while !shutdown.load(Ordering::Relaxed) {
                    let res = unsafe { WaitForSingleObject(handle, 500) };
                    if shutdown.load(Ordering::Relaxed) {
                        break;
                    }
                    if res == WAIT_OBJECT_0 {
                        on_wake();
                    }
                }
            })
        {
            *guard = Some(handle);
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if !self.event_handle.is_invalid() {
            unsafe {
                let _ = SetEvent(self.event_handle);
            }
        }
        if let Some(handle) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
        {
            let _ = handle.join();
        }
        if !self.event_handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.event_handle);
            }
        }
        if !self.mutex_handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.mutex_handle);
            }
        }
    }
}
