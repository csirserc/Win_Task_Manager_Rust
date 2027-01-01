//! Reusable custom-painted widgets: gauges, meters, buttons, segmented
//! controls, badges, switches, search field and small helpers.

use std::f32::consts::PI;

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Label,
    Layout, Margin, Pos2, Response, RichText, Sense, Shadow, Shape, Stroke, TextEdit, Ui, Vec2,
};

use crate::icons::{Icon, paint_icon};
use crate::theme::{self, Palette, mix};

/// The card corner radius used across the whole app (16dp).
pub const CARD_RADIUS: u8 = 16;
/// The standard gap between cards and sections (16dp).
pub const SECTION_GAP: f32 = 16.0;
/// The standard horizontal page padding (24dp).
pub const PAGE_PADDING: i8 = 24;

/// Soft card: solid surface, 1dp hairline border and a barely-there shadow.
/// One padding (20dp) and one radius for every card in the app so the grid
/// reads evenly.
pub fn card_frame(pal: &Palette) -> Frame {
    Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(20))
        .shadow(Shadow {
            offset: [0, 1],
            blur: 6,
            spread: 0,
            color: pal.shadow(if pal.dark { 36 } else { 10 }),
        })
}

/// A card frame with a painted specular highlight along the top edge.
/// Returns whatever the content closure returns.
pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    let resp = card_frame(pal).show(ui, add);
    theme::paint_top_highlight(
        ui.painter(),
        resp.response.rect,
        CARD_RADIUS as f32,
        pal.highlight,
    );
    resp.inner
}

/// Inset tile drawn on top of a card: a slightly deeper soft fill with a
/// 12dp radius and a hairline border.
pub fn inset_frame(pal: &Palette) -> Frame {
    Frame::NONE
        .fill(pal.elevated)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
}

/// Uniform card header: 15px semibold title, 12px muted subtitle, actions
/// right-aligned on the same baseline.
pub fn card_header(ui: &mut Ui, title: &str, subtitle: Option<&str>, pal: &Palette, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(title)
                    .font(theme::font_title_medium(15.0))
                    .color(pal.text),
            );
            if let Some(sub) = subtitle {
                ui.label(
                    RichText::new(sub)
                        .font(theme::font_body_medium(12.0))
                        .color(pal.muted),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
        });
    });
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Toggle,
    Danger,
    DangerSoft,
}

pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind, pal: &Palette, enabled: bool) -> Response {
    button_ex(ui, text, None, kind, pal, enabled)
}

pub fn button_ex(
    ui: &mut Ui,
    text: &str,
    icon: Option<Icon>,
    kind: ButtonKind,
    pal: &Palette,
    enabled: bool,
) -> Response {
    // Soft buttons: 36dp tall, 10dp radius, in four styles — filled
    // (Primary), tonal (Secondary), outlined (Toggle), text (Ghost) plus
    // error variants. Hover/press apply a gentle state layer.
    let font = theme::font_label_large(13.0);
    let (base_fg, base_bg, outline) = if enabled {
        match kind {
            ButtonKind::Primary => (pal.on_accent, pal.accent, None),
            ButtonKind::Secondary => (
                pal.on_secondary_container,
                pal.secondary_container,
                None,
            ),
            ButtonKind::Ghost => (pal.accent, Color32::TRANSPARENT, None),
            ButtonKind::Toggle => (pal.on_primary_container, pal.primary_container, Some(pal.accent)),
            ButtonKind::Danger => (pal.on_danger, pal.danger, None),
            ButtonKind::DangerSoft => (
                pal.on_error_container,
                pal.error_container,
                Some(pal.danger),
            ),
        }
    } else {
        // Disabled buttons keep their shape but drop to the M3 disabled
        // colours (onSurface 38% on surfaceContainer 12%).
        (
            Palette::soft(pal.text, 0.38),
            Palette::soft(pal.surface_container_high, 0.12),
            Some(Palette::soft(pal.text, 0.12)),
        )
    };
    let probe = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), base_fg);
    let icon_extra = if icon.is_some() { 18.0 } else { 0.0 };
    let width = (probe.size().x + icon_extra + 28.0).max(if icon.is_some() { 36.0 } else { 0.0 });
    let height = 36.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    // Ease state-layer transitions so the interface feels fluid, not binary.
    let hover_t = if enabled {
        ui.ctx().animate_bool_responsive(resp.id.with("hover"), hovered)
    } else {
        0.0
    };

    // State layer: onPrimary/onSurface 8% on hover, 12% while pressed.
    let layer_fg = match kind {
        ButtonKind::Primary | ButtonKind::Danger => base_fg,
        ButtonKind::Ghost => base_fg,
        _ => pal.text,
    };
    let layer_alpha = if pressed { 0.12 } else { 0.08 * hover_t };
    let mut bg = base_bg;
    if layer_alpha > 0.0 && bg != Color32::TRANSPARENT {
        bg = theme::state_layer(bg, layer_fg, layer_alpha);
    }
    let fg = if kind == ButtonKind::Ghost && hovered {
        mix(base_fg, pal.text, 0.25)
    } else {
        base_fg
    };

    let painter = ui.painter_at(rect.expand(1.0));
    let radius = CornerRadius::same(10);
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, radius, bg);
    }
    if let Some(outline_color) = outline {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, outline_color), egui::StrokeKind::Inside);
    }

    let content_w = icon_extra + probe.size().x;
    let x0 = rect.center().x - content_w * 0.5;
    if let Some(icon) = icon {
        let icon_rect = egui::Rect::from_center_size(
            Pos2::new(x0 + 7.0, rect.center().y),
            Vec2::splat(16.0),
        );
        paint_icon(&painter, icon_rect, icon, fg, 1.1);
    }
    let galley = if fg != base_fg {
        painter.layout_no_wrap(text.to_owned(), font, fg)
    } else {
        probe
    };
    let text_pos = Pos2::new(
        x0 + icon_extra,
        rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, fg);

    resp
}

