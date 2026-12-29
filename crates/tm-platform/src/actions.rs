//! Guarded process actions and elevation relaunch.
//!
//! Every action opens the target fresh and verifies its creation timestamp
//! against the identity captured in the UI snapshot, preventing accidental
//! actions on a reused PID.

use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::process::CommandExt;
use std::process::Command;

use tm_core::{PriorityClass, ProcKey};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Threading::{
    GetProcessAffinityMask, GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_TERMINATE, ProcessPowerThrottling, SetPriorityClass, SetProcessAffinityMask,
    SetProcessInformation, TerminateProcess,
};
use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;

pub type ActionResult<T = ()> = Result<T, String>;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn win_error(context: &str, err: windows::core::Error) -> String {
    format!("{context}: {}", err.message())
}

fn open_validated(key: ProcKey, required: PROCESS_ACCESS_RIGHTS) -> ActionResult<Handle> {
    if key.pid == 0 || key.pid == 4 {
        return Err("Windows does not allow this protected system process to be modified.".to_owned());
    }
    let access = PROCESS_ACCESS_RIGHTS(required.0 | PROCESS_QUERY_LIMITED_INFORMATION.0);
    let raw = unsafe { OpenProcess(access, false, key.pid) }
        .map_err(|e| win_error("Access denied or process has exited", e))?;
    let handle = Handle(raw);
    let created = creation_time(handle.0)
        .ok_or_else(|| "Could not verify the process identity.".to_owned())?;
    if created != key.create_time_100ns {
        return Err(
            "The original process has already exited and its PID now belongs to a different process."
                .to_owned(),
        );
    }
    Ok(handle)
}

fn creation_time(handle: HANDLE) -> Option<u64> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }.ok()?;
    Some(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
}

/// Terminate a single process after re-validating its identity.
pub fn end_process(key: ProcKey, name: &str, is_critical: bool) -> ActionResult {
    if key.pid <= 4 {
        return Err(format!(
            "{} is a protected system process and cannot be ended.",
            if name.is_empty() { "This process" } else { name }
        ));
    }
    if is_critical {
        return Err(format!(
            "{name} is marked critical by Windows and cannot be ended safely."
        ));
    }
    let handle = open_validated(key, PROCESS_TERMINATE)?;
    unsafe { TerminateProcess(handle.0, 1) }.map_err(|e| win_error("Could not end process", e))
}

/// Set the priority class of a process.
pub fn set_priority(key: ProcKey, class: PriorityClass) -> ActionResult {
    let flag = match class {
        PriorityClass::Idle => 0x0000_0040u32,
        PriorityClass::BelowNormal => 0x0000_4000,
        PriorityClass::Normal => 0x0000_0020,
        PriorityClass::AboveNormal => 0x0000_8000,
        PriorityClass::High => 0x0000_0080,
        PriorityClass::Realtime => 0x0000_0100,
        PriorityClass::Unknown => return Err("Unknown priority class.".to_owned()),
    };
    let handle = open_validated(key, PROCESS_SET_INFORMATION)?;
    unsafe { SetPriorityClass(handle.0, windows::Win32::System::Threading::PROCESS_CREATION_FLAGS(flag)) }
        .map_err(|e| {
            // Realtime usually fails without SeIncreaseBasePriorityPrivilege.
            if class == PriorityClass::Realtime {
                format!(
                    "Could not set Realtime priority (administrator rights are usually required): {}",
                    e.message()
                )
            } else {
                win_error("Could not set priority", e)
            }
        })
}

/// Return `(process_affinity_mask, system_affinity_mask)`.
pub fn query_affinity(key: ProcKey) -> ActionResult<(usize, usize)> {
    let handle = open_validated(key, PROCESS_ACCESS_RIGHTS(0))?;
    let mut process_mask = 0usize;
    let mut system_mask = 0usize;
    unsafe { GetProcessAffinityMask(handle.0, &mut process_mask, &mut system_mask) }
        .map_err(|e| win_error("Could not read CPU affinity", e))?;
    Ok((process_mask, system_mask))
}

/// Restrict a process to the CPUs selected in `mask`.
pub fn set_affinity(key: ProcKey, mask: usize) -> ActionResult {
    if mask == 0 {
        return Err("At least one CPU must remain selected.".to_owned());
    }
    let handle = open_validated(key, PROCESS_SET_INFORMATION)?;
    let mut current = 0usize;
    let mut system_mask = 0usize;
    unsafe { GetProcessAffinityMask(handle.0, &mut current, &mut system_mask) }
        .map_err(|e| win_error("Could not read CPU affinity", e))?;
    if mask & !system_mask != 0 {
        return Err("The selected CPU is not available on this system.".to_owned());
    }
    unsafe { SetProcessAffinityMask(handle.0, mask) }
        .map_err(|e| win_error("Could not set CPU affinity", e))
}

/// Toggle Windows Efficiency Mode (EcoQoS execution-speed throttling).
pub fn set_efficiency_mode(key: ProcKey, enabled: bool) -> ActionResult {
    let handle = open_validated(key, PROCESS_SET_INFORMATION)?;
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if enabled {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    unsafe {
        SetProcessInformation(
            handle.0,
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast::<c_void>(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .map_err(|e| {
        if enabled {
            format!("Could not enable Efficiency Mode: {}", e.message())
        } else {
            format!("Could not disable Efficiency Mode: {}", e.message())
        }
    })
}

/// Reveal a file in File Explorer.
pub fn reveal_in_explorer(path: &str) -> ActionResult {
    if path.is_empty() {
        return Err("This process does not expose a file path.".to_owned());
    }
    let status = Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.replace('"', "")))
        .spawn()
        .map_err(|e| format!("Could not open File Explorer: {e}"))?;
    let _ = status;
    Ok(())
}

/// Relaunch this executable through UAC. Returns only on failure; on success
/// the shell has started the elevated copy and the caller should exit.
pub fn relaunch_elevated() -> ActionResult {
    let exe = std::env::current_exe().map_err(|e| format!("Could not locate executable: {e}"))?;
    let exe_w = wide_path(&exe);
    let verb = w!("runas");
    let params = w!("--elevated");
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb,
        lpFile: PCWSTR(exe_w.as_ptr()),
        lpParameters: params,
        nShow: SW_SHOWNORMAL.0 as i32,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }
        .map_err(|e| format!("Could not relaunch as administrator: {}", e.message()))?;
    if !info.hProcess.is_invalid() {
        unsafe {
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

fn wide_path(path: &std::path::Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
