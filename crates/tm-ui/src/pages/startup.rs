//! Startup apps page: items from HKCU/HKLM Run keys and the Startup folders,
//! grouped by scope, with enable/disable switches.

use eframe::egui::{
    self, Align, FontFamily, FontId, Label, Layout, Rect, RichText, Ui, Vec2,
};
use tm_core::{StartupEntry, StartupSource};

use crate::app::{Loadable, TaskManagerApp};
use crate::icons::{Icon, paint_icon};
use crate::ipc::AppCommand;
use crate::pages;
use crate::theme::Palette;
use crate::widgets::{self, ButtonKind};

pub fn show(app: &mut TaskManagerApp, ui: &mut Ui, pal: &Palette) {
    let elevated = app
        .snapshot
        .as_ref()
        .map(|s| s.identity.is_elevated)
        .unwrap_or(false);

    // ---- Toolbar ----------------------------------------------------------
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let refresh = widgets::button_ex(
                ui,
                "Refresh",
                Some(Icon::Restart),
                ButtonKind::Secondary,
                pal,
                app.startup_busy.is_empty(),
            );
            if refresh.clicked() {
                app.refresh_startup();
            }
            if !elevated {
                ui.label(
                    RichText::new("Machine-wide items need administrator rights")
                        .size(11.5)
                        .color(pal.faint),
                );
            }
        });
    });
    ui.add_space(2.0);

    let Loadable::Ready(list) = &app.startup else {
        match &app.startup {
            Loadable::Failed(err) => {
                let err = err.clone();
                widgets::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    let mut retry = false;
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 22.0, Palette::soft(pal.danger, 0.12));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(22.0)),
                            Icon::Warning,
                            pal.danger,
                            1.2,
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("Could not read startup items").size(15.0).color(pal.text));
                        ui.add(Label::new(RichText::new(err).size(12.0).color(pal.muted)).wrap());
                        ui.add_space(10.0);
                        retry = widgets::button(ui, "Try again", ButtonKind::Primary, pal, true).clicked();
                        ui.add_space(20.0);
                    });
                    if retry {
                        app.refresh_startup();
                    }
                });
            }
            Loadable::Idle => app.refresh_startup(),
            _ => {
                widgets::card(ui, pal, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(70.0);
                        widgets::spinner(ui, 32.0, pal.accent, pal);
                        ui.add_space(10.0);
                        ui.label(RichText::new("Reading Run keys and Startup folders…").size(14.0).color(pal.text));
                        ui.add_space(70.0);
                    });
                });
            }
        }
        return;
    };

    if list.is_empty() {
        widgets::card(ui, pal, |ui| {
            ui.set_width(ui.available_width());
            widgets::empty_state(
                ui,
                Icon::Startup,
                "No startup apps found",
                "Nothing is registered in the current user or machine Run keys, or in the Startup folders.",
                None,
                pal,
            );
        });
        return;
    }

    // Own the list locally so the scroll closure can borrow `app` mutably.
    let list: Vec<StartupEntry> = list.clone();
    let mut user: Vec<&StartupEntry> = list.iter().filter(|e| !e.requires_admin).collect();
    let mut machine: Vec<&StartupEntry> = list.iter().filter(|e| e.requires_admin).collect();
    user.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    machine.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.scope.cmp(&b.scope))
    });

    egui::ScrollArea::vertical()
        .id_salt("startup_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !user.is_empty() {
                group_card(app, ui, pal, "Current user", "Starts when you sign in", true, &user, elevated);
                ui.add_space(12.0);
            }
            if !machine.is_empty() {
                group_card(
                    app,
                    ui,
                    pal,
                    "All users",
                    "Starts for every account on this PC",
                    false,
                    &machine,
                    elevated,
                );
                ui.add_space(12.0);
            }
            ui.add_space(4.0);
        });
}

#[allow(clippy::too_many_arguments)]
fn group_card(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    subtitle: &str,
    user_group: bool,
    entries: &[&StartupEntry],
    elevated: bool,
) {
    let _ = user_group;
    widgets::card(ui, pal, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_header(
            ui,
            title,
            Some(&format!(
                "{subtitle} · {} item{}",
                entries.len(),
                if entries.len() == 1 { "" } else { "s" }
            )),
            pal,
            |_| {},
        );
        ui.add_space(8.0);

        for (i, e) in entries.iter().enumerate() {
            if i > 0 {
                ui.add_space(6.0);
                widgets::hline(ui, pal);
                ui.add_space(6.0);
            }
            startup_row(app, ui, pal, e, elevated);
        }
    });
}

fn startup_row(app: &mut TaskManagerApp, ui: &mut Ui, pal: &Palette, e: &StartupEntry, elevated: bool) {
    let w = ui.available_width();
    let busy = app.startup_busy.contains(&e.id);
    let can_toggle = !busy && (!e.requires_admin || elevated);
    let mut toggle = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let switch_w = 46.0;
        let text_w = (w - switch_w - 46.0 - 10.0).max(120.0);
        // The left block holds the icon and text; the right block holds the
        // switch and an optional busy spinner.
        ui.allocate_ui_with_layout(
            Vec2::new(w - switch_w - 10.0, 52.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                pages::paint_proc_icon(ui.painter(), r, &e.name, pal);
                ui.allocate_ui_with_layout(
                    Vec2::new(text_w, 50.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(text_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            Label::new(RichText::new(widgets::truncate(&e.name, 64)).size(13.0).color(pal.text))
                                .truncate()
                                .wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .on_hover_text(&e.name);
                        ui.add(
                            Label::new(
                                RichText::new(&e.command)
                                    .size(11.0)
                                    .font(FontId::new(11.0, FontFamily::Monospace))
                                    .color(pal.muted),
                            )
                            .truncate()
                            .wrap_mode(egui::TextWrapMode::Truncate),
                        )
                        .on_hover_text(&e.command);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                            let source = match e.source {
                                StartupSource::RegistryRun => "Registry Run",
                                StartupSource::StartupFolder => "Startup folder",
                            };
                            widgets::badge(ui, source, pal.muted, pal.elevated);
                            widgets::badge(
                                ui,
                                &if e.scope.is_empty() { "Unknown scope".to_owned() } else { e.scope.clone() },
                                pal.accent,
                                Palette::soft(pal.accent, 0.12),
                            );
                            if e.requires_admin && !elevated {
                                widgets::badge(ui, "Admin required", pal.warn, Palette::soft(pal.warn, 0.13));
                            }
                        });
                    },
                );
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(switch_w, 52.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                let resp = widgets::switch(ui, e.enabled, can_toggle, pal);
                if resp.clicked() {
                    toggle = true;
                }
                if busy {
                    widgets::spinner(ui, 14.0, pal.accent, pal);
                }
                if !can_toggle && !busy {
                    resp.on_hover_text("Restart as administrator to change machine-wide startup items");
                } else if busy {
                    resp.on_hover_text("Applying change…");
                } else if e.enabled {
                    resp.on_hover_text("Enabled — click to disable");
                } else {
                    resp.on_hover_text("Disabled — click to enable");
                }
            },
        );
    });

    if toggle {
        app.startup_busy.insert(e.id.clone());
        app.send(AppCommand::SetStartupEnabled {
            entry: e.clone(),
            enabled: !e.enabled,
        });
    }
}
