//! Time-series area/line chart and sparkline, custom-painted on an egui canvas.

use eframe::egui::epaint::Mesh;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::theme::Palette;

pub struct ChartSeries {
    pub name: String,
    pub color: Color32,
    pub values: Vec<f32>,
}

impl ChartSeries {
    pub fn new(name: impl Into<String>, color: Color32, values: Vec<f32>) -> Self {
        Self {
            name: name.into(),
            color,
            values,
        }
    }
}

/// A live time-series chart with grid lines, filled/staked series, a hover
/// crosshair and a tooltip listing every series at the hovered sample.
pub struct TimeChart {
    pub times_ms: Vec<u64>,
    pub series: Vec<ChartSeries>,
    pub window_ms: u64,
    /// Fixed upper bound; `<= 0.0` selects a nice automatic bound.
    pub y_max: f32,
    pub auto_floor: f32,
    /// Optional cap for the automatic upper bound (e.g. `100.0` for percent
    /// gauges). `<= 0.0` leaves the automatic bound uncapped.
    pub y_cap: f32,
    pub y_format: fn(f32) -> String,
    pub stacked: bool,
    pub fill: bool,
    pub height: f32,
}

impl TimeChart {
    pub fn new(window_ms: u64, height: f32, y_format: fn(f32) -> String) -> Self {
        Self {
            times_ms: Vec::new(),
            series: Vec::new(),
            window_ms,
            y_max: 0.0,
            auto_floor: 1.0,
            y_cap: 0.0,
            y_format,
            stacked: false,
            fill: true,
            height,
        }
    }

    pub fn fixed_max(mut self, y_max: f32) -> Self {
        self.y_max = y_max;
        self
    }

    pub fn auto_floor(mut self, floor: f32) -> Self {
        self.auto_floor = floor;
        self
    }

    pub fn y_cap(mut self, cap: f32) -> Self {
        self.y_cap = cap;
        self
    }

    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    pub fn fill(mut self, fill: bool) -> Self {
        self.fill = fill;
        self
    }

