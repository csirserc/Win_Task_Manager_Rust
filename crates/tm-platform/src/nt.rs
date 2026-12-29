//! Raw NT API declarations that are not exposed by the `windows` crate.
//!
//! Layouts below are for x64 Windows and are guarded by compile-time size
//! assertions. They mirror the public `ntddk.h` / `winternl.h` definitions.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;

pub const SYSTEM_PROCESS_INFORMATION_CLASS: u32 = 5;
pub const SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION_CLASS: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct UnicodeStringRaw {
    pub Length: u16,
    pub MaximumLength: u16,
    pub Buffer: *const u16,
}

/// x64 `SYSTEM_PROCESS_INFORMATION`, header portion (threads follow it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SystemProcessInformationRaw {
    pub NextEntryOffset: u32,
    pub NumberOfThreads: u32,
    pub WorkingSetPrivateSize: i64,
    pub HardFaultCount: u32,
    pub NumberOfThreadsHighWatermark: u32,
    pub CycleTime: u64,
    pub CreateTime: i64,
    pub UserTime: i64,
    pub KernelTime: i64,
    pub ImageName: UnicodeStringRaw,
    pub BasePriority: i32,
    pub UniqueProcessId: usize,
    pub InheritedFromUniqueProcessId: usize,
    pub HandleCount: u32,
    pub SessionId: u32,
    pub UniqueProcessKey: usize,
    pub PeakVirtualSize: usize,
    pub VirtualSize: usize,
    pub PageFaultCount: u32,
    pub PeakWorkingSetSize: usize,
    pub WorkingSetSize: usize,
    pub QuotaPeakPagedPoolUsage: usize,
    pub QuotaPagedPoolUsage: usize,
    pub QuotaPeakNonPagedPoolUsage: usize,
    pub QuotaNonPagedPoolUsage: usize,
    pub PagefileUsage: usize,
    pub PeakPagefileUsage: usize,
    pub PrivatePageCount: usize,
    pub ReadOperationCount: i64,
    pub WriteOperationCount: i64,
    pub OtherOperationCount: i64,
    pub ReadTransferCount: i64,
    pub WriteTransferCount: i64,
    pub OtherTransferCount: i64,
}

const _: () = assert!(std::mem::size_of::<SystemProcessInformationRaw>() == 256);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SystemProcessorPerformanceInformationRaw {
    pub IdleTime: i64,
    pub KernelTime: i64,
    pub UserTime: i64,
    pub DpcTime: i64,
    pub InterruptTime: i64,
    pub InterruptCount: u32,
    pub _Reserved: u32,
}

const _: () = assert!(std::mem::size_of::<SystemProcessorPerformanceInformationRaw>() == 48);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ProcessBasicInformationRaw {
    pub ExitStatus: i32,
    pub PebBaseAddress: usize,
    pub AffinityMask: usize,
    pub BasePriority: i32,
    pub UniqueProcessId: usize,
    pub InheritedFromUniqueProcessId: usize,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    pub fn NtQuerySystemInformation(
        SystemInformationClass: u32,
        SystemInformation: *mut c_void,
        SystemInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;

    pub fn NtQueryInformationProcess(
        ProcessHandle: *mut c_void,
        ProcessInformationClass: u32,
        ProcessInformation: *mut c_void,
        ProcessInformationLength: u32,
        ReturnLength: *mut u32,
    ) -> i32;
}

pub const PROCESS_BASIC_INFORMATION_CLASS: u32 = 0;
pub const PROCESS_WOW64_INFORMATION_CLASS: u32 = 26;
