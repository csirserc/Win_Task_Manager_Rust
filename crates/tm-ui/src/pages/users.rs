//! Users page: active logon sessions derived from the processes in the latest
//! snapshot, grouped by user name and session ID.

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Align2, FontFamily, FontId, Label, Layout, RichText, Sense, Ui, Vec2,
};
use tm_core::units::*;
use tm_core::SystemSnapshot;

use crate::app::TaskManagerApp;
use crate::icons::Icon;
use crate::pages;
use crate::theme::Palette;
use crate::widgets;

struct SessionAgg {
    user: String,
    session_id: u32,
    process_count: usize,
    total_cpu: f32,
    total_mem: u64,
    top_name: Option<String>,
    top_cpu: f32,
}

pub fn show(
    _app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snapshot: Option<&SystemSnapshot>,
) {
    let Some(snap) = snapshot else {
        return;
    };

    let mut map: HashMap<(String, u32), SessionAgg> = HashMap::new();
    for p in &snap.processes {
        let user = p
            .user
            .clone()
            .unwrap_or_else(|| "System / unknown".to_owned());
        let key = (user.clone(), p.session_id);
        let agg = map.entry(key).or_insert_with(|| SessionAgg {
            user,
            session_id: p.session_id,
            process_count: 0,
            total_cpu: 0.0,
            total_mem: 0,
            top_name: None,
            top_cpu: -1.0,
        });
        agg.process_count += 1;
        agg.total_cpu += p.cpu_pct.max(0.0);
        agg.total_mem = agg.total_mem.saturating_add(p.memory_bytes);
        if p.cpu_pct > agg.top_cpu {
            agg.top_cpu = p.cpu_pct;
            agg.top_name = Some(p.display_name().to_owned());
        }
    }
    let mut sessions: Vec<SessionAgg> = map.into_values().collect();
    sessions.sort_by(|a, b| {
        a.session_id
            .cmp(&b.session_id)
            .then_with(|| a.user.to_ascii_lowercase().cmp(&b.user.to_ascii_lowercase()))
    });

    let total_mem = snap.identity.total_memory_bytes.max(1) as f32;
    let total_cpu: f32 = sessions.iter().map(|s| s.total_cpu).sum();
    let total_proc_mem: u64 = sessions.iter().map(|s| s.total_mem).sum();
    let distinct_users: std::collections::HashSet<&str> = sessions
        .iter()
        .map(|s| s.user.as_str())
        .filter(|u| *u != "System / unknown")
        .collect();
    let distinct_sessions: std::collections::HashSet<u32> =
        sessions.iter().map(|s| s.session_id).collect();

    egui::ScrollArea::vertical()
        .id_salt("users_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Summary tiles
            let tiles: [(&str, String, Option<String>); 4] = [
                (
                    "Active sessions",
                    distinct_sessions.len().to_string(),
                    Some(format!(
                        "{} owner group{} across {} session{}",
                        sessions.len(),
                        if sessions.len() == 1 { "" } else { "s" },
                        distinct_sessions.len(),
                        if distinct_sessions.len() == 1 { "" } else { "s" }
                    )),
                ),
                (
                    "Users",
                    distinct_users.len().to_string(),
                    Some("Accounts owning at least one process".to_owned()),
                ),
                (
                    "Processes attributed",
                    format_count(snap.processes.len() as u64),
                    Some(format!(
                        "{} total CPU · {} private memory",
                        format_percent(total_cpu),
                        format_bytes_compact(total_proc_mem)
                    )),
                ),
                (
                    "Memory per session",
                    if !sessions.is_empty() {
                        format_bytes_compact(total_proc_mem / sessions.len() as u64)
                    } else {
                        "—".to_owned()
                    },
                    Some(format!("of {} installed", format_bytes_compact(snap.identity.total_memory_bytes))),
                ),
            ];
            widgets::responsive_cells(ui, 200.0, 10.0, tiles.len(), |ui, i, _w| {
                let (label, value, sub) = &tiles[i];
                pages::stat_tile(ui, label, value, sub.as_deref(), pal);
            });
            ui.add_space(4.0);

            ui.add(
                Label::new(
                    RichText::new(
                        "Sessions are inferred from process owners and session IDs. Processes whose owner could not be read are grouped under “System / unknown”.",
                    )
                    .size(11.5)
                    .color(pal.faint),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            if sessions.is_empty() {
                widgets::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    widgets::empty_state(
                        ui,
                        Icon::Users,
                        "No sessions found",
                        "The snapshot did not contain any processes.",
                        None,
                        pal,
                    );
                });
                return;
            }

            widgets::responsive_cells(ui, 340.0, 12.0, sessions.len(), |ui, i, w| {
                let s = &sessions[i];
                let card_w = w;
                widgets::card(ui, pal, |ui| {
                    ui.set_width((card_w - 32.0).max(60.0));
                    ui.set_min_height(232.0);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    // Header
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                        let accent = user_color(&s.user, pal);
                        ui.painter().circle_filled(r.center(), 21.0, Palette::soft(accent, 0.18));
                        let initial = s
                            .user
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_else(|| "?".to_owned());
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            initial,
                            FontId::new(17.0, FontFamily::Proportional),
                            accent,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(
                                Label::new(
                                    RichText::new(&s.user)
                                        .size(14.0)
                                        .color(pal.text),
                                )
                                .wrap(),
                            );
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                widgets::badge(
                                    ui,
                                    &format!("Session {}", s.session_id),
                                    pal.accent,
                                    Palette::soft(pal.accent, 0.13),
                                );
                                if s.session_id == 0 {
                                    widgets::badge(ui, "Services", pal.muted, pal.elevated);
                                }
                            });
                        });
                    });
                    ui.add_space(12.0);
                    widgets::hline(ui, pal);
                    ui.add_space(10.0);

                    // Processes
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Processes").size(12.0).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_count(s.process_count as u64))
                                    .size(12.5)
                                    .color(pal.text),
                            );
                        });
                    });
                    ui.add_space(8.0);

                    // CPU
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("CPU").size(12.0).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_percent(s.total_cpu))
                                    .size(12.5)
                                    .color(pal.text),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    widgets::meter(
                        ui,
                        ui.available_width(),
                        7.0,
                        s.total_cpu / 100.0,
                        pal.cpu,
                        pal,
                    );
                    ui.add_space(10.0);

                    // Memory
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Memory").size(12.0).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}  ({:.1}%)",
                                    format_bytes(s.total_mem),
                                    s.total_mem as f32 / total_mem * 100.0
                                ))
                                .size(12.5)
                                .color(pal.text),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    widgets::meter(
                        ui,
                        ui.available_width(),
                        7.0,
                        s.total_mem as f32 / total_mem,
                        pal.mem,
                        pal,
                    );
                    ui.add_space(10.0);

                    // Top process
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Top process").size(12.0).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let top = match &s.top_name {
                                Some(name) if s.top_cpu > 0.0 => {
                                    format!("{} · {}", widgets::truncate(name, 22), format_cpu_compact(s.top_cpu))
                                }
                                _ => "Idle".to_owned(),
                            };
                            ui.add(
                                Label::new(RichText::new(top).size(12.0).color(pal.text))
                                    .truncate()
                                    .wrap_mode(egui::TextWrapMode::Truncate),
                            );
                        });
                    });
                });
            });
            ui.add_space(6.0);
        });
}

fn user_color(user: &str, pal: &Palette) -> egui::Color32 {
    let colors = [
        pal.cpu,
        pal.mem,
        pal.gpu,
        pal.disk,
        pal.net_down,
        pal.net_up,
        pal.accent,
    ];
    let mut hash: u32 = 2166136261;
    for b in user.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    colors[(hash as usize) % colors.len()]
}