/// Soft icon button: a 36dp rounded-square target with a gentle state-layer
/// fill. When `active`, the fill becomes a tonal accent tint.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    tooltip: &str,
    active: bool,
    pal: &Palette,
    enabled: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(36.0), if enabled { Sense::click() } else { Sense::hover() });
    if !ui.is_rect_visible(rect) {
        return resp.on_hover_text(tooltip);
    }
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let hover_t = if enabled {
        ui.ctx().animate_bool_responsive(resp.id.with("hover"), hovered)
    } else {
        0.0
    };
    let layer_alpha = if pressed { 0.12 } else { 0.08 * hover_t };
    if active {
        painter.rect_filled(rect, CornerRadius::same(10), pal.primary_container);
        if layer_alpha > 0.0 {
            painter.rect_filled(
                rect,
                CornerRadius::same(10),
                theme::state_layer(pal.primary_container, pal.text, layer_alpha),
            );
        }
    } else if layer_alpha > 0.0 {
        painter.rect_filled(
            rect,
            CornerRadius::same(10),
            Palette::soft(pal.text, layer_alpha),
        );
    }
    let fg = if !enabled {
        Palette::soft(pal.text, 0.38)
    } else if active {
        pal.on_primary_container
    } else if hovered {
        pal.text
    } else {
        pal.muted
    };
    paint_icon(
        painter,
        egui::Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
        icon,
        fg,
        1.1,
    );
    resp.on_hover_text(tooltip)
}

