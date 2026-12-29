//! Active network adapter throughput via `GetIfTable2`.

use std::collections::HashMap;

use tm_core::{NetworkAdapter, NetworkStats};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, MIB_IF_ROW2, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::{IfOperStatusUp, TUNNEL_TYPE_NONE};

use crate::win::from_wide_buf;

const IF_TYPE_TUNNEL: u32 = 131;
const HARDWARE_INTERFACE_FLAG: u8 = 0x01;

#[derive(Clone, Copy)]
struct PrevCounters {
    in_octets: u64,
    out_octets: u64,
    t_ms: u64,
}

pub struct NetworkCollector {
    prev: HashMap<u64, PrevCounters>,
    seen: bool,
}

impl NetworkCollector {
    pub fn new() -> Self {
        Self {
            prev: HashMap::new(),
            seen: false,
        }
    }

    pub fn sample(&mut self, now_ms: u64) -> NetworkStats {
        let rows = read_rows();
        if rows.is_empty() {
            // Keep CPU/network graphs at zero when no hardware adapter is active.
            self.prev.clear();
            return NetworkStats::default();
        }

        let mut adapters = Vec::new();
        let mut next_prev = HashMap::new();
        let mut valid = false;

        for row in &rows {
            let luid = unsafe { row.InterfaceLuid.Value };
            let name = from_wide_buf(&row.Alias);
            let description = from_wide_buf(&row.Description);
            let in_octets = row.InOctets;
            let out_octets = row.OutOctets;

            let (down_bps, up_bps) = match self.prev.get(&luid) {
                Some(prev) => {
                    let dt = now_ms.saturating_sub(prev.t_ms) as f64 / 1000.0;
                    if dt > 0.001 {
                        valid = true;
                        let down = in_octets.saturating_sub(prev.in_octets) as f64 * 8.0 / dt;
                        let up = out_octets.saturating_sub(prev.out_octets) as f64 * 8.0 / dt;
                        (down, up)
                    } else {
                        (0.0, 0.0)
                    }
                }
                None => (0.0, 0.0),
            };

            next_prev.insert(
                luid,
                PrevCounters {
                    in_octets,
                    out_octets,
                    t_ms: now_ms,
                },
            );

            adapters.push(NetworkAdapter {
                name: if name.is_empty() {
                    description.clone()
                } else {
                    name
                },
                description,
                up_bps,
                down_bps,
                total_sent_bytes: out_octets,
                total_received_bytes: in_octets,
                link_speed_bps: row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed),
            });
        }

        self.prev = next_prev;
        self.seen = true;

        adapters.sort_by(|a, b| {
            (b.up_bps + b.down_bps)
                .total_cmp(&(a.up_bps + a.down_bps))
                .then_with(|| a.name.cmp(&b.name))
        });

        let up_bps = adapters.iter().map(|a| a.up_bps).sum();
        let down_bps = adapters.iter().map(|a| a.down_bps).sum();

        NetworkStats {
            adapters,
            up_bps,
            down_bps,
            valid: valid || self.seen,
        }
    }
}

fn read_rows() -> Vec<MIB_IF_ROW2> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    let err = unsafe { GetIfTable2(&mut table) };
    if err.0 != 0 || table.is_null() {
        return Vec::new();
    }
    let mut out = Vec::new();
    unsafe {
        let count = (*table).NumEntries as usize;
        if count > 0 {
            let first = std::ptr::addr_of!((*table).Table) as *const MIB_IF_ROW2;
            let rows = std::slice::from_raw_parts(first, count);
            for row in rows {
                if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.Type == IF_TYPE_TUNNEL {
                    continue;
                }
                if row.TunnelType != TUNNEL_TYPE_NONE {
                    continue;
                }
                if row.OperStatus != IfOperStatusUp {
                    continue;
                }
                let flags = row.InterfaceAndOperStatusFlags._bitfield;
                if flags & HARDWARE_INTERFACE_FLAG == 0 {
                    continue;
                }
                out.push(*row);
            }
        }
        FreeMibTable(table as *const core::ffi::c_void);
    }
    out
}
