//! Small hand-drawn vector icon set so the app ships without an icon font.

use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Overview,
    Processes,
    Performance,
    Services,
    Startup,
    Users,
    Settings,
    Search,
    Close,
    ChevronRight,
    ChevronDown,
    Shield,
    ShieldCheck,
    Warning,
    Check,
    Play,
    Stop,
    Restart,
    Bolt,
    Folder,
    Copy,
    Trash,
    Cpu,
    Memory,
    Gpu,
    Disk,
    Network,
    Clock,
    Info,
    Power,
    ArrowUp,
    ArrowDown,
    External,
}

/// Paint `icon` centred inside `rect` using the icon's 18px design grid scaled
/// to the rect. `weight` nudges the stroke width (1.0 = normal).
pub fn paint_icon(
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    color: Color32,
    weight: f32,
) {
    let side = rect.width().min(rect.height());
    let origin = rect.center() - eframe::egui::vec2(side * 0.5, side * 0.5);
    let p = |x: f32, y: f32| Pos2::new(origin.x + x * side, origin.y + y * side);
    let sw = (side * 0.095 * weight).clamp(1.0, 3.4);
    let stroke = Stroke::new(sw, color);

    let line = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::line(v, stroke));
    };
    let closed = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::closed_line(v, stroke));
    };
    let fill = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        painter.add(Shape::convex_polygon(v, color, Stroke::NONE));
    };
    let circle = |cx: f32, cy: f32, r: f32| {
        painter.circle_stroke(p(cx, cy), r * side, stroke);
    };
    let disc = |cx: f32, cy: f32, r: f32| {
        painter.circle_filled(p(cx, cy), r * side, color);
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, radius: f32| {
        let rect = Rect::from_min_max(p(x0, y0), p(x1, y1));
        painter.rect_stroke(
            rect,
            CornerRadius::same(((radius * side).round() as u32).min(255) as u8),
            stroke,
            StrokeKind::Inside,
        );
    };
    let rrect_fill = |x0: f32, y0: f32, x1: f32, y1: f32, radius: f32| {
        let rect = Rect::from_min_max(p(x0, y0), p(x1, y1));
        painter.rect_filled(
            rect,
            CornerRadius::same(((radius * side).round() as u32).min(255) as u8),
            color,
        );
    };

    match icon {
        Icon::Overview => {
            rrect_fill(0.12, 0.12, 0.44, 0.44, 0.07);
            rrect_fill(0.56, 0.12, 0.88, 0.44, 0.07);
            rrect_fill(0.12, 0.56, 0.44, 0.88, 0.07);
            rrect_fill(0.56, 0.56, 0.88, 0.88, 0.07);
        }
        Icon::Processes => {
            for y in [0.24f32, 0.5, 0.76] {
                disc(0.16, y, 0.065);
                line(&[(0.36, y), (0.88, y)]);
            }
        }
        Icon::Performance => {
            line(&[
                (0.06, 0.56),
                (0.28, 0.56),
                (0.41, 0.24),
                (0.58, 0.80),
                (0.71, 0.44),
                (0.94, 0.44),
            ]);
        }
        Icon::Services => {
            let pts: Vec<(f32, f32)> = (0..6)
                .map(|i| {
                    let a = (60.0 * i as f32 + 30.0).to_radians();
                    (0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin())
                })
                .collect();
            closed(&pts);
            disc(0.5, 0.5, 0.11);
        }
        Icon::Startup => {
            line(&[(0.12, 0.58), (0.12, 0.88), (0.88, 0.88), (0.88, 0.58)]);
            line(&[(0.5, 0.72), (0.5, 0.12)]);
            line(&[(0.3, 0.32), (0.5, 0.12), (0.7, 0.32)]);
        }
        Icon::Users => {
            // Primary person: head + flat-topped torso with rounded shoulders.
            circle(0.375, 0.30, 0.16);
            let mut body: Vec<(f32, f32)> = vec![(0.085, 0.88), (0.085, 0.80)];
            for i in 0..=8 {
                let a = (180.0 + 90.0 * i as f32 / 8.0).to_radians();
                body.push((0.25 + 0.165 * a.cos(), 0.80 + 0.165 * a.sin()));
            }
            body.push((0.50, 0.635));
            for i in 0..=8 {
                let a = (270.0 + 90.0 * i as f32 / 8.0).to_radians();
                body.push((0.50 + 0.165 * a.cos(), 0.80 + 0.165 * a.sin()));
            }
            body.push((0.665, 0.88));
            line(&body);

            // Secondary person peeking out behind on the right.
            let head: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let a = (-55.0 + 110.0 * i as f32 / 10.0).to_radians();
                    (0.70 + 0.15 * a.cos(), 0.30 + 0.15 * a.sin())
                })
                .collect();
            line(&head);
            let mut shoulder: Vec<(f32, f32)> = vec![(0.93, 0.88), (0.93, 0.80)];
            for i in 0..=10 {
                let a = (78.0 * i as f32 / 10.0).to_radians();
                shoulder.push((0.76 + 0.17 * a.cos(), 0.80 - 0.17 * a.sin()));
            }
            line(&shoulder);
        }
        Icon::Settings => {
            circle(0.5, 0.5, 0.19);
            for i in 0..8 {
                let a = (45.0 * i as f32).to_radians();
                let (s, c) = a.sin_cos();
                line(&[
                    (0.5 + 0.30 * c, 0.5 + 0.30 * s),
                    (0.5 + 0.43 * c, 0.5 + 0.43 * s),
                ]);
            }
        }
        Icon::Search => {
            circle(0.43, 0.43, 0.27);
            line(&[(0.63, 0.63), (0.88, 0.88)]);
        }
        Icon::Close => {
            line(&[(0.22, 0.22), (0.78, 0.78)]);
            line(&[(0.78, 0.22), (0.22, 0.78)]);
        }
        Icon::ChevronRight => {
            line(&[(0.36, 0.2), (0.68, 0.5), (0.36, 0.8)]);
        }
        Icon::ChevronDown => {
            line(&[(0.2, 0.36), (0.5, 0.68), (0.8, 0.36)]);
        }
        Icon::Shield | Icon::ShieldCheck => {
            closed(&[
                (0.5, 0.08),
                (0.84, 0.21),
                (0.84, 0.5),
                (0.72, 0.72),
                (0.5, 0.92),
                (0.28, 0.72),
                (0.16, 0.5),
                (0.16, 0.21),
            ]);
            if icon == Icon::ShieldCheck {
                line(&[(0.34, 0.48), (0.46, 0.61), (0.68, 0.36)]);
            }
        }
        Icon::Warning => {
            closed(&[(0.5, 0.1), (0.93, 0.86), (0.07, 0.86)]);
            line(&[(0.5, 0.38), (0.5, 0.62)]);
            disc(0.5, 0.735, 0.05);
        }
        Icon::Check => {
            line(&[(0.17, 0.53), (0.41, 0.77), (0.84, 0.27)]);
        }
        Icon::Play => {
            fill(&[(0.3, 0.16), (0.84, 0.5), (0.3, 0.84)]);
        }
        Icon::Stop => {
            rrect_fill(0.22, 0.22, 0.78, 0.78, 0.08);
        }
        Icon::Restart => {
            arc_with_arrow(painter, origin, side, color, sw, -55.0, 235.0, 0.31, true);
        }
        Icon::Bolt => {
            fill(&[
                (0.58, 0.05),
                (0.2, 0.56),
                (0.46, 0.56),
                (0.4, 0.95),
                (0.82, 0.42),
                (0.55, 0.42),
            ]);
        }
        Icon::Folder => {
            closed(&[
                (0.08, 0.84),
                (0.08, 0.22),
                (0.38, 0.22),
                (0.5, 0.36),
                (0.92, 0.36),
                (0.92, 0.84),
            ]);
        }
        Icon::Copy => {
            rrect(0.32, 0.32, 0.88, 0.88, 0.08);
            line(&[(0.16, 0.68), (0.12, 0.68), (0.12, 0.12), (0.68, 0.12), (0.68, 0.16)]);
        }
        Icon::Trash => {
            line(&[(0.14, 0.26), (0.86, 0.26)]);
            line(&[(0.38, 0.26), (0.38, 0.12), (0.62, 0.12), (0.62, 0.26)]);
            line(&[(0.22, 0.26), (0.28, 0.9), (0.72, 0.9), (0.78, 0.26)]);
            line(&[(0.42, 0.42), (0.42, 0.74)]);
            line(&[(0.58, 0.42), (0.58, 0.74)]);
        }
        Icon::Cpu => {
            rrect(0.26, 0.26, 0.74, 0.74, 0.07);
            rrect_fill(0.41, 0.41, 0.59, 0.59, 0.03);
            for t in [0.36f32, 0.64] {
                line(&[(t, 0.08), (t, 0.26)]);
                line(&[(t, 0.74), (t, 0.92)]);
                line(&[(0.08, t), (0.26, t)]);
                line(&[(0.74, t), (0.92, t)]);
            }
        }
        Icon::Memory => {
            rrect(0.08, 0.28, 0.92, 0.64, 0.06);
            for t in [0.24f32, 0.42, 0.58, 0.76] {
                line(&[(t, 0.64), (t, 0.84)]);
            }
            line(&[(0.18, 0.38), (0.82, 0.38)]);
        }
        Icon::Gpu => {
            rrect(0.08, 0.26, 0.92, 0.68, 0.06);
            circle(0.36, 0.47, 0.14);
            disc(0.36, 0.47, 0.04);
            line(&[(0.58, 0.38), (0.82, 0.38)]);
            line(&[(0.58, 0.56), (0.82, 0.56)]);
            line(&[(0.22, 0.68), (0.22, 0.86)]);
            line(&[(0.42, 0.68), (0.42, 0.82)]);
        }
        Icon::Disk => {
            rrect(0.1, 0.32, 0.9, 0.68, 0.12);
            disc(0.74, 0.5, 0.055);
            line(&[(0.2, 0.44), (0.55, 0.44)]);
        }
        Icon::Network => {
            line(&[(0.34, 0.88), (0.34, 0.14)]);
            line(&[(0.16, 0.32), (0.34, 0.14), (0.52, 0.32)]);
            line(&[(0.66, 0.12), (0.66, 0.86)]);
            line(&[(0.48, 0.68), (0.66, 0.86), (0.84, 0.68)]);
        }
        Icon::Clock => {
            circle(0.5, 0.5, 0.4);
            line(&[(0.5, 0.26), (0.5, 0.5), (0.68, 0.62)]);
        }
        Icon::Info => {
            circle(0.5, 0.5, 0.4);
            disc(0.5, 0.31, 0.055);
            line(&[(0.5, 0.46), (0.5, 0.72)]);
        }
        Icon::Power => {
            arc_with_arrow(painter, origin, side, color, sw, -42.0, 222.0, 0.35, false);
            line(&[(0.5, 0.08), (0.5, 0.48)]);
        }
        Icon::ArrowUp => {
            line(&[(0.5, 0.86), (0.5, 0.16)]);
            line(&[(0.24, 0.42), (0.5, 0.16), (0.76, 0.42)]);
        }
        Icon::ArrowDown => {
            line(&[(0.5, 0.14), (0.5, 0.84)]);
            line(&[(0.24, 0.58), (0.5, 0.84), (0.76, 0.58)]);
        }
        Icon::External => {
            line(&[(0.5, 0.14), (0.88, 0.14), (0.88, 0.52)]);
            line(&[(0.52, 0.48), (0.86, 0.14)]);
            line(&[(0.76, 0.62), (0.76, 0.86), (0.14, 0.86), (0.14, 0.24), (0.38, 0.24)]);
        }
    }
}

