//! Windows service enumeration and control via the Service Control Manager.

use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

use tm_core::{ServiceInfo, ServiceStartType, ServiceState};
use windows::Win32::Foundation::ERROR_MORE_DATA;
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    ENUM_SERVICE_STATUS_PROCESSW, ENUM_SERVICE_TYPE, EnumServicesStatusExW, OpenSCManagerW,
    OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW,
    QueryServiceStatusEx, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO, SERVICE_ACCEPT_STOP, SERVICE_AUTO_START,
    SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONFIG_DESCRIPTION,
    SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DEMAND_START,
    SERVICE_DESCRIPTIONW, SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE,
    SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_STATE_ALL, SERVICE_STATUS,
    SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_WIN32, StartServiceW,
};
use windows::core::PCWSTR;

use crate::win::{from_wide_terminated, wide};

struct ScHandle(SC_HANDLE);

impl ScHandle {
    fn new(h: SC_HANDLE) -> Option<Self> {
        (!h.is_invalid()).then_some(Self(h))
    }
}

impl Drop for ScHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn open_scm(access: u32) -> Result<ScHandle, String> {
    let raw = unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) }
        .map_err(|e| format!("Could not open Service Control Manager: {}", e.message()))?;
    ScHandle::new(raw).ok_or_else(|| "Could not open Service Control Manager.".to_owned())
}

fn open_service(scm: &ScHandle, name: &str, access: u32) -> Result<ScHandle, String> {
    let name_w = wide(name);
    let raw = unsafe { OpenServiceW(scm.0, PCWSTR(name_w.as_ptr()), access) }
        .map_err(|e| format!("Could not open service '{name}': {}", e.message()))?;
    ScHandle::new(raw).ok_or_else(|| format!("Could not open service '{name}'."))
}

fn win32_code(err: &windows::core::Error) -> u32 {
    (err.code().0 as u32) & 0xFFFF
}

pub fn list_services() -> Result<Vec<ServiceInfo>, String> {
    let scm = open_scm(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)?;
    let mut services = Vec::new();
    let mut resume: u32 = 0;

    loop {
        let mut needed = 0u32;
        let mut returned = 0u32;
        // Probe required size (or get the data directly if it fits a null buffer).
        let probe = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                None,
                &mut needed,
                &mut returned,
                Some(&mut resume),
                PCWSTR::null(),
            )
        };
        if probe.is_ok() && needed == 0 {
            break;
        }
        if needed == 0 {
            needed = 256 * 1024;
        }
        let words = (needed as usize).div_ceil(size_of::<usize>()).max(1);
        let mut buf = vec![0usize; words];
        let byte_len = words * size_of::<usize>();
        let slice = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), byte_len) };
        let mut needed2 = 0u32;
        let mut returned2 = 0u32;
        let result = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(slice),
                &mut needed2,
                &mut returned2,
                Some(&mut resume),
                PCWSTR::null(),
            )
        };
        let more = match &result {
            Ok(()) => false,
            Err(e) if win32_code(e) == ERROR_MORE_DATA.0 => true,
            Err(e) => return Err(format!("Could not enumerate services: {}", e.message())),
        };

        let count = (returned2 as usize).min(buf.len() * size_of::<usize>() / size_of::<ENUM_SERVICE_STATUS_PROCESSW>());
        let entries = buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
        for i in 0..count {
            let entry = unsafe { &*entries.add(i) };
            let name = unsafe { from_wide_terminated(entry.lpServiceName.0) };
            let display_name = unsafe { from_wide_terminated(entry.lpDisplayName.0) };
            let status = entry.ServiceStatusProcess;
            let state = map_state(status.dwCurrentState.0);
            let (start_type, binary_path, description) = query_service_details(&scm, &name);
            let pid = (status.dwProcessId != 0 && state == ServiceState::Running)
                .then_some(status.dwProcessId);
            services.push(ServiceInfo {
                name,
                display_name,
                description,
                state,
                start_type,
                pid,
                binary_path,
                can_stop: state == ServiceState::Running
                    && (status.dwControlsAccepted & SERVICE_ACCEPT_STOP) != 0,
            });
        }

        if !more || returned2 == 0 {
            break;
        }
    }

    services.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
    });
    Ok(services)
}

