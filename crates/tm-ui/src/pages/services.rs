//! Services page: searchable service list with state filters, a detail pane
//! and start / stop / restart / startup-type controls.

use eframe::egui::{
    self, Align, Align2, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Label, Layout, Margin,
    Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2,
};
use tm_core::{ServiceInfo, ServiceStartType, ServiceState};

use crate::app::{Loadable, TaskManagerApp};
use crate::icons::{Icon, paint_icon};
use crate::ipc::AppCommand;
use crate::theme::Palette;
use crate::widgets::{self, ButtonKind};

const ROW_H: f32 = 42.0;
const HEADER_H: f32 = 34.0;

pub fn show(app: &mut TaskManagerApp, ui: &mut Ui, pal: &Palette) {
    // ---- Toolbar ----------------------------------------------------------
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::search_box(
            ui,
            "service_search",
            &mut app.service_filter,
            "Search services…",
            260.0,
            pal,
        );
        let mut state_idx = app.service_state_filter;
        if widgets::segmented(
            ui,
            &["All", "Running", "Stopped"],
            &mut state_idx,
            pal,
            None,
        ) {
            app.service_state_filter = state_idx;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let refresh = widgets::button_ex(
                ui,
                "Refresh",
                Some(Icon::Restart),
                ButtonKind::Secondary,
                pal,
                !app.service_busy,
            );
            if refresh.clicked() {
                app.refresh_services();
            }
            if app.service_busy {
                widgets::spinner(ui, 18.0, pal.accent, pal);
            }
        });
    });
    ui.add_space(2.0);

    let Loadable::Ready(list) = &app.services else {
        match &app.services {
            Loadable::Failed(err) => {
                let err = err.clone();
                widgets::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    let mut retry = false;
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 22.0, Palette::soft(pal.danger, 0.12));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(22.0)),
                            Icon::Warning,
                            pal.danger,
                            1.2,
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("Could not enumerate services").size(15.0).color(pal.text));
                        ui.add(
                            Label::new(RichText::new(err).size(12.0).color(pal.muted)).wrap(),
                        );
                        ui.add_space(10.0);
                        retry = widgets::button(ui, "Try again", ButtonKind::Primary, pal, true).clicked();
                        ui.add_space(20.0);
                    });
                    if retry {
                        app.refresh_services();
                    }
                });
            }
            Loadable::Idle => {
                app.refresh_services();
            }
            _ => {
                widgets::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(70.0);
                        widgets::spinner(ui, 32.0, pal.accent, pal);
                        ui.add_space(10.0);
                        ui.label(RichText::new("Querying the Service Control Manager…").size(14.0).color(pal.text));
                        ui.add_space(70.0);
                    });
                });
            }
        }
        return;
    };

    // Clone the list so the page closures below can borrow `app` mutably;
    // the service list changes only when the worker reports a refresh.
    let list: Vec<ServiceInfo> = list.clone();

    // ---- Filter -----------------------------------------------------------
    let q = app.service_filter.trim().to_ascii_lowercase();
    let filtered: Vec<&ServiceInfo> = list
        .iter()
        .filter(|s| match app.service_state_filter {
            1 => s.state == ServiceState::Running,
            2 => s.state == ServiceState::Stopped,
            _ => true,
        })
        .filter(|s| {
            if q.is_empty() {
                return true;
            }
            s.display_name.to_ascii_lowercase().contains(&q)
                || s.name.to_ascii_lowercase().contains(&q)
                || s.description.to_ascii_lowercase().contains(&q)
                || s.pid.is_some_and(|p| p.to_string().contains(&q))
        })
        .collect();

    let full_w = ui.available_width();
    let full_h = ui.available_height().max(240.0);
    let detail_w = 330.0;
    let gap = 12.0;
    let table_w = (full_w - detail_w - gap).max(400.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.allocate_ui_with_layout(
            Vec2::new(table_w, full_h),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(table_w);
                service_table(app, ui, pal, &filtered, table_w, full_h);
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(detail_w, full_h),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(detail_w);
                let selected = app
                    .selected_service
                    .as_ref()
                    .and_then(|name| list.iter().find(|s| &s.name == name))
                    .cloned();
                service_detail(app, ui, pal, selected.as_ref(), detail_w, full_h);
            },
        );
    });
}

