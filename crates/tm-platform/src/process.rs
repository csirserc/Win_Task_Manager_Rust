//! Process sampling via `NtQuerySystemInformation(SystemProcessInformation)`
//! and lazily cached process metadata (path, command line, owner, integrity).

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::size_of;

use tm_core::{IntegrityLevel, PriorityClass, ProcKey, ProcessInfo, ProcessStatus};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, LookupAccountSidW,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenIntegrityLevel,
    TokenUser,
};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_I386;
use windows::Win32::System::Threading::{
    GetPriorityClass, IsProcessCritical, IsWow64Process2, OpenProcess, OpenProcessToken,
    PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ, QueryFullProcessImageNameW,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

use crate::gpu::ProcessGpuUsage;
use crate::nt::{
    NtQueryInformationProcess, NtQuerySystemInformation, PROCESS_BASIC_INFORMATION_CLASS,
    PROCESS_WOW64_INFORMATION_CLASS, ProcessBasicInformationRaw,
    SYSTEM_PROCESS_INFORMATION_CLASS, SystemProcessInformationRaw,
};
use crate::win::{from_wide_ptr, wide};

const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;
const MAX_REASONABLE_BUFFER: usize = 64 * 1024 * 1024;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Clone, Copy)]
struct PrevCounters {
    kernel_100ns: i64,
    user_100ns: i64,
    read_bytes: i64,
    write_bytes: i64,
    other_bytes: i64,
    t_ms: u64,
}

#[derive(Clone, Default)]
struct CachedMeta {
    path: Option<String>,
    command_line: Option<String>,
    user: Option<String>,
    integrity: IntegrityLevel,
    priority_class: PriorityClass,
    is_elevated: bool,
    is_critical: bool,
}

#[derive(Default)]
pub struct ProcessCollector {
    logical_cores: usize,
    prev: HashMap<ProcKey, PrevCounters>,
    meta: HashMap<ProcKey, CachedMeta>,
}

