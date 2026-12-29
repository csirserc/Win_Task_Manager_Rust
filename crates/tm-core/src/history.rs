use std::collections::{HashMap, VecDeque};

use crate::types::{ProcKey, SystemSnapshot};

/// One global system sample, stored at 1 Hz by default (900 samples = 15 minutes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobalSample {
    pub t_ms: u64,
    pub cpu_pct: f32,
    pub cpu_user_pct: f32,
    pub cpu_kernel_pct: f32,
    pub per_core_pct: Vec<f32>,
    pub mem_used_bytes: u64,
    pub mem_committed_bytes: u64,
    pub mem_cached_bytes: u64,
    pub gpu_util_pct: f32,
    pub gpu_dedicated_bytes: u64,
    pub gpu_shared_bytes: u64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_active_pct: f32,
    pub net_up_bps: f64,
    pub net_down_bps: f64,
}

impl GlobalSample {
    pub fn from_snapshot(snapshot: &SystemSnapshot) -> Self {
        Self {
            t_ms: snapshot.sampled_at_unix_ms,
            cpu_pct: snapshot.cpu.total_pct,
            cpu_user_pct: snapshot.cpu.user_pct,
            cpu_kernel_pct: snapshot.cpu.kernel_pct,
            per_core_pct: snapshot.cpu.per_core_pct.clone(),
            mem_used_bytes: snapshot.memory.used_bytes,
            mem_committed_bytes: snapshot.memory.committed_bytes,
            mem_cached_bytes: snapshot.memory.cached_bytes,
            gpu_util_pct: snapshot.gpu.utilization_pct,
            gpu_dedicated_bytes: snapshot.gpu.dedicated_used,
            gpu_shared_bytes: snapshot.gpu.shared_used,
            disk_read_bps: snapshot.disk.read_bps,
            disk_write_bps: snapshot.disk.write_bps,
            disk_active_pct: snapshot.disk.active_pct,
            net_up_bps: snapshot.network.up_bps,
            net_down_bps: snapshot.network.down_bps,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GlobalHistory {
    cap: usize,
    samples: VecDeque<GlobalSample>,
}

impl Default for GlobalHistory {
    fn default() -> Self {
        Self::new(900)
    }
}

impl GlobalHistory {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            samples: VecDeque::with_capacity(cap.min(4096)),
        }
    }

    pub fn push(&mut self, sample: GlobalSample) {
        if self.samples.len() == self.cap {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn samples(&self) -> &VecDeque<GlobalSample> {
        &self.samples
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn latest(&self) -> Option<&GlobalSample> {
        self.samples.back()
    }

    /// Samples within the last `seconds` relative to the newest sample.
    pub fn window(&self, seconds: u64) -> impl Iterator<Item = &GlobalSample> + '_ {
        let latest = self.latest().map(|s| s.t_ms).unwrap_or(0);
        let cutoff = latest.saturating_sub(seconds.saturating_mul(1000));
        self.samples.iter().filter(move |s| s.t_ms >= cutoff)
    }
}

/// Per-process minute-scale history used for inline sparklines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcPoint {
    pub t_ms: u64,
    pub cpu_pct: f32,
    pub memory_bytes: u64,
    pub gpu_pct: Option<f32>,
}

#[derive(Clone, Debug)]
struct ProcSeries {
    samples: VecDeque<ProcPoint>,
    last_seen_seq: u64,
}

#[derive(Clone, Debug)]
pub struct ProcHistory {
    cap: usize,
    prune_after_samples: u64,
    series: HashMap<ProcKey, ProcSeries>,
}

impl Default for ProcHistory {
    fn default() -> Self {
        Self::new(60, 120)
    }
}

impl ProcHistory {
    pub fn new(cap: usize, prune_after_samples: u64) -> Self {
        Self {
            cap: cap.max(1),
            prune_after_samples,
            series: HashMap::new(),
        }
    }

    pub fn record(&mut self, snapshot: &SystemSnapshot) {
        let seen_seq = snapshot.seq;
        for proc in &snapshot.processes {
            let series = self.series.entry(proc.key).or_insert_with(|| ProcSeries {
                samples: VecDeque::with_capacity(self.cap.min(256)),
                last_seen_seq: seen_seq,
            });
            if series.samples.len() == self.cap {
                series.samples.pop_front();
            }
            series.samples.push_back(ProcPoint {
                t_ms: snapshot.sampled_at_unix_ms,
                cpu_pct: proc.cpu_pct,
                memory_bytes: proc.memory_bytes,
                gpu_pct: proc.gpu_pct,
            });
            series.last_seen_seq = seen_seq;
        }
        // Prune after iterating so we do not borrow `self` twice.
        if self.prune_after_samples > 0 {
            let cutoff = seen_seq.saturating_sub(self.prune_after_samples);
            self.series.retain(|_, s| s.last_seen_seq >= cutoff);
        }
    }

    pub fn series(&self, key: &ProcKey) -> Option<impl Iterator<Item = &ProcPoint> + '_> {
        self.series.get(key).map(|s| s.samples.iter())
    }

    pub fn len(&self) -> usize {
        self.series.len()
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }
}

/// Derive a synthetic but deterministic 1 Hz history, useful for tests and
/// previewing charts without live collectors.
pub fn seed_demo_history(history: &mut GlobalHistory, now_ms: u64, points: usize) {
    let start = now_ms.saturating_sub((points as u64).saturating_mul(1000));
    for i in 0..points {
        let t = (i as f32) * 0.11;
        let cpu = 22.0 + 12.0 * (t * 0.7).sin() + 5.0 * (t * 1.9).sin();
        let mem = 0.52 + 0.04 * (t * 0.2).sin();
        let sample = GlobalSample {
            t_ms: start + (i as u64) * 1000,
            cpu_pct: cpu.clamp(0.0, 100.0),
            cpu_user_pct: (cpu * 0.78).clamp(0.0, 100.0),
            cpu_kernel_pct: (cpu * 0.22).clamp(0.0, 100.0),
            per_core_pct: Vec::new(),
            mem_used_bytes: (mem * 32.0 * 1024.0 * 1024.0 * 1024.0) as u64,
            mem_committed_bytes: (0.41 * 32.0 * 1024.0 * 1024.0 * 1024.0) as u64,
            mem_cached_bytes: (0.18 * 32.0 * 1024.0 * 1024.0 * 1024.0) as u64,
            gpu_util_pct: (18.0 + 15.0 * (t * 0.5).sin().abs()).clamp(0.0, 100.0),
            gpu_dedicated_bytes: (1.2 + 0.3 * (t * 0.3).sin().abs()) as u64 * 1024 * 1024 * 1024,
            gpu_shared_bytes: 180 * 1024 * 1024,
            disk_read_bps: (40_000_000.0 * (1.0 + (t * 0.9).sin())) as f64,
            disk_write_bps: (12_000_000.0 * (1.0 + (t * 1.3).cos())) as f64,
            disk_active_pct: (18.0 + 10.0 * (t * 0.8).sin()).clamp(0.0, 100.0),
            net_up_bps: (80_000.0 * (1.2 + (t * 1.1).sin())) as f64,
            net_down_bps: (2_800_000.0 * (1.2 + (t * 0.6).cos())) as f64,
        };
        history.push(sample);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ProcKey, ProcessInfo};

    fn sample(t_ms: u64) -> GlobalSample {
        GlobalSample {
            t_ms,
            ..Default::default()
        }
    }

    #[test]
    fn ring_buffer_evicts_oldest() {
        let mut h = GlobalHistory::new(3);
        for t in 0..5 {
            h.push(sample(t * 1000));
        }
        assert_eq!(h.len(), 3);
        let times: Vec<u64> = h.samples().iter().map(|s| s.t_ms / 1000).collect();
        assert_eq!(times, vec![2, 3, 4]);
    }

    #[test]
    fn window_filters_relative_to_latest() {
        let mut h = GlobalHistory::new(10);
        for t in 0..10 {
            h.push(sample(t * 1000));
        }
        let times: Vec<u64> = h.window(3).map(|s| s.t_ms / 1000).collect();
        // Latest is 9 s; cutoff is 6 s inclusive.
        assert_eq!(times, vec![6, 7, 8, 9]);
    }

    #[test]
    fn proc_history_tracks_and_prunes() {
        let mut h = ProcHistory::new(2, 2);
        let make = |seq: u64, pids: &[u32]| {
            let mut s = SystemSnapshot {
                seq,
                sampled_at_unix_ms: seq * 1000,
                ..Default::default()
            };
            for pid in pids {
                let mut p = ProcessInfo::default();
                p.key = ProcKey::new(*pid, 100);
                p.pid = *pid;
                p.cpu_pct = seq as f32;
                s.processes.push(p);
            }
            s
        };

        h.record(&make(1, &[10, 20]));
        h.record(&make(2, &[10, 20]));
        h.record(&make(3, &[10, 20]));
        let series: Vec<f32> = h.series(&ProcKey::new(10, 100)).unwrap().map(|p| p.cpu_pct).collect();
        assert_eq!(series, vec![2.0, 3.0]);

        // Process 20 disappears at seq 4, still retained until seq 5 (cutoff 3), pruned at seq 6? cutoff=4 -> 3 < 4 pruned.
        h.record(&make(4, &[10]));
        assert!(h.series(&ProcKey::new(20, 100)).is_some());
        h.record(&make(5, &[10]));
        assert!(h.series(&ProcKey::new(20, 100)).is_some()); // cutoff 3, last seen 3
        h.record(&make(6, &[10]));
        assert!(h.series(&ProcKey::new(20, 100)).is_none());
    }

    #[test]
    fn pid_reuse_does_not_share_series() {
        let mut h = ProcHistory::new(4, 10);
        let mut s = SystemSnapshot {
            seq: 1,
            ..Default::default()
        };
        let mut p = ProcessInfo::default();
        p.key = ProcKey::new(42, 111);
        p.pid = 42;
        s.processes.push(p);
        h.record(&s);

        s.seq = 2;
        s.processes[0].key = ProcKey::new(42, 222);
        h.record(&s);

        assert_eq!(h.series(&ProcKey::new(42, 111)).unwrap().count(), 1);
        assert_eq!(h.series(&ProcKey::new(42, 222)).unwrap().count(), 1);
    }
}
