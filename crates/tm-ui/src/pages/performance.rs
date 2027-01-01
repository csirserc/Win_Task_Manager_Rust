//! Performance page: CPU, Memory, GPU, Disk and Network tabs with live charts,
//! detailed statistics and per-core / per-adapter breakdowns.

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Layout, Margin,
    Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use tm_core::units::*;
use tm_core::{GlobalHistory, GlobalSample, SystemSnapshot};

use crate::app::{PerfTab, TaskManagerApp};
use crate::charts;
use crate::icons::{Icon, paint_icon};
use crate::pages::{self, SeriesSpec};
use crate::theme::{Palette, mix};
use crate::widgets;

fn axis_pct(v: f32) -> String {
    format!("{v:.0}%")
}

fn axis_gib(v: f32) -> String {
    format!("{v:.1} GiB")
}

fn axis_mib_s(v: f32) -> String {
    if v >= 100.0 {
        format!("{v:.0} MiB/s")
    } else {
        format!("{v:.1} MiB/s")
    }
}

fn axis_mbps(v: f32) -> String {
    if v >= 100.0 {
        format!("{v:.0} Mbps")
    } else if v >= 10.0 {
        format!("{v:.1} Mbps")
    } else {
        format!("{v:.2} Mbps")
    }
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
            ui.label(RichText::new("Waiting for performance counters…").size(14.0).color(pal.text));
        });
        return;
    };

    // ---- Tab bar + range selector -------------------------------------
    ui.horizontal(|ui| {
        let mut idx = match app.perf_tab {
            PerfTab::Cpu => 0,
            PerfTab::Memory => 1,
            PerfTab::Gpu => 2,
            PerfTab::Disk => 3,
            PerfTab::Network => 4,
        };
        if widgets::segmented(
            ui,
            &["CPU", "Memory", "GPU", "Disk", "Network"],
            &mut idx,
            pal,
            None,
        ) {
            app.perf_tab = match idx {
                0 => PerfTab::Cpu,
                1 => PerfTab::Memory,
                2 => PerfTab::Gpu,
                3 => PerfTab::Disk,
                _ => PerfTab::Network,
            };
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut range = app.perf_range_secs;
            if pages::range_selector(ui, &mut range, pal) {
                app.perf_range_secs = range;
            }
            ui.label(RichText::new("Window").size(11.5).color(pal.muted));
        });
    });
    ui.add_space(4.0);

    let range = app.perf_range_secs;
    egui::ScrollArea::vertical()
        .id_salt("perf_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match app.perf_tab {
                PerfTab::Cpu => cpu_tab(ui, pal, snap, history, range),
                PerfTab::Memory => memory_tab(ui, pal, snap, history, range),
                PerfTab::Gpu => gpu_tab(app, ui, pal, snap, history, range),
                PerfTab::Disk => disk_tab(ui, pal, snap, history, range),
                PerfTab::Network => network_tab(ui, pal, snap, history, range),
            }
            ui.add_space(6.0);
        });
}

// ---------------------------------------------------------------------------
// Shared building blocks
// ---------------------------------------------------------------------------

fn card(ui: &mut Ui, width: f32, pal: &Palette, add: impl FnOnce(&mut Ui)) {
    widgets::card(ui, pal, |ui| {
        ui.set_width((width - 40.0).max(30.0));
        add(ui);
    });
}

/// Two columns whose widths are proportional to `left_frac`.
fn split(
    ui: &mut Ui,
    left_frac: f32,
    gap: f32,
    left: impl FnOnce(&mut Ui, f32),
    right: impl FnOnce(&mut Ui, f32),
) {
    let avail = ui.available_width();
    let left_w = ((avail - gap) * left_frac).floor().max(200.0);
    let right_w = (avail - gap - left_w).max(180.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.allocate_ui_with_layout(Vec2::new(left_w, 10.0), Layout::top_down(Align::Min), |ui| {
            left(ui, left_w);
        });
        ui.allocate_ui_with_layout(Vec2::new(right_w, 10.0), Layout::top_down(Align::Min), |ui| {
            right(ui, right_w);
        });
    });
}