fn query_service_details(scm: &ScHandle, name: &str) -> (ServiceStartType, String, String) {
    let Ok(svc) = open_service(scm, name, SERVICE_QUERY_CONFIG) else {
        return (ServiceStartType::Unknown, String::new(), String::new());
    };

    let mut start_type = ServiceStartType::Unknown;
    let mut binary_path = String::new();
    let mut needed = 0u32;
    let first = unsafe { QueryServiceConfigW(svc.0, None, 0, &mut needed) };
    if first.is_err() && needed > 0 {
        let words = (needed as usize).div_ceil(size_of::<usize>());
        let mut buf = vec![0usize; words];
        let mut needed2 = 0u32;
        let ok = unsafe {
            QueryServiceConfigW(
                svc.0,
                Some(buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>()),
                (words * size_of::<usize>()) as u32,
                &mut needed2,
            )
        };
        if ok.is_ok() {
            let cfg = unsafe { &*buf.as_ptr().cast::<QUERY_SERVICE_CONFIGW>() };
            start_type = match cfg.dwStartType.0 {
                0 => ServiceStartType::Boot,
                1 => ServiceStartType::System,
                2 => ServiceStartType::Automatic,
                3 => ServiceStartType::Manual,
                4 => ServiceStartType::Disabled,
                _ => ServiceStartType::Unknown,
            };
            if start_type == ServiceStartType::Automatic {
                let info = query_delayed_auto_start(&svc);
                if info {
                    start_type = ServiceStartType::AutomaticDelayed;
                }
            }
            if !cfg.lpBinaryPathName.0.is_null() {
                binary_path = unsafe { from_wide_terminated(cfg.lpBinaryPathName.0) };
            }
        }
    }

    let mut description = String::new();
    let mut desc_buf = vec![0usize; 64];
    let mut desc_needed = 0u32;
    if unsafe {
        QueryServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DESCRIPTION,
            Some(std::slice::from_raw_parts_mut(
                desc_buf.as_mut_ptr().cast::<u8>(),
                desc_buf.len() * size_of::<usize>(),
            )),
            &mut desc_needed,
        )
    }
    .is_ok()
    {
        let desc = unsafe { &*desc_buf.as_ptr().cast::<SERVICE_DESCRIPTIONW>() };
        if !desc.lpDescription.0.is_null() {
            description = unsafe { from_wide_terminated(desc.lpDescription.0) };
        }
    }

    (start_type, binary_path, description)
}

fn query_delayed_auto_start(svc: &ScHandle) -> bool {
    let mut buf = [0u64; 2];
    let mut needed = 0u32;
    let ok = unsafe {
        QueryServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            Some(std::slice::from_raw_parts_mut(
                buf.as_mut_ptr().cast::<u8>(),
                size_of::<u64>() * 2,
            )),
            &mut needed,
        )
    };
    if ok.is_ok() {
        let info = unsafe { &*buf.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>() };
        info.fDelayedAutostart.as_bool()
    } else {
        false
    }
}

fn map_state(code: u32) -> ServiceState {
    match code {
        1 => ServiceState::Stopped,
        2 => ServiceState::StartPending,
        3 => ServiceState::StopPending,
        4 => ServiceState::Running,
        5 => ServiceState::ContinuePending,
        6 => ServiceState::PausePending,
        7 => ServiceState::Paused,
        _ => ServiceState::Unknown,
    }
}

