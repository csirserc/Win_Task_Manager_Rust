//! Licensing and ownership information for Rust Task Manager.
//!
//! CSIR-SERC (Council of Scientific and Industrial Research – Structural
//! Engineering Research Centre), Chennai, India, is the sole owner of this
//! software. The public copy of the End User License Agreement lives on
//! GitHub; every surface that mentions licensing links to it so users can
//! read the terms that govern their use.

use eframe::egui::{Color32, CursorIcon, Pos2, RichText, Sense, Ui, Vec2};

use crate::icons::{Icon, paint_icon};
use crate::theme::{self, Palette};

/// Short owner name shown in footers and status bars.
pub const OWNER: &str = "CSIR-SERC";

/// Full legal name of the owner.
pub const OWNER_FULL: &str =
    "Council of Scientific and Industrial Research – Structural Engineering Research Centre";

/// Public copy of the End User License Agreement.
pub const EULA_URL: &str =
    "https://github.com/csirserc/Win_Task_Manager_Rust/blob/main/EULA.md";

/// Copyright line pinned to the bottom of every window.
pub const COPYRIGHT: &str = "© 2026 CSIR-SERC. All rights reserved.";

/// One-line license classification.
pub const LICENSE_LABEL: &str = "Proprietary software";

/// Product name.
pub const APP_NAME: &str = "Rust Task Manager";

/// Product version, taken from the workspace manifest.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compact licensing block for the bottom of the navigation drawer: a
/// copyright line and a tappable EULA row with an external-link affordance.
/// Drawn as one fixed-height painter block so it renders identically
/// regardless of the parent layout direction (the drawer footer is laid out
/// bottom-up, which would otherwise reverse widget order).
pub fn drawer_footer(ui: &mut Ui, pal: &Palette) {
    const HEIGHT: f32 = 78.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    // Divider above the block.
    painter.line_segment(
        [Pos2::new(rect.left(), rect.top() + 0.5), Pos2::new(rect.right(), rect.top() + 0.5)],
        eframe::egui::Stroke::new(1.0, pal.border),
    );
    painter.text(
        Pos2::new(rect.left(), rect.top() + 12.0),
        eframe::egui::Align2::LEFT_TOP,
        format!("© 2026 {OWNER}"),
        theme::font_label_medium(11.5),
        pal.muted,
    );
    painter.text(
        Pos2::new(rect.left(), rect.top() + 30.0),
        eframe::egui::Align2::LEFT_TOP,
        LICENSE_LABEL,
        theme::font_label_small(10.5),
        pal.faint,
    );
    // EULA row pinned to the bottom of the block.
    let row_rect = eframe::egui::Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - 20.0),
        Vec2::new(rect.width(), 20.0),
    );
    let resp = ui.interact(row_rect, ui.scope_id().with("drawer_eula"), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let fg = if resp.hovered() { mix_accent(pal, 0.75) } else { pal.accent };
    painter.text(
        Pos2::new(row_rect.left(), row_rect.center().y),
        eframe::egui::Align2::LEFT_CENTER,
        "EULA",
        theme::font_label_medium(11.5),
        fg,
    );
    paint_icon(
        painter,
        eframe::egui::Rect::from_center_size(
            Pos2::new(row_rect.left() + 34.0, row_rect.center().y),
            Vec2::splat(13.0),
        ),
        Icon::External,
        fg,
        1.15,
    );
    if resp.clicked() {
        open_eula(ui);
    }
    resp.on_hover_text("Open the End User License Agreement");
}

/// Single-row licensing strip for the bottom status bar of the main area.
/// Left side carries the product name and version; the right side carries
/// the owner, the copyright and a tappable EULA link.
pub fn status_strip(ui: &mut Ui, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(APP_NAME)
                .font(theme::font_label_medium(11.5))
                .color(pal.muted),
        );
        ui.label(
            RichText::new(format!("v{APP_VERSION}"))
                .font(theme::font_label_small(11.0))
                .color(pal.faint),
        );
        ui.with_layout(eframe::egui::Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            // Clickable EULA link with an external-link icon.
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 20.0), Sense::click());
            if ui.is_rect_visible(rect) {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let fg = if resp.hovered() { mix_accent(pal, 0.75) } else { pal.accent };
                let painter = ui.painter();
                painter.text(
                    Pos2::new(rect.left(), rect.center().y),
                    eframe::egui::Align2::LEFT_CENTER,
                    "EULA",
                    theme::font_label_medium(11.5),
                    fg,
                );
                paint_icon(
                    painter,
                    eframe::egui::Rect::from_center_size(
                        Pos2::new(rect.left() + 34.0, rect.center().y),
                        Vec2::splat(13.0),
                    ),
                    Icon::External,
                    fg,
                    1.15,
                );
                if resp.clicked() {
                    open_eula(ui);
                }
                resp.on_hover_text("Open the End User License Agreement");
            }
            ui.label(
                RichText::new(COPYRIGHT)
                    .font(theme::font_label_small(11.0))
                    .color(pal.faint),
            );
        });
    });
}

/// Accent nudged towards `on_surface` so the EULA link stays legible on
/// hover without losing its primary identity.
fn mix_accent(pal: &Palette, t: f32) -> Color32 {
    let a = pal.accent.to_srgba_unmultiplied();
    let b = pal.text.to_srgba_unmultiplied();
    let lerp = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2]))
}

/// Standalone EULA hyperlink used in the Settings → About section.
pub fn eula_hyperlink(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.hyperlink_to(
        RichText::new(text).font(theme::font_label_large(12.5)).color(pal.accent),
        EULA_URL,
    );
}

/// Open the public EULA in the default browser.
pub fn open_eula(ui: &Ui) {
    ui.ctx().open_url(eframe::egui::OpenUrl::new_tab(EULA_URL));
}
