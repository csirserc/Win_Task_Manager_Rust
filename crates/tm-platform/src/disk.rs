//! Disk capacity (fixed volumes) and PhysicalDisk performance counters.

use std::collections::BTreeMap;

use tm_core::{DiskDeviceInfo, DiskStats, VolumeInfo};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use windows::core::PCWSTR;

use crate::pdh::{PdhCounter, PdhQuery};
use crate::win::{from_wide_buf, wide};

const DRIVE_FIXED: u32 = 3;

pub struct DiskCollector {
    query: Option<PdhQuery>,
    idle: Option<PdhCounter>,
    read: Option<PdhCounter>,
    write: Option<PdhCounter>,
    queue: Option<PdhCounter>,
    seen_data: bool,
}

impl DiskCollector {
    pub fn new() -> Self {
        let mut collector = Self {
            query: None,
            idle: None,
            read: None,
            write: None,
            queue: None,
            seen_data: false,
        };
        if let Some(q) = PdhQuery::new() {
            let idle = q.add_counter(r"\PhysicalDisk(*)\% Idle Time");
            let read = q.add_counter(r"\PhysicalDisk(*)\Disk Read Bytes/sec");
            let write = q.add_counter(r"\PhysicalDisk(*)\Disk Write Bytes/sec");
            let queue = q.add_counter(r"\PhysicalDisk(*)\Current Disk Queue Length");
            if idle.is_some() || read.is_some() || write.is_some() {
                collector.query = Some(q);
                collector.idle = idle;
                collector.read = read;
                collector.write = write;
                collector.queue = queue;
            }
        }
        collector
    }

    pub fn sample(&mut self) -> DiskStats {
        let volumes = sample_volumes();
        let mut devices: Vec<DiskDeviceInfo> = Vec::new();

        if let Some(query) = &self.query {
            let _ = query.collect();
            let idle = self.idle.map(|c| c.values()).unwrap_or_default();
            let read = self.read.map(|c| c.values()).unwrap_or_default();
            let write = self.write.map(|c| c.values()).unwrap_or_default();
            let queue = self.queue.map(|c| c.values()).unwrap_or_default();

            if !idle.is_empty() || !read.is_empty() || !write.is_empty() || !queue.is_empty() {
                self.seen_data = true;
            }

            // Merge all counter instances by physical disk name.
            let mut merged: BTreeMap<String, DiskDeviceInfo> = BTreeMap::new();
            for (name, value) in idle {
                if is_total(&name) {
                    continue;
                }
                let entry = merged.entry(name.clone()).or_insert_with(|| blank_device(&name));
                entry.active_pct = (100.0 - value as f32).clamp(0.0, 100.0);
            }
            for (name, value) in read {
                if is_total(&name) {
                    continue;
                }
                merged
                    .entry(name.clone())
                    .or_insert_with(|| blank_device(&name))
                    .read_bps = value.max(0.0);
            }
            for (name, value) in write {
                if is_total(&name) {
                    continue;
                }
                merged
                    .entry(name.clone())
                    .or_insert_with(|| blank_device(&name))
                    .write_bps = value.max(0.0);
            }
            for (name, value) in queue {
                if is_total(&name) {
                    continue;
                }
                merged
                    .entry(name.clone())
                    .or_insert_with(|| blank_device(&name))
                    .queue_length = value.max(0.0) as f32;
            }
            devices = merged.into_values().collect();
            // Sort by instance name naturally: "0 C:" before "10 ...".
            devices.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        }

        let read_bps = devices.iter().map(|d| d.read_bps).sum();
        let write_bps = devices.iter().map(|d| d.write_bps).sum();
        let active_pct = devices
            .iter()
            .map(|d| d.active_pct)
            .fold(0.0f32, f32::max);

        let counters_available = self.seen_data && !devices.is_empty();
        DiskStats {
            volumes,
            devices,
            active_pct,
            read_bps,
            write_bps,
            counters_available,
        }
    }
}

fn is_total(name: &str) -> bool {
    name.eq_ignore_ascii_case("_Total") || name.starts_with('_')
}

fn blank_device(name: &str) -> DiskDeviceInfo {
    DiskDeviceInfo {
        name: name.to_owned(),
        ..Default::default()
    }
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    // Instance names begin with a disk number: order by that number when possible.
    let num = |s: &str| {
        s.split_whitespace()
            .next()
            .and_then(|t| t.parse::<u32>().ok())
    };
    match (num(a), num(b)) {
        (Some(x), Some(y)) => x.cmp(&y).then_with(|| a.cmp(b)),
        _ => a.cmp(b),
    }
}

fn sample_volumes() -> Vec<VolumeInfo> {
    let mut out = Vec::new();
    let mut buf = vec![0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    if len == 0 {
        return out;
    }
    let slice = &buf[..len.min(buf.len())];
    for part in slice.split(|&c| c == 0) {
        if part.is_empty() {
            continue;
        }
        let mount = String::from_utf16_lossy(part);
        let mount_w = wide(&mount);
        if unsafe { GetDriveTypeW(PCWSTR(mount_w.as_ptr())) } != DRIVE_FIXED {
            continue;
        }
        let mut free_for_caller = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(mount_w.as_ptr()),
                Some(&mut free_for_caller),
                Some(&mut total),
                Some(&mut total_free),
            )
        };
        let _ = free_for_caller;
        if ok.is_err() || total == 0 {
            continue;
        }

        let mut label_buf = [0u16; 261];
        let mut fs_buf = [0u16; 64];
        let info_ok = unsafe {
            GetVolumeInformationW(
                PCWSTR(mount_w.as_ptr()),
                Some(&mut label_buf),
                None,
                None,
                None,
                Some(&mut fs_buf),
            )
        };
        let (label, file_system) = if info_ok.is_ok() {
            (from_wide_buf(&label_buf), from_wide_buf(&fs_buf))
        } else {
            (String::new(), String::new())
        };

        out.push(VolumeInfo {
            mount_point: mount,
            label,
            file_system,
            total_bytes: total,
            free_bytes: total_free,
        });
    }
    out
}