/// Soft segmented control: one muted track with a raised white pill marking
/// the selection. Returns true when the selection changed.
pub fn segmented(
    ui: &mut Ui,
    options: &[&str],
    selected: &mut usize,
    pal: &Palette,
    fill_width: Option<f32>,
) -> bool {
    if options.is_empty() {
        return false;
    }
    let font = theme::font_label_large(12.5);
    let heights = 34.0;
    let pad = 3.0;
    let mut widths: Vec<f32> = options
        .iter()
        .map(|o| {
            let g = ui.painter().layout_no_wrap((*o).to_owned(), font.clone(), pal.text);
            (g.size().x + 24.0).max(48.0)
        })
        .collect();
    if let Some(total) = fill_width {
        let each = ((total - pad * 2.0) / options.len() as f32).max(36.0);
        widths = vec![each; options.len()];
    }
    let inner_w: f32 = widths.iter().sum();
    let total_w = inner_w + pad * 2.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, heights), Sense::hover());
    let painter = ui.painter().clone();
    // Muted track.
    painter.rect_filled(rect, CornerRadius::same(10), pal.control);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
    let mut changed = false;
    let mut x = rect.left() + pad;
    for (i, label) in options.iter().enumerate() {
        let w = widths[i];
        let seg_rect = egui::Rect::from_min_size(
            Pos2::new(x, rect.top() + pad),
            Vec2::new(w, heights - pad * 2.0),
        );
        let id = ui.scope_id().with(("seg", label, i));
        let resp = ui.interact(seg_rect, id, Sense::click());
        let active = i == *selected;
        let t = ui.ctx().animate_bool_responsive(id.with("active"), active);
        let hover_t = ui.ctx().animate_bool_responsive(id.with("hover"), resp.hovered() && !active);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        // Raised white pill for the selected segment.
        if t > 0.001 {
            let pill_rect = seg_rect.shrink2(Vec2::splat(0.5));
            painter.add(Shadow {
                offset: [0, 1],
                blur: 4,
                spread: 0,
                color: pal.shadow(if pal.dark { 60 } else { 16 }),
            }
            .as_shape(pill_rect, CornerRadius::same(8)));
            painter.rect_filled(
                pill_rect,
                CornerRadius::same(8),
                mix(pal.control, pal.surface_bright, t),
            );
        }
        if hover_t > 0.001 && !active {
            painter.rect_filled(
                seg_rect,
                CornerRadius::same(8),
                Palette::soft(pal.text, 0.06 * hover_t),
            );
        }
        let fg = mix(pal.muted, pal.text, t.max(hover_t * 0.5));
        let g = painter.layout_no_wrap((*label).to_owned(), font.clone(), fg);
        painter.galley(
            Pos2::new(
                seg_rect.center().x - g.size().x * 0.5,
                seg_rect.center().y - g.size().y * 0.5,
            ),
            g,
            fg,
        );
        if resp.clicked() && !active {
            *selected = i;
            changed = true;
        }
        x += w;
    }
    changed
}

/// Soft switch (46x28): the track fills with the accent when on and the
/// thumb grows slightly with a check icon. The caller owns the state and
/// decides when to flip it.
pub fn switch(ui: &mut Ui, on: bool, enabled: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(46.0, 28.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, on);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    // Disabled switches keep the thumb on the correct side but fade towards
    // the neutral track colour so they read as read-only.
    let track_t = if enabled { t } else { t * 0.35 };
    let track_color = mix(pal.control, pal.accent, track_t);
    let track = egui::Rect::from_center_size(rect.center(), Vec2::new(46.0, 28.0));
    painter.rect_filled(track, CornerRadius::same(14), track_color);
    if !on {
        painter.rect_stroke(
            track,
            CornerRadius::same(14),
            Stroke::new(1.5, if hovered { pal.border_strong } else { pal.border }),
            egui::StrokeKind::Inside,
        );
    }
    if hovered && enabled {
        let halo_x = egui::lerp((track.left() + 14.0)..=(track.right() - 14.0), t);
        painter.circle_filled(
            Pos2::new(halo_x, track.center().y),
            18.0,
            Palette::soft(if on { pal.on_accent } else { pal.text }, 0.08),
        );
    }
    // Thumb: 20dp off, 22dp on.
    let thumb_r = egui::lerp(10.0..=11.0, t);
    let thumb_x = egui::lerp((track.left() + thumb_r + 2.0)..=(track.right() - thumb_r - 2.0), t);
    let thumb_color = if enabled {
        mix(pal.faint, Color32::WHITE, t)
    } else {
        mix(pal.faint, Color32::from_rgb(0xC9, 0xD2, 0xDC), t)
    };
    let thumb = Pos2::new(thumb_x, track.center().y);
    painter.circle_filled(thumb + Vec2::new(0.0, 1.0), thumb_r, Color32::from_black_alpha(36));
    painter.circle_filled(thumb, thumb_r, thumb_color);
    if t > 0.5 {
        paint_icon(
            painter,
            egui::Rect::from_center_size(thumb, Vec2::splat(13.0)),
            Icon::Check,
            pal.accent,
            1.2,
        );
    }
    resp
}

/// Compact fixed-size toggle chip (56x28) for dense pickers such as the CPU
/// affinity dialog. Filled with a soft accent tint while `on`.
pub fn chip_toggle(ui: &mut Ui, text: &str, on: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(56.0, 28.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let radius = CornerRadius::same(7);
    let (bg, border, fg) = if on {
        (
            Palette::soft(pal.accent, if hovered { 0.28 } else { 0.20 }),
            Stroke::new(1.0, Palette::soft(pal.accent, 0.62)),
            pal.accent,
        )
    } else {
        (
            if hovered { pal.control_hover } else { pal.control },
            Stroke::new(1.0, if hovered { pal.border_strong } else { pal.border }),
            pal.text,
        )
    };
    let painter = ui.painter();
    painter.rect_filled(rect, radius, bg);
    painter.rect_stroke(rect, radius, border, egui::StrokeKind::Inside);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        theme::font_medium(11.5),
        fg,
    );
    resp
}

