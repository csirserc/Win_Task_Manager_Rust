//! System identity, elevation status, CPU and memory sampling.

use std::ffi::c_void;
use std::mem::size_of;

use tm_core::{CpuStats, MemoryStats, SystemIdentity};
use windows::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetSystemTimes, OpenProcessToken, OpenThreadToken,
};
use windows::Win32::Foundation::FILETIME;

use crate::nt::{
    NtQuerySystemInformation, SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION_CLASS,
    SystemProcessorPerformanceInformationRaw,
};
use crate::win::{reg_read_string, reg_read_u32};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorPowerInformation {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn CallNtPowerInformation(
        information_level: i32,
        input_buffer: *mut c_void,
        input_buffer_length: u32,
        output_buffer: *mut c_void,
        output_buffer_length: u32,
    ) -> i32;
}

const PROCESSOR_INFORMATION_CLASS: i32 = 11;

/// True when the current process token is elevated.
pub fn is_current_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// The process token is elevated (UAC prompt accepted for this process).
pub fn is_user_in_admin_group() -> bool {
    is_current_process_elevated()
}

/// Retrieve the identity of the machine and OS, used for the header/about UI.
pub fn query_identity() -> SystemIdentity {
    let cv = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product_name = reg_read_string(HKEY_LOCAL_MACHINE, cv, "ProductName")
        .unwrap_or_else(|| "Windows".to_owned());
    let display_version = reg_read_string(HKEY_LOCAL_MACHINE, cv, "DisplayVersion")
        .unwrap_or_default();
    let build = reg_read_string(HKEY_LOCAL_MACHINE, cv, "CurrentBuildNumber")
        .unwrap_or_else(|| "0".to_owned());
    let ubr = reg_read_u32(HKEY_LOCAL_MACHINE, cv, "UBR").unwrap_or(0);
    let build_num: u32 = build.parse().unwrap_or(0);
    let edition = product_name
        .strip_prefix("Windows 10 ")
        .or_else(|| product_name.strip_prefix("Windows 11 "))
        .unwrap_or(&product_name)
        .trim()
        .to_owned();
    let os_base = if build_num >= 22_000 {
        "Windows 11"
    } else {
        "Windows 10"
    };
    let os_name = if edition.is_empty() || edition == "Windows" {
        os_base.to_owned()
    } else {
        format!("{os_base} {edition}")
    };
    let os_version = if display_version.is_empty() {
        format!("Build {build}.{ubr}")
    } else {
        format!("{display_version} · Build {build}.{ubr}")
    };

    let hostname = reg_read_string(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\ComputerName\ComputerName",
        "ComputerName",
    )
    .or_else(|| std::env::var("COMPUTERNAME").ok())
    .unwrap_or_else(|| "Unknown".to_owned());

    let cpu_brand = reg_read_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .map(|s| s.trim().to_owned())
    .unwrap_or_else(|| "Unknown CPU".to_owned());

    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let physical_cores = query_physical_cores();
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let total_memory_bytes = if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        mem.ullTotalPhys
    } else {
        0
    };

    SystemIdentity {
        hostname,
        os_name,
        os_version,
        os_build: format!("{build}.{ubr}"),
        cpu_brand,
        logical_cores,
        physical_cores,
        total_memory_bytes,
        is_elevated: is_current_process_elevated(),
        is_admin: is_user_in_admin_group(),
    }
}

fn query_physical_cores() -> Option<u32> {
    unsafe {
        let mut len: u32 = 0;
        let first = GetLogicalProcessorInformation(None, &mut len);
        if first.is_ok() || len == 0 {
            return None;
        }
        let err = first.err()?;
        if err.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult() {
            return None;
        }
        let count = (len as usize).div_ceil(size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>());
        let mut buf: Vec<SYSTEM_LOGICAL_PROCESSOR_INFORMATION> =
            vec![Default::default(); count + 2];
        let mut len2 = (buf.len() * size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()) as u32;
        GetLogicalProcessorInformation(Some(buf.as_mut_ptr()), &mut len2).ok()?;
        let n = (len2 as usize) / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        let cores = buf
            .iter()
            .take(n)
            .filter(|info| info.Relationship == RelationProcessorCore)
            .count();
        (cores > 0).then_some(cores as u32)
    }
}