type Stat = (&'static str, String, Option<String>);

fn stat_grid(ui: &mut Ui, pal: &Palette, stats: &[Stat]) {
    widgets::responsive_cells(ui, 168.0, 10.0, stats.len(), |ui, i, _w| {
        let (label, value, sub) = &stats[i];
        pages::stat_tile(ui, label, value, sub.as_deref(), pal);
    });
}

fn small_metric_row(ui: &mut Ui, pal: &Palette, items: &[(&str, String, Color32)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(18.0, 4.0);
        for (label, value, color) in items {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, *color);
                ui.label(RichText::new(*label).size(11.5).color(pal.muted));
                ui.label(RichText::new(value).size(12.0).color(pal.text));
            });
        }
    });
}

// ---------------------------------------------------------------------------
// CPU
// ---------------------------------------------------------------------------

fn cpu_tab(
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
    range: u64,
) {
    let cpu = &snap.cpu;

    split(
        ui,
        0.62,
        12.0,
        |ui, w| {
            card(ui, w, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("CPU utilization").size(14.0).color(pal.text));
                        ui.label(
                            RichText::new("User and kernel time, stacked")
                                .size(11.5)
                                .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format_percent(cpu.total_pct))
                                .size(22.0)
                                .color(pal.text),
                        );
                        widgets::legend_chip(ui, pal.warn, "Kernel", pal);
                        widgets::legend_chip(ui, pal.cpu, "User", pal);
                    });
                });
                ui.add_space(8.0);
                let specs = [
                    SeriesSpec::new("User", pal.cpu, |s: &GlobalSample| s.cpu_user_pct),
                    SeriesSpec::new("Kernel", pal.warn, |s: &GlobalSample| s.cpu_kernel_pct),
                ];
                let chart = pages::history_chart(
                    history, range, 262.0, axis_pct, &specs, true, 0.0, 10.0, 100.0,
                );
                chart.show(ui, pal);
                ui.add_space(10.0);
                small_metric_row(
                    ui,
                    pal,
                    &[
                        ("Total", format_percent(cpu.total_pct), pal.text),
                        ("User", format_percent(cpu.user_pct), pal.cpu),
                        ("Kernel", format_percent(cpu.kernel_pct), pal.warn),
                        ("Speed", format_freq_mhz(cpu.current_mhz), pal.accent),
                    ],
                );
            });
        },
        |ui, w| {
            card(ui, w, pal, |ui| {
                widgets::card_header(ui, "Hardware", Some("Processor & topology"), pal, |_| {});
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                widgets::kv(ui, "Processor", &snap.identity.cpu_brand, pal);
                widgets::kv(
                    ui,
                    "Physical cores",
                    &snap
                        .identity
                        .physical_cores
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    pal,
                );
                widgets::kv(ui, "Logical processors", &cpu.logical_cores.to_string(), pal);
                widgets::kv(
                    ui,
                    "Base speed",
                    &cpu.base_mhz.map(format_freq_mhz).unwrap_or_else(|| "—".to_owned()),
                    pal,
                );
                widgets::kv(ui, "Current speed", &format_freq_mhz(cpu.current_mhz), pal);
                widgets::kv(ui, "Max speed", &format_freq_mhz(cpu.max_mhz), pal);
            });
            ui.add_space(12.0);
            card(ui, w, pal, |ui| {
                widgets::card_header(ui, "System load", Some("Since boot"), pal, |_| {});
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                widgets::kv(ui, "Uptime", &format_uptime(cpu.uptime_secs), pal);
                widgets::kv(ui, "Processes", &format_count(cpu.process_count as u64), pal);
                widgets::kv(ui, "Threads", &format_count(cpu.thread_count as u64), pal);
                widgets::kv(ui, "Handles", &format_count(cpu.handle_count as u64), pal);
            });
        },
    );

    ui.add_space(12.0);
    card(ui, ui.available_width(), pal, |ui| {
        let cores = cpu.per_core_pct.len().max(1);
        widgets::card_header(
            ui,
            "Logical processors",
            Some(&format!("Per-core utilization · {cores} threads")),
            pal,
            |_| {},
        );
        ui.add_space(8.0);
        widgets::responsive_cells(ui, 156.0, 10.0, cores, |ui, i, w| {
            let pct = cpu.per_core_pct.get(i).copied().unwrap_or(0.0);
            let series: Vec<f32> = history
                .window(range)
                .map(|s| s.per_core_pct.get(i).copied().unwrap_or(0.0))
                .collect();
            Frame::NONE
                .fill(pal.elevated)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width((w - 22.0).max(40.0));
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("CPU {i}")).size(11.5).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{pct:.0}%"))
                                    .size(12.0)
                                    .color(pal.text),
                            );
                        });
                    });
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, CornerRadius::same(6), pal.chart_bg);
                    let inner = rect.shrink2(Vec2::new(5.0, 6.0));
                    let color = if pct >= 85.0 { pal.danger } else { pal.cpu };
                    charts::paint_sparkline(&painter, inner, &series, color, true);
                });
        });
    });
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

