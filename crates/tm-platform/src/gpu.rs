//! GPU utilisation and memory sampling via PDH GPU counters plus DXGI
//! adapter metadata for names and memory capacities.

use std::collections::HashMap;

use tm_core::{GpuAdapter, GpuEngine, GpuStats};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
};

use crate::pdh::{PdhCounter, PdhQuery};
use crate::win::from_wide_buf;

#[derive(Clone, Debug)]
struct DxgiAdapter {
    name: String,
    luid: u64,
    dedicated_total: u64,
    shared_total: u64,
}

#[derive(Clone, Debug, Default)]
struct ParsedInstance {
    pid: Option<u32>,
    luid: Option<u64>,
    engine_type: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessGpuUsage {
    pub util_pct: f32,
    pub memory_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct GpuSample {
    pub stats: GpuStats,
    pub by_pid: HashMap<u32, ProcessGpuUsage>,
}

pub struct GpuCollector {
    query: Option<PdhQuery>,
    engine_util: Option<PdhCounter>,
    adapter_dedicated: Option<PdhCounter>,
    adapter_shared: Option<PdhCounter>,
    process_dedicated: Option<PdhCounter>,
    process_shared: Option<PdhCounter>,
    dxgi_adapters: Vec<DxgiAdapter>,
}

impl GpuCollector {
    pub fn new() -> Self {
        let dxgi_adapters = enumerate_dxgi_adapters();
        let query = PdhQuery::new();
        let mut collector = Self {
            query: None,
            engine_util: None,
            adapter_dedicated: None,
            adapter_shared: None,
            process_dedicated: None,
            process_shared: None,
            dxgi_adapters,
        };
        if let Some(q) = query {
            let engine_util = q.add_counter(r"\GPU Engine(*)\Utilization Percentage");
            let adapter_dedicated = q.add_counter(r"\GPU Adapter Memory(*)\Dedicated Usage");
            let adapter_shared = q.add_counter(r"\GPU Adapter Memory(*)\Shared Usage");
            let process_dedicated = q.add_counter(r"\GPU Process Memory(*)\Dedicated Usage");
            let process_shared = q.add_counter(r"\GPU Process Memory(*)\Shared Usage");
            let any = engine_util.is_some()
                || adapter_dedicated.is_some()
                || process_dedicated.is_some();
            if any {
                collector.query = Some(q);
                collector.engine_util = engine_util;
                collector.adapter_dedicated = adapter_dedicated;
                collector.adapter_shared = adapter_shared;
                collector.process_dedicated = process_dedicated;
                collector.process_shared = process_shared;
            }
        }
        collector
    }

    pub fn sample(&mut self) -> GpuSample {
        let Some(query) = &self.query else {
            return GpuSample::default();
        };
        let collected = query.collect();

        let engines = self.engine_util.map(|c| c.values()).unwrap_or_default();
        let adapter_ded = self.adapter_dedicated.map(|c| c.values()).unwrap_or_default();
        let adapter_shr = self.adapter_shared.map(|c| c.values()).unwrap_or_default();
        let proc_ded = self.process_dedicated.map(|c| c.values()).unwrap_or_default();
        let proc_shr = self.process_shared.map(|c| c.values()).unwrap_or_default();

        let available = !engines.is_empty() || !adapter_ded.is_empty() || !proc_ded.is_empty();
        if !collected && !available {
            return GpuSample::default();
        }
        if !available {
            return GpuSample::default();
        }

        // Aggregate engine utilisation per process and per (adapter, engine type).
        let mut by_pid: HashMap<u32, ProcessGpuUsage> = HashMap::new();
        let mut engines_agg: HashMap<(u64, String), f32> = HashMap::new();
        let mut adapters_agg: HashMap<u64, f32> = HashMap::new();
        let mut engine_luids: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut total_engine_util = 0.0f32;

        for (instance, value) in &engines {
            let parsed = parse_instance(instance);
            let util = (*value as f32).clamp(0.0, 100.0);
            if let Some(luid) = parsed.luid {
                engine_luids.insert(luid);
            }
            if util <= 0.0 {
                continue;
            }
            if let Some(pid) = parsed.pid {
                let entry = by_pid.entry(pid).or_default();
                entry.util_pct += util;
            }
            if let Some(luid) = parsed.luid {
                let engine_type = parsed
                    .engine_type
                    .clone()
                    .unwrap_or_else(|| "Other".to_owned());
                *engines_agg.entry((luid, engine_type)).or_default() += util;
                *adapters_agg.entry(luid).or_default() += util;
                total_engine_util += util;
            }
        }

        // Memory counters.
        let mut adapter_dedicated: HashMap<u64, u64> = HashMap::new();
        let mut adapter_shared: HashMap<u64, u64> = HashMap::new();
        let mut adapter_mem_luids: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for (instance, value) in &adapter_ded {
            if let Some(luid) = parse_instance(instance).luid {
                adapter_mem_luids.insert(luid);
                *adapter_dedicated.entry(luid).or_default() += value.max(0.0) as u64;
            }
        }
        for (instance, value) in &adapter_shr {
            if let Some(luid) = parse_instance(instance).luid {
                adapter_mem_luids.insert(luid);
                *adapter_shared.entry(luid).or_default() += value.max(0.0) as u64;
            }
        }
        let active_luids: std::collections::HashSet<u64> = engine_luids
            .union(&adapter_mem_luids)
            .copied()
            .collect();
        for (instance, value) in &proc_ded {
            if let Some(pid) = parse_instance(instance).pid {
                by_pid.entry(pid).or_default().memory_bytes += value.max(0.0) as u64;
            }
        }
        for (instance, value) in &proc_shr {
            if let Some(pid) = parse_instance(instance).pid {
                by_pid.entry(pid).or_default().memory_bytes += value.max(0.0) as u64;
            }
        }
        for usage in by_pid.values_mut() {
            usage.util_pct = usage.util_pct.clamp(0.0, 100.0);
        }

        // Adapter list: start from DXGI, keeping only adapters that actually
        // have PDH activity and real hardware metadata. DXGI often exposes
        // extra software/duplicate adapters that Task Manager does not show.
        let mut adapters: Vec<GpuAdapter> = Vec::new();
        let mut seen_luids: Vec<u64> = Vec::new();
        for dx in &self.dxgi_adapters {
            let has_activity = active_luids.contains(&dx.luid);
            let has_substance = dx.dedicated_total > 0
                || adapters_agg.get(&dx.luid).copied().unwrap_or(0.0) > 0.2
                || adapter_dedicated.get(&dx.luid).copied().unwrap_or(0) > 0
                || adapter_shared.get(&dx.luid).copied().unwrap_or(0) > 0;
            if !(has_activity && has_substance) {
                continue;
            }
            seen_luids.push(dx.luid);
            adapters.push(GpuAdapter {
                name: dx.name.clone(),
                luid: dx.luid,
                utilization_pct: adapters_agg.get(&dx.luid).copied().unwrap_or(0.0).min(100.0),
                dedicated_used: adapter_dedicated.get(&dx.luid).copied().unwrap_or(0),
                dedicated_total: dx.dedicated_total,
                shared_used: adapter_shared.get(&dx.luid).copied().unwrap_or(0),
                shared_total: dx.shared_total,
            });
        }
        let mut extra_luids: Vec<u64> = active_luids
            .iter()
            .copied()
            .filter(|l| {
                !seen_luids.contains(l)
                    && (adapters_agg.get(l).copied().unwrap_or(0.0) > 0.5
                        || adapter_dedicated.get(l).copied().unwrap_or(0) > 0)
            })
            .collect();
        extra_luids.sort_unstable();
        for (i, luid) in extra_luids.into_iter().enumerate() {
            adapters.push(GpuAdapter {
                name: format!("GPU {}", i + 1),
                luid,
                utilization_pct: adapters_agg.get(&luid).copied().unwrap_or(0.0).min(100.0),
                dedicated_used: adapter_dedicated.get(&luid).copied().unwrap_or(0),
                dedicated_total: 0,
                shared_used: adapter_shared.get(&luid).copied().unwrap_or(0),
                shared_total: 0,
            });
        }
        adapters.sort_by(|a, b| {
            b.dedicated_total
                .cmp(&a.dedicated_total)
                .then_with(|| a.luid.cmp(&b.luid))
        });

        let mut engine_list: Vec<GpuEngine> = engines_agg
            .into_iter()
            .map(|((luid, engine_type), util)| GpuEngine {
                adapter_luid: luid,
                engine_type,
                utilization_pct: util.min(100.0),
            })
            .collect();
        engine_list.sort_by(|a, b| {
            b.utilization_pct
                .total_cmp(&a.utilization_pct)
                .then_with(|| a.engine_type.cmp(&b.engine_type))
        });

        let used_luids: std::collections::HashSet<u64> = adapters.iter().map(|a| a.luid).collect();
        let stats = GpuStats {
            available: !adapters.is_empty() || !engine_list.is_empty(),
            utilization_pct: total_engine_util.clamp(0.0, 100.0),
            dedicated_used: adapters.iter().map(|a| a.dedicated_used).sum(),
            dedicated_total: adapters.iter().map(|a| a.dedicated_total).sum(),
            shared_used: adapters.iter().map(|a| a.shared_used).sum(),
            shared_total: adapters.iter().map(|a| a.shared_total).sum(),
            engines: engine_list
                .into_iter()
                .filter(|e| used_luids.contains(&e.adapter_luid))
                .collect(),
            adapters,
        };

        GpuSample { stats, by_pid }
    }
}

fn enumerate_dxgi_adapters() -> Vec<DxgiAdapter> {
    let mut out = Vec::new();
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(_) => return out,
    };
    for index in 0..16u32 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let name = from_wide_buf(&desc.Description);
        let luid = ((desc.AdapterLuid.HighPart as u32 as u64) << 32)
            | desc.AdapterLuid.LowPart as u64;
        out.push(DxgiAdapter {
            name: if name.is_empty() {
                format!("GPU {}", index + 1)
            } else {
                name
            },
            luid,
            dedicated_total: desc.DedicatedVideoMemory as u64,
            shared_total: desc.SharedSystemMemory as u64,
        });
    }
    out
}