#[derive(Clone, Copy, Default)]
struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

pub struct CpuCollector {
    logical_cores: usize,
    prev_total: Option<CpuTimes>,
    prev_cores: Vec<CpuTimes>,
    physical_cores: Option<u32>,
    base_mhz: Option<u32>,
}

impl CpuCollector {
    pub fn new(logical_cores: usize, physical_cores: Option<u32>) -> Self {
        Self {
            logical_cores: logical_cores.max(1),
            prev_total: None,
            prev_cores: Vec::new(),
            physical_cores,
            base_mhz: query_base_mhz(),
        }
    }

    /// Sample CPU utilisation. The first call returns `valid = false` and
    /// primes the counters; subsequent calls produce deltas.
    pub fn sample(&mut self) -> CpuStats {
        let total = query_total_times();
        let cores = query_core_times(self.logical_cores);
        let (current_mhz, max_mhz) = query_cpu_frequency(self.logical_cores);

        let mut stats = CpuStats {
            per_core_pct: vec![0.0; self.logical_cores],
            current_mhz,
            max_mhz,
            logical_cores: self.logical_cores,
            physical_cores: self.physical_cores,
            base_mhz: self.base_mhz,
            ..Default::default()
        };

        if let (Some(prev), Some(cur)) = (self.prev_total, total) {
            let d_idle = cur.idle.saturating_sub(prev.idle) as f64;
            let d_kernel = cur.kernel.saturating_sub(prev.kernel) as f64;
            let d_user = cur.user.saturating_sub(prev.user) as f64;
            let total_delta = d_kernel + d_user;
            if total_delta > 0.0 {
                let idle_pct = (d_idle / total_delta * 100.0).clamp(0.0, 100.0);
                let kernel_pct = ((d_kernel - d_idle).max(0.0) / total_delta * 100.0).clamp(0.0, 100.0);
                let user_pct = (d_user / total_delta * 100.0).clamp(0.0, 100.0);
                stats.total_pct = (100.0 - idle_pct).clamp(0.0, 100.0) as f32;
                stats.user_pct = user_pct as f32;
                stats.kernel_pct = kernel_pct as f32;
                stats.valid = true;

                if self.prev_cores.len() == cores.len() && !cores.is_empty() {
                    for (i, cur_core) in cores.iter().enumerate() {
                        let p = self.prev_cores[i];
                        let dk = cur_core.kernel.saturating_sub(p.kernel) as f64;
                        let du = cur_core.user.saturating_sub(p.user) as f64;
                        let di = cur_core.idle.saturating_sub(p.idle) as f64;
                        let dt = dk + du;
                        if dt > 0.0 {
                            stats.per_core_pct[i] =
                                ((1.0 - di / dt) * 100.0).clamp(0.0, 100.0) as f32;
                        }
                    }
                }
            }
        }

        if let Some(t) = total {
            self.prev_total = Some(t);
        }
        if !cores.is_empty() {
            self.prev_cores = cores;
        }
        stats
    }
}

fn query_total_times() -> Option<CpuTimes> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    ok.ok()?;
    Some(CpuTimes {
        idle: filetime_u64(idle),
        kernel: filetime_u64(kernel),
        user: filetime_u64(user),
    })
}

fn filetime_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn query_core_times(cores: usize) -> Vec<CpuTimes> {
    if cores == 0 || cores > 4096 {
        return Vec::new();
    }
    let mut buf = vec![SystemProcessorPerformanceInformationRaw::default(); cores];
    let mut returned: u32 = 0;
    let len = (cores * size_of::<SystemProcessorPerformanceInformationRaw>()) as u32;
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION_CLASS,
            buf.as_mut_ptr().cast(),
            len,
            &mut returned,
        )
    };
    if status < 0 || returned == 0 {
        return Vec::new();
    }
    let count = (returned as usize / size_of::<SystemProcessorPerformanceInformationRaw>())
        .min(cores);
    buf.truncate(count);
    buf.into_iter()
        .map(|c| CpuTimes {
            idle: c.IdleTime.max(0) as u64,
            kernel: c.KernelTime.max(0) as u64,
            user: c.UserTime.max(0) as u64,
        })
        .collect()
}