impl ProcessCollector {
    pub fn new(logical_cores: usize) -> Self {
        Self {
            logical_cores: logical_cores.max(1),
            prev: HashMap::new(),
            meta: HashMap::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sample(
        &mut self,
        now_ms: u64,
        gpu_by_pid: &HashMap<u32, ProcessGpuUsage>,
        gpu_available: bool,
    ) -> Vec<ProcessInfo> {
        let raw = query_process_buffer();
        let mut out = Vec::new();
        let mut seen_keys = HashSet::with_capacity(raw.len() / 256 + 16);
        let mut next_prev = HashMap::with_capacity(raw.len() / 256 + 16);

        let mut offset = 0usize;
        let len = raw.len() * size_of::<u64>();

        while offset + size_of::<SystemProcessInformationRaw>() <= len {
            // SAFETY: offset is checked to leave room for the fixed header and
            // the buffer is 8-byte aligned (Vec<u64>).
            let info = unsafe {
                &*(raw.as_ptr().cast::<u8>().add(offset) as *const SystemProcessInformationRaw)
            };

            let pid = info.UniqueProcessId as u32;
            let create_time_100ns = info.CreateTime.max(0) as u64;
            let key = ProcKey::new(pid, create_time_100ns);
            seen_keys.insert(key);

            let name = {
                let raw_name = if info.ImageName.Buffer.is_null() || info.ImageName.Length == 0 {
                    String::new()
                } else {
                    unsafe {
                        from_wide_ptr(info.ImageName.Buffer, (info.ImageName.Length / 2) as usize)
                    }
                };
                if raw_name.is_empty() {
                    match pid {
                        0 => "System Idle Process".to_owned(),
                        4 => "System".to_owned(),
                        _ => format!("PID {pid}"),
                    }
                } else {
                    raw_name
                }
            };

            let prev = self.prev.get(&key).copied();
            let dt_ms = prev
                .map(|p| now_ms.saturating_sub(p.t_ms))
                .filter(|&d| d > 0)
                .unwrap_or(0);

            let mut cpu_pct = 0.0f32;
            let mut read_bps = 0.0f64;
            let mut write_bps = 0.0f64;
            let mut other_bps = 0.0f64;

            if let Some(prev) = prev {
                if dt_ms > 0 && pid != 0 {
                    let d_kernel = info.KernelTime.saturating_sub(prev.kernel_100ns).max(0) as f64;
                    let d_user = info.UserTime.saturating_sub(prev.user_100ns).max(0) as f64;
                    // Times are in 100 ns units; normalise by wall time × logical CPUs.
                    let capacity = dt_ms as f64 * 10_000.0 * self.logical_cores as f64;
                    if capacity > 0.0 {
                        cpu_pct = (((d_kernel + d_user) / capacity) * 100.0).clamp(0.0, 100.0) as f32;
                    }

                    let dt_sec = dt_ms as f64 / 1000.0;
                    read_bps = (info.ReadTransferCount.saturating_sub(prev.read_bytes).max(0) as f64
                        / dt_sec)
                        .max(0.0);
                    write_bps = (info
                        .WriteTransferCount
                        .saturating_sub(prev.write_bytes)
                        .max(0) as f64
                        / dt_sec)
                        .max(0.0);
                    other_bps = (info
                        .OtherTransferCount
                        .saturating_sub(prev.other_bytes)
                        .max(0) as f64
                        / dt_sec)
                        .max(0.0);
                }
            }

            next_prev.insert(
                key,
                PrevCounters {
                    kernel_100ns: info.KernelTime,
                    user_100ns: info.UserTime,
                    read_bytes: info.ReadTransferCount,
                    write_bytes: info.WriteTransferCount,
                    other_bytes: info.OtherTransferCount,
                    t_ms: now_ms,
                },
            );

            // Metadata is fetched once per process instance and cached.
            let meta = if let Some(cached) = self.meta.get(&key) {
                cached.clone()
            } else {
                let fresh = collect_metadata(pid, &name);
                self.meta.insert(key, fresh.clone());
                fresh
            };

            let gpu = gpu_by_pid.get(&pid).copied().unwrap_or_default();
            let parent_pid = {
                let raw_parent = info.InheritedFromUniqueProcessId as u32;
                (raw_parent != 0 && raw_parent != pid).then_some(raw_parent)
            };

            out.push(ProcessInfo {
                key,
                pid,
                parent_pid,
                name,
                path: meta.path,
                command_line: meta.command_line,
                user: meta.user,
                session_id: info.SessionId,
                cpu_pct,
                memory_bytes: info.WorkingSetPrivateSize.max(0) as u64,
                working_set_bytes: info.WorkingSetSize as u64,
                private_bytes: info.PrivatePageCount as u64,
                commit_bytes: info.PagefileUsage as u64,
                disk_read_bps: read_bps,
                disk_write_bps: write_bps,
                other_io_bps: other_bps,
                network_bps: None,
                gpu_pct: if gpu_available {
                    Some(gpu.util_pct)
                } else {
                    None
                },
                gpu_memory_bytes: gpu.memory_bytes,
                handle_count: info.HandleCount,
                thread_count: info.NumberOfThreads,
                base_priority: info.BasePriority,
                priority_class: meta.priority_class,
                integrity: meta.integrity,
                is_elevated: meta.is_elevated,
                status: ProcessStatus::Running,
                is_critical: meta.is_critical,
            });

            if info.NextEntryOffset == 0 {
                break;
            }
            offset = match offset.checked_add(info.NextEntryOffset as usize) {
                Some(next) if next > offset && next < len => next,
                _ => break,
            };
        }

        // Drop bookkeeping for processes that no longer exist.
        self.prev.retain(|k, _| seen_keys.contains(k));
        self.meta.retain(|k, _| seen_keys.contains(k));
        self.prev = next_prev;

        out
    }
}

fn query_process_buffer() -> Vec<u64> {
    let mut size = 1024 * 1024usize;
    for _ in 0..10 {
        let words = size.div_ceil(size_of::<u64>());
        let mut buf: Vec<u64> = vec![0; words];
        let mut returned: u32 = 0;
        let byte_len = (buf.len() * size_of::<u64>()).min(u32::MAX as usize) as u32;
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PROCESS_INFORMATION_CLASS,
                buf.as_mut_ptr().cast(),
                byte_len,
                &mut returned,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            let wanted = (returned as usize).max(size.saturating_mul(2));
            size = wanted.saturating_add(256 * 1024);
            if size > MAX_REASONABLE_BUFFER {
                return Vec::new();
            }
            continue;
        }
        if status < 0 || returned == 0 {
            return Vec::new();
        }
        buf.truncate((returned as usize).div_ceil(size_of::<u64>()));
        return buf;
    }
    Vec::new()
}

fn collect_metadata(pid: u32, name: &str) -> CachedMeta {
    let mut meta = CachedMeta::default();
    if pid == 0 || pid == 4 {
        if pid == 4 {
            meta.integrity = IntegrityLevel::System;
            meta.is_elevated = true;
            meta.priority_class = PriorityClass::Normal;
        }
        return meta;
    }

    let limited = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) };
    if let Ok(handle) = limited {
        let handle = Handle(handle);
        meta.path = query_image_path(handle.0);
        if meta.path.is_none() && name.contains('.') {
            meta.path = None;
        }
        meta.priority_class = query_priority_class(handle.0);
        meta.is_critical = query_is_critical(handle.0);
        let (user, integrity, elevated) = query_token_info(handle.0);
        meta.user = user;
        meta.integrity = integrity;
        meta.is_elevated = elevated;

        // Command line reading needs VM_READ and is best-effort.
        if let Ok(vm_handle) = unsafe {
            OpenProcess(
                windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS(
                    PROCESS_QUERY_INFORMATION.0 | PROCESS_VM_READ.0,
                ),
                false,
                pid,
            )
        } {
            let vm_handle = Handle(vm_handle);
            meta.command_line = unsafe { read_command_line(vm_handle.0) };
        }
    } else if name.eq_ignore_ascii_case("Registry") || name.eq_ignore_ascii_case("Memory Compression") {
        meta.integrity = IntegrityLevel::System;
        meta.is_elevated = true;
    }
    meta
}

