//! Overview dashboard: five KPI gauges, CPU activity chart, system summary,
//! top processes and storage volumes.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Layout, Pos2,
    Rect, Response, RichText, Sense, Ui, Vec2,
};
use tm_core::units::*;
use tm_core::{GlobalHistory, GlobalSample, ProcessInfo, SystemSnapshot};

use crate::app::{Page, TaskManagerApp};
use crate::icons::{Icon, paint_icon};
use crate::pages::{self, SeriesSpec};
use crate::theme::Palette;
use crate::widgets::{self, ButtonKind};

struct Kpi {
    icon: Icon,
    label: &'static str,
    color: Color32,
    fraction: f32,
    value: String,
    caption: &'static str,
    footer: [String; 2],
    /// (up, down) rates for the Network card, rendered with painted arrows
    /// instead of unicode glyphs.
    net_rates: Option<(String, String)>,
}

pub fn show(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snapshot: Option<&SystemSnapshot>,
    history: &GlobalHistory,
) {
    let Some(snap) = snapshot else {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            widgets::spinner(ui, 34.0, pal.accent, pal);
            ui.add_space(12.0);
            ui.label(RichText::new("Collecting the first sample…").size(14.0).color(pal.text));
            ui.label(
                RichText::new("CPU, memory, disk, GPU and network counters are being primed.")
                    .size(12.0)
                    .color(pal.muted),
            );
        });
        return;
    };

    egui::ScrollArea::vertical()
        .id_salt("overview_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // ---- KPI gauge cards -----------------------------------------
            let kpis = build_kpis(snap, pal);
            widgets::responsive_cells(ui, 190.0, 12.0, kpis.len(), |ui, idx, _w| {
                let cell_w = ui.available_width();
                kpi_card(ui, cell_w, &kpis[idx], pal);
            });

            ui.add_space(widgets::SECTION_GAP);

            // ---- CPU activity chart + system card ------------------------
            let avail = ui.available_width();
            let gap = widgets::SECTION_GAP;
            let left_w = ((avail - gap) * 0.60).floor().max(360.0);
            let right_w = (avail - gap - left_w).max(260.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 10.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        activity_card(app, ui, left_w, pal, snap, history);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 10.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        system_card(ui, right_w, pal, snap);
                    },
                );
            });

            ui.add_space(widgets::SECTION_GAP);

            // ---- Top processes + storage --------------------------------
            let left_w = ((avail - gap) * 0.58).floor().max(360.0);
            let right_w = (avail - gap - left_w).max(260.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 10.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        top_processes_card(app, ui, left_w, pal, snap);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 10.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        storage_card(ui, right_w, pal, snap);
                    },
                );
            });
        });
}