/// Parse PDH GPU instance names such as:
/// `pid_1234_luid_0x00000000_0x0000D1E5_phys_0_eng_0_engtype_3D`
/// or `luid_0x00000000_0x0000D1E5_phys_0`.
fn parse_instance(name: &str) -> ParsedInstance {
    let tokens: Vec<&str> = name.split('_').collect();
    let mut parsed = ParsedInstance::default();
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "pid" if i + 1 < tokens.len() => {
                parsed.pid = tokens[i + 1].parse::<u32>().ok();
                i += 2;
            }
            "luid" if i + 2 < tokens.len() => {
                let high = parse_hex_u32(tokens[i + 1]);
                let low = parse_hex_u32(tokens[i + 2]);
                if let (Some(high), Some(low)) = (high, low) {
                    parsed.luid = Some(((high as u64) << 32) | low as u64);
                }
                i += 3;
            }
            "engtype" if i + 1 < tokens.len() => {
                parsed.engine_type = Some(tokens[i + 1..].join("_"));
                break;
            }
            _ => i += 1,
        }
    }
    parsed
}

fn parse_hex_u32(s: &str) -> Option<u32> {
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u32::from_str_radix(s, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_engine_instance() {
        let p = parse_instance("pid_4321_luid_0x00000000_0x0000D1E5_phys_0_eng_0_engtype_3D");
        assert_eq!(p.pid, Some(4321));
        assert_eq!(p.luid, Some(0xD1E5));
        assert_eq!(p.engine_type.as_deref(), Some("3D"));
    }

    #[test]
    fn parses_engine_type_with_underscore() {
        let p = parse_instance("pid_7_luid_0x00000001_0x00000002_phys_0_eng_0_engtype_Video_Decode");
        assert_eq!(p.pid, Some(7));
        assert_eq!(p.luid, Some((1u64 << 32) | 2));
        assert_eq!(p.engine_type.as_deref(), Some("Video_Decode"));
    }

    #[test]
    fn parses_adapter_memory_instance() {
        let p = parse_instance("luid_0x00000000_0x0000ABCD_phys_0");
        assert_eq!(p.pid, None);
        assert_eq!(p.luid, Some(0xABCD));
        assert_eq!(p.engine_type, None);
    }
}