fn service_table(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    services: &[&ServiceInfo],
    table_w: f32,
    full_h: f32,
) {
    Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(widgets::CARD_RADIUS))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_width((table_w - 2.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 0.0;

            let (hrect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), HEADER_H),
                Sense::hover(),
            );
            let painter = ui.painter();
            let font = FontId::new(11.5, FontFamily::Proportional);
            let pid_r = hrect.right() - 12.0;
            let startup_r = pid_r - 64.0;
            let status_r = startup_r - 122.0;
            for (label, x, right_align) in [
                ("Name", hrect.left() + 12.0, false),
                ("Status", status_r, true),
                ("Startup type", startup_r, true),
                ("PID", pid_r, true),
            ] {
                let g = painter.layout_no_wrap(label.to_owned(), font.clone(), pal.muted);
                let pos = if right_align {
                    Pos2::new(x - g.size().x, hrect.center().y - g.size().y * 0.5)
                } else {
                    Pos2::new(x, hrect.center().y - g.size().y * 0.5)
                };
                painter.galley(pos, g, pal.muted);
            }
            painter.line_segment(
                [
                    Pos2::new(hrect.left(), hrect.bottom()),
                    Pos2::new(hrect.right(), hrect.bottom()),
                ],
                Stroke::new(1.0, pal.border),
            );

            let scroll_h = (full_h - HEADER_H - 4.0).max(100.0);
            if services.is_empty() {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), scroll_h),
                    Layout::top_down(Align::Center),
                    |ui| {
                        widgets::empty_state(
                            ui,
                            Icon::Services,
                            "No services match",
                            "Try a different search term or state filter.",
                            None,
                            pal,
                        );
                    },
                );
                return;
            }

            ScrollArea::vertical()
                .id_salt("service_rows")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show_rows(ui, ROW_H, services.len(), |ui, range| {
                    let mut newly_selected: Option<String> = None;
                    for idx in range {
                        let s = services[idx];
                        let selected = app.selected_service.as_deref() == Some(s.name.as_str());
                        let width = ui.available_width();
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let hovered = resp.hovered();
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let p = ui.painter();
                        if selected {
                            p.rect_filled(rect, CornerRadius::ZERO, Palette::soft(pal.accent, 0.13));
                            p.rect_filled(
                                Rect::from_min_size(rect.left_top(), Vec2::new(3.0, rect.height())),
                                CornerRadius::ZERO,
                                pal.accent,
                            );
                        } else if hovered {
                            p.rect_filled(rect, CornerRadius::ZERO, pal.card_hover);
                        }
                        p.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(rect.left(), rect.bottom() - 1.0),
                                Vec2::new(rect.width(), 1.0),
                            ),
                            CornerRadius::ZERO,
                            Palette::soft(pal.border, 0.6),
                        );

                        let pr = rect.right() - 12.0;
                        let startup_r = pr - 64.0;
                        let status_r = startup_r - 122.0;

                        // Name + machine name
                        let dot = Pos2::new(rect.left() + 18.0, rect.center().y - 7.0);
                        let (_, sc) = state_color(s.state, pal);
                        p.circle_filled(dot, 4.0, sc);
                        let name_x = rect.left() + 30.0;
                        let max_chars = (((status_r - 120.0 - name_x) / 6.6).floor() as usize).clamp(8, 70);
                        let display = widgets::truncate(&s.display_name, max_chars);
                        p.text(
                            Pos2::new(name_x, rect.center().y - 7.5),
                            Align2::LEFT_CENTER,
                            &display,
                            FontId::new(12.5, FontFamily::Proportional),
                            pal.text,
                        );
                        let sub = widgets::truncate(&s.name, max_chars + 6);
                        p.text(
                            Pos2::new(name_x, rect.center().y + 7.5),
                            Align2::LEFT_CENTER,
                            &sub,
                            FontId::new(10.5, FontFamily::Monospace),
                            pal.faint,
                        );
                        if display.ends_with('…') || sub.ends_with('…') {
                            resp.clone().on_hover_text(format!("{}\n{}", s.display_name, s.name));
                        }

                        // Status
                        p.text(
                            Pos2::new(status_r, rect.center().y),
                            Align2::RIGHT_CENTER,
                            s.state.as_str(),
                            FontId::new(12.0, FontFamily::Proportional),
                            sc,
                        );
                        // Startup type
                        p.text(
                            Pos2::new(startup_r, rect.center().y),
                            Align2::RIGHT_CENTER,
                            s.start_type.as_str(),
                            FontId::new(11.5, FontFamily::Proportional),
                            pal.muted,
                        );
                        // PID
                        p.text(
                            Pos2::new(pr, rect.center().y),
                            Align2::RIGHT_CENTER,
                            s.pid.map(|v| v.to_string()).unwrap_or_else(|| "—".to_owned()),
                            FontId::new(11.5, FontFamily::Monospace),
                            if s.pid.is_some() { pal.text } else { pal.faint },
                        );

                        if resp.clicked() {
                            newly_selected = Some(s.name.clone());
                        }
                    }
                    if let Some(name) = newly_selected {
                        app.selected_service = Some(name);
                    }
                });
        });
}