fn build_kpis(s: &SystemSnapshot, pal: &Palette) -> Vec<Kpi> {
    let mut kpis = Vec::with_capacity(5);

    // CPU
    let logical = s.cpu.logical_cores.max(1);
    let physical = s.cpu.physical_cores.unwrap_or(logical as u32);
    kpis.push(Kpi {
        icon: Icon::Cpu,
        label: "CPU",
        color: pal.cpu,
        fraction: s.cpu.total_pct / 100.0,
        value: format!("{:.0}%", s.cpu.total_pct.clamp(0.0, 100.0)),
        caption: "utilization",
        footer: [
            format!("{physical} cores · {logical} threads"),
            format!("{}", format_freq_mhz(s.cpu.current_mhz)),
        ],
        net_rates: None,
    });

    // Memory
    kpis.push(Kpi {
        icon: Icon::Memory,
        label: "Memory",
        color: pal.mem,
        fraction: s.memory.percent / 100.0,
        value: format!("{:.0}%", s.memory.percent.clamp(0.0, 100.0)),
        caption: "in use",
        footer: [
            format!(
                "{} of {}",
                format_bytes_compact(s.memory.used_bytes),
                format_bytes_compact(s.memory.total_bytes)
            ),
            format!("{} available", format_bytes_compact(s.memory.available_bytes)),
        ],
        net_rates: None,
    });

    // GPU
    if s.gpu.available {
        let adapter = s
            .gpu
            .adapters
            .iter()
            .max_by(|a, b| a.utilization_pct.total_cmp(&b.utilization_pct))
            .or_else(|| s.gpu.adapters.first());
        let name = adapter.map(|a| a.name.as_str()).unwrap_or("GPU");
        let (used, total) = if s.gpu.dedicated_total > 0 {
            (s.gpu.dedicated_used, s.gpu.dedicated_total)
        } else if let Some(a) = adapter {
            (a.dedicated_used, a.dedicated_total)
        } else {
            (0, 0)
        };
        kpis.push(Kpi {
            icon: Icon::Gpu,
            label: "GPU",
            color: pal.gpu,
            fraction: s.gpu.utilization_pct / 100.0,
            value: format!("{:.0}%", s.gpu.utilization_pct.clamp(0.0, 100.0)),
            caption: "utilization",
            footer: [
                widgets::truncate(name, 24),
                if total > 0 {
                    format!("{} / {} VRAM", format_bytes_compact(used), format_bytes_compact(total))
                } else {
                    format!("{} in use", format_bytes_compact(used))
                },
            ],
            net_rates: None,
        });
    } else {
        kpis.push(Kpi {
            icon: Icon::Gpu,
            label: "GPU",
            color: pal.gpu,
            fraction: 0.0,
            value: "—".to_owned(),
            caption: "unavailable",
            footer: ["No GPU counters".to_owned(), "exposed by Windows".to_owned()],
            net_rates: None,
        });
    }

    // Disk
    if s.disk.counters_available {
        kpis.push(Kpi {
            icon: Icon::Disk,
            label: "Disk",
            color: pal.disk,
            fraction: s.disk.active_pct / 100.0,
            value: format!("{:.0}%", s.disk.active_pct.clamp(0.0, 100.0)),
            caption: "active time",
            footer: [
                format!(
                    "R {} · W {}",
                    format_bytes_per_sec_compact(s.disk.read_bps),
                    format_bytes_per_sec_compact(s.disk.write_bps)
                ),
                format!("{} disk{}", s.disk.devices.len(), if s.disk.devices.len() == 1 { "" } else { "s" }),
            ],
            net_rates: None,
        });
    } else {
        kpis.push(Kpi {
            icon: Icon::Disk,
            label: "Disk",
            color: pal.disk,
            fraction: 0.0,
            value: "—".to_owned(),
            caption: "unavailable",
            footer: ["Disk counters".to_owned(), "not available".to_owned()],
            net_rates: None,
        });
    }

    // Network
    if s.network.valid && !s.network.adapters.is_empty() {
        let link = s
            .network
            .adapters
            .iter()
            .map(|a| a.link_speed_bps)
            .filter(|v| *v > 0)
            .max()
            .unwrap_or(0);
        let scale = if link > 0 { link as f64 } else { 1_000_000_000.0 };
        let total = s.network.up_bps + s.network.down_bps;
        kpis.push(Kpi {
            icon: Icon::Network,
            label: "Network",
            color: pal.net_down,
            fraction: (total / scale) as f32,
            value: format_bps_compact(total),
            caption: "throughput",
            footer: [
                "Up and down rates".to_owned(),
                if link > 0 {
                    format!("of {} link", format_bps_compact(link as f64))
                } else {
                    format!("{} adapter{}", s.network.adapters.len(), if s.network.adapters.len() == 1 { "" } else { "s" })
                },
            ],
            net_rates: Some((
                format_bps_compact(s.network.up_bps),
                format_bps_compact(s.network.down_bps),
            )),
        });
    } else {
        kpis.push(Kpi {
            icon: Icon::Network,
            label: "Network",
            color: pal.net_down,
            fraction: 0.0,
            value: "—".to_owned(),
            caption: "no adapter",
            footer: ["No active network".to_owned(), "adapter detected".to_owned()],
            net_rates: None,
        });
    }

    kpis
}

fn kpi_card(ui: &mut Ui, width: f32, kpi: &Kpi, pal: &Palette) {
    let fraction = if kpi.fraction.is_finite() { kpi.fraction.clamp(0.0, 1.0) } else { 0.0 };
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(40.0));
        ui.set_min_height(232.0);
        ui.spacing_mut().item_spacing.y = 0.0;

        // Header: soft pastel icon tile + label.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(9), Palette::soft(kpi.color, 0.14));
            paint_icon(
                ui.painter(),
                Rect::from_center_size(r.center(), Vec2::splat(17.0)),
                kpi.icon,
                kpi.color,
                1.15,
            );
            ui.label(
                RichText::new(kpi.label)
                    .font(crate::theme::font_title_small(14.0))
                    .color(pal.text),
            );
        });

        // Gauge, centred, with room to breathe.
        ui.add_space(6.0);
        let gauge_size = (ui.available_width() * 0.72).clamp(104.0, 128.0);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), gauge_size),
            Layout::top_down(Align::Center),
            |ui| {
                widgets::radial_gauge(
                    ui,
                    gauge_size,
                    fraction,
                    kpi.color,
                    &kpi.value,
                    Some(kpi.caption),
                    pal,
                );
            },
        );

        // Footer: two centred lines; the Network card shows painted
        // up/down arrows with the rates instead of glyph text.
        ui.add_space(8.0);
        if let Some((up, down)) = &kpi.net_rates {
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(12.0)),
                        Icon::ArrowUp,
                        pal.net_up,
                        1.15,
                    );
                    ui.label(RichText::new(up).size(12.0).color(pal.text));
                    ui.label(RichText::new("·").size(12.0).color(pal.faint));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(12.0)),
                        Icon::ArrowDown,
                        pal.net_down,
                        1.15,
                    );
                    ui.label(RichText::new(down).size(12.0).color(pal.text));
                });
                ui.label(
                    RichText::new(&kpi.footer[1])
                        .font(crate::theme::font_body_medium(11.5))
                        .color(pal.muted),
                );
            });
        } else {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(
                    egui::Label::new(RichText::new(&kpi.footer[0]).size(12.0).color(pal.text))
                        .truncate()
                        .wrap_mode(egui::TextWrapMode::Truncate),
                )
                .on_hover_text(&kpi.footer[0]);
                ui.add(
                    egui::Label::new(
                        RichText::new(&kpi.footer[1])
                            .font(crate::theme::font_body_medium(11.5))
                            .color(pal.muted),
                    )
                    .truncate()
                    .wrap_mode(egui::TextWrapMode::Truncate),
                )
                .on_hover_text(&kpi.footer[1]);
            });
        }
    });
}