fn memory_tab(
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
    range: u64,
) {
    let mem = &snap.memory;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

    split(
        ui,
        0.62,
        12.0,
        |ui, w| {
            card(ui, w, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("Memory usage").size(14.0).color(pal.text));
                        ui.label(
                            RichText::new("Physical memory in use and committed memory")
                                .size(11.5)
                                .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.1}%", mem.percent))
                                .size(22.0)
                                .color(pal.text),
                        );
                        widgets::legend_chip(ui, pal.accent, "Committed", pal);
                        widgets::legend_chip(ui, pal.mem, "In use", pal);
                    });
                });
                ui.add_space(8.0);
                let specs = [
                    SeriesSpec::new("In use", pal.mem, |s: &GlobalSample| {
                        s.mem_used_bytes as f32 / GIB as f32
                    }),
                    SeriesSpec::new("Committed", pal.accent, |s: &GlobalSample| {
                        s.mem_committed_bytes as f32 / GIB as f32
                    }),
                ];
                let floor = if mem.total_bytes > 0 {
                    (mem.total_bytes as f32 / GIB as f32).max(1.0)
                } else {
                    4.0
                };
                let chart = pages::history_chart(
                    history, range, 262.0, axis_gib, &specs, false, 0.0, floor, 0.0,
                );
                chart.show(ui, pal);
                ui.add_space(10.0);
                small_metric_row(
                    ui,
                    pal,
                    &[
                        ("In use", format_bytes(mem.used_bytes), pal.mem),
                        ("Available", format_bytes(mem.available_bytes), pal.good),
                        ("Committed", format_bytes(mem.committed_bytes), pal.accent),
                    ],
                );
            });
        },
        |ui, w| {
            card(ui, w, pal, |ui| {
                widgets::card_header(ui, "Composition", Some("Share of physical memory"), pal, |_| {});
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} in use", format_bytes(mem.used_bytes)))
                            .size(18.0)
                            .color(pal.text),
                    );
                });
                ui.label(
                    RichText::new(format!("of {} installed", format_bytes(mem.total_bytes)))
                        .size(12.0)
                        .color(pal.muted),
                );
                ui.add_space(14.0);
                let total = mem.total_bytes.max(1) as f32;
                let cached = mem.cached_bytes.min(mem.available_bytes);
                let free = mem.available_bytes.saturating_sub(cached);
                let parts = [
                    (mem.used_bytes as f32 / total, pal.mem),
                    (cached as f32 / total, pal.accent),
                    (free as f32 / total, mix(pal.track, pal.good, 0.35)),
                ];
                widgets::segmented_bar(ui, ui.available_width(), 14.0, &parts, pal);
                ui.add_space(12.0);
                legend_row(ui, pal, "In use", mem.used_bytes, pal.mem);
                legend_row(ui, pal, "Cached / standby", cached, pal.accent);
                legend_row(ui, pal, "Free", free, mix(pal.track, pal.good, 0.35));
                ui.add_space(12.0);
                widgets::hline(ui, pal);
                ui.add_space(10.0);
                widgets::kv(
                    ui,
                    "Commit charge",
                    &format!(
                        "{} of {}",
                        format_bytes(mem.committed_bytes),
                        format_bytes(mem.commit_limit_bytes)
                    ),
                    pal,
                );
                ui.add_space(4.0);
                let commit_frac = if mem.commit_limit_bytes > 0 {
                    mem.committed_bytes as f32 / mem.commit_limit_bytes as f32
                } else {
                    0.0
                };
                widgets::meter(
                    ui,
                    ui.available_width(),
                    8.0,
                    commit_frac,
                    if commit_frac > 0.9 { pal.danger } else { pal.accent },
                    pal,
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Cached and free are derived from available memory.")
                        .size(11.0)
                        .color(pal.faint),
                );
            });
        },
    );

    ui.add_space(12.0);
    let stats: Vec<Stat> = vec![
        (
            "In use (private working set)".into(),
            format_bytes(mem.used_bytes),
            Some(format!("{:.1}% of total", mem.percent)),
        ),
        (
            "Available".into(),
            format_bytes(mem.available_bytes),
            Some(format!(
                "{:.1}% of total",
                if mem.total_bytes > 0 {
                    mem.available_bytes as f32 / mem.total_bytes as f32 * 100.0
                } else {
                    0.0
                }
            )),
        ),
        (
            "Committed".into(),
            format_bytes(mem.committed_bytes),
            Some(format!(
                "of {} limit",
                format_bytes(mem.commit_limit_bytes)
            )),
        ),
        (
            "Cached".into(),
            format_bytes(mem.cached_bytes),
            Some("Standby + modified".to_owned()),
        ),
        (
            "Paged pool".into(),
            format_bytes(mem.paged_pool_bytes),
            Some("Kernel paged allocations".to_owned()),
        ),
        (
            "Non-paged pool".into(),
            format_bytes(mem.nonpaged_pool_bytes),
            Some("Kernel non-paged allocations".to_owned()),
        ),
        (
            "Total physical".into(),
            format_bytes(mem.total_bytes),
            Some(format!("Page size {}", format_bytes(mem.page_size))),
        ),
        (
            "Hardware reserved".into(),
            format_bytes(
                snap.identity
                    .total_memory_bytes
                    .saturating_sub(mem.total_bytes),
            ),
            Some("Reported total minus usable".to_owned()),
        ),
    ];
    stat_grid(ui, pal, &stats);

    if !mem.valid {
        ui.add_space(8.0);
        ui.label(
            RichText::new("Memory counters are still initialising; some values may read zero.")
                .size(11.5)
                .color(pal.warn),
        );
    }
}