fn state_color(state: ServiceState, pal: &Palette) -> (&'static str, egui::Color32) {
    match state {
        ServiceState::Running => ("Running", pal.good),
        ServiceState::Stopped => ("Stopped", pal.muted),
        ServiceState::StartPending => ("Starting", pal.warn),
        ServiceState::StopPending => ("Stopping", pal.warn),
        ServiceState::Paused => ("Paused", pal.warn),
        ServiceState::PausePending => ("Pausing", pal.warn),
        ServiceState::ContinuePending => ("Resuming", pal.warn),
        ServiceState::Unknown => ("Unknown", pal.faint),
    }
}

fn service_detail(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    service: Option<&ServiceInfo>,
    width: f32,
    height: f32,
) {
    Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(widgets::CARD_RADIUS))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width((width - 32.0).max(100.0));
            ui.set_height((height - 32.0).max(100.0));
            let Some(s) = service else {
                ui.vertical_centered(|ui| {
                    ui.add_space((height * 0.26).max(40.0));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 26.0, Palette::soft(pal.accent, 0.10));
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(26.0)),
                        Icon::Services,
                        pal.accent,
                        1.2,
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new("Select a service").size(14.0).color(pal.text));
                    ui.add(
                        Label::new(
                            RichText::new("Inspect its state and start, stop or reconfigure it.")
                                .size(12.0)
                                .color(pal.muted),
                        )
                        .wrap(),
                    );
                });
                return;
            };

            let elevated = app
                .snapshot
                .as_ref()
                .map(|s| s.identity.is_elevated)
                .unwrap_or(false);
            let busy = app.service_busy;

            ScrollArea::vertical()
                .id_salt("service_detail_scroll")
                .max_height((height - 36.0).max(80.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((width - 34.0).max(60.0));

                    // Header
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(10), Palette::soft(pal.accent, 0.14));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(22.0)),
                            Icon::Services,
                            pal.accent,
                            1.15,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(
                                Label::new(RichText::new(&s.display_name).size(15.0).color(pal.text)).wrap(),
                            );
                            ui.add(
                                Label::new(RichText::new(&s.name).size(11.0).color(pal.muted).monospace()).wrap(),
                            );
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                let (_, c) = state_color(s.state, pal);
                                widgets::badge(ui, s.state.as_str(), c, Palette::soft(c, 0.15));
                                if s.start_type == ServiceStartType::AutomaticDelayed {
                                    widgets::badge(
                                        ui,
                                        "Delayed start",
                                        pal.muted,
                                        pal.elevated,
                                    );
                                }
                            });
                        });
                    });
                    ui.add_space(12.0);

                    // Controls
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let can_start = s.state == ServiceState::Stopped && !busy;
                        let can_stop = s.state == ServiceState::Running && s.can_stop && !busy;
                        let can_restart = s.state == ServiceState::Running && !busy;
                        if widgets::button_ex(ui, "Start", Some(Icon::Play), ButtonKind::Primary, pal, can_start).clicked() {
                            app.service_busy = true;
                            app.send(AppCommand::StartService { name: s.name.clone() });
                        }
                        if widgets::button_ex(ui, "Stop", Some(Icon::Stop), ButtonKind::Secondary, pal, can_stop).clicked() {
                            app.service_busy = true;
                            app.send(AppCommand::StopService { name: s.name.clone() });
                        }
                        if widgets::button_ex(ui, "Restart", Some(Icon::Restart), ButtonKind::Secondary, pal, can_restart).clicked() {
                            app.service_busy = true;
                            app.send(AppCommand::RestartService { name: s.name.clone() });
                        }
                    });
                    if busy {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            widgets::spinner(ui, 14.0, pal.accent, pal);
                            ui.label(RichText::new("Waiting for the Service Control Manager…").size(11.5).color(pal.muted));
                        });
                    }
                    if !elevated && (s.state == ServiceState::Running || !s.can_stop) {
                        ui.add_space(6.0);
                        ui.add(
                            Label::new(
                                RichText::new("Starting, stopping or reconfiguring services requires administrator rights.")
                                    .size(11.0)
                                    .color(pal.warn),
                            )
                            .wrap(),
                        );
                    }

                    ui.add_space(10.0);
                    widgets::hline(ui, pal);
                    ui.add_space(10.0);

                    // Startup type
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Startup type").size(12.0).color(pal.muted));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let mut sel = s.start_type;
                            egui::ComboBox::from_id_salt("service_start_combo")
                                .width(184.0)
                                .selected_text(RichText::new(sel.as_str()).size(12.5).color(pal.text))
                                .show_ui(ui, |ui| {
                                    let mut options = vec![
                                        ServiceStartType::Automatic,
                                        ServiceStartType::AutomaticDelayed,
                                        ServiceStartType::Manual,
                                        ServiceStartType::Disabled,
                                    ];
                                    if matches!(s.start_type, ServiceStartType::Boot | ServiceStartType::System) {
                                        options.push(s.start_type);
                                    }
                                    for opt in options {
                                        ui.selectable_value(&mut sel, opt, opt.as_str());
                                    }
                                });
                            if sel != s.start_type {
                                app.service_busy = true;
                                app.send(AppCommand::SetServiceStartType {
                                    name: s.name.clone(),
                                    start_type: sel,
                                });
                            }
                        });
                    });
                    ui.add_space(4.0);
                    if s.start_type == ServiceStartType::AutomaticDelayed {
                        ui.label(
                            RichText::new("Starts automatically after the boot-critical services have finished.")
                                .size(11.0)
                                .color(pal.faint),
                        );
                    }

                    ui.add_space(10.0);
                    widgets::hline(ui, pal);
                    ui.add_space(10.0);

                    if !s.description.is_empty() {
                        ui.add(
                            Label::new(RichText::new(&s.description).size(12.0).color(pal.text)).wrap(),
                        );
                        ui.add_space(10.0);
                    }

                    ui.spacing_mut().item_spacing.y = 6.0;
                    widgets::kv(ui, "Service name", &s.name, pal);
                    widgets::kv(ui, "Status", s.state.as_str(), pal);
                    widgets::kv(ui, "Startup type", s.start_type.as_str(), pal);
                    widgets::kv(
                        ui,
                        "Process ID",
                        &s.pid.map(|p| p.to_string()).unwrap_or_else(|| "Not running".to_owned()),
                        pal,
                    );
                    widgets::kv(ui, "Can be stopped", if s.can_stop { "Yes" } else { "No" }, pal);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Binary path").size(11.5).color(pal.muted));
                    ui.add(
                        Label::new(
                            RichText::new(if s.binary_path.is_empty() { "—" } else { &s.binary_path })
                                .size(11.5)
                                .color(pal.text)
                                .monospace(),
                        )
                        .wrap()
                        .selectable(true),
                    );
                    ui.add_space(8.0);
                });
        });
}