fn activity_card(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    width: f32,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
) {
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(40.0));
        let mut range = app.overview_range_secs;
        widgets::card_header(
            ui,
            "CPU activity",
            Some("Total processor utilization over time"),
            pal,
            |ui| {
                if pages::range_selector(ui, &mut range, pal) {
                    app.overview_range_secs = range;
                }
                widgets::legend_chip(ui, pal.cpu, "Total CPU", pal);
            },
        );
        ui.add_space(8.0);
        let spec = [SeriesSpec::new("CPU", pal.cpu, |s: &GlobalSample| s.cpu_pct)];
        let chart = pages::history_chart(
            history,
            range,
            224.0,
            |v| format!("{v:.0}%"),
            &spec,
            false,
            0.0,
            10.0,
            100.0,
        );
        chart.show(ui, pal);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            mini_metric(ui, pal, "Now", &format_percent(snap.cpu.total_pct), pal.cpu);
            mini_metric(ui, pal, "User", &format_percent(snap.cpu.user_pct), pal.accent);
            mini_metric(ui, pal, "Kernel", &format_percent(snap.cpu.kernel_pct), pal.warn);
            mini_metric(ui, pal, "Speed", &format_freq_mhz(snap.cpu.current_mhz), pal.muted);
        });
    });
}

fn mini_metric(ui: &mut Ui, pal: &Palette, label: &str, value: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.5, color);
        ui.label(RichText::new(label).size(11.5).color(pal.muted));
        ui.label(RichText::new(value).size(12.0).color(pal.text));
    });
}

fn system_card(ui: &mut Ui, width: f32, pal: &Palette, s: &SystemSnapshot) {
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(40.0));
        widgets::card_header(ui, "System", Some("Device and operating system"), pal, |_ui| {});
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 5.0;
        widgets::kv(ui, "Device", &s.identity.hostname, pal);
        let os = format!(
            "{} {}",
            s.identity.os_name,
            if s.identity.os_build.is_empty() { String::new() } else { format!("(build {})", s.identity.os_build) }
        );
        widgets::kv(ui, "Windows", os.trim(), pal);
        widgets::kv(ui, "Processor", &s.identity.cpu_brand, pal);
        let logical = s.identity.logical_cores.max(1);
        let cores = match s.identity.physical_cores {
            Some(p) => format!("{p} physical · {logical} logical"),
            None => format!("{logical} logical"),
        };
        widgets::kv(ui, "Cores", &cores, pal);
        widgets::kv(ui, "Memory", &format_bytes(s.identity.total_memory_bytes), pal);
        let gpu_name = s
            .gpu
            .adapters
            .first()
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "Not detected".to_owned());
        widgets::kv(ui, "Graphics", &gpu_name, pal);
        widgets::kv(ui, "Uptime", &format_uptime(s.cpu.uptime_secs), pal);
        widgets::kv(ui, "Processes", &format_count(s.processes.len() as u64), pal);
        widgets::kv(ui, "Threads", &format_count(s.cpu.thread_count as u64), pal);
        widgets::kv(ui, "Handles", &format_count(s.cpu.handle_count as u64), pal);
    });
}

