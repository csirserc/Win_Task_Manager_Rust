//! Settings page: theme, accent colour, sampling interval, elevation,
//! local data and about information.

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Label, Layout, Rect, Response, RichText,
    Sense, Stroke, Ui, Vec2,
};
use tm_core::units::format_bytes;
use tm_core::SystemSnapshot;

use crate::app::{Loadable, TaskManagerApp};
use crate::icons::{Icon, paint_icon};
use crate::ipc::AppCommand;
use crate::license;
use crate::settings::{Accent, Settings, ThemeMode};
use crate::theme::{self, Palette};
use crate::widgets::{self, ButtonKind};

pub fn show(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snapshot: Option<&SystemSnapshot>,
) {
    let scroll_bottom = app.scroll_bottom;
    egui::ScrollArea::vertical()
        .id_salt("settings_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut changed = false;
            // ---- Startup -------------------------------------------------
            section(ui, pal, "Startup", "Launch Rust Task Manager automatically when you sign in", |ui| {
                startup_card(ui, pal, app);
            });

            ui.add_space(12.0);

            // ---- Appearance ----------------------------------------------
            section(ui, pal, "Appearance", "How the dashboard looks on this PC", |ui| {
                setting_row(
                    ui,
                    pal,
                    "Theme",
                    "Follow Windows or pin the interface to dark or light.",
                    |ui| {
                        let mut idx = match app.settings.theme {
                            ThemeMode::Dark => 0,
                            ThemeMode::Light => 1,
                            ThemeMode::System => 2,
                        };
                        if widgets::segmented(ui, &["Dark", "Light", "System"], &mut idx, pal, Some(232.0)) {
                            app.settings.theme = match idx {
                                0 => ThemeMode::Dark,
                                1 => ThemeMode::Light,
                                _ => ThemeMode::System,
                            };
                            changed = true;
                        }
                    },
                );
                ui.add_space(10.0);
                widgets::hline(ui, pal);
                ui.add_space(10.0);
                setting_row(
                    ui,
                    pal,
                    "Accent colour",
                    "Used for highlights, selection states and the primary action.",
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for accent in Accent::ALL {
                                let selected = app.settings.accent == accent;
                                let resp = swatch(ui, accent, selected, pal);
                                if resp
                                    .clone()
                                    .on_hover_text(accent.label())
                                    .clicked()
                                    && !selected
                                {
                                    app.settings.accent = accent;
                                    changed = true;
                                }
                            }
                        });
                    },
                );
            });

            ui.add_space(12.0);

            // ---- Sampling ------------------------------------------------
            section(ui, pal, "Sampling", "Freshness of live performance data", |ui| {
                setting_row(
                    ui,
                    pal,
                    "Update interval",
                    "How often CPU, memory, disk, GPU and network counters are refreshed. History covers the last 15 minutes at every setting.",
                    |ui| {
                        let cur = Settings::INTERVALS
                            .iter()
                            .position(|v| *v == app.settings.interval_ms)
                            .unwrap_or(0);
                        let mut idx = cur;
                        if widgets::segmented(
                            ui,
                            &["1 second", "2 seconds", "5 seconds"],
                            &mut idx,
                            pal,
                            Some(232.0),
                        ) {
                            let ms = Settings::INTERVALS[idx];
                            app.settings.interval_ms = ms;
                            changed = true;
                            app.send(AppCommand::SetInterval(ms));
                        }
                    },
                );
            });

            ui.add_space(12.0);

            // ---- Elevation -----------------------------------------------
            let elevated = snapshot.map(|s| s.identity.is_elevated).unwrap_or(false);
            let is_admin = snapshot.map(|s| s.identity.is_admin).unwrap_or(false);
            section(ui, pal, "Elevation", "Privileges for managing processes and services", |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    let color = if elevated { pal.good } else { pal.muted };
                    ui.painter().rect_filled(r, CornerRadius::same(10), Palette::soft(color, 0.14));
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(21.0)),
                        if elevated { Icon::ShieldCheck } else { Icon::Shield },
                        color,
                        1.15,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if elevated {
                                    "Running as administrator"
                                } else {
                                    "Running as a standard user"
                                })
                                .size(13.5)
                                .color(pal.text),
                            );
                            if elevated {
                                widgets::badge(ui, "Elevated", pal.good, Palette::soft(pal.good, 0.14));
                            }
                        });
                        ui.add(
                            Label::new(
                                RichText::new(if elevated {
                                    "Every action in this window runs with full administrator rights. Ending protected processes, changing service configuration and toggling machine-wide startup items are available."
                                } else if is_admin {
                                    "Most actions work, but protected processes, service changes and machine-wide startup items need an elevated session. Restarting asks Windows for consent (UAC) and then closes this window."
                                } else {
                                    "This Windows account is not a member of the Administrators group, so the app cannot elevate. Sign in with an administrator account to manage protected processes, services and machine-wide startup items."
                                })
                                .size(12.0)
                                .color(pal.muted),
                            )
                            .wrap(),
                        );
                        if !elevated && is_admin {
                            ui.add_space(8.0);
                            if widgets::button_ex(
                                ui,
                                "Restart as administrator",
                                Some(Icon::Power),
                                ButtonKind::Primary,
                                pal,
                                true,
                            )
                            .clicked()
                            {
                                app.send(AppCommand::RelaunchElevated);
                            }
                        }
                    });
                });
            });

            ui.add_space(12.0);

            // ---- Local data ----------------------------------------------
            section(ui, pal, "Local data", "Everything stays on this machine", |ui| {
                ui.add(
                    Label::new(
                        RichText::new("Rust Task Manager has no telemetry, ads or network features. Snapshots live only in memory; the sole file it writes is this settings file:")
                            .size(12.0)
                            .color(pal.muted),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                match Settings::config_path() {
                    Some(path) => {
                        let text = path.to_string_lossy().to_string();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add(
                                Label::new(RichText::new(&text).size(11.5).color(pal.text).monospace())
                                    .wrap()
                                    .selectable(true),
                            );
                            if widgets::icon_button(ui, Icon::Copy, "Copy settings path", false, pal, true).clicked() {
                                ui.ctx().copy_text(text.clone());
                                app.toast(true, "Path copied", "Settings file location");
                            }
                        });
                    }
                    None => {
                        ui.label(
                            RichText::new("APPDATA is not defined; settings will not persist.")
                                .size(12.0)
                                .color(pal.warn),
                        );
                    }
                }
                ui.add_space(10.0);
                if widgets::button(ui, "Reset settings to defaults", ButtonKind::Secondary, pal, true).clicked() {
                    app.settings = Settings::default();
                    app.settings.save();
                    app.send(AppCommand::SetInterval(app.settings.interval_ms));
                    app.toast(true, "Settings reset", "Theme, accent and sampling restored to defaults");
                }
            });

            ui.add_space(12.0);

            // ---- About ---------------------------------------------------
            section(ui, pal, "About", "Version and technology", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(14), Palette::soft(pal.accent, 0.16));
                    ui.painter().rect_stroke(
                        r,
                        CornerRadius::same(14),
                        Stroke::new(1.0, Palette::soft(pal.accent, 0.45)),
                        egui::StrokeKind::Inside,
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(28.0)),
                        Icon::Performance,
                        pal.accent,
                        1.15,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Rust Task Manager").size(16.0).color(pal.text));
                            widgets::badge(
                                ui,
                                &format!("v{}", env!("CARGO_PKG_VERSION")),
                                pal.accent,
                                Palette::soft(pal.accent, 0.13),
                            );
                        });
                        ui.add(
                            Label::new(
                                RichText::new("A fast, standalone Windows task manager and performance monitor written entirely in Rust.")
                                    .size(12.0)
                                    .color(pal.muted),
                            )
                            .wrap(),
                        );
                    });
                });
                ui.add_space(12.0);
                widgets::hline(ui, pal);
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.y = 6.0;
                widgets::kv(ui, "Interface", "egui / eframe 0.38", pal);
                widgets::kv(ui, "Data sources", "Win32 · NtQuerySystemInformation · PDH · DXGI", pal);
                widgets::kv(ui, "Target", "Windows 10 22H2 and Windows 11 · x64", pal);
                widgets::kv(ui, "Sampling", "1 Hz by default · 15 minutes of history", pal);
                if let Some(s) = snapshot {
                    widgets::kv(
                        ui,
                        "This machine",
                        &format!(
                            "{} · {} logical processors · {} RAM",
                            s.identity.hostname,
                            s.identity.logical_cores,
                            format_bytes(s.identity.total_memory_bytes)
                        ),
                        pal,
                    );
                }
            });

            ui.add_space(12.0);

            // ---- License & Ownership --------------------------------------
            section(
                ui,
                pal,
                "License & ownership",
                "Who owns this software and what governs its use",
                |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(theme::RADIUS_M),
                            pal.primary_container,
                        );
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(21.0)),
                            Icon::ShieldCheck,
                            pal.on_primary_container,
                            1.15,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(license::OWNER)
                                    .font(theme::font_title_small(13.5))
                                    .color(pal.text),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new(license::OWNER_FULL)
                                        .font(theme::font_body_medium(12.0))
                                        .color(pal.muted),
                                )
                                .wrap(),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    widgets::hline(ui, pal);
                    ui.add_space(10.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    widgets::kv(ui, "Owner", "CSIR-SERC — sole owner", pal);
                    widgets::kv(ui, "License", license::LICENSE_LABEL, pal);
                    widgets::kv(ui, "Copyright", license::COPYRIGHT, pal);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if widgets::button_ex(
                            ui,
                            "View End User License Agreement",
                            Some(Icon::External),
                            ButtonKind::Primary,
                            pal,
                            true,
                        )
                        .clicked()
                        {
                            license::open_eula(ui);
                        }
                        ui.label(
                            RichText::new("The EULA also lives in the bottom status bar of every page.")
                                .font(theme::font_body_medium(12.0))
                                .color(pal.muted),
                        );
                    });
                },
            );

            if changed {
                app.settings.save();
            }
            ui.add_space(8.0);
            if scroll_bottom {
                ui.scroll_to_cursor(Some(Align::BOTTOM));
            }
        });
}