fn legend_row(ui: &mut Ui, pal: &Palette, label: &str, bytes: u64, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().rect_filled(r.shrink(1.5), CornerRadius::same(2), color);
        ui.label(RichText::new(label).size(12.0).color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format_bytes(bytes)).size(12.0).color(pal.text));
        });
    });
}

// ---------------------------------------------------------------------------
// GPU
// ---------------------------------------------------------------------------

fn gpu_tab(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
    range: u64,
) {
    let gpu = &snap.gpu;
    if !gpu.available {
        widgets::card(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            widgets::empty_state(
                ui,
                Icon::Gpu,
                "GPU performance counters are not available",
                "Windows did not expose GPU Engine or GPU Adapter Memory counters on this machine. Graphics hardware is still listed in the system summary when it can be detected through DXGI.",
                None,
                pal,
            );
        });
        return;
    }

    // Adapter cards
    if !gpu.adapters.is_empty() {
        let selected = app.gpu_adapter_idx.min(gpu.adapters.len() - 1);
        let mut clicked: Option<usize> = None;
        widgets::responsive_cells(ui, 260.0, 12.0, gpu.adapters.len(), |ui, i, w| {
            let a = &gpu.adapters[i];
            let is_sel = i == selected;
            let resp = Frame::NONE
                .fill(if is_sel { mix(pal.card, pal.accent, 0.08) } else { pal.card })
                .stroke(Stroke::new(
                    if is_sel { 1.5 } else { 1.0 },
                    if is_sel { Palette::soft(pal.accent, 0.7) } else { pal.border },
                ))
                .corner_radius(CornerRadius::same(widgets::CARD_RADIUS))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width((w - 30.0).max(40.0));
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(8), Palette::soft(pal.gpu, 0.15));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                            Icon::Gpu,
                            pal.gpu,
                            1.15,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(widgets::truncate(&a.name, 34))
                                        .size(13.0)
                                        .color(pal.text),
                                )
                                .truncate()
                                .wrap_mode(egui::TextWrapMode::Truncate),
                            )
                            .on_hover_text(&a.name);
                            ui.label(
                                RichText::new(format!("Adapter {}", i))
                                    .size(10.5)
                                    .color(pal.faint),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{:.0}%", a.utilization_pct))
                                .size(20.0)
                                .color(pal.text),
                        );
                        ui.label(RichText::new("utilization").size(11.5).color(pal.muted));
                    });
                    ui.add_space(4.0);
                    widgets::meter(
                        ui,
                        ui.available_width(),
                        7.0,
                        a.utilization_pct / 100.0,
                        pal.gpu,
                        pal,
                    );
                    ui.add_space(8.0);
                    if a.dedicated_total > 0 {
                        ui.label(
                            RichText::new(format!(
                                "Dedicated {} of {}",
                                format_bytes_compact(a.dedicated_used),
                                format_bytes_compact(a.dedicated_total)
                            ))
                            .size(11.5)
                            .color(pal.muted),
                        );
                        ui.add_space(2.0);
                        widgets::meter(
                            ui,
                            ui.available_width(),
                            5.0,
                            a.dedicated_used as f32 / a.dedicated_total as f32,
                            pal.accent,
                            pal,
                        );
                    }
                });
            let click = resp.response.interact(Sense::click());
            if click.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if click.clicked() {
                clicked = Some(i);
            }
        });
        if let Some(i) = clicked {
            app.gpu_adapter_idx = i;
        }
        ui.add_space(10.0);
    }

    let selected = app.gpu_adapter_idx.min(gpu.adapters.len().saturating_sub(1));
    let adapter = gpu.adapters.get(selected);

    split(
        ui,
        0.62,
        12.0,
        |ui, w| {
            card(ui, w, pal, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("GPU utilization").size(14.0).color(pal.text));
                        ui.label(
                            RichText::new("Combined engine utilization across adapters")
                                .size(11.5)
                                .color(pal.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.0}%", gpu.utilization_pct))
                                .size(22.0)
                                .color(pal.text),
                        );
                        widgets::legend_chip(ui, pal.gpu, "3D / compute / copy", pal);
                    });
                });
                ui.add_space(8.0);
                let specs = [SeriesSpec::new("GPU", pal.gpu, |s: &GlobalSample| {
                    s.gpu_util_pct
                })];
                let chart = pages::history_chart(
                    history, range, 250.0, axis_pct, &specs, false, 0.0, 10.0, 100.0,
                );
                chart.show(ui, pal);
                ui.add_space(10.0);
                small_metric_row(
                    ui,
                    pal,
                    &[
                        ("Now", format_percent(gpu.utilization_pct), pal.gpu),
                        (
                            "Dedicated",
                            format!(
                                "{} / {}",
                                format_bytes_compact(gpu.dedicated_used),
                                format_bytes_compact(gpu.dedicated_total)
                            ),
                            pal.accent,
                        ),
                        (
                            "Shared",
                            format!(
                                "{} / {}",
                                format_bytes_compact(gpu.shared_used),
                                format_bytes_compact(gpu.shared_total)
                            ),
                            pal.mem,
                        ),
                        ("Adapters", gpu.adapters.len().to_string(), pal.muted),
                    ],
                );
            });
        },
        |ui, w| {
            card(ui, w, pal, |ui| {
                widgets::card_header(ui, "Adapter", Some("Selected graphics adapter"), pal, |_| {});
                ui.add_space(8.0);
                match adapter {
                    Some(a) => {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (gauge_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(118.0), Sense::hover());
                            widgets::paint_radial_gauge(
                                ui.painter(),
                                gauge_rect,
                                a.utilization_pct / 100.0,
                                pal.gpu,
                                &format!("{:.0}%", a.utilization_pct),
                                Some("utilization"),
                                pal,
                            );
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add(
                                    egui::Label::new(RichText::new(&a.name).size(14.0).color(pal.text))
                                        .wrap(),
                                );
                                ui.label(
                                    RichText::new("Dedicated GPU memory").size(11.5).color(pal.muted),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} of {}",
                                        format_bytes(a.dedicated_used),
                                        format_bytes(a.dedicated_total)
                                    ))
                                    .size(12.5)
                                    .color(pal.text),
                                );
                                let frac = if a.dedicated_total > 0 {
                                    a.dedicated_used as f32 / a.dedicated_total as f32
                                } else {
                                    0.0
                                };
                                widgets::meter(ui, ui.available_width().min(170.0), 7.0, frac, pal.accent, pal);
                            });
                        });
                        ui.add_space(12.0);
                        widgets::hline(ui, pal);
                        ui.add_space(10.0);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        widgets::kv(
                            ui,
                            "Dedicated memory",
                            &format!(
                                "{} / {}",
                                format_bytes(a.dedicated_used),
                                format_bytes(a.dedicated_total)
                            ),
                            pal,
                        );
                        widgets::kv(
                            ui,
                            "Shared memory",
                            &format!(
                                "{} / {}",
                                format_bytes(a.shared_used),
                                format_bytes(a.shared_total)
                            ),
                            pal,
                        );
                        widgets::kv(ui, "Adapter LUID", &format!("0x{:X}", a.luid), pal);
                    }
                    None => {
                        ui.label(
                            RichText::new("No graphics adapters with performance counters were found.")
                                .size(12.0)
                                .color(pal.muted),
                        );
                    }
                }
            });
            ui.add_space(12.0);
            card(ui, w, pal, |ui| {
                widgets::card_header(ui, "Engines", Some("Utilization by engine"), pal, |_| {});
                ui.add_space(8.0);
                let mut engines: Vec<&tm_core::GpuEngine> = gpu
                    .engines
                    .iter()
                    .filter(|e| adapter.map(|a| e.adapter_luid == a.luid).unwrap_or(true))
                    .collect();
                if engines.is_empty() && gpu.adapters.len() <= 1 {
                    engines = gpu.engines.iter().collect();
                }
                engines.sort_by(|a, b| b.utilization_pct.total_cmp(&a.utilization_pct));
                if engines.is_empty() {
                    ui.label(
                        RichText::new("No engine counters reported for this adapter.")
                            .size(12.0)
                            .color(pal.muted),
                    );
                }
                for (i, e) in engines.iter().take(8).enumerate() {
                    if i > 0 {
                        ui.add_space(7.0);
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(widgets::truncate(&e.engine_type, 28))
                                    .size(12.0)
                                    .color(pal.text),
                            )
                            .truncate()
                            .wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .on_hover_text(&e.engine_type);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}%", e.utilization_pct))
                                    .size(12.0)
                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                    .color(pal.text),
                            );
                        });
                    });
                    widgets::meter(
                        ui,
                        ui.available_width(),
                        5.0,
                        e.utilization_pct / 100.0,
                        pal.gpu,
                        pal,
                    );
                }
            });
        },
    );
}

