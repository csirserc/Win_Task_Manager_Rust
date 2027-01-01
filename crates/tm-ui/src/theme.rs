//! Soft colour palette, typography and egui styling. The design language is
//! flat and calm: solid pastel surfaces, muted ink, generous whitespace and
//! one consistent spacing grid — no glass, gradients or glow effects.

use std::sync::{Arc, OnceLock};

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Pos2, Rect, Shadow, Stroke, TextStyle, Theme, Visuals,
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
    // Material Design 3 colour roles. The fields above stay for the many
    // existing call sites; new M3 components use these tokens directly.
    /// M3 `surfaceContainer` — elevated cards and menus.
    pub surface_container: Color32,
    /// M3 `surfaceContainerHigh` — dialogs and the topmost layers.
    pub surface_container_high: Color32,
    /// M3 `surfaceContainerLow` — the status bar and low-emphasis fills.
    pub surface_container_low: Color32,
    /// M3 `primaryContainer` — tonal fills for selected navigation items.
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    /// M3 `secondaryContainer` — tonal buttons and segmented selections.
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    /// M3 `tertiary` accent for secondary data series.
    pub tertiary: Color32,
    /// M3 `outlineVariant` — hairline dividers and card borders.
    pub outline_variant: Color32,
    /// M3 `errorContainer` / `onErrorContainer` for danger surfaces.
    pub error_container: Color32,
    pub on_error_container: Color32,
    /// M3 `inverseSurface` / `inverseOnSurface` for snackbars (toasts).
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    /// M3 `scrim` behind modal dialogs.
    pub scrim: Color32,
    /// M3 `surfaceBright` / `surfaceDim` extremes for the backdrop.
    pub surface_bright: Color32,
    pub surface_dim: Color32,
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

impl Palette {
    /// Soft deep-slate dark theme: muted surfaces, pastel data series.
    pub fn dark(accent: Accent) -> Self {
        let (ar, ag, ab) = accent.rgb();
        // Soften the accent slightly towards white so it never reads neon.
        let accent_soft = mix(Color32::from_rgb(ar, ag, ab), Color32::WHITE, 0.18);
        Self {
            dark: true,
            bg: rgb(0x161E29),
            bg_top: rgb(0x161E29),
            bg_bottom: rgb(0x161E29),
            glow_accent: Color32::TRANSPARENT,
            glow_secondary: Color32::TRANSPARENT,
            glow_tertiary: Color32::TRANSPARENT,
            sidebar: rgb(0x1B2431),
            card: rgb(0x202B3A),
            card_hover: rgb(0x253142),
            elevated: rgb(0x263345),
            popup: rgb(0x232F40),
            control: rgb(0x263345),
            control_hover: rgb(0x2E3D52),
            border: rgb(0x2E3D52),
            border_strong: rgb(0x3D5069),
            highlight: Color32::TRANSPARENT,
            text: rgb(0xE4EBF3),
            muted: rgb(0x9AA9BC),
            faint: rgb(0x6E8098),
            accent: accent_soft,
            on_accent: rgb(0x101A26),
            on_danger: rgb(0x2A0A0D),
            track: rgb(0x2E3D52),
            grid: rgb(0x2A394D),
            chart_bg: rgb(0x1B2431),
            surface_container: rgb(0x202B3A),
            surface_container_high: rgb(0x263345),
            surface_container_low: rgb(0x1B2431),
            primary_container: mix(accent_soft, rgb(0x1B2431), 0.62),
            on_primary_container: mix(accent_soft, Color32::WHITE, 0.55),
            secondary_container: mix(accent_soft, rgb(0x263345), 0.72),
            on_secondary_container: mix(accent_soft, Color32::WHITE, 0.45),
            tertiary: rgb(0x7FC8B5),
            outline_variant: rgb(0x2E3D52),
            error_container: rgb(0x4A2830),
            on_error_container: rgb(0xF2B8BC),
            inverse_surface: rgb(0xE4EBF3),
            inverse_on_surface: rgb(0x1B2431),
            scrim: Color32::from_black_alpha(150),
            surface_bright: rgb(0x263345),
            surface_dim: rgb(0x111823),
            cpu: rgb(0x7FB3E0),
            mem: rgb(0xB3A6F2),
            gpu: rgb(0x6BC79B),
            disk: rgb(0xF2B97E),
            net_up: rgb(0xF29A9A),
            net_down: rgb(0x6FCBDC),
            good: rgb(0x5CBF8A),
            warn: rgb(0xEFB35C),
            danger: rgb(0xF08080),
        }
    }