fn arc_with_arrow(
    painter: &Painter,
    origin: Pos2,
    side: f32,
    color: Color32,
    sw: f32,
    start_deg: f32,
    end_deg: f32,
    radius: f32,
    arrow: bool,
) {
    let p = |x: f32, y: f32| Pos2::new(origin.x + x * side, origin.y + y * side);
    let mut pts = Vec::with_capacity(40);
    let steps = 36;
    for i in 0..=steps {
        let a = (start_deg + (end_deg - start_deg) * i as f32 / steps as f32).to_radians();
        pts.push(p(0.5 + radius * a.cos(), 0.5 + radius * a.sin()));
    }
    painter.add(Shape::line(pts, Stroke::new(sw, color)));
    if !arrow {
        return;
    }

    // Clockwise tangent at the end of the arc.
    let a = end_deg.to_radians();
    let tip = p(0.5 + radius * a.cos(), 0.5 + radius * a.sin());
    let tangent = (-a.sin(), a.cos());
    for sign in [-1.0f32, 1.0] {
        let ang = 0.55 * sign;
        let (s, c) = ang.sin_cos();
        let rx = tangent.0 * c - tangent.1 * s;
        let ry = tangent.0 * s + tangent.1 * c;
        let base = p(
            0.5 + radius * a.cos() + rx * 0.24,
            0.5 + radius * a.sin() + ry * 0.24,
        );
        painter.line_segment([tip, base], Stroke::new(sw, color));
    }
}