    pub fn show(self, ui: &mut Ui, pal: &Palette) -> Response {
        let width = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, self.height), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let painter = ui.painter_at(rect);
        let radius = CornerRadius::same(10);
        painter.rect_filled(rect, radius, pal.chart_bg);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, pal.border),
            StrokeKind::Inside,
        );

        let n = self
            .times_ms
            .len()
            .min(self.series.iter().map(|s| s.values.len()).min().unwrap_or(0));
        let font_axis = FontId::new(10.0, FontFamily::Monospace);

        if n == 0 {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Collecting samples…",
                FontId::new(12.0, FontFamily::Proportional),
                pal.faint,
            );
            return resp;
        }
        let times = &self.times_ms[..n];
        let x_max = *times.last().unwrap_or(&0);
        let span_ms = if self.window_ms == 0 {
            (x_max.saturating_sub(times[0])).max(1)
        } else {
            self.window_ms
        };
        let x_min = x_max.saturating_sub(span_ms);

        // Cumulative values are only materialised for stacked mode; plain
        // overlays read their samples in place to avoid copying every frame.
        let mut cum: Vec<Vec<f32>> = Vec::new();
        if self.stacked {
            cum.reserve(self.series.len());
            let mut running = vec![0.0f32; n];
            for s in &self.series {
                for i in 0..n {
                    let v = s.values[i];
                    if v.is_finite() {
                        running[i] += v.max(0.0);
                    }
                }
                cum.push(running.clone());
            }
        }
        let value_at = |si: usize, i: usize| -> f32 {
            if self.stacked {
                cum[si][i]
            } else {
                let v = self.series[si].values[i];
                if v.is_finite() {
                    v.max(0.0)
                } else {
                    0.0
                }
            }
        };
        let raw_max = if self.stacked {
            cum.last()
                .map(|row| row.iter().copied().fold(0.0f32, f32::max))
                .unwrap_or(0.0)
        } else {
            self.series
                .iter()
                .map(|s| {
                    s.values[..n]
                        .iter()
                        .copied()
                        .filter(|v| v.is_finite())
                        .fold(0.0f32, f32::max)
                })
                .fold(0.0f32, f32::max)
        };
        let mut y_max = if self.y_max > 0.0 {
            self.y_max
        } else {
            nice_ceil((raw_max * 1.15).max(self.auto_floor).max(1e-6))
        };
        if self.y_max <= 0.0 && self.y_cap > 0.0 {
            y_max = y_max.min(self.y_cap);
        }
        // Size the left gutter from the widest Y-axis label so values such as
        // "384.0 GiB" are never clipped, regardless of font metrics.
        let mut label_w = 0.0f32;
        for i in 0..=4 {
            let label = (self.y_format)(y_max * i as f32 / 4.0);
            label_w = label_w.max(
                painter
                    .layout_no_wrap(label, font_axis.clone(), pal.faint)
                    .size()
                    .x,
            );
        }
        let left_pad = (label_w + 16.0).clamp(42.0, 112.0);
        let plot = Rect::from_min_max(
            Pos2::new(rect.left() + left_pad, rect.top() + 12.0),
            Pos2::new(rect.right() - 14.0, rect.bottom() - 24.0),
        );
        if plot.width() < 40.0 {
            return resp;
        }
        let y_of = |v: f32| plot.bottom() - (v / y_max).clamp(0.0, 1.0) * plot.height();
        let x_of = |t: u64| -> f32 {
            let frac = (t.saturating_sub(x_min)) as f64 / span_ms as f64;
            plot.left() + plot.width() * frac.clamp(0.0, 1.0) as f32
        };

        let grid = Stroke::new(1.0, pal.grid);
        // Horizontal grid + Y labels.
        for i in 0..=4 {
            let y = plot.bottom() - plot.height() * (i as f32 / 4.0);
            painter.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                grid,
            );
            let value = y_max * i as f32 / 4.0;
            painter.text(
                Pos2::new(plot.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                (self.y_format)(value),
                font_axis.clone(),
                pal.faint,
            );
        }
        // Vertical grid + X labels.
        let divisions = tick_divisions(span_ms);
        for i in 0..=divisions {
            let frac = i as f32 / divisions as f32;
            let x = plot.left() + plot.width() * frac;
            if i > 0 && i < divisions {
                painter.line_segment(
                    [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                    Stroke::new(1.0, Palette::soft(pal.grid, 0.7)),
                );
            }
            let secs_ago = (span_ms as f64 * (1.0 - frac as f64) / 1000.0).round() as u64;
            let label = time_tick(secs_ago);
            let (anchor, lx) = if i == 0 {
                (Align2::LEFT_TOP, x)
            } else if i == divisions {
                (Align2::RIGHT_TOP, x)
            } else {
                (Align2::CENTER_TOP, x)
            };
            painter.text(
                Pos2::new(lx, plot.bottom() + 6.0),
                anchor,
                label,
                font_axis.clone(),
                pal.faint,
            );
        }

        // Samples inside the visible window form a contiguous suffix of the
        // history buffers, so no index vector needs to be allocated.
        let vis_start = times.partition_point(|&t| t < x_min);
        let vis_len = n.saturating_sub(vis_start);
        if vis_len == 0 {
            return resp;
        }

        let clip_painter = painter.with_clip_rect(plot.intersect(rect));

        // Filled areas: all series share one mesh, which keeps the per-frame
        // allocation count constant regardless of how many series are shown.
        if self.fill && vis_len >= 2 {
            let mut mesh = Mesh::default();
            mesh.reserve_vertices(self.series.len() * vis_len * 2);
            mesh.reserve_triangles(self.series.len() * (vis_len - 1) * 2);
            for (si, s) in self.series.iter().enumerate() {
                let top_color = if self.stacked {
                    Palette::soft(s.color, 0.58)
                } else {
                    Palette::soft(s.color, 0.30)
                };
                let bottom_color = if self.stacked {
                    Palette::soft(s.color, 0.50)
                } else {
                    Palette::soft(s.color, 0.02)
                };
                let mut prev: Option<(u32, u32)> = None;
                for i in vis_start..n {
                    let x = x_of(times[i]);
                    let top_y = y_of(value_at(si, i));
                    let bottom_y = if self.stacked && si > 0 {
                        y_of(value_at(si - 1, i))
                    } else {
                        plot.bottom()
                    };
                    let base = mesh.vertices.len() as u32;
                    mesh.colored_vertex(Pos2::new(x, top_y), top_color);
                    mesh.colored_vertex(Pos2::new(x, bottom_y), bottom_color);
                    if let Some((pa, pb)) = prev {
                        mesh.add_triangle(pa, base, pb);
                        mesh.add_triangle(base, base + 1, pb);
                    }
                    prev = Some((base, base + 1));
                }
            }
            clip_painter.add(Shape::mesh(mesh));
        }

        // Lines on top.
        let mut pts: Vec<Pos2> = Vec::with_capacity(vis_len);
        for (si, s) in self.series.iter().enumerate() {
            pts.clear();
            for i in vis_start..n {
                pts.push(Pos2::new(x_of(times[i]), y_of(value_at(si, i))));
            }
            if pts.len() == 1 {
                clip_painter.circle_filled(pts[0], 2.6, s.color);
            } else if pts.len() > 1 {
                clip_painter.add(Shape::line(
                    pts.clone(),
                    Stroke::new(if self.stacked { 1.5 } else { 1.8 }, s.color),
                ));
            }
        }

        // Hover crosshair + tooltip.
        if let Some(pos) = resp.hover_pos() {
            if plot.expand(2.0).contains(pos) {
                let frac = ((pos.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0) as f64;
                let target = x_min as f64 + frac * span_ms as f64;
                // `times` is sorted, so binary search finds the nearest sample.
                let idx = times.partition_point(|&t| (t as f64) < target).clamp(vis_start, n);
                let best = if idx >= n {
                    n - 1
                } else if idx <= vis_start {
                    vis_start
                } else if (times[idx] as f64 - target).abs() < (target - times[idx - 1] as f64).abs() {
                    idx
                } else {
                    idx - 1
                };
                let hx = x_of(times[best]);
                painter.line_segment(
                    [Pos2::new(hx, plot.top()), Pos2::new(hx, plot.bottom())],
                    Stroke::new(1.0, Palette::soft(pal.muted, 0.55)),
                );
                for (si, s) in self.series.iter().enumerate() {
                    let cy = y_of(value_at(si, best));
                    painter.circle_filled(Pos2::new(hx, cy), 4.6, pal.chart_bg);
                    painter.circle_filled(Pos2::new(hx, cy), 3.2, s.color);
                }

                // Tooltip layout.
                let title = {
                    let ago_ms = x_max.saturating_sub(times[best]);
                    if ago_ms < span_ms / 200 {
                        "Now".to_owned()
                    } else {
                        time_tick((ago_ms as f64 / 1000.0).round() as u64)
                    }
                };
                let font_title = FontId::new(11.0, FontFamily::Proportional);
                let font_row = FontId::new(11.5, FontFamily::Proportional);
                let title_g = painter.layout_no_wrap(title, font_title, pal.muted);
                let mut name_gs = Vec::with_capacity(self.series.len());
                let mut value_gs = Vec::with_capacity(self.series.len());
                for s in &self.series {
                    name_gs.push(painter.layout_no_wrap(s.name.clone(), font_row.clone(), pal.muted));
                    value_gs.push(painter.layout_no_wrap(
                        (self.y_format)(s.values[best]),
                        font_row.clone(),
                        pal.text,
                    ));
                }
                let row_w = name_gs
                    .iter()
                    .zip(&value_gs)
                    .map(|(a, b)| 16.0 + a.size().x + 18.0 + b.size().x)
                    .fold(0.0f32, f32::max);
                let box_w = row_w.max(title_g.size().x).max(120.0) + 24.0;
                let row_h = 18.0;
                let box_h = 12.0 + title_g.size().y + 6.0 + self.series.len() as f32 * row_h + 6.0;
                let bx = if pos.x + 16.0 + box_w <= rect.right() - 4.0 {
                    pos.x + 16.0
                } else {
                    (pos.x - 16.0 - box_w).max(rect.left() + 4.0)
                };
                let by = (plot.top() + 4.0).min(rect.bottom() - box_h - 4.0).max(rect.top() + 4.0);
                let box_rect = Rect::from_min_size(Pos2::new(bx, by), Vec2::new(box_w, box_h));
                painter.rect_filled(box_rect, CornerRadius::same(10), pal.popup);
                painter.rect_stroke(
                    box_rect,
                    CornerRadius::same(10),
                    Stroke::new(1.0, pal.border_strong),
                    StrokeKind::Inside,
                );
                let tx = bx + 12.0;
                let mut ty = by + 10.0;
                painter.galley(Pos2::new(tx, ty), title_g.clone(), pal.muted);
                ty += title_g.size().y + 6.0;
                for (si, s) in self.series.iter().enumerate() {
                    painter.circle_filled(Pos2::new(tx + 4.0, ty + row_h * 0.5 - 1.0), 3.2, s.color);
                    let ng = &name_gs[si];
                    painter.galley(Pos2::new(tx + 14.0, ty), ng.clone(), pal.muted);
                    let vg = &value_gs[si];
                    painter.galley(
                        Pos2::new(bx + box_w - 12.0 - vg.size().x, ty),
                        vg.clone(),
                        pal.text,
                    );
                    ty += row_h;
                }
            }
        }

        resp
    }
}

