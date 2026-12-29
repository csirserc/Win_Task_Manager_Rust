//! Minimal safe wrapper around Performance Data Helper (PDH).
//!
//! Counters are always added through `PdhAddEnglishCounterW`, so paths like
//! `\GPU Engine(*)\Utilization Percentage` work on localized Windows too.

use windows::Win32::System::Performance::{
    PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW,
    PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_NO_INSTANCE, PDH_CSTATUS_VALID_DATA, PDH_MORE_DATA,
};
use windows::core::PCWSTR;

/// PDH_FMT_NOCAP100 is not exposed by the windows crate; it stops PDH from
/// clamping counters such as `% Idle Time` at 100.
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
const FORMAT_DOUBLE: PDH_FMT = PDH_FMT(512 | PDH_FMT_NOCAP100);

pub struct PdhQuery {
    handle: PDH_HQUERY,
}

impl PdhQuery {
    pub fn new() -> Option<Self> {
        let mut handle = PDH_HQUERY::default();
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) };
        if status == 0 && !handle.is_invalid() {
            Some(Self { handle })
        } else {
            None
        }
    }

    pub fn add_counter(&self, english_path: &str) -> Option<PdhCounter> {
        let wide: Vec<u16> = english_path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut handle = PDH_HCOUNTER::default();
        let status = unsafe {
            PdhAddEnglishCounterW(self.handle, PCWSTR(wide.as_ptr()), 0, &mut handle)
        };
        if status == 0 && !handle.is_invalid() {
            Some(PdhCounter { handle })
        } else {
            None
        }
    }

    /// Collect a new data set for every counter in the query.
    pub fn collect(&self) -> bool {
        let status = unsafe { PdhCollectQueryData(self.handle) };
        status == 0
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = PdhCloseQuery(self.handle);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct PdhCounter {
    handle: PDH_HCOUNTER,
}

impl PdhCounter {
    /// Return `(instance_name, value)` for every instance of a wildcard counter.
    ///
    /// Returns an empty vector when no instance exists or values are not ready
    /// yet; this is normal on the first sample after adding a wildcard counter.
    pub fn values(&self) -> Vec<(String, f64)> {
        let mut buffer_size: u32 = 0;
        let mut item_count: u32 = 0;

        let first = unsafe {
            PdhGetFormattedCounterArrayW(
                self.handle,
                FORMAT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            )
        };

        if first != PDH_MORE_DATA && first != 0 {
            // PDH_CSTATUS_NO_INSTANCE / PDH_INVALID_DATA / PDH_NO_DATA etc.
            return Vec::new();
        }
        if buffer_size == 0 || item_count == 0 {
            return Vec::new();
        }

        let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let capacity = (buffer_size as usize).div_ceil(item_size) + 1;
        let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![Default::default(); capacity];
        buffer_size = (capacity * item_size) as u32;

        let second = unsafe {
            PdhGetFormattedCounterArrayW(
                self.handle,
                FORMAT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(buffer.as_mut_ptr()),
            )
        };
        if second != 0 && second != PDH_MORE_DATA {
            return Vec::new();
        }

        let count = (item_count as usize).min(capacity);
        let mut out = Vec::with_capacity(count);
        for item in buffer.iter().take(count) {
            let status = item.FmtValue.CStatus;
            if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            let name = unsafe { super::win::from_wide_terminated(item.szName.0) };
            if name.is_empty() {
                continue;
            }
            let value = unsafe { item.FmtValue.Anonymous.doubleValue };
            if value.is_finite() {
                out.push((name, value));
            }
        }
        out
    }
}

/// Convert a PDH status into an empty-vector check for tests/logging.
#[allow(dead_code)]
pub fn is_no_instance(status: u32) -> bool {
    status == PDH_CSTATUS_NO_INSTANCE
}