fn query_image_path(handle: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size)
            .ok()?;
    }
    if size == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

fn query_priority_class(handle: HANDLE) -> PriorityClass {
    let class = unsafe { GetPriorityClass(handle) };
    match class {
        0x40 => PriorityClass::Idle,
        0x4000 => PriorityClass::BelowNormal,
        0x20 => PriorityClass::Normal,
        0x8000 => PriorityClass::AboveNormal,
        0x80 => PriorityClass::High,
        0x100 => PriorityClass::Realtime,
        _ => PriorityClass::Unknown,
    }
}

fn query_is_critical(handle: HANDLE) -> bool {
    let mut critical = BOOL(0);
    let ok = unsafe { IsProcessCritical(handle, &mut critical) };
    ok.is_ok() && critical.as_bool()
}

fn token_query_buffer(token: HANDLE, class: windows::Win32::Security::TOKEN_INFORMATION_CLASS) -> Option<Vec<usize>> {
    let mut needed = 0u32;
    unsafe {
        let _ = GetTokenInformation(token, class, None, 0, &mut needed);
    }
    if needed == 0 || needed > 1024 * 1024 {
        return None;
    }
    let words = (needed as usize).div_ceil(size_of::<usize>());
    let mut buf = vec![0usize; words];
    let mut returned = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            class,
            Some(buf.as_mut_ptr().cast()),
            (words * size_of::<usize>()) as u32,
            &mut returned,
        )
    };
    ok.ok()?;
    Some(buf)
}

fn query_token_info(handle: HANDLE) -> (Option<String>, IntegrityLevel, bool) {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) }.is_err() {
        return (None, IntegrityLevel::Unknown, false);
    }
    let token = Handle(token);

    let user = token_query_buffer(token.0, TokenUser).and_then(|buf| unsafe {
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        lookup_sid(tu.User.Sid)
    });

    let elevated = token_query_buffer(token.0, TokenElevation)
        .map(|buf| unsafe { (*(buf.as_ptr() as *const windows::Win32::Security::TOKEN_ELEVATION)).TokenIsElevated != 0 })
        .unwrap_or(false);

    let integrity = token_query_buffer(token.0, TokenIntegrityLevel)
        .map(|buf| unsafe {
            let tml = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
            let sid = tml.Label.Sid;
            if sid.is_invalid() {
                return IntegrityLevel::Unknown;
            }
            let count_ptr = GetSidSubAuthorityCount(sid);
            if count_ptr.is_null() || *count_ptr == 0 {
                return IntegrityLevel::Unknown;
            }
            let count = *count_ptr as u32;
            let rid_ptr = GetSidSubAuthority(sid, count - 1);
            if rid_ptr.is_null() {
                return IntegrityLevel::Unknown;
            }
            match *rid_ptr {
                0x0000..=0x0FFF => IntegrityLevel::Low,
                0x1000..=0x1FFF => IntegrityLevel::Low,
                0x2000..=0x2FFF => IntegrityLevel::Medium,
                0x3000..=0x3FFF => IntegrityLevel::High,
                _ => IntegrityLevel::System,
            }
        })
        .unwrap_or(IntegrityLevel::Unknown);

    (user, integrity, elevated)
}