/// Soft chip: 8dp radius, 22dp tall, labelMedium text.
pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let font = theme::font_label_medium(11.5);
    let g = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 14.0, 22.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_S), bg);
        painter.galley(
            Pos2::new(rect.center().x - g.size().x * 0.5, rect.center().y - g.size().y * 0.5),
            g,
            fg,
        );
    }
    resp
}

/// Legend chip: colour dot + label.
pub fn legend_chip(ui: &mut Ui, color: Color32, label: &str, pal: &Palette) -> Response {
    let font = theme::font_regular(12.0);
    let g = ui.painter().layout_no_wrap(label.to_owned(), font, pal.muted);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(14.0 + g.size().x, 18.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.circle_filled(Pos2::new(rect.left() + 4.0, rect.center().y), 4.0, color);
        painter.galley(
            Pos2::new(rect.left() + 14.0, rect.center().y - g.size().y * 0.5),
            g,
            pal.muted,
        );
    }
    resp
}

// ---------------------------------------------------------------------------
// Gauges and meters
// ---------------------------------------------------------------------------

fn arc_points(center: Pos2, radius: f32, start_deg: f32, sweep_deg: f32) -> Vec<Pos2> {
    let steps = ((sweep_deg.abs() / 4.0).ceil() as usize).clamp(8, 90);
    (0..=steps)
        .map(|i| {
            let a = (start_deg + sweep_deg * i as f32 / steps as f32).to_radians();
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

/// Paint a 270-degree radial gauge with rounded caps, a soft glow, a big
/// centred value and an optional caption.
pub fn paint_radial_gauge(
    painter: &egui::Painter,
    rect: egui::Rect,
    fraction: f32,
    color: Color32,
    value_text: &str,
    caption: Option<&str>,
    pal: &Palette,
) {
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let stroke_w = (side * 0.085).clamp(4.5, 11.0);
    let radius = side * 0.5 - stroke_w * 0.85 - 1.0;
    let start = 135.0f32;
    let sweep = 270.0f32;
    let f = fraction.clamp(0.0, 1.0);

    // Track
    let track_pts = arc_points(center, radius, start, sweep);
    painter.add(Shape::line(track_pts.clone(), Stroke::new(stroke_w, pal.track)));
    painter.circle_filled(track_pts[0], stroke_w * 0.5, pal.track);
    painter.circle_filled(*track_pts.last().unwrap(), stroke_w * 0.5, pal.track);

    if f > 0.0015 {
        let val_pts = arc_points(center, radius, start, sweep * f);
        // Soft halo
        painter.add(Shape::line(
            val_pts.clone(),
            Stroke::new(stroke_w * 2.1, Palette::soft(color, 0.10)),
        ));
        // Arc body
        painter.add(Shape::line(val_pts.clone(), Stroke::new(stroke_w, color)));
        painter.circle_filled(val_pts[0], stroke_w * 0.5, color);
        painter.circle_filled(*val_pts.last().unwrap(), stroke_w * 0.5, color);
    }

    // Value text: shrink the font until the text fits inside the ring.
    let max_text_w = side * 0.60;
    let mut value_size = (side * 0.23).clamp(13.0, 34.0);
    let mut galley = painter.layout_no_wrap(
        value_text.to_owned(),
        theme::font_semibold(value_size),
        pal.text,
    );
    while galley.size().x > max_text_w && value_size > 8.5 {
        value_size -= 0.75;
        galley = painter.layout_no_wrap(
            value_text.to_owned(),
            theme::font_semibold(value_size),
            pal.text,
        );
    }
    let text_y = if caption.is_some() {
        center.y - value_size * 0.20
    } else {
        center.y
    };
    painter.galley(
        Pos2::new(center.x - galley.size().x * 0.5, text_y - galley.size().y * 0.5),
        galley,
        pal.text,
    );
    if let Some(caption) = caption {
        let cap_size = (side * 0.10).clamp(9.5, 12.0);
        let mut cap = painter.layout_no_wrap(
            caption.to_owned(),
            theme::font_regular(cap_size),
            pal.muted,
        );
        if cap.size().x > max_text_w {
            cap = painter.layout_no_wrap(
                truncate(caption, ((max_text_w / (cap_size * 0.58)).max(4.0)) as usize),
                theme::font_regular(cap_size),
                pal.muted,
            );
        }
        painter.galley(
            Pos2::new(
                center.x - cap.size().x * 0.5,
                center.y + value_size * 0.56 - cap.size().y * 0.5 + 2.0,
            ),
            cap,
            pal.muted,
        );
    }
}

pub fn radial_gauge(
    ui: &mut Ui,
    size: f32,
    fraction: f32,
    color: Color32,
    value_text: &str,
    caption: Option<&str>,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_radial_gauge(ui.painter(), rect, fraction, color, value_text, caption, pal);
    }
    resp
}

/// Horizontal rounded meter (0..1).
pub fn meter(ui: &mut Ui, width: f32, height: f32, fraction: f32, color: Color32, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(1.0), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let painter = ui.painter();
    let r = CornerRadius::same((height * 0.5).round().clamp(1.0, 255.0) as u8);
    painter.rect_filled(rect, r, pal.track);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let w = (rect.width() * f).max(height);
        let fill_rect = egui::Rect::from_min_size(rect.min, Vec2::new(w.min(rect.width()), rect.height()));
        painter.rect_filled(fill_rect, r, color);
    }
    resp
}

/// Multi-segment composition bar. Fraction values are relative parts of the
/// whole; leftover space shows the track.
pub fn segmented_bar(ui: &mut Ui, width: f32, height: f32, parts: &[(f32, Color32)], pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(1.0), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let painter = ui.painter();
    let track_r = CornerRadius::same((height * 0.5).round().clamp(1.0, 255.0) as u8);
    painter.rect_filled(rect, track_r, pal.track);
    let visible: Vec<(f32, Color32)> = parts
        .iter()
        .copied()
        .filter(|(f, _)| *f > 0.0005)
        .collect();
    if visible.is_empty() {
        return resp;
    }
    let gap = 2.0;
    let usable = rect.width() - gap * (visible.len().saturating_sub(1)) as f32;
    let mut x = rect.left();
    for (i, (frac, color)) in visible.iter().enumerate() {
        let last = i + 1 == visible.len();
        let w = if last {
            (rect.right() - x).max(0.0)
        } else {
            (usable * frac.clamp(0.0, 1.0)).max(0.0)
        };
        if w > 0.5 {
            let seg = egui::Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(w, rect.height()));
            let r = if visible.len() == 1 {
                track_r
            } else {
                CornerRadius::same((height * 0.3).round().clamp(1.0, 6.0) as u8)
            };
            painter.rect_filled(seg, r, *color);
            x += w + gap;
        }
    }
    resp
}