fn top_processes_card(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    width: f32,
    pal: &Palette,
    snap: &SystemSnapshot,
) {
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(40.0));
        let mut open = false;
        widgets::card_header(
            ui,
            "Top processes",
            Some("Highest CPU usage right now"),
            pal,
            |ui| {
                if widgets::button_ex(ui, "All processes", Some(Icon::Processes), ButtonKind::Ghost, pal, true).clicked() {
                    open = true;
                }
            },
        );
        ui.add_space(6.0);

        let mut procs: Vec<&ProcessInfo> = snap.processes.iter().collect();
        procs.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes))
        });
        let top: Vec<&ProcessInfo> = procs.into_iter().take(6).collect();
        if top.is_empty() {
            ui.label(RichText::new("No processes reported.").size(12.0).color(pal.muted));
        }
        let mut clicked: Option<tm_core::ProcKey> = None;
        for (i, p) in top.iter().enumerate() {
            if i > 0 {
                ui.add_space(1.0);
            }
            if top_process_row(ui, p, pal).clicked() {
                clicked = Some(p.key);
            }
        }
        if open {
            app.page = Page::Processes;
        }
        if let Some(key) = clicked {
            app.selected_proc = Some(key);
            app.detail_open = true;
            app.page = Page::Processes;
        }
    });
}

fn top_process_row(ui: &mut Ui, p: &ProcessInfo, pal: &Palette) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(8), pal.card_hover);
    }
    let icon_rect = Rect::from_center_size(Pos2::new(rect.left() + 15.0, rect.center().y), Vec2::splat(22.0));
    pages::paint_proc_icon(painter, icon_rect, p.display_name(), pal);
    painter.text(
        Pos2::new(rect.left() + 34.0, rect.center().y - 7.0),
        Align2::LEFT_CENTER,
        widgets::truncate(p.display_name(), 28),
        FontId::new(12.5, FontFamily::Proportional),
        pal.text,
    );
    painter.text(
        Pos2::new(rect.left() + 34.0, rect.center().y + 7.0),
        Align2::LEFT_CENTER,
        format!("PID {}", p.pid),
        FontId::new(10.0, FontFamily::Monospace),
        pal.faint,
    );

    let right = rect.right() - 6.0;
    painter.text(
        Pos2::new(right, rect.center().y),
        Align2::RIGHT_CENTER,
        format_cpu_compact(p.cpu_pct),
        FontId::new(12.0, FontFamily::Monospace),
        pal.text,
    );
    let bar_w = 96.0f32.min((rect.width() * 0.28).max(40.0));
    let bar_rect = Rect::from_center_size(
        Pos2::new(right - 52.0 - 8.0 - bar_w * 0.5, rect.center().y),
        Vec2::new(bar_w, 6.0),
    );
    if bar_rect.left() > rect.left() + 150.0 {
        painter.rect_filled(bar_rect, CornerRadius::same(3), pal.track);
        let f = (p.cpu_pct / 100.0).clamp(0.0, 1.0);
        if f > 0.0 {
            let fill = Rect::from_min_size(bar_rect.min, Vec2::new((bar_w * f).max(3.0), 6.0));
            painter.rect_filled(fill, CornerRadius::same(3), pal.cpu);
        }
    }
    resp
}

fn storage_card(ui: &mut Ui, width: f32, pal: &Palette, snap: &SystemSnapshot) {
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(40.0));
        let count = snap.disk.volumes.len();
        widgets::card_header(
            ui,
            "Storage",
            Some(&format!("{count} mounted volume{}", if count == 1 { "" } else { "s" })),
            pal,
            |_ui| {},
        );
        ui.add_space(8.0);
        if snap.disk.volumes.is_empty() {
            ui.label(RichText::new("No mounted volumes found.").size(12.0).color(pal.muted));
            return;
        }
        for (i, v) in snap.disk.volumes.iter().take(5).enumerate() {
            if i > 0 {
                ui.add_space(10.0);
            }
            let used = v.total_bytes.saturating_sub(v.free_bytes);
            let frac = if v.total_bytes > 0 {
                used as f32 / v.total_bytes as f32
            } else {
                0.0
            };
            let color = if frac >= 0.92 {
                pal.danger
            } else if frac >= 0.80 {
                pal.warn
            } else {
                pal.accent
            };
            ui.horizontal(|ui| {
                let title = if v.label.is_empty() || v.label == v.mount_point {
                    v.mount_point.clone()
                } else {
                    format!("{}  {}", v.mount_point, v.label)
                };
                ui.add(
                    egui::Label::new(RichText::new(widgets::truncate(&title, 26)).size(12.5).color(pal.text))
                        .truncate()
                        .wrap_mode(egui::TextWrapMode::Truncate),
                )
                .on_hover_text(&title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{} free of {}",
                                format_bytes_compact(v.free_bytes),
                                format_bytes_compact(v.total_bytes)
                            ))
                            .size(11.5)
                            .color(pal.muted),
                        )
                        .truncate()
                        .wrap_mode(egui::TextWrapMode::Truncate),
                    );
                });
            });
            ui.add_space(2.0);
            widgets::meter(ui, ui.available_width(), 8.0, frac, color, pal);
            ui.add_space(4.0);
        }
    });
}
