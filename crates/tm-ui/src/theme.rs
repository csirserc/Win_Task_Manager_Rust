//! Colour palette, typography, glass backdrop and egui styling.

use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Mesh, Pos2, Rect, Shadow, Shape, Stroke, TextStyle, Theme, Visuals,
};
use egui::style::{WidgetVisuals, Widgets};

use crate::settings::{Accent, ThemeMode};

/// Semantic colour palette for one resolved theme. Many surface colours are
/// translucent on purpose: everything is layered over the painted ambient
/// backdrop to produce the frosted-glass look.
#[derive(Clone, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Opaque base colour (window clear colour and fallback).
    pub bg: Color32,
    /// Vertical gradient endpoints of the ambient backdrop.
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    /// Ambient glow blobs (already carrying their own alpha).
    pub glow_accent: Color32,
    pub glow_secondary: Color32,
    pub glow_tertiary: Color32,
    /// Floating glass sidebar.
    pub sidebar: Color32,
    /// Frosted card surface.
    pub card: Color32,
    pub card_hover: Color32,
    /// Inset glass tile drawn on top of a card.
    pub elevated: Color32,
    /// Near-opaque surface for menus, tooltips, toasts and modals.
    pub popup: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    /// Glass rim colours.
    pub border: Color32,
    pub border_strong: Color32,
    /// Specular highlight along the top edge of glass surfaces.
    pub highlight: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub on_danger: Color32,
    pub track: Color32,
    pub grid: Color32,
    pub chart_bg: Color32,
    pub cpu: Color32,
    pub mem: Color32,
    pub gpu: Color32,
    pub disk: Color32,
    pub net_up: Color32,
    pub net_down: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

impl Palette {
    pub fn dark(accent: Accent) -> Self {
        let (ar, ag, ab) = accent.rgb();
        Self {
            dark: true,
            bg: rgb(0x06090F),
            bg_top: rgb(0x0C1422),
            bg_bottom: rgb(0x05080E),
            glow_accent: rgba(ar, ag, ab, 92),
            glow_secondary: rgba(0x4C, 0x63, 0xF5, 72),
            glow_tertiary: rgba(0x14, 0xB8, 0xD4, 40),
            sidebar: rgba(255, 255, 255, 13),
            card: rgba(255, 255, 255, 15),
            card_hover: rgba(255, 255, 255, 17),
            elevated: rgba(255, 255, 255, 10),
            popup: rgba(16, 24, 37, 248),
            control: rgba(255, 255, 255, 15),
            control_hover: rgba(255, 255, 255, 26),
            border: rgba(255, 255, 255, 24),
            border_strong: rgba(255, 255, 255, 48),
            highlight: rgba(255, 255, 255, 40),
            text: rgb(0xEDF3FA),
            muted: rgb(0x9BAFC5),
            faint: rgb(0x6C8299),
            accent: Color32::from_rgb(ar, ag, ab),
            on_accent: rgb(0x04121C),
            on_danger: rgb(0x2A0A0D),
            track: rgba(255, 255, 255, 22),
            grid: rgba(255, 255, 255, 15),
            chart_bg: rgba(4, 8, 15, 96),
            cpu: Color32::from_rgb(0x56, 0xA4, 0xFF),
            mem: Color32::from_rgb(0xB6, 0x93, 0xFF),
            gpu: Color32::from_rgb(0x45, 0xE0, 0x9F),
            disk: Color32::from_rgb(0xFF, 0xB8, 0x5A),
            net_up: Color32::from_rgb(0xFF, 0x80, 0x98),
            net_down: Color32::from_rgb(0x4F, 0xD6, 0xEC),
            good: Color32::from_rgb(0x45, 0xE0, 0x9F),
            warn: Color32::from_rgb(0xFF, 0xCB, 0x5C),
            danger: Color32::from_rgb(0xFF, 0x64, 0x74),
        }
    }