fn query_state(svc: &ScHandle) -> Option<(ServiceState, u32)> {
    let mut buf = [0u64; 16];
    let mut needed = 0u32;
    let ok = unsafe {
        QueryServiceStatusEx(
            svc.0,
            SC_STATUS_PROCESS_INFO,
            Some(std::slice::from_raw_parts_mut(
                buf.as_mut_ptr().cast::<u8>(),
                size_of::<u64>() * 16,
            )),
            &mut needed,
        )
    };
    if ok.is_err() {
        return None;
    }
    let status = unsafe { &*buf.as_ptr().cast::<SERVICE_STATUS_PROCESS>() };
    Some((map_state(status.dwCurrentState.0), status.dwControlsAccepted))
}

fn wait_for_state(scm: &ScHandle, name: &str, want: ServiceState, timeout: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        let svc = open_service(scm, name, SERVICE_QUERY_STATUS)?;
        if let Some((state, _)) = query_state(&svc) {
            if state == want {
                return Ok(());
            }
            if state == ServiceState::Stopped && want == ServiceState::Running {
                // keep waiting for the pending window, unless it never started
            }
        }
        if started.elapsed() >= timeout {
            return Err(format!(
                "Timed out waiting for service '{name}' to become {}.",
                state_label(want)
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn state_label(state: ServiceState) -> &'static str {
    match state {
        ServiceState::Running => "running",
        ServiceState::Stopped => "stopped",
        _ => "ready",
    }
}

pub fn start_service(name: &str) -> Result<(), String> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_START | SERVICE_QUERY_STATUS)?;
    match unsafe { StartServiceW(svc.0, None) } {
        Ok(()) => {}
        Err(e) if win32_code(&e) == 1056 => return Ok(()), // already running
        Err(e) => return Err(format!("Could not start '{name}': {}", e.message())),
    }
    drop(svc);
    wait_for_state(&scm, name, ServiceState::Running, Duration::from_secs(20))
}

pub fn stop_service(name: &str) -> Result<(), String> {
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    let mut status = SERVICE_STATUS::default();
    match unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) } {
        Ok(()) => {}
        Err(e) if win32_code(&e) == 1062 => return Ok(()), // not started
        Err(e) => return Err(format!("Could not stop '{name}': {}", e.message())),
    }
    drop(svc);
    wait_for_state(&scm, name, ServiceState::Stopped, Duration::from_secs(20))
}

pub fn restart_service(name: &str) -> Result<(), String> {
    stop_service(name)?;
    // Some services briefly report Stopped but refuse an immediate start.
    let mut last_err = String::new();
    for _ in 0..10 {
        match start_service(name) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = e;
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    }
    Err(last_err)
}

pub fn set_service_start_type(name: &str, start_type: ServiceStartType) -> Result<(), String> {
    let desired = match start_type {
        ServiceStartType::Automatic | ServiceStartType::AutomaticDelayed => SERVICE_AUTO_START,
        ServiceStartType::Manual => SERVICE_DEMAND_START,
        ServiceStartType::Disabled => SERVICE_DISABLED,
        ServiceStartType::Boot | ServiceStartType::System => {
            return Err("Boot and System start types cannot be changed from the app.".to_owned());
        }
        ServiceStartType::Unknown => return Err("Unknown start type.".to_owned()),
    };
    let scm = open_scm(SC_MANAGER_CONNECT)?;
    let svc = open_service(&scm, name, SERVICE_QUERY_CONFIG | SERVICE_CHANGE_CONFIG)?;
    unsafe {
        ChangeServiceConfigW(
            svc.0,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            desired,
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
    .map_err(|e| format!("Could not change start type for '{name}': {}", e.message()))?;

    let delayed = SERVICE_DELAYED_AUTO_START_INFO {
        fDelayedAutostart: windows::core::BOOL::from(start_type == ServiceStartType::AutomaticDelayed),
    };
    unsafe {
        ChangeServiceConfig2W(
            svc.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            Some((&delayed as *const SERVICE_DELAYED_AUTO_START_INFO).cast::<c_void>()),
        )
    }
    .map_err(|e| format!("Could not update delayed start for '{name}': {}", e.message()))?;
    Ok(())
}