fn tick_divisions(span_ms: u64) -> usize {
    let secs = span_ms / 1000;
    if secs >= 300 {
        5
    } else {
        4
    }
}

/// Format a time offset relative to "now" for chart axes.
pub fn time_tick(secs_ago: u64) -> String {
    if secs_ago == 0 {
        "now".to_owned()
    } else if secs_ago < 60 {
        format!("-{secs_ago}s")
    } else if secs_ago % 60 == 0 {
        format!("-{}m", secs_ago / 60)
    } else {
        format!("-{}m{:02}s", secs_ago / 60, secs_ago % 60)
    }
}

/// Round a value up to a "nice" chart bound.
pub fn nice_ceil(v: f32) -> f32 {
    if !v.is_finite() || v <= 0.0 {
        return 1.0;
    }
    let exp = v.log10().floor();
    let base = 10f32.powf(exp);
    let frac = v / base;
    let steps = [1.0f32, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
    let mut nice = 10.0;
    for s in steps {
        if frac <= s + 1e-4 {
            nice = s;
            break;
        }
    }
    nice * base
}

/// Draw a compact sparkline inside `rect` using the provided painter.
pub fn paint_sparkline(painter: &egui::Painter, rect: Rect, values: &[f32], color: Color32, fill: bool) {
    if values.len() < 2 || rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let max = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0f32, f32::max)
        .max(1e-6);
    let n = values.len();
    let x_of = |i: usize| rect.left() + rect.width() * i as f32 / (n - 1) as f32;
    let y_of = |v: f32| rect.bottom() - (if v.is_finite() { v.max(0.0) } else { 0.0 } / max).clamp(0.0, 1.0) * rect.height();

    if fill {
        let mut mesh = Mesh::default();
        let top_color = Palette::soft(color, 0.26);
        let bottom_color = Palette::soft(color, 0.0);
        let mut prev: Option<(u32, u32)> = None;
        for (i, &v) in values.iter().enumerate() {
            let x = x_of(i);
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(Pos2::new(x, y_of(v)), top_color);
            mesh.colored_vertex(Pos2::new(x, rect.bottom()), bottom_color);
            if let Some((pa, pb)) = prev {
                mesh.add_triangle(pa, base, pb);
                mesh.add_triangle(base, base + 1, pb);
            }
            prev = Some((base, base + 1));
        }
        painter.add(Shape::mesh(mesh));
    }
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| Pos2::new(x_of(i), y_of(v)))
        .collect();
    painter.add(Shape::line(pts, Stroke::new(1.4, color)));
}