    /// Soft paper light theme: white cards on a warm cool-gray canvas,
    /// pastel data series, muted ink.
    pub fn light(accent: Accent) -> Self {
        // Softened, slightly desaturated accent for legibility on paper.
        let accent_l = match accent {
            Accent::Sky => rgb(0x4A90D9),
            Accent::Violet => rgb(0x8B7BD8),
            Accent::Emerald => rgb(0x3FA98A),
            Accent::Amber => rgb(0xD99A45),
            Accent::Rose => rgb(0xE07A8A),
        };
        Self {
            dark: false,
            bg: rgb(0xF2F5F9),
            bg_top: rgb(0xF2F5F9),
            bg_bottom: rgb(0xF2F5F9),
            glow_accent: Color32::TRANSPARENT,
            glow_secondary: Color32::TRANSPARENT,
            glow_tertiary: Color32::TRANSPARENT,
            sidebar: rgb(0xE9EFF6),
            card: Color32::WHITE,
            card_hover: rgb(0xF6F9FC),
            elevated: rgb(0xF6F9FC),
            popup: Color32::WHITE,
            control: rgb(0xE9EFF6),
            control_hover: rgb(0xDFE9F3),
            border: rgb(0xDCE5EF),
            border_strong: rgb(0xC3D2E2),
            highlight: Color32::TRANSPARENT,
            text: rgb(0x26374A),
            muted: rgb(0x5F7186),
            faint: rgb(0x8FA1B5),
            accent: accent_l,
            on_accent: Color32::WHITE,
            on_danger: Color32::WHITE,
            track: rgb(0xDCE5EF),
            grid: rgb(0xE4EAF2),
            chart_bg: Color32::WHITE,
            surface_container: Color32::WHITE,
            surface_container_high: Color32::WHITE,
            surface_container_low: rgb(0xEDF2F7),
            primary_container: mix(accent_l, Color32::WHITE, 0.85),
            on_primary_container: mix(accent_l, Color32::BLACK, 0.35),
            secondary_container: mix(accent_l, Color32::WHITE, 0.88),
            on_secondary_container: mix(accent_l, Color32::BLACK, 0.35),
            tertiary: rgb(0x3D9B8A),
            outline_variant: rgb(0xDCE5EF),
            error_container: rgb(0xFBEAEA),
            on_error_container: rgb(0xA33A3A),
            inverse_surface: rgb(0x26374A),
            inverse_on_surface: rgb(0xF2F5F9),
            scrim: Color32::from_black_alpha(140),
            surface_bright: Color32::WHITE,
            surface_dim: rgb(0xE2E9F1),
            cpu: rgb(0x5B9BD5),
            mem: rgb(0x9B8AF0),
            gpu: rgb(0x4FB286),
            disk: rgb(0xF0A868),
            net_up: rgb(0xF08A8A),
            net_down: rgb(0x3FB6C9),
            good: rgb(0x3FA46A),
            warn: rgb(0xE09A3C),
            danger: rgb(0xE05D5D),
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

// ---------------------------------------------------------------------------
// Material Design 3 shape scale
// ---------------------------------------------------------------------------

/// M3 `corner.extraSmall` — chips and dividers.
pub const RADIUS_XS: u8 = 4;
/// M3 `corner.small` — navigation indicator pills and small tiles.
pub const RADIUS_S: u8 = 8;
/// M3 `corner.medium` — buttons, text fields, switches' containers.
pub const RADIUS_M: u8 = 12;
/// M3 `corner.large` — cards.
pub const RADIUS_L: u8 = 16;
/// M3 `corner.extraLarge` — dialogs and bottom sheets.
pub const RADIUS_XL: u8 = 28;
/// M3 `corner.full` — pills, buttons and meters (half of their height).
pub fn radius_full(height: f32) -> CornerRadius {
    CornerRadius::same((height * 0.5).round() as u8)
}

/// M3 state-layer overlay: `alpha` of `color` blended over `base`. Hover is
/// 8% and pressed is 12% in Material 3.
pub fn state_layer(base: Color32, color: Color32, alpha: f32) -> Color32 {
    mix(base, color, alpha.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------
// Material Design 3 type scale
// ---------------------------------------------------------------------------

/// M3 `displaySmall` — hero numbers and page headlines.
pub fn font_display_small(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_SEMIBOLD, "noto_semibold"))
}

/// M3 `headlineSmall` — top app bar titles.
pub fn font_headline_small(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_SEMIBOLD, "noto_semibold"))
}

/// M3 `titleLarge` — section titles.
pub fn font_title_large(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_SEMIBOLD, "noto_semibold"))
}