fn startup_card(ui: &mut Ui, pal: &Palette, app: &mut TaskManagerApp) {
    let (enabled, busy, loading, status_text, status_color, registered_path) = match &app.autostart {
        Loadable::Ready(info) => {
            let (text, color) = if info.enabled {
                ("Registered for the current user".to_owned(), pal.good)
            } else if info.registered && !info.matches_current_exe {
                (
                    "A sign-in entry exists but points to a different executable. Turn this on to update it."
                        .to_owned(),
                    pal.warn,
                )
            } else if info.registered && !info.approved {
                (
                    "The entry is currently turned off in Windows Startup Apps. Turn this on to re-enable it."
                        .to_owned(),
                    pal.warn,
                )
            } else {
                (
                    "Not registered. The app only starts when you open it yourself.".to_owned(),
                    pal.muted,
                )
            };
            let path = if info.registered {
                info.registered_command.clone()
            } else {
                Some(format!("\"{}\"", info.exe_path))
            };
            (info.enabled, app.autostart_busy, false, text, color, path)
        }
        Loadable::Loading => (
            false,
            true,
            true,
            "Checking the sign-in registry entry…".to_owned(),
            pal.muted,
            None,
        ),
        Loadable::Failed(err) => (
            false,
            false,
            false,
            format!("Could not read the sign-in entry: {err}"),
            pal.danger,
            None,
        ),
        Loadable::Idle => (
            false,
            false,
            true,
            "Checking the sign-in registry entry…".to_owned(),
            pal.muted,
            None,
        ),
    };

    setting_row(
        ui,
        pal,
        "Start with Windows",
        "Adds this executable to your per-user sign-in items (HKCU Run key). Works for the portable app with no installer or administrator rights. Windows may still ask you to confirm startup apps after a major update.",
        |ui| {
            if widgets::switch(ui, enabled, !busy && !loading, pal).clicked() {
                app.set_autostart(!enabled);
            }
            if widgets::button(ui, "Refresh", ButtonKind::Ghost, pal, !busy && !loading)
                .on_hover_text("Re-read the sign-in entry")
                .clicked()
            {
                app.refresh_autostart();
            }
        },
    );

    ui.add_space(10.0);
    widgets::hline(ui, pal);
    ui.add_space(10.0);

    // Status card
    status_strip(ui, pal, status_color, &status_text, registered_path.as_deref());
}

