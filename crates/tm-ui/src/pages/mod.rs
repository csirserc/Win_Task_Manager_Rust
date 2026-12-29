//! Page implementations. Each page is a function that receives the full
//! `TaskManagerApp` plus the data it needs (taken out of `self` by `app.rs` so
//! the page can mutate selection and dialogs freely while reading history).

pub mod overview;
pub mod performance;
pub mod processes;
pub mod services;
pub mod settings;
pub mod startup;
pub mod users;

use eframe::egui::{self, Align, Color32, Frame, Layout, RichText, Ui, Vec2};
use tm_core::{GlobalHistory, GlobalSample};

use crate::charts::{ChartSeries, TimeChart};
use crate::theme::Palette;
use crate::widgets;

pub const RANGE_LABELS: [&str; 3] = ["1 min", "5 min", "15 min"];
pub const RANGE_SECS: [u64; 3] = [60, 300, 900];

pub fn range_index(secs: u64) -> usize {
    RANGE_SECS.iter().position(|s| *s == secs).unwrap_or(0)
}

/// One metric extracted from a `GlobalSample` for a history chart.
pub struct SeriesSpec {
    pub name: &'static str,
    pub color: Color32,
    pub value: fn(&GlobalSample) -> f32,
}

impl SeriesSpec {
    pub fn new(name: &'static str, color: Color32, value: fn(&GlobalSample) -> f32) -> Self {
        Self { name, color, value }
    }
}

/// Build a `TimeChart` from the global history restricted to a time window.
#[allow(clippy::too_many_arguments)]
pub fn history_chart(
    history: &GlobalHistory,
    window_secs: u64,
    height: f32,
    y_format: fn(f32) -> String,
    specs: &[SeriesSpec],
    stacked: bool,
    y_max: f32,
    auto_floor: f32,
    y_cap: f32,
) -> TimeChart {
    let mut times = Vec::new();
    let mut series: Vec<ChartSeries> = specs
        .iter()
        .map(|s| ChartSeries::new(s.name, s.color, Vec::new()))
        .collect();
    for sample in history.window(window_secs) {
        times.push(sample.t_ms);
        for (i, spec) in specs.iter().enumerate() {
            series[i].values.push((spec.value)(sample));
        }
    }
    let mut chart = TimeChart::new(window_secs.saturating_mul(1000), height, y_format);
    chart.times_ms = times;
    chart.series = series;
    chart.stacked = stacked;
    chart.y_max = y_max;
    chart.auto_floor = auto_floor;
    chart.y_cap = y_cap;
    chart.fill = true;
    chart
}

/// Segmented "1 min / 5 min / 15 min" range picker. Returns true on change.
pub fn range_selector(ui: &mut Ui, secs: &mut u64, pal: &Palette) -> bool {
    let mut idx = range_index(*secs);
    if widgets::segmented(ui, &RANGE_LABELS, &mut idx, pal, None) {
        *secs = RANGE_SECS[idx];
        true
    } else {
        false
    }
}

/// A small rounded tile showing a label, a big value and an optional sub-line.
pub fn stat_tile(ui: &mut Ui, label: &str, value: &str, sub: Option<&str>, pal: &Palette) {
    let resp = Frame::NONE
        .fill(pal.elevated)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(13, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(52.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(11.0).color(pal.muted).font(crate::theme::font_medium(11.0)));
            ui.add(
                egui::Label::new(
                    RichText::new(value)
                        .font(crate::theme::font_semibold(16.0))
                        .color(pal.text),
                )
                .wrap()
                .extend(),
            );
            if let Some(sub) = sub {
                ui.label(RichText::new(sub).size(11.0).color(pal.faint));
            }
        });
    crate::theme::paint_top_highlight(ui.painter(), resp.response.rect, 12.0, pal.highlight);
}

/// Square rounded app icon with the first letter of the process name and a
/// colour derived from the name, used in process tables and detail panes.
pub fn paint_proc_icon(painter: &egui::Painter, rect: egui::Rect, name: &str, pal: &Palette) {
    let colors = [
        pal.cpu, pal.mem, pal.gpu, pal.disk, pal.net_down, pal.net_up, pal.accent,
    ];
    let mut hash: u32 = 2166136261;
    for b in name.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let color = colors[(hash as usize) % colors.len()];
    let radius = egui::CornerRadius::same((rect.width() * 0.24).round().clamp(2.0, 10.0) as u8);
    painter.rect_filled(rect, radius, Palette::soft(color, 0.20));
    let letter = name
        .chars()
        .find(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        crate::theme::font_semibold(rect.height() * 0.55),
        color,
    );
}

/// A bordered card whose content gets a fixed width.
pub fn fixed_width_card(
    ui: &mut Ui,
    width: f32,
    height: f32,
    pal: &Palette,
    add: impl FnOnce(&mut Ui),
) {
    ui.allocate_ui_with_layout(Vec2::new(width, height), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        widgets::card(ui, pal, |ui| {
            ui.set_width(width - 32.0);
            add(ui);
        });
    });
}

/// Small horizontal line with a section caption above it.
pub fn section_caption(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.label(RichText::new(text).size(11.0).color(pal.faint));
}

/// Format GiB with one decimal for chart axes.
pub fn fmt_gib(v: f32) -> String {
    format!("{v:.1} GiB")
}