// ---------------------------------------------------------------------------
// Search box, spinner, empty state
// ---------------------------------------------------------------------------

pub fn search_box(
    ui: &mut Ui,
    id_salt: &str,
    query: &mut String,
    hint: &str,
    width: f32,
    pal: &Palette,
) -> Response {
    let mut clear_clicked = false;
    let frame = Frame::NONE
        .fill(pal.control)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 5));
    let inner = frame.show(ui, |ui| {
        ui.set_width(width - 20.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), icon_rect, Icon::Search, pal.faint, 1.15);
            let has_text = !query.is_empty();
            let text_w = (width - 20.0 - 16.0 - 7.0 - 4.0 - if has_text { 22.0 } else { 0.0 }).max(40.0);
            let response = ui.add(
                TextEdit::singleline(query)
                    .id_salt(id_salt)
                    .hint_text(RichText::new(hint).size(13.0).color(pal.faint))
                    .font(FontId::new(13.0, FontFamily::Proportional))
                    .text_color(pal.text)
                    .frame(Frame::NONE)
                    .margin(Margin::ZERO)
                    .desired_width(text_w),
            );
            if has_text {
                let (clear_rect, clear_resp) =
                    ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                if clear_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(clear_rect.center(), Vec2::splat(11.0)),
                    Icon::Close,
                    if clear_resp.hovered() { pal.text } else { pal.faint },
                    1.2,
                );
                if clear_resp.clicked() {
                    clear_clicked = true;
                }
            }
            response
        })
        .inner
    });
    if clear_clicked {
        query.clear();
    }
    inner.inner
}