// ---------------------------------------------------------------------------
// Disk
// ---------------------------------------------------------------------------

fn disk_tab(
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
    range: u64,
) {
    let disk = &snap.disk;
    if !disk.counters_available {
        widgets::card(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            widgets::empty_state(
                ui,
                Icon::Disk,
                "Disk performance counters are unavailable",
                "Windows did not expose the PhysicalDisk counter set. Volume capacity is still listed below.",
                None,
                pal,
            );
        });
    } else {
        split(
            ui,
            0.42,
            12.0,
            |ui, w| {
                card(ui, w, pal, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new("Active time").size(14.0).color(pal.text));
                            ui.label(RichText::new("Percent of time disks were busy").size(11.5).color(pal.muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}%", disk.active_pct))
                                    .size(22.0)
                                    .color(pal.text),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    let specs = [SeriesSpec::new("Active", pal.disk, |s: &GlobalSample| {
                        s.disk_active_pct
                    })];
                    let chart = pages::history_chart(
                        history, range, 240.0, axis_pct, &specs, false, 0.0, 10.0, 100.0,
                    );
                    chart.show(ui, pal);
                });
            },
            |ui, w| {
                card(ui, w, pal, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new("Throughput").size(14.0).color(pal.text));
                            ui.label(RichText::new("Read and write, stacked").size(11.5).color(pal.muted));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            widgets::legend_chip(ui, pal.mem, "Write", pal);
                            widgets::legend_chip(ui, pal.disk, "Read", pal);
                        });
                    });
                    ui.add_space(8.0);
                    const MIB: f64 = 1024.0 * 1024.0;
                    let specs = [
                        SeriesSpec::new("Read", pal.disk, |s: &GlobalSample| {
                            (s.disk_read_bps / MIB) as f32
                        }),
                        SeriesSpec::new("Write", pal.mem, |s: &GlobalSample| {
                            (s.disk_write_bps / MIB) as f32
                        }),
                    ];
                    let chart = pages::history_chart(
                        history, range, 240.0, axis_mib_s, &specs, true, 0.0, 1.0, 0.0,
                    );
                    chart.show(ui, pal);
                });
            },
        );
        ui.add_space(12.0);
        let queue: f32 = disk.devices.iter().map(|d| d.queue_length).sum();
        let stats: Vec<Stat> = vec![
            ("Active time".into(), format!("{:.1}%", disk.active_pct), Some("All physical disks".to_owned())),
            ("Read", format_bytes_per_sec(disk.read_bps), None),
            ("Write", format_bytes_per_sec(disk.write_bps), None),
            ("Queue length".into(), format!("{queue:.2}"), Some("Average requests waiting".to_owned())),
        ];
        stat_grid(ui, pal, &stats);
        ui.add_space(12.0);
        if !disk.devices.is_empty() {
            card(ui, ui.available_width(), pal, |ui| {
                widgets::card_header(
                    ui,
                    "Physical disks",
                    Some(&format!("{} device{}", disk.devices.len(), if disk.devices.len() == 1 { "" } else { "s" })),
                    pal,
                    |_| {},
                );
                ui.add_space(8.0);
                for (i, d) in disk.devices.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(8.0);
                        widgets::hline(ui, pal);
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(RichText::new(widgets::truncate(&d.name, 22)).size(12.5).color(pal.text).monospace());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "R {} · W {} · queue {:.1}",
                                    format_bytes_per_sec_compact(d.read_bps),
                                    format_bytes_per_sec_compact(d.write_bps),
                                    d.queue_length
                                ))
                                .size(11.5)
                                .color(pal.muted),
                            );
                            ui.label(
                                RichText::new(format!("{:.0}%", d.active_pct))
                                    .size(12.0)
                                    .color(pal.text)
                                    .monospace(),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    widgets::meter(
                        ui,
                        ui.available_width(),
                        6.0,
                        d.active_pct / 100.0,
                        if d.active_pct > 90.0 { pal.danger } else { pal.disk },
                        pal,
                    );
                }
            });
            ui.add_space(12.0);
        }
    }

    // Volumes are always available.
    card(ui, ui.available_width(), pal, |ui| {
        widgets::card_header(ui, "Volumes", Some("Capacity of mounted drives"), pal, |_| {});
        ui.add_space(8.0);
        if disk.volumes.is_empty() {
            ui.label(RichText::new("No mounted volumes found.").size(12.0).color(pal.muted));
        }
        for (i, v) in disk.volumes.iter().enumerate() {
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
                ui.label(RichText::new(&v.mount_point).size(12.5).color(pal.text));
                if !v.label.is_empty() {
                    ui.label(RichText::new(&v.label).size(12.0).color(pal.muted));
                }
                if !v.file_system.is_empty() {
                    widgets::badge(ui, &v.file_system, pal.muted, pal.elevated);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} free of {}",
                            format_bytes(v.free_bytes),
                            format_bytes(v.total_bytes)
                        ))
                        .size(11.5)
                        .color(pal.muted),
                    );
                });
            });
            ui.add_space(4.0);
            widgets::meter(ui, ui.available_width(), 8.0, frac, color, pal);
        }
    });
}