    pub fn light(accent: Accent) -> Self {
        let (ar, ag, ab) = accent.rgb();
        // Darken the accent a little on light backgrounds for readable text.
        let accent_l = match accent {
            Accent::Sky => Color32::from_rgb(0x0B, 0x7F, 0xD4),
            Accent::Violet => Color32::from_rgb(0x66, 0x45, 0xE0),
            Accent::Emerald => Color32::from_rgb(0x0C, 0x9A, 0x6A),
            Accent::Amber => Color32::from_rgb(0xBE, 0x74, 0x06),
            Accent::Rose => Color32::from_rgb(0xDC, 0x3B, 0x5A),
        };
        Self {
            dark: false,
            bg: Color32::from_rgb(0xE6, 0xED, 0xF7),
            bg_top: Color32::from_rgb(0xF4, 0xF8, 0xFD),
            bg_bottom: rgb(0xE1EAF6),
            glow_accent: rgba(ar, ag, ab, 84),
            glow_secondary: rgba(0x6D, 0x7D, 0xFF, 62),
            glow_tertiary: rgba(0x2C, 0xC4, 0xE0, 56),
            sidebar: rgba(255, 255, 255, 138),
            card: rgba(255, 255, 255, 158),
            card_hover: rgba(15, 35, 62, 11),
            elevated: rgba(255, 255, 255, 118),
            popup: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            control: rgba(255, 255, 255, 146),
            control_hover: rgba(255, 255, 255, 222),
            border: rgba(18, 42, 74, 28),
            border_strong: rgba(18, 42, 74, 58),
            highlight: rgba(255, 255, 255, 235),
            text: Color32::from_rgb(0x13, 0x20, 0x2E),
            muted: Color32::from_rgb(0x52, 0x66, 0x7C),
            faint: Color32::from_rgb(0x7E, 0x91, 0xA7),
            accent: accent_l,
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            on_danger: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            track: rgba(18, 42, 74, 26),
            grid: rgba(18, 42, 74, 20),
            chart_bg: rgba(255, 255, 255, 112),
            cpu: Color32::from_rgb(0x2B, 0x77, 0xE0),
            mem: Color32::from_rgb(0x76, 0x57, 0xE6),
            gpu: Color32::from_rgb(0x11, 0x9B, 0x67),
            disk: Color32::from_rgb(0xD4, 0x82, 0x16),
            net_up: Color32::from_rgb(0xDD, 0x4C, 0x6A),
            net_down: Color32::from_rgb(0x0B, 0x99, 0xB8),
            good: Color32::from_rgb(0x10, 0x9B, 0x67),
            warn: Color32::from_rgb(0xC4, 0x84, 0x06),
            danger: Color32::from_rgb(0xDD, 0x3C, 0x4C),
        }
    }

    pub fn soft(color: Color32, alpha: f32) -> Color32 {
        color.gamma_multiply(alpha.clamp(0.0, 1.0))
    }

    /// Colour for shadows cast by glass cards.
    pub fn shadow(&self, alpha: u8) -> Color32 {
        if self.dark {
            Color32::from_black_alpha(alpha)
        } else {
            Color32::from_rgba_unmultiplied(20, 45, 85, alpha)
        }
    }
}

pub fn palette(theme: Theme, accent: Accent) -> Palette {
    match theme {
        Theme::Dark => Palette::dark(accent),
        Theme::Light => Palette::light(accent),
    }
}

/// Blend two colours in sRGB space.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    let (a, b) = (a.to_srgba_unmultiplied(), b.to_srgba_unmultiplied());
    Color32::from_rgba_unmultiplied(
        lerp(a[0], b[0]),
        lerp(a[1], b[1]),
        lerp(a[2], b[2]),
        lerp(a[3], b[3]),
    )
}

// ---------------------------------------------------------------------------
// Typography
// ---------------------------------------------------------------------------

const REGULAR: &str = "noto_sans_regular";
const MEDIUM: &str = "noto_sans_medium";
const SEMIBOLD: &str = "noto_sans_semibold";
const BOLD: &str = "noto_sans_bold";
const MONO_REGULAR: &str = "noto_sans_mono_regular";
const MONO_MEDIUM: &str = "noto_sans_mono_medium";