/// A compact frosted status strip showing whether startup registration is
/// active, plus the exact command stored in the Run key.
fn status_strip(
    ui: &mut Ui,
    pal: &Palette,
    color: Color32,
    status: &str,
    command: Option<&str>,
) {
    let resp = egui::Frame::NONE
        .fill(pal.elevated)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, color);
                ui.label(
                    RichText::new(status)
                        .font(theme::font_medium(12.5))
                        .color(pal.text),
                );
            });
            if let Some(cmd) = command {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    ui.add(
                        Label::new(
                            RichText::new(cmd)
                                .font(theme::font_mono(11.5))
                                .color(pal.muted),
                        )
                        .wrap()
                        .selectable(true),
                    );
                });
            }
        });
    theme::paint_top_highlight(ui.painter(), resp.response.rect, 12.0, pal.highlight);
}

fn section(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    subtitle: &str,
    add: impl FnOnce(&mut Ui),
) {
    widgets::card(ui, pal, |ui| {
        ui.set_width(ui.available_width());
        widgets::card_header(ui, title, Some(subtitle), pal, |_| {});
        ui.add_space(10.0);
        add(ui);
    });
}

fn setting_row(
    ui: &mut Ui,
    pal: &Palette,
    title: &str,
    description: &str,
    add_control: impl FnOnce(&mut Ui),
) {
    let w = ui.available_width();
    let control_w = 244.0f32.min((w * 0.45).max(150.0));
    let text_w = (w - control_w - 12.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 10.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(title).size(13.0).color(pal.text));
                ui.add(
                    Label::new(RichText::new(description).size(11.5).color(pal.muted)).wrap(),
                );
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(control_w, 10.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.set_width(control_w);
                add_control(ui);
            },
        );
    });
}

fn swatch(ui: &mut Ui, accent: Accent, selected: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let (r, g, b) = accent.rgb();
    let color = Color32::from_rgb(r, g, b);
    let center = rect.center();
    let painter = ui.painter();
    if selected {
        painter.circle_stroke(center, 13.5, Stroke::new(1.8, pal.text));
    } else if resp.hovered() {
        painter.circle_stroke(center, 13.5, Stroke::new(1.0, pal.border_strong));
    }
    painter.circle_filled(center, 10.0, color);
    if selected {
        paint_icon(
            painter,
            Rect::from_center_size(center, Vec2::splat(12.0)),
            Icon::Check,
            Color32::from_rgb(10, 16, 22),
            1.6,
        );
    }
    resp
}