/// M3 `titleMedium` — card headers.
pub fn font_title_medium(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
}

/// M3 `titleSmall` — list headers and emphasis.
pub fn font_title_small(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
}

/// M3 `bodyLarge` — primary reading text.
pub fn font_body_large(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// M3 `bodyMedium` — secondary text and descriptions.
pub fn font_body_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// M3 `labelLarge` — buttons and navigation labels.
pub fn font_label_large(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
}

/// M3 `labelMedium` — chips, badges and meta text.
pub fn font_label_medium(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
}

/// M3 `labelSmall` — captions, section eyebrows and footers.
pub fn font_label_small(size: f32) -> FontId {
    FontId::new(size, named_family(&FAMILY_MEDIUM, "noto_medium"))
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

/// Paint the window background: one flat, calm surface colour. The soft
/// design deliberately avoids gradients and glow blobs so every card and
/// panel sits on an even, organized canvas.
pub fn paint_backdrop(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    painter.rect_filled(rect, CornerRadius::ZERO, pal.bg);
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
    v.window_fill = pal.surface_container_high;
    v.window_stroke = Stroke::new(1.0, pal.outline_variant);
    v.window_corner_radius = CornerRadius::same(RADIUS_XL);
    v.menu_corner_radius = CornerRadius::same(RADIUS_M);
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
    // M3 corner.medium for all standard widgets.
    let radius = CornerRadius::same(RADIUS_M);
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
        // Calm type scale: 20px headings, 13.5px body, 13px buttons,
        // 11.5px captions.
        style.text_styles = [
            (TextStyle::Heading, font_headline_small(20.0)),
            (TextStyle::Body, font_body_large(13.5)),
            (TextStyle::Button, font_label_large(13.0)),
            (TextStyle::Small, font_label_small(11.5)),
            (TextStyle::Monospace, font_mono(12.5)),
        ]
        .into();
        // One consistent spacing grid across the whole app: 8dp gaps,
        // 20dp window margins, 16dp indent.
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.interact_size = egui::vec2(44.0, 36.0);
        style.spacing.indent = 16.0;
        style.spacing.combo_width = 168.0;
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.window_margin = Margin::same(20);
        style.spacing.tooltip_width = 420.0;

        style.visuals.window_highlight_topmost = false;
    });

    ctx.set_visuals_of(Theme::Dark, visuals_for(&Palette::dark(accent)));
    ctx.set_visuals_of(Theme::Light, visuals_for(&Palette::light(accent)));
}
