//! Human-readable formatting helpers. Binary units (1024) are used for
//! memory, disk, and I/O, and labelled KiB/MiB/GiB so values are unambiguous.

const BYTE_UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];

fn scaled(value: f64, base: f64, units: &[&str]) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let mut v = value.abs();
    let mut idx = 0usize;
    while v >= base && idx + 1 < units.len() {
        v /= base;
        idx += 1;
    }
    let decimals = if idx == 0 {
        0
    } else if v >= 100.0 {
        0
    } else if v >= 10.0 {
        1
    } else {
        2
    };
    format!("{sign}{v:.decimals$} {}", units[idx])
}

pub fn format_bytes(bytes: u64) -> String {
    scaled(bytes as f64, 1024.0, &BYTE_UNITS)
}

pub fn format_bytes_f64(bytes: f64) -> String {
    scaled(bytes, 1024.0, &BYTE_UNITS)
}

pub fn format_bytes_per_sec(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() {
        return "—".to_owned();
    }
    format!("{}/s", scaled(bytes_per_sec, 1024.0, &BYTE_UNITS))
}

const BIT_UNITS: [&str; 5] = ["bps", "Kbps", "Mbps", "Gbps", "Tbps"];

/// Network throughput is traditionally decimal (1 Kbps = 1000 bps).
pub fn format_bitrate(bits_per_sec: f64) -> String {
    if !bits_per_sec.is_finite() {
        return "—".to_owned();
    }
    let v = bits_per_sec.max(0.0);
    if v < 1000.0 {
        return format!("{v:.0} bps");
    }
    scaled(v, 1000.0, &BIT_UNITS)
}

pub fn format_percent(pct: f32) -> String {
    if !pct.is_finite() {
        return "—".to_owned();
    }
    format!("{:.1}%", pct.max(0.0))
}

pub fn format_freq_mhz(mhz: u32) -> String {
    if mhz == 0 {
        return "—".to_owned();
    }
    if mhz >= 1000 {
        format!("{:.2} GHz", mhz as f64 / 1000.0)
    } else {
        format!("{mhz} MHz")
    }
}

pub fn format_uptime(total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let rem = total_secs % 86_400;
    let hours = rem / 3_600;
    let minutes = (rem % 3_600) / 60;
    let seconds = rem % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// Format an integer with thousands separators (e.g. `1,234,567`).
pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let first = match s.len() % 3 {
        0 => 3,
        r => r,
    };
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && i >= first && (i - first) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format a duration in seconds as a compact age such as `2m 14s` or `3h 05m`.
pub fn format_age(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3_600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else if seconds < 86_400 {
        format!("{}h {:02}m", seconds / 3_600, (seconds % 3_600) / 60)
    } else {
        format!("{}d {:02}h", seconds / 86_400, (seconds % 86_400) / 3_600)
    }
}

/// Compact variant used inside dense table cells.
pub fn format_bps_compact(bits_per_sec: f64) -> String {
    if !bits_per_sec.is_finite() || bits_per_sec <= 0.0 {
        return "0 bps".to_owned();
    }
    if bits_per_sec < 1_000.0 {
        return format!("{:.0} bps", bits_per_sec);
    }
    let kbps = bits_per_sec / 1_000.0;
    if kbps < 1_000.0 {
        format!("{kbps:.0} Kbps")
    } else {
        let mbps = kbps / 1_000.0;
        if mbps < 100.0 {
            format!("{mbps:.1} Mbps")
        } else {
            format!("{mbps:.0} Mbps")
        }
    }
}

/// Compact byte rate for table cells.
pub fn format_bytes_per_sec_compact(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() || bytes_per_sec <= 0.0 {
        return "0 B/s".to_owned();
    }
    if bytes_per_sec < 1024.0 {
        format!("{bytes_per_sec:.0} B/s")
    } else {
        let kib = bytes_per_sec / 1024.0;
        if kib < 1024.0 {
            format!("{kib:.0} KiB/s")
        } else {
            let mib = kib / 1024.0;
            if mib < 100.0 {
                format!("{mib:.1} MiB/s")
            } else {
                format!("{mib:.0} MiB/s")
            }
        }
    }
}

/// Compact CPU percentage for dense tables: integers above 10%.
pub fn format_cpu_compact(pct: f32) -> String {
    if !pct.is_finite() || pct <= 0.0 {
        "0%".to_owned()
    } else if pct < 10.0 {
        format!("{pct:.1}%")
    } else {
        format!("{pct:.0}%")
    }
}

/// Compact memory value for dense tables (e.g. `182.4 MiB`).
pub fn format_bytes_compact(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        let kib = bytes as f64 / 1024.0;
        if kib < 1024.0 {
            format!("{kib:.1} KiB")
        } else {
            let mib = kib / 1024.0;
            if mib < 1024.0 {
                format!("{mib:.1} MiB")
            } else {
                let gib = mib / 1024.0;
                format!("{gib:.2} GiB")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_units_scale_binary() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.00 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
        assert_eq!(format_bytes(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(format_bytes(1024_i64.pow(4) as u64), "1.00 TiB");
    }

    #[test]
    fn bitrate_units_scale_decimal() {
        assert_eq!(format_bitrate(0.0), "0 bps");
        assert_eq!(format_bitrate(999.0), "999 bps");
        assert_eq!(format_bitrate(1_000.0), "1.00 Kbps");
        assert_eq!(format_bitrate(1_500_000.0), "1.50 Mbps");
        assert_eq!(format_bitrate(1_500_000_000.0), "1.50 Gbps");
    }

    #[test]
    fn percent_and_frequency() {
        assert_eq!(format_percent(12.34), "12.3%");
        assert_eq!(format_percent(-2.0), "0.0%");
        assert_eq!(format_freq_mhz(0), "—");
        assert_eq!(format_freq_mhz(800), "800 MHz");
        assert_eq!(format_freq_mhz(3400), "3.40 GHz");
    }

    #[test]
    fn uptime_and_counts() {
        assert_eq!(format_uptime(59), "00:00:59");
        assert_eq!(format_uptime(3_723), "01:02:03");
        assert_eq!(format_uptime(90_063), "1d 01:01:03");
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(999), "999");
        assert_eq!(format_count(1_234), "1,234");
        assert_eq!(format_count(1_234_567), "1,234,567");
    }

    #[test]
    fn compact_formats() {
        assert_eq!(format_cpu_compact(0.0), "0%");
        assert_eq!(format_cpu_compact(4.25), "4.2%");
        assert_eq!(format_cpu_compact(42.6), "43%");
        assert_eq!(format_bytes_compact(1536), "1.5 KiB");
        assert_eq!(format_bytes_per_sec_compact(2_621_440.0), "2.5 MiB/s");
    }
}
