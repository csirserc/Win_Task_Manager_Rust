use std::thread::sleep;
use std::time::Duration;
use tm_platform::SystemSampler;

fn main() {
    let mut sampler = SystemSampler::new();
    println!("identity: {:?}", sampler.identity());
    for i in 0..4 {
        let s = sampler.sample();
        println!(
            "\n--- sample {} (took {:.1} ms) ---",
            i + 1,
            s.sample_duration_ms
        );
        println!(
            "CPU {:.1}% user {:.1} kernel {:.1} cores {} [{}]",
            s.cpu.total_pct,
            s.cpu.user_pct,
            s.cpu.kernel_pct,
            s.cpu.logical_cores,
            s.cpu
                .per_core_pct
                .iter()
                .map(|v| format!("{v:.0}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        println!(
            "MEM {:.1}% used {:.2} GiB / {:.2} GiB commit {:.2}/{:.2} cache {:.2}",
            s.memory.percent,
            s.memory.used_bytes as f64 / 1073741824.0,
            s.memory.total_bytes as f64 / 1073741824.0,
            s.memory.committed_bytes as f64 / 1073741824.0,
            s.memory.commit_limit_bytes as f64 / 1073741824.0,
            s.memory.cached_bytes as f64 / 1073741824.0
        );
        println!(
            "GPU available={} util {:.1}% ded {:.2}/{:.2} GiB shared {:.2}/{:.2} GiB engines {} adapters {}",
            s.gpu.available,
            s.gpu.utilization_pct,
            s.gpu.dedicated_used as f64 / 1073741824.0,
            s.gpu.dedicated_total as f64 / 1073741824.0,
            s.gpu.shared_used as f64 / 1073741824.0,
            s.gpu.shared_total as f64 / 1073741824.0,
            s.gpu.engines.len(),
            s.gpu.adapters.len()
        );
        for a in &s.gpu.adapters {
            println!(
                "  GPU adapter {:?} luid={:#x} util={:.1}% ded={}/{} shared={}/{}",
                a.name, a.luid, a.utilization_pct, a.dedicated_used, a.dedicated_total, a.shared_used, a.shared_total
            );
        }
        for e in s.gpu.engines.iter().take(6) {
            println!("  engine {:#x} {} {:.1}%", e.adapter_luid, e.engine_type, e.utilization_pct);
        }
        println!(
            "DISK counters={} active {:.1}% read {:.1} MiB/s write {:.1} MiB/s devices {} volumes {}",
            s.disk.counters_available,
            s.disk.active_pct,
            s.disk.read_bps / 1048576.0,
            s.disk.write_bps / 1048576.0,
            s.disk.devices.len(),
            s.disk.volumes.len()
        );
        for d in &s.disk.devices {
            println!("  disk {:?} active {:.1}% r {:.1} w {:.1}", d.name, d.active_pct, d.read_bps, d.write_bps);
        }
        for v in &s.disk.volumes {
            println!("  volume {} {:?} {} {}/{}", v.mount_point, v.label, v.file_system, v.total_bytes, v.free_bytes);
        }
        println!(
            "NET valid={} up {:.0} bps down {:.0} bps adapters {}",
            s.network.valid,
            s.network.up_bps,
            s.network.down_bps,
            s.network.adapters.len()
        );
        for a in &s.network.adapters {
            println!("  net {:?} up {:.0} down {:.0} link {}", a.name, a.up_bps, a.down_bps, a.link_speed_bps);
        }
        println!("PROCESSES {}", s.processes.len());
        let mut procs = s.processes.clone();
        procs.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        for p in procs.iter().take(8) {
            println!(
                "  pid {:5} ppid {:?} {:28} cpu {:5.1}% mem {:8.1} MiB gpu {:?} user {:?} cmd {:?}",
                p.pid,
                p.parent_pid,
                p.name,
                p.cpu_pct,
                p.memory_bytes as f64 / 1048576.0,
                p.gpu_pct,
                p.user,
                p.command_line.as_deref().map(|c| c.chars().take(70).collect::<String>())
            );
        }
        let mut by_mem = s.processes.clone();
        by_mem.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
        for p in by_mem.iter().take(5) {
            println!(
                "  mem pid {:5} {:28} cpu {:5.1}% mem {:8.1} MiB priv {:8.1} MiB ws {:8.1} MiB",
                p.pid,
                p.name,
                p.cpu_pct,
                p.memory_bytes as f64 / 1048576.0,
                p.private_bytes as f64 / 1048576.0,
                p.working_set_bytes as f64 / 1048576.0,
            );
        }
        sleep(Duration::from_secs(1));
    }
}