unsafe fn lookup_sid(sid: windows::Win32::Security::PSID) -> Option<String> {
    if sid.is_invalid() {
        return None;
    }
    let mut name_len = 0u32;
    let mut domain_len = 0u32;
    let mut sid_type = windows::Win32::Security::SID_NAME_USE::default();
    let _ = unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            sid,
            None,
            &mut name_len,
            None,
            &mut domain_len,
            &mut sid_type,
        )
    };
    if name_len == 0 {
        return None;
    }
    let mut name = vec![0u16; name_len as usize + 1];
    let mut domain = vec![0u16; domain_len as usize + 1];
    unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut sid_type,
        )
    }
    .ok()?;
    let name = crate::win::from_wide_buf(&name);
    let domain = crate::win::from_wide_buf(&domain);
    if domain.is_empty() {
        Some(name)
    } else {
        Some(format!("{domain}\\{name}"))
    }
}

/// Read another process's command line from its PEB. Handles both native
/// 64-bit processes and 32-bit WOW64 processes.
unsafe fn read_command_line(handle: HANDLE) -> Option<String> {
    let mut pbi = ProcessBasicInformationRaw::default();
    let mut returned = 0u32;
    let status = unsafe {
        NtQueryInformationProcess(
            handle.0,
            PROCESS_BASIC_INFORMATION_CLASS,
            (&mut pbi as *mut ProcessBasicInformationRaw).cast(),
            size_of::<ProcessBasicInformationRaw>() as u32,
            &mut returned,
        )
    };
    if status < 0 || pbi.PebBaseAddress == 0 {
        return None;
    }

    let mut process_machine = windows::Win32::System::SystemInformation::IMAGE_FILE_MACHINE::default();
    let is_wow64 = unsafe {
        IsWow64Process2(handle, &mut process_machine, Some(&mut Default::default())).is_ok()
    } && process_machine == IMAGE_FILE_MACHINE_I386;

    if is_wow64 {
        let mut peb32: usize = 0;
        let mut ret = 0u32;
        let status = unsafe {
            NtQueryInformationProcess(
                handle.0,
                PROCESS_WOW64_INFORMATION_CLASS,
                (&mut peb32 as *mut usize).cast(),
                size_of::<usize>() as u32,
                &mut ret,
            )
        };
        if status < 0 || peb32 == 0 {
            return None;
        }
        // 32-bit PEB: ProcessParameters at +0x10.
        let params: u32 = unsafe { read_mem(handle, peb32 + 0x10) }?;
        if params == 0 {
            return None;
        }
        // 32-bit RTL_USER_PROCESS_PARAMETERS: CommandLine UNICODE_STRING at +0x40.
        let length: u16 = unsafe { read_mem(handle, params as usize + 0x40) }?;
        let buffer: u32 = unsafe { read_mem(handle, params as usize + 0x44) }?;
        unsafe { read_utf16(handle, buffer as usize, length) }
    } else {
        // Native x64 PEB: ProcessParameters at +0x20.
        let params: usize = unsafe { read_mem(handle, pbi.PebBaseAddress + 0x20) }?;
        if params == 0 {
            return None;
        }
        // Native RTL_USER_PROCESS_PARAMETERS: CommandLine UNICODE_STRING at +0x70.
        let length: u16 = unsafe { read_mem(handle, params + 0x70) }?;
        let buffer: usize = unsafe { read_mem(handle, params + 0x78) }?;
        unsafe { read_utf16(handle, buffer, length) }
    }
}

unsafe fn read_mem<T: Copy + Default>(handle: HANDLE, address: usize) -> Option<T> {
    if address == 0 {
        return None;
    }
    let mut value = T::default();
    let mut read = 0usize;
    unsafe {
        ReadProcessMemory(
            handle,
            address as *const c_void,
            (&mut value as *mut T).cast(),
            size_of::<T>(),
            Some(&mut read),
        )
    }
    .ok()?;
    (read == size_of::<T>()).then_some(value)
}

unsafe fn read_utf16(handle: HANDLE, address: usize, byte_len: u16) -> Option<String> {
    let byte_len = byte_len as usize;
    if address == 0 || byte_len < 2 || byte_len > 32 * 1024 {
        return None;
    }
    let units = byte_len / 2;
    let mut buf = vec![0u16; units];
    let mut read = 0usize;
    unsafe {
        ReadProcessMemory(
            handle,
            address as *const c_void,
            buf.as_mut_ptr().cast(),
            byte_len,
            Some(&mut read),
        )
    }
    .ok()?;
    if read < 2 {
        return None;
    }
    let valid_units = (read / 2).min(buf.len());
    let mut s = String::from_utf16_lossy(&buf[..valid_units]);
    while s.ends_with('\0') {
        s.pop();
    }
    (!s.is_empty()).then_some(s)
}

/// Expose a helper for wide strings used by tests or future metadata.
#[allow(dead_code)]
fn _wide_used(s: &str) -> Vec<u16> {
    wide(s)
}
