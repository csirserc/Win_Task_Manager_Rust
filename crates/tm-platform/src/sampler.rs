//! Orchestrates all collectors into one consistent `SystemSnapshot` per tick.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tm_core::{SystemIdentity, SystemSnapshot};

use crate::disk::DiskCollector;
use crate::gpu::GpuCollector;
use crate::network::NetworkCollector;
use crate::process::ProcessCollector;
use crate::system::{self, CpuCollector};

pub struct SystemSampler {
    identity: SystemIdentity,
    cpu: CpuCollector,
    disk: DiskCollector,
    gpu: GpuCollector,
    network: NetworkCollector,
    processes: ProcessCollector,
    started: Instant,
    seq: u64,
}

impl SystemSampler {
    pub fn new() -> Self {
        let identity = system::query_identity();
        let cpu = CpuCollector::new(identity.logical_cores, identity.physical_cores);
        let processes = ProcessCollector::new(identity.logical_cores);
        Self {
            identity,
            cpu,
            disk: DiskCollector::new(),
            gpu: GpuCollector::new(),
            network: NetworkCollector::new(),
            processes,
            started: Instant::now(),
            seq: 0,
        }
    }

    pub fn identity(&self) -> &SystemIdentity {
        &self.identity
    }

    pub fn refresh_identity(&mut self) -> SystemIdentity {
        self.identity = system::query_identity();
        self.identity.clone()
    }

    pub fn sample(&mut self) -> SystemSnapshot {
        self.seq = self.seq.saturating_add(1);
        let tick_start = Instant::now();
        let mono_ms = self.started.elapsed().as_millis() as u64;
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let perf = system::query_perf_info();
        let mut cpu = self.cpu.sample();
        if let Some(p) = perf {
            cpu.process_count = p.process_count;
            cpu.thread_count = p.thread_count;
            cpu.handle_count = p.handle_count;
        }
        cpu.uptime_secs = system::uptime_secs();
        cpu.logical_cores = self.identity.logical_cores;
        cpu.physical_cores = self.identity.physical_cores;

        let memory = system::sample_memory(perf);
        let gpu_sample = self.gpu.sample();
        let disk = self.disk.sample();
        let network = self.network.sample(mono_ms);
        let processes = self.processes.sample(mono_ms, &gpu_sample.by_pid, gpu_sample.stats.available);

        let sample_duration_ms = tick_start.elapsed().as_secs_f32() * 1000.0;

        SystemSnapshot {
            seq: self.seq,
            sampled_at_unix_ms: unix_ms,
            sample_duration_ms,
            identity: self.identity.clone(),
            cpu,
            memory,
            gpu: gpu_sample.stats,
            disk,
            network,
            processes,
        }
    }
}

impl Default for SystemSampler {
    fn default() -> Self {
        Self::new()
    }
}