// ---------------------------------------------------------------------------
// Network
// ---------------------------------------------------------------------------

fn network_tab(
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    history: &GlobalHistory,
    range: u64,
) {
    let net = &snap.network;
    if !net.valid {
        widgets::card(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            widgets::empty_state(
                ui,
                Icon::Network,
                "Network counters are not available",
                "No active network adapter with throughput counters was found.",
                None,
                pal,
            );
        });
        return;
    }

    card(ui, ui.available_width(), pal, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Throughput").size(14.0).color(pal.text));
                ui.label(RichText::new("Aggregate upload and download across adapters").size(11.5).color(pal.muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("↓ {}", format_bitrate(net.down_bps)))
                        .size(16.0)
                        .color(pal.net_down),
                );
                ui.label(
                    RichText::new(format!("↑ {}", format_bitrate(net.up_bps)))
                        .size(16.0)
                        .color(pal.net_up),
                );
                widgets::legend_chip(ui, pal.net_up, "Upload", pal);
                widgets::legend_chip(ui, pal.net_down, "Download", pal);
            });
        });
        ui.add_space(8.0);
        let specs = [
            SeriesSpec::new("Upload", pal.net_up, |s: &GlobalSample| {
                (s.net_up_bps / 1_000_000.0) as f32
            }),
            SeriesSpec::new("Download", pal.net_down, |s: &GlobalSample| {
                (s.net_down_bps / 1_000_000.0) as f32
            }),
        ];
        let chart = pages::history_chart(
            history, range, 264.0, axis_mbps, &specs, false, 0.0, 1.0, 0.0,
        );
        chart.show(ui, pal);
        ui.add_space(10.0);
        small_metric_row(
            ui,
            pal,
            &[
                ("Upload", format_bitrate(net.up_bps), pal.net_up),
                ("Download", format_bitrate(net.down_bps), pal.net_down),
                (
                    "Total",
                    format_bitrate(net.up_bps + net.down_bps),
                    pal.text,
                ),
            ],
        );
    });

    ui.add_space(12.0);
    if net.adapters.is_empty() {
        card(ui, ui.available_width(), pal, |ui| {
            widgets::card_header(ui, "Adapters", None, pal, |_| {});
            ui.add_space(6.0);
            ui.label(RichText::new("No adapters reported.").size(12.0).color(pal.muted));
        });
        return;
    }
    ui.label(RichText::new("Adapters").size(13.0).color(pal.muted));
    ui.add_space(2.0);
    widgets::responsive_cells_max(ui, 320.0, 620.0, 12.0, net.adapters.len(), |ui, i, w| {
        let a = &net.adapters[i];
        card(ui, w, pal, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(8), Palette::soft(pal.net_down, 0.14));
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(17.0)),
                    Icon::Network,
                    pal.net_down,
                    1.15,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(
                        egui::Label::new(RichText::new(widgets::truncate(&a.name, 30)).size(13.0).color(pal.text))
                            .truncate()
                            .wrap_mode(egui::TextWrapMode::Truncate),
                    )
                    .on_hover_text(&a.name);
                    ui.add(
                        egui::Label::new(
                            RichText::new(widgets::truncate(&a.description, 40))
                                .size(11.0)
                                .color(pal.muted),
                        )
                        .truncate()
                        .wrap_mode(egui::TextWrapMode::Truncate),
                    )
                    .on_hover_text(&a.description);
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if a.link_speed_bps > 0 {
                        widgets::badge(
                            ui,
                            &format_bps_compact(a.link_speed_bps as f64),
                            pal.accent,
                            Palette::soft(pal.accent, 0.14),
                        );
                    } else {
                        widgets::badge(ui, "No link", pal.muted, pal.elevated);
                    }
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new("Upload").size(11.0).color(pal.muted));
                    ui.label(RichText::new(format_bitrate(a.up_bps)).size(14.0).color(pal.net_up));
                });
                ui.add_space(18.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new("Download").size(11.0).color(pal.muted));
                    ui.label(RichText::new(format_bitrate(a.down_bps)).size(14.0).color(pal.net_down));
                });
            });
            ui.add_space(8.0);
            let total = (a.up_bps + a.down_bps).max(0.0);
            let link = if a.link_speed_bps > 0 { a.link_speed_bps as f64 } else { 1_000_000_000.0 };
            widgets::meter(
                ui,
                ui.available_width(),
                7.0,
                (total / link) as f32,
                pal.net_down,
                pal,
            );
            ui.add_space(10.0);
            widgets::hline(ui, pal);
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing.y = 5.0;
            widgets::kv(ui, "Link speed", &format_bitrate(a.link_speed_bps as f64), pal);
            widgets::kv(ui, "Sent", &format_bytes(a.total_sent_bytes), pal);
            widgets::kv(ui, "Received", &format_bytes(a.total_received_bytes), pal);
        });
    });
}