fn query_cpu_frequency(cores: usize) -> (u32, u32) {
    if cores == 0 || cores > 4096 {
        return (0, 0);
    }
    let mut buf = vec![ProcessorPowerInformation::default(); cores];
    let status = unsafe {
        CallNtPowerInformation(
            PROCESSOR_INFORMATION_CLASS,
            std::ptr::null_mut(),
            0,
            buf.as_mut_ptr().cast(),
            (cores * size_of::<ProcessorPowerInformation>()) as u32,
        )
    };
    if status < 0 {
        return (0, 0);
    }
    let current = buf.iter().map(|p| p.current_mhz).filter(|&v| v > 0).max();
    let max = buf.iter().map(|p| p.max_mhz).filter(|&v| v > 0).max();
    (current.unwrap_or(0), max.unwrap_or(0))
}

fn query_base_mhz() -> Option<u32> {
    reg_read_u32(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "~MHz",
    )
    .filter(|&v| v > 0)
}

/// Read processor, memory, thread, and handle totals from `GetPerformanceInfo`.
#[derive(Clone, Copy, Default)]
pub struct PerfInfo {
    pub commit_total: u64,
    pub commit_limit: u64,
    pub physical_total: u64,
    pub physical_available: u64,
    pub system_cache: u64,
    pub kernel_paged: u64,
    pub kernel_nonpaged: u64,
    pub page_size: u64,
    pub handle_count: u32,
    pub process_count: u32,
    pub thread_count: u32,
}

pub fn query_perf_info() -> Option<PerfInfo> {
    let mut info = PERFORMANCE_INFORMATION {
        cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    unsafe { GetPerformanceInfo(&mut info, info.cb) }.ok()?;
    let page = info.PageSize as u64;
    Some(PerfInfo {
        commit_total: info.CommitTotal as u64 * page,
        commit_limit: info.CommitLimit as u64 * page,
        physical_total: info.PhysicalTotal as u64 * page,
        physical_available: info.PhysicalAvailable as u64 * page,
        system_cache: info.SystemCache as u64 * page,
        kernel_paged: info.KernelPaged as u64 * page,
        kernel_nonpaged: info.KernelNonpaged as u64 * page,
        page_size: page,
        handle_count: info.HandleCount,
        process_count: info.ProcessCount,
        thread_count: info.ThreadCount,
    })
}

pub fn sample_memory(perf: Option<PerfInfo>) -> MemoryStats {
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_err() {
        return MemoryStats::default();
    }
    let total = mem.ullTotalPhys;
    let available = mem.ullAvailPhys;
    let used = total.saturating_sub(available);
    let percent = if total > 0 {
        (used as f64 / total as f64 * 100.0) as f32
    } else {
        0.0
    };
    let p = perf.unwrap_or_default();
    MemoryStats {
        total_bytes: total,
        used_bytes: used,
        available_bytes: available,
        committed_bytes: p.commit_total,
        commit_limit_bytes: p.commit_limit,
        cached_bytes: p.system_cache,
        paged_pool_bytes: p.kernel_paged,
        nonpaged_pool_bytes: p.kernel_nonpaged,
        page_size: p.page_size,
        percent,
        valid: true,
    }
}

pub fn uptime_secs() -> u64 {
    unsafe { GetTickCount64() / 1000 }
}

/// `OpenThreadToken` / `OpenProcessToken` variant for the current thread.
#[allow(dead_code)]
pub fn current_thread_token() -> Option<HANDLE> {
    unsafe {
        let mut token = HANDLE::default();
        if OpenThreadToken(
            windows::Win32::System::Threading::GetCurrentThread(),
            TOKEN_QUERY,
            true,
            &mut token,
        )
        .is_ok()
        {
            Some(token)
        } else {
            None
        }
    }
}