/// Animated spinner arc. Requests repaint while visible.
pub fn spinner(ui: &mut Ui, size: f32, color: Color32, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        let t = ui.input(|i| i.time) as f32;
        let painter = ui.painter();
        let center = rect.center();
        let radius = size * 0.5 - 2.0;
        let sw = (size * 0.14).clamp(1.8, 3.4);
        let track = arc_points(center, radius, 0.0, 360.0);
        painter.add(Shape::line(track, Stroke::new(sw, pal.track)));
        let start = (t * 320.0) % 360.0;
        let pts = arc_points(center, radius, start, 100.0);
        painter.add(Shape::line(pts.clone(), Stroke::new(sw, color)));
        painter.circle_filled(pts[0], sw * 0.5, color);
        painter.circle_filled(*pts.last().unwrap(), sw * 0.5, color);
        ui.ctx().request_repaint();
    }
    resp
}

/// Full-width empty/error state with icon, title and body.
pub fn empty_state(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    body: &str,
    action: Option<(&str, ButtonKind)>,
    pal: &Palette,
) -> Option<Response> {
    let mut action_resp = None;
    ui.vertical_centered(|ui| {
        ui.add_space(26.0);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 22.0, Palette::soft(pal.accent, 0.10));
        paint_icon(ui.painter(), egui::Rect::from_center_size(r.center(), Vec2::splat(22.0)), icon, pal.accent, 1.25);
        ui.add_space(8.0);
        ui.label(RichText::new(title).size(15.0).color(pal.text));
        ui.add(egui::Label::new(RichText::new(body).size(12.5).color(pal.muted)).wrap());
        if let Some((label, kind)) = action {
            ui.add_space(8.0);
            action_resp = Some(button(ui, label, kind, pal, true));
        }
        ui.add_space(18.0);
    });
    action_resp
}

/// Small vertical spacer that also plays nicely inside horizontal layouts.
pub fn vspace(ui: &mut Ui, height: f32) {
    ui.add_space(height);
}

/// M3 divider: a 1dp `outlineVariant` rule spanning the available width.
pub fn hline(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, pal.outline_variant),
    );
}

/// Wrap text with a muted label style.
pub fn muted(text: impl Into<String>, size: f32, pal: &Palette) -> RichText {
    RichText::new(text).size(size).color(pal.muted)
}

pub fn body(text: impl Into<String>, size: f32, pal: &Palette) -> RichText {
    RichText::new(text).size(size).color(pal.text)
}

/// Truncate a string to `max_chars` with an ellipsis (char-safe).
pub fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Key/value row used in detail panes and property dialogs.
pub fn kv(ui: &mut Ui, label: &str, value: &str, pal: &Palette) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            Vec2::new(106.0, 18.0),
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.add(Label::new(RichText::new(label).size(12.0).color(pal.muted)).wrap());
            },
        );
        ui.add(Label::new(RichText::new(value).size(12.5).color(pal.text)).wrap());
    });
}

/// Lay out `count` cells in as many equal columns as fit, calling `add` with
/// the cell index and width. Each cell is laid out top-down with fixed width.
pub fn responsive_cells(
    ui: &mut Ui,
    min_width: f32,
    gap: f32,
    count: usize,
    add: impl FnMut(&mut Ui, usize, f32),
) {
    responsive_cells_max(ui, min_width, f32::MAX, gap, count, add);
}

/// Like [`responsive_cells`], but no cell grows wider than `max_width`
/// (cells stay left-aligned when the row does not fill the full width).
pub fn responsive_cells_max(
    ui: &mut Ui,
    min_width: f32,
    max_width: f32,
    gap: f32,
    count: usize,
    mut add: impl FnMut(&mut Ui, usize, f32),
) {
    if count == 0 {
        return;
    }
    let avail = ui.available_width().max(80.0);
    let cols = (((avail + gap) / (min_width + gap)).floor() as usize).clamp(1, count);
    let cell_w = ((avail - gap * (cols.saturating_sub(1)) as f32) / cols as f32)
        .floor()
        .min(max_width)
        .max(60.0);
    let mut idx = 0;
    while idx < count {
        let row_height = ui.spacing().interact_size.y;
        let _ = row_height;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.spacing_mut().item_spacing.y = gap;
            for _ in 0..cols {
                if idx >= count {
                    break;
                }
                ui.allocate_ui_with_layout(
                    Vec2::new(cell_w, 10.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(cell_w);
                        add(ui, idx, cell_w);
                    },
                );
                idx += 1;
            }
        });
        ui.add_space(gap - 6.0);
    }
}

/// 270° helper for arc-based decorations elsewhere.
#[allow(dead_code)]
pub fn deg(rad: f32) -> f32 {
    rad * 180.0 / PI
}