static FAMILY_MEDIUM: OnceLock<FontFamily> = OnceLock::new();
static FAMILY_SEMIBOLD: OnceLock<FontFamily> = OnceLock::new();
static FAMILY_BOLD: OnceLock<FontFamily> = OnceLock::new();
static FAMILY_MONO_MEDIUM: OnceLock<FontFamily> = OnceLock::new();

fn named_family(cell: &OnceLock<FontFamily>, name: &'static str) -> FontFamily {
    cell.get_or_init(|| FontFamily::Name(name.into())).clone()
}

/// Display/body font at the regular (400) weight.
pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Medium (500) weight — used for buttons, labels and active navigation.
pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
}

/// Semi-bold (600) weight — page titles, card headers and big values.
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_SEMIBOLD, "noto_semibold"))
}

/// Bold (700) weight — hero numbers.
pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_BOLD, "noto_bold"))
}

/// Tabular monospace font for numbers and paths.
pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Medium monospace for emphasised numeric values.
pub fn font_mono_medium(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MONO_MEDIUM, "noto_mono_medium"))
}

/// Bundle Noto Sans (regular, medium, semibold, bold) and Noto Sans Mono so
/// text renders identically on every Windows install, with egui's built-in
/// fonts kept as a last-resort fallback for emoji and exotic scripts.
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &'static str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        REGULAR,
        include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    );
    add(MEDIUM, include_bytes!("../assets/fonts/NotoSans-Medium.ttf"));
    add(
        SEMIBOLD,
        include_bytes!("../assets/fonts/NotoSans-SemiBold.ttf"),
    );
    add(BOLD, include_bytes!("../assets/fonts/NotoSans-Bold.ttf"));
    add(
        MONO_REGULAR,
        include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf"),
    );
    add(
        MONO_MEDIUM,
        include_bytes!("../assets/fonts/NotoSansMono-Medium.ttf"),
    );

    let mut proportional = vec![REGULAR.to_owned(), MEDIUM.to_owned()];
    // Keep egui's bundled fonts (emoji / symbol fallbacks) behind Noto Sans.
    if let Some(defaults) = fonts.families.get(&FontFamily::Proportional) {
        for f in defaults {
            if !proportional.contains(f) {
                proportional.push(f.clone());
            }
        }
    }
    let weighted = |first: &str, base: &[String]| {
        let mut list = vec![first.to_owned(), REGULAR.to_owned()];
        for f in base {
            if !list.contains(f) {
                list.push(f.clone());
            }
        }
        list
    };
    let medium_family = weighted(MEDIUM, &proportional);
    let semibold_family = weighted(SEMIBOLD, &proportional);
    let bold_family = weighted(BOLD, &proportional);

    let mut monospace = vec![MONO_REGULAR.to_owned(), MONO_MEDIUM.to_owned(), REGULAR.to_owned()];
    if let Some(defaults) = fonts.families.get(&FontFamily::Monospace) {
        for f in defaults {
            if !monospace.contains(f) {
                monospace.push(f.clone());
            }
        }
    }

    fonts.families.insert(FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(FontFamily::Name("noto_medium".into()), medium_family);
    fonts
        .families
        .insert(FontFamily::Name("noto_semibold".into()), semibold_family);
    fonts
        .families
        .insert(FontFamily::Name("noto_bold".into()), bold_family);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts.families.insert(
        FontFamily::Name("noto_mono_medium".into()),
        vec![
            MONO_MEDIUM.to_owned(),
            MONO_REGULAR.to_owned(),
            MEDIUM.to_owned(),
            REGULAR.to_owned(),
        ],
    );
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Ambient glass backdrop
// ---------------------------------------------------------------------------

/// Paint the full-window ambient backdrop: a soft vertical gradient with a few
/// large, organic, accent-tinted glow blobs. Pure tessellation (no textures),
/// so it is crisp at any DPI and cheap enough to draw every frame.
pub fn paint_backdrop(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    // Base gradient, interpolated over a small grid so it stays smooth.
    let cols = 8;
    let rows = 5;
    let mut mesh = Mesh::default();
    for j in 0..=rows {
        let ty = j as f32 / rows as f32;
        for i in 0..=cols {
            let tx = i as f32 / cols as f32;
            let pos = Pos2::new(
                rect.left() + rect.width() * tx,
                rect.top() + rect.height() * ty,
            );
            // Mostly vertical, with a slight diagonal bias.
            let t = (ty * 0.86 + tx * 0.14).clamp(0.0, 1.0);
            mesh.colored_vertex(pos, mix(pal.bg_top, pal.bg_bottom, t));
        }
    }
    let stride = cols + 1;
    for j in 0..rows {
        for i in 0..cols {
            let a = (j * stride + i) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(Shape::mesh(mesh));

    let w = rect.width();
    let h = rect.height();
    let unit = w.min(h);
    let blobs: [(f32, f32, f32, Color32, f32); 4] = [
        // x, y, radius, colour, phase
        (0.86, 0.02, unit * 0.60, pal.glow_accent, 0.4),
        (0.08, 0.98, unit * 0.66, pal.glow_secondary, 2.1),
        (0.52, 0.50, unit * 0.36, pal.glow_tertiary, 4.0),
        (0.98, 0.86, unit * 0.38, pal.glow_accent, 5.3),
    ];
    for (fx, fy, radius, color, phase) in blobs {
        paint_glow(
            painter,
            Pos2::new(rect.left() + w * fx, rect.top() + h * fy),
            radius,
            color,
            phase,
        );
    }
}

fn paint_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, phase: f32) {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a == 0 || radius < 8.0 {
        return;
    }
    const RINGS: usize = 16;
    const SEGS: usize = 28;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::from_rgba_unmultiplied(r, g, b, a));
    let mut ring_start = Vec::with_capacity(RINGS + 1);
    for ring in 1..=RINGS {
        ring_start.push(mesh.vertices.len() as u32);
        let t = ring as f32 / RINGS as f32;
        // Smooth radial falloff (steeper in the centre, long soft tail).
        let falloff = (1.0 - t).powf(2.2) * (1.0 - t * 0.15);
        let alpha = (a as f32 * falloff).round().clamp(0.0, 255.0) as u8;
        let color = Color32::from_rgba_unmultiplied(r, g, b, alpha);
        for s in 0..SEGS {
            let ang = s as f32 / SEGS as f32 * std::f32::consts::TAU;
            // Organic outline so the blobs do not read as perfect circles.
            let wobble = 1.0
                + 0.13 * (2.0 * ang + phase).sin()
                + 0.07 * (3.0 * ang - phase * 1.7).sin()
                + 0.04 * (5.0 * ang + phase * 0.6).cos();
            let rad = radius * t * wobble;
            mesh.colored_vertex(
                Pos2::new(center.x + ang.cos() * rad, center.y + ang.sin() * rad),
                color,
            );
        }
    }
    // Fan around the centre.
    let first = ring_start[0];
    for s in 0..SEGS {
        let a = first + s as u32;
        let b = first + ((s + 1) % SEGS) as u32;
        mesh.add_triangle(0, a, b);
    }
    // Quads between rings.
    for ring in 0..RINGS - 1 {
        let inner = ring_start[ring];
        let outer = ring_start[ring + 1];
        for s in 0..SEGS {
            let s1 = ((s + 1) % SEGS) as u32;
            let a = inner + s as u32;
            let b = inner + s1;
            let c = outer + s as u32;
            let d = outer + s1;
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, d);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Thin bright line hugging the top edge of a rounded glass surface.
pub fn paint_top_highlight(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    if rect.width() < radius * 2.0 + 8.0 || color.a() == 0 {
        return;
    }
    let inset = radius * 0.72;
    let y = rect.top() + 0.75;
    let stroke = Stroke::new(1.0, color);
    painter.line_segment(
        [Pos2::new(rect.left() + inset, y), Pos2::new(rect.right() - inset, y)],
        stroke,
    );
}

// ---------------------------------------------------------------------------
// egui visuals
// ---------------------------------------------------------------------------

fn base_visuals(pal: &Palette) -> Visuals {
    let mut v = if pal.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.override_text_color = Some(pal.text);
    v.weak_text_color = Some(pal.muted);
    v.panel_fill = pal.bg;
    v.window_fill = pal.popup;
    v.window_stroke = Stroke::new(1.0, pal.border_strong);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    v.extreme_bg_color = pal.control;
    v.text_edit_bg_color = Some(pal.control);
    v.faint_bg_color = pal.card;
    v.hyperlink_color = pal.accent;
    v.warn_fg_color = pal.warn;
    v.error_fg_color = pal.danger;
    v.selection.bg_fill = Palette::soft(pal.accent, 0.30);
    v.selection.stroke = Stroke::new(1.0, pal.text);
    let shadow_alpha = if pal.dark { 140 } else { 40 };
    v.window_shadow = Shadow {
        offset: [0, 14],
        blur: 32,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 10],
        blur: 26,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.button_frame = true;
    v.grid.striped = false;
    v.table.striped = false;
    v
}

fn visuals_for(pal: &Palette) -> Visuals {
    let mut v = base_visuals(pal);
    let radius = CornerRadius::same(9);
    v.widgets = Widgets {
        noninteractive: WidgetVisuals {
            bg_fill: pal.card,
            weak_bg_fill: pal.card,
            bg_stroke: Stroke::new(1.0, pal.border),
            fg_stroke: Stroke::new(1.0, pal.text),
            corner_radius: radius,
            expansion: 0.0,
        },
        inactive: WidgetVisuals {
            bg_fill: pal.control,
            weak_bg_fill: pal.control,
            bg_stroke: Stroke::new(1.0, pal.border),
            fg_stroke: Stroke::new(1.0, pal.text),
            corner_radius: radius,
            expansion: 0.0,
        },
        hovered: WidgetVisuals {
            bg_fill: pal.control_hover,
            weak_bg_fill: pal.control_hover,
            bg_stroke: Stroke::new(1.0, pal.border_strong),
            fg_stroke: Stroke::new(1.0, pal.text),
            corner_radius: radius,
            expansion: 0.0,
        },
        active: WidgetVisuals {
            bg_fill: Palette::soft(pal.accent, 0.24),
            weak_bg_fill: Palette::soft(pal.accent, 0.24),
            bg_stroke: Stroke::new(1.0, Palette::soft(pal.accent, 0.55)),
            fg_stroke: Stroke::new(1.0, pal.text),
            corner_radius: radius,
            expansion: 0.0,
        },
        open: WidgetVisuals {
            bg_fill: pal.control_hover,
            weak_bg_fill: pal.control_hover,
            bg_stroke: Stroke::new(1.0, pal.border_strong),
            fg_stroke: Stroke::new(1.0, pal.text),
            corner_radius: radius,
            expansion: 0.0,
        },
    };
    v
}

/// Apply the user's theme preference, Noto-based text styles, spacing and our
/// custom visuals for both dark and light themes so `System` mode switches
/// cleanly when Windows changes theme.
pub fn apply(ctx: &Context, mode: ThemeMode, accent: Accent, resolved: Theme) {
    if ctx.options(|o| o.theme_preference) != mode.to_egui() {
        ctx.set_theme(mode.to_egui());
    }
    let _ = resolved;

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, font_semibold(21.0)),
            (TextStyle::Body, font_regular(13.5)),
            (TextStyle::Button, font_medium(13.0)),
            (TextStyle::Small, font_regular(11.5)),
            (TextStyle::Monospace, font_mono(12.5)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.interact_size = egui::vec2(32.0, 28.0);
        style.spacing.indent = 16.0;
        style.spacing.combo_width = 168.0;
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.window_margin = Margin::same(14);
        style.spacing.tooltip_width = 420.0;

        style.visuals.window_highlight_topmost = false;
    });

    ctx.set_visuals_of(Theme::Dark, visuals_for(&Palette::dark(accent)));
    ctx.set_visuals_of(Theme::Light, visuals_for(&Palette::light(accent)));
}
