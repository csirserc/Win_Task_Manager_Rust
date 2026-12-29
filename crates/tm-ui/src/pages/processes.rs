//! Processes page: filterable, sortable table with list and tree views, a
//! right-hand detail pane and the full set of per-process actions.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Label,
    Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2,
};
use tm_core::units::*;
use tm_core::{
    PriorityClass, ProcHistory, ProcKey, ProcessInfo, ProcessStatus, SystemSnapshot,
    build_process_tree,
};

use crate::app::{EndConfirm, ProcView, SortDir, SortKey, TaskManagerApp};
use crate::charts;
use crate::icons::{Icon, paint_icon};
use crate::ipc::AppCommand;
use crate::pages;
use crate::theme::Palette;
use crate::widgets::{self, ButtonKind};

const ROW_H: f32 = 32.0;
const HEADER_H: f32 = 34.0;
const W_NET: f32 = 62.0;
const W_GPU: f32 = 50.0;
const W_DISK: f32 = 80.0;
const W_MEM: f32 = 80.0;
const W_CPU: f32 = 62.0;
const COL_GAP: f32 = 10.0;

#[derive(Clone, Copy)]
struct Cols {
    name_left: f32,
    name_right: f32,
    cpu_r: f32,
    mem_r: f32,
    disk_r: f32,
    gpu_r: f32,
    net_r: f32,
}

impl Cols {
    fn from_rect(rect: Rect) -> Self {
        let net_r = rect.right() - 10.0;
        let gpu_r = net_r - W_NET - COL_GAP;
        let disk_r = gpu_r - W_GPU - COL_GAP;
        let mem_r = disk_r - W_DISK - COL_GAP;
        let cpu_r = mem_r - W_MEM - COL_GAP;
        let name_right = cpu_r - W_CPU - COL_GAP;
        Self {
            name_left: rect.left() + 12.0,
            name_right,
            cpu_r,
            mem_r,
            disk_r,
            gpu_r,
            net_r,
        }
    }
}

/// What the cached process rows were computed from. Any mismatch triggers a
/// rebuild; identical keys reuse the previous tree and row order across frames.
#[derive(Clone, PartialEq, Eq)]
struct CacheKey {
    snap_seq: u64,
    collapsed_rev: u64,
    view: ProcView,
    filter: String,
    sort: SortKey,
    dir: SortDir,
}

/// Per-session cache of the process tree and the sorted/filtered row list.
#[derive(Default)]
pub struct ProcCache {
    key: Option<CacheKey>,
    snap_seq: u64,
    tree: tm_core::ProcessTree,
    rows: Vec<(ProcKey, usize)>,
}

#[derive(Clone, Debug)]
enum RowAction {
    Select(ProcKey),
    End(ProcKey, bool),
    Efficiency(ProcKey),
    Affinity(ProcKey),
    Properties(ProcKey),
    Reveal(ProcKey),
    CopyPath(ProcKey),
    CopyCommand(ProcKey),
    ToggleCollapse(ProcKey),
}

pub fn show(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snapshot: Option<&SystemSnapshot>,
    proc_history: &ProcHistory,
) {
    let Some(snap) = snapshot else {
        return;
    };
    let by_key: HashMap<ProcKey, &ProcessInfo> = snap.processes.iter().map(|p| (p.key, p)).collect();

    // ---- Toolbar ----------------------------------------------------------
    let mut actions: Vec<RowAction> = Vec::new();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::search_box(
            ui,
            "proc_search",
            &mut app.proc_filter,
            "Search name, PID or user…",
            250.0,
            pal,
        );
        let mut view_idx = match app.proc_view {
            ProcView::List => 0,
            ProcView::Tree => 1,
        };
        if widgets::segmented(ui, &["List", "Tree"], &mut view_idx, pal, None) {
            app.proc_view = if view_idx == 0 { ProcView::List } else { ProcView::Tree };
        }
        if app.proc_view == ProcView::Tree && !app.collapsed.is_empty() {
            if widgets::button(ui, "Expand all", ButtonKind::Ghost, pal, true).clicked() {
                app.collapsed.clear();
                app.collapsed_rev = app.collapsed_rev.wrapping_add(1);
            }
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let detail_label = if app.detail_open { "Hide details" } else { "Show details" };
            if widgets::button_ex(ui, detail_label, Some(Icon::Processes), ButtonKind::Ghost, pal, true).clicked() {
                app.detail_open = !app.detail_open;
            }
            let selected = app.selected_proc.and_then(|k| by_key.get(&k).copied());
            let can_end = selected.is_some_and(|p| !p.is_critical);
            let end_label = if app.selected_proc.is_some() { "End task" } else { "End task" };
            if widgets::button_ex(ui, end_label, Some(Icon::Trash), ButtonKind::DangerSoft, pal, can_end).clicked() {
                if let Some(p) = selected {
                    actions.push(RowAction::End(p.key, false));
                }
            }
        });
    });
    ui.add_space(2.0);

    // ---- Body: table + detail pane ---------------------------------------
    let full_w = ui.available_width();
    let full_h = ui.available_height().max(220.0);
    let detail_w = 322.0;
    let gap = if app.detail_open { 12.0 } else { 0.0 };
    let table_w = (full_w - gap - if app.detail_open { detail_w } else { 0.0 }).max(380.0);

    let selected_key = app.selected_proc.filter(|k| by_key.contains_key(k));

    // Rebuild the tree only when new process data arrives; rebuild the sorted
    // row list only when the snapshot or the filter/sort/view/collapse state
    // actually changed. Hover, scroll and animations then reuse the cache.
    if app.proc_cache.snap_seq != app.snap_seq {
        app.proc_cache.tree = build_process_tree(&snap.processes);
        app.proc_cache.snap_seq = app.snap_seq;
        app.proc_cache.key = None;
    }
    let key = CacheKey {
        snap_seq: app.snap_seq,
        collapsed_rev: app.collapsed_rev,
        view: app.proc_view,
        filter: app.proc_filter.trim().to_ascii_lowercase(),
        sort: app.proc_sort,
        dir: app.proc_sort_dir,
    };
    if app.proc_cache.key.as_ref() != Some(&key) {
        let new_rows = build_rows(app, snap, &app.proc_cache.tree, &by_key);
        app.proc_cache.rows = new_rows;
        app.proc_cache.key = Some(key);
    }
    let tree = std::mem::take(&mut app.proc_cache.tree);
    let rows = std::mem::take(&mut app.proc_cache.rows);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.allocate_ui_with_layout(
            Vec2::new(table_w, full_h),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(table_w);
                table(
                    app,
                    ui,
                    pal,
                    &snap,
                    &tree,
                    &by_key,
                    &rows,
                    selected_key,
                    table_w,
                    full_h,
                    &mut actions,
                );
            },
        );
        if app.detail_open {
            ui.allocate_ui_with_layout(
                Vec2::new(detail_w, full_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(detail_w);
                    let selected = selected_key.and_then(|k| by_key.get(&k).copied());
                    detail_pane(app, ui, pal, &snap, &tree, &by_key, selected, proc_history, detail_w, full_h, &mut actions);
                },
            );
        }
    });

    handle_actions(app, snap, ui, &mut actions);

    // Put the (possibly rebuilt) cache back for the next frame.
    app.proc_cache.tree = tree;
    app.proc_cache.rows = rows;
}

// ---------------------------------------------------------------------------
// Row model
// ---------------------------------------------------------------------------

fn matches_query(p: &ProcessInfo, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    p.name.to_ascii_lowercase().contains(q)
        || p.pid.to_string().contains(q)
        || p.user
            .as_deref()
            .is_some_and(|u| u.to_ascii_lowercase().contains(q))
}

fn compare(a: &ProcessInfo, b: &ProcessInfo, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => a
            .name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.pid.cmp(&b.pid)),
        SortKey::Pid => a.pid.cmp(&b.pid),
        SortKey::Cpu => a.cpu_pct.total_cmp(&b.cpu_pct),
        SortKey::Memory => a.memory_bytes.cmp(&b.memory_bytes),
        SortKey::Gpu => a.gpu_pct.unwrap_or(0.0).total_cmp(&b.gpu_pct.unwrap_or(0.0)),
        SortKey::Disk => (a.disk_read_bps + a.disk_write_bps)
            .total_cmp(&(b.disk_read_bps + b.disk_write_bps)),
        SortKey::Network => a
            .network_bps
            .unwrap_or(0.0)
            .total_cmp(&b.network_bps.unwrap_or(0.0)),
    }
}

fn build_rows(
    app: &TaskManagerApp,
    snap: &SystemSnapshot,
    tree: &tm_core::ProcessTree,
    by_key: &HashMap<ProcKey, &ProcessInfo>,
) -> Vec<(ProcKey, usize)> {
    let q = app.proc_filter.trim().to_ascii_lowercase();
    match app.proc_view {
        ProcView::List => {
            let mut keys: Vec<ProcKey> = snap
                .processes
                .iter()
                .filter(|p| matches_query(p, &q))
                .map(|p| p.key)
                .collect();
            keys.sort_by(|a, b| {
                let pa = by_key[a];
                let pb = by_key[b];
                let ord = compare(pa, pb, app.proc_sort).then_with(|| pa.pid.cmp(&pb.pid));
                match app.proc_sort_dir {
                    SortDir::Asc => ord,
                    SortDir::Desc => ord.reverse(),
                }
            });
            keys.into_iter().map(|k| (k, 0)).collect()
        }
        ProcView::Tree => {
            let flat = if q.is_empty() {
                tree.flatten(&app.collapsed)
            } else {
                // Keep every match plus its ancestors so the hierarchy stays
                // intact, and ignore collapse state while filtering.
                let mut keep: HashSet<ProcKey> = snap
                    .processes
                    .iter()
                    .filter(|p| matches_query(p, &q))
                    .map(|p| p.key)
                    .collect();
                let mut parent_of: HashMap<ProcKey, ProcKey> = HashMap::new();
                for (parent, kids) in &tree.children {
                    for k in kids {
                        parent_of.insert(*k, *parent);
                    }
                }
                let mut frontier: Vec<ProcKey> = keep.iter().copied().collect();
                while let Some(k) = frontier.pop() {
                    if let Some(parent) = parent_of.get(&k) {
                        if keep.insert(*parent) {
                            frontier.push(*parent);
                        }
                    }
                }
                tree.flatten(&HashSet::new())
                    .into_iter()
                    .filter(|(k, _)| keep.contains(k))
                    .collect()
            };
            flat
        }
    }
}

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn table(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    _snap: &SystemSnapshot,
    tree: &tm_core::ProcessTree,
    by_key: &HashMap<ProcKey, &ProcessInfo>,
    rows: &[(ProcKey, usize)],
    selected_key: Option<ProcKey>,
    table_w: f32,
    full_h: f32,
    actions: &mut Vec<RowAction>,
) {
    Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(widgets::CARD_RADIUS))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_width((table_w - 2.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 0.0;

            // Header row
            let (hrect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), HEADER_H),
                Sense::hover(),
            );
            header_row(app, ui, hrect, pal);

            ui.painter().line_segment(
                [
                    Pos2::new(hrect.left(), hrect.bottom()),
                    Pos2::new(hrect.right(), hrect.bottom()),
                ],
                Stroke::new(1.0, pal.border),
            );

            let scroll_h = (full_h - HEADER_H - 4.0).max(100.0);
            if rows.is_empty() {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), scroll_h),
                    Layout::top_down(Align::Center),
                    |ui| {
                        widgets::empty_state(
                            ui,
                            Icon::Search,
                            "No matching processes",
                            "Try a different name, PID or user name.",
                            None,
                            pal,
                        );
                    },
                );
                return;
            }

            ScrollArea::vertical()
                .id_salt("proc_rows")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show_rows(ui, ROW_H, rows.len(), |ui, range| {
                    for idx in range {
                        let (key, depth) = rows[idx];
                        let Some(p) = by_key.get(&key).copied() else {
                            continue;
                        };
                        row(
                            ui,
                            pal,
                            tree,
                            p,
                            depth,
                            app.proc_view == ProcView::Tree,
                            selected_key == Some(key),
                            &app.collapsed,
                            actions,
                        );
                    }
                });
        });
}

fn header_row(app: &mut TaskManagerApp, ui: &mut Ui, rect: Rect, pal: &Palette) {
    let cols = Cols::from_rect(rect);
    let painter = ui.painter();
    let anchors: [(&str, f32, f32, SortKey, bool); 6] = [
        ("Name", cols.name_left, cols.name_left + 120.0, SortKey::Name, false),
        ("CPU", cols.cpu_r - W_CPU, cols.cpu_r, SortKey::Cpu, true),
        ("Memory", cols.mem_r - W_MEM, cols.mem_r, SortKey::Memory, true),
        ("Disk", cols.disk_r - W_DISK, cols.disk_r, SortKey::Disk, true),
        ("GPU", cols.gpu_r - W_GPU, cols.gpu_r, SortKey::Gpu, true),
        ("Network", cols.net_r - W_NET, cols.net_r, SortKey::Network, true),
    ];
    for (label, x0, x1, key, numeric) in anchors {
        let cell = Rect::from_min_max(
            Pos2::new(x0, rect.top()),
            Pos2::new(x1, rect.bottom()),
        );
        let resp = ui.interact(cell, ui.scope_id().with(("proc_hdr", label)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let active = app.proc_sort == key;
        let color = if active { pal.text } else if resp.hovered() { pal.text } else { pal.muted };
        let font_h = FontId::new(11.5, FontFamily::Proportional);
        let g = painter.layout_no_wrap(label.to_owned(), font_h, color);
        let y = rect.center().y;
        if numeric {
            let tx = x1 - g.size().x;
            painter.galley(Pos2::new(tx, y - g.size().y * 0.5), g.clone(), color);
            if active {
                let icon_rect = Rect::from_center_size(
                    Pos2::new(tx - 9.0, y),
                    Vec2::splat(10.0),
                );
                paint_icon(
                    painter,
                    icon_rect,
                    if app.proc_sort_dir == SortDir::Asc { Icon::ArrowUp } else { Icon::ArrowDown },
                    pal.accent,
                    1.3,
                );
            }
        } else {
            painter.galley(Pos2::new(x0, y - g.size().y * 0.5), g, color);
            if active {
                let icon_rect = Rect::from_center_size(
                    Pos2::new(x0 + 42.0, y),
                    Vec2::splat(10.0),
                );
                paint_icon(
                    painter,
                    icon_rect,
                    if app.proc_sort_dir == SortDir::Asc { Icon::ArrowUp } else { Icon::ArrowDown },
                    pal.accent,
                    1.3,
                );
            }
        }
        if resp.clicked() {
            if app.proc_sort == key {
                app.proc_sort_dir = match app.proc_sort_dir {
                    SortDir::Asc => SortDir::Desc,
                    SortDir::Desc => SortDir::Asc,
                };
            } else {
                app.proc_sort = key;
                app.proc_sort_dir = if key == SortKey::Name { SortDir::Asc } else { SortDir::Desc };
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn row(
    ui: &mut Ui,
    pal: &Palette,
    tree: &tm_core::ProcessTree,
    p: &ProcessInfo,
    depth: usize,
    tree_mode: bool,
    selected: bool,
    collapsed: &HashSet<ProcKey>,
    actions: &mut Vec<RowAction>,
) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::ZERO, Palette::soft(pal.accent, 0.13));
        let bar = Rect::from_min_size(rect.left_top(), Vec2::new(3.0, rect.height()));
        painter.rect_filled(bar, CornerRadius::ZERO, pal.accent);
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::ZERO, pal.card_hover);
    }

    let cols = Cols::from_rect(rect);
    let cy = rect.center().y;

    // Name cell
    let mut x = cols.name_left;
    if tree_mode {
        let has_kids = tree.has_children(&p.key);
        let chev_rect = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::new(18.0, 22.0));
        if has_kids {
            let chev_resp = ui.interact(chev_rect, ui.scope_id().with(("chev", p.key, depth)), Sense::click());
            let chev_hover = chev_resp.hovered();
            let color = if chev_hover { pal.text } else { pal.muted };
            paint_icon(
                painter,
                Rect::from_center_size(chev_rect.center(), Vec2::splat(11.0)),
                if collapsed.contains(&p.key) { Icon::ChevronRight } else { Icon::ChevronDown },
                color,
                1.25,
            );
            if chev_resp.clicked() {
                actions.push(RowAction::ToggleCollapse(p.key));
            }
        }
        x += depth as f32 * 15.0 + 18.0;
    }
    let icon_rect = Rect::from_center_size(Pos2::new(x + 10.0, cy), Vec2::splat(20.0));
    pages::paint_proc_icon(painter, icon_rect, p.display_name(), pal);
    let name_x = x + 26.0;
    let max_chars = (((cols.name_right - name_x) / 6.4).floor() as usize).clamp(4, 80);
    let display = widgets::truncate(p.display_name(), max_chars);
    painter.text(
        Pos2::new(name_x, cy),
        Align2::LEFT_CENTER,
        &display,
        FontId::new(12.5, FontFamily::Proportional),
        pal.text,
    );
    // Suspended marker / elevated shield
    if p.status == ProcessStatus::Suspended {
        let bx = name_x + display.chars().count() as f32 * 6.6 + 8.0;
        if bx + 60.0 < cols.name_right {
            painter.text(
                Pos2::new(bx, cy),
                Align2::LEFT_CENTER,
                "suspended",
                FontId::new(10.0, FontFamily::Proportional),
                pal.warn,
            );
        }
    }

    // Numeric cells
    let mono = FontId::new(12.0, FontFamily::Monospace);
    let small = FontId::new(11.5, FontFamily::Monospace);

    let cpu_color = if p.cpu_pct >= 85.0 {
        pal.danger
    } else if p.cpu_pct >= 50.0 {
        pal.warn
    } else if p.cpu_pct > 0.05 {
        pal.text
    } else {
        pal.faint
    };
    painter.text(
        Pos2::new(cols.cpu_r, cy),
        Align2::RIGHT_CENTER,
        format_cpu_compact(p.cpu_pct),
        mono.clone(),
        cpu_color,
    );
    let mem_color = if p.memory_bytes > 0 { pal.text } else { pal.faint };
    painter.text(
        Pos2::new(cols.mem_r, cy),
        Align2::RIGHT_CENTER,
        format_bytes_compact(p.memory_bytes),
        mono.clone(),
        mem_color,
    );
    let disk_total = p.disk_read_bps + p.disk_write_bps;
    let (disk_text, disk_color) = if disk_total > 0.5 {
        (format_bytes_per_sec_compact(disk_total), pal.text)
    } else {
        ("0 B/s".to_owned(), pal.faint)
    };
    painter.text(
        Pos2::new(cols.disk_r, cy),
        Align2::RIGHT_CENTER,
        disk_text,
        small.clone(),
        disk_color,
    );
    match p.gpu_pct {
        Some(g) if g > 0.0 => {
            painter.text(
                Pos2::new(cols.gpu_r, cy),
                Align2::RIGHT_CENTER,
                format!("{g:.0}%"),
                mono.clone(),
                pal.text,
            );
        }
        _ => {
            painter.text(
                Pos2::new(cols.gpu_r, cy),
                Align2::RIGHT_CENTER,
                "—",
                small.clone(),
                pal.faint,
            );
        }
    }
    match p.network_bps {
        Some(v) => {
            painter.text(
                Pos2::new(cols.net_r, cy),
                Align2::RIGHT_CENTER,
                format_bps_compact(v),
                small,
                pal.text,
            );
        }
        None => {
            painter.text(
                Pos2::new(cols.net_r, cy),
                Align2::RIGHT_CENTER,
                "—",
                small,
                pal.faint,
            );
        }
    }

    // Interaction
    if resp.clicked() {
        actions.push(RowAction::Select(p.key));
    }
    if resp.double_clicked() {
        actions.push(RowAction::Properties(p.key));
    }
    if resp.hovered() && display.ends_with('…') {
        resp.clone()
            .on_hover_text(format!("{}  (PID {})", p.display_name(), p.pid));
    }
    let has_kids = tree.has_children(&p.key);
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        if ui.button("Switch to").on_hover_text("Click to select").clicked() {
            actions.push(RowAction::Select(p.key));
        }
        ui.separator();
        if ui
            .add_enabled(!p.is_critical, egui::Button::new("End task"))
            .clicked()
        {
            actions.push(RowAction::End(p.key, false));
        }
        if ui
            .add_enabled(has_kids, egui::Button::new("End process tree"))
            .clicked()
        {
            actions.push(RowAction::End(p.key, true));
        }
        if ui.button("Efficiency mode").clicked() {
            actions.push(RowAction::Efficiency(p.key));
        }
        ui.separator();
        if ui.button("CPU affinity…").clicked() {
            actions.push(RowAction::Affinity(p.key));
        }
        if ui.button("Properties").clicked() {
            actions.push(RowAction::Properties(p.key));
        }
        ui.separator();
        if ui
            .add_enabled(p.path.is_some(), egui::Button::new("Open file location"))
            .clicked()
        {
            actions.push(RowAction::Reveal(p.key));
        }
        if ui
            .add_enabled(p.path.is_some(), egui::Button::new("Copy path"))
            .clicked()
        {
            actions.push(RowAction::CopyPath(p.key));
        }
        if ui
            .add_enabled(p.command_line.is_some(), egui::Button::new("Copy command line"))
            .clicked()
        {
            actions.push(RowAction::CopyCommand(p.key));
        }
    });
}

// ---------------------------------------------------------------------------
// Detail pane
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn detail_pane(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    tree: &tm_core::ProcessTree,
    by_key: &HashMap<ProcKey, &ProcessInfo>,
    selected: Option<&ProcessInfo>,
    proc_history: &ProcHistory,
    width: f32,
    height: f32,
    actions: &mut Vec<RowAction>,
) {
    Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(widgets::CARD_RADIUS))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((width - 30.0).max(100.0));
            ui.set_height((height - 30.0).max(100.0));
            let Some(p) = selected else {
                ui.vertical_centered(|ui| {
                    ui.add_space((height * 0.28).max(40.0));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 26.0, Palette::soft(pal.accent, 0.10));
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(26.0)),
                        Icon::Processes,
                        pal.accent,
                        1.2,
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new("Select a process").size(14.0).color(pal.text));
                    ui.add(
                        Label::new(
                            RichText::new("Pick a row to inspect its details and run actions.")
                                .size(12.0)
                                .color(pal.muted),
                        )
                        .wrap(),
                    );
                });
                return;
            };

            ScrollArea::vertical()
                .id_salt("proc_detail_scroll")
                .max_height((height - 34.0).max(80.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((width - 30.0).max(60.0));
                    detail_content(app, ui, pal, snap, tree, by_key, p, proc_history, actions);
                });
        });
}

#[allow(clippy::too_many_arguments)]
fn detail_content(
    app: &mut TaskManagerApp,
    ui: &mut Ui,
    pal: &Palette,
    snap: &SystemSnapshot,
    tree: &tm_core::ProcessTree,
    by_key: &HashMap<ProcKey, &ProcessInfo>,
    p: &ProcessInfo,
    proc_history: &ProcHistory,
    actions: &mut Vec<RowAction>,
) {
    let elevated = snap.identity.is_elevated;

    // Header
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        pages::paint_proc_icon(ui.painter(), r, p.display_name(), pal);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(
                Label::new(RichText::new(p.display_name()).size(15.0).color(pal.text)).wrap(),
            );
            ui.label(
                RichText::new(format!("PID {} · Session {}", p.pid, p.session_id))
                    .size(11.5)
                    .color(pal.muted),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                let (status_text, status_color) = match p.status {
                    ProcessStatus::Running => ("Running", pal.good),
                    ProcessStatus::Suspended => ("Suspended", pal.warn),
                };
                widgets::badge(ui, status_text, status_color, Palette::soft(status_color, 0.14));
                if p.is_critical {
                    widgets::badge(ui, "Critical", pal.danger, Palette::soft(pal.danger, 0.14));
                }
                if p.is_elevated {
                    widgets::badge(ui, "Elevated", pal.accent, Palette::soft(pal.accent, 0.14));
                }
                if app.efficiency_overrides.contains(&p.key) {
                    widgets::badge(ui, "Efficiency on", pal.gpu, Palette::soft(pal.gpu, 0.14));
                }
            });
        });
    });
    ui.add_space(10.0);

    // Sparkline stat boxes
    let cpu_series: Vec<f32> = proc_history
        .series(&p.key)
        .map(|it| it.map(|pt| pt.cpu_pct).collect())
        .unwrap_or_default();
    let mem_series: Vec<f32> = proc_history
        .series(&p.key)
        .map(|it| it.map(|pt| pt.memory_bytes as f32 / (1024.0 * 1024.0)).collect())
        .unwrap_or_default();
    ui.columns(2, |cols| {
        spark_box(
            &mut cols[0],
            pal,
            "CPU",
            &format_percent(p.cpu_pct),
            &cpu_series,
            pal.cpu,
        );
        spark_box(
            &mut cols[1],
            pal,
            "Memory",
            &format_bytes_compact(p.memory_bytes),
            &mem_series,
            pal.mem,
        );
    });
    ui.add_space(10.0);

    // Actions
    let has_kids = tree.has_children(&p.key);
    let descendant_count = if has_kids { tree.descendants(&p.key).len() } else { 0 };
    let non_critical_desc = if has_kids {
        tree.descendants(&p.key)
            .iter()
            .filter(|k| by_key.get(*k).is_some_and(|q| !q.is_critical))
            .count()
    } else {
        0
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if widgets::button_ex(ui, "End task", Some(Icon::Trash), ButtonKind::Danger, pal, !p.is_critical)
            .on_hover_text(if p.is_critical {
                "This is a critical system process and cannot be ended."
            } else {
                "Terminate this process"
            })
            .clicked()
        {
            actions.push(RowAction::End(p.key, false));
        }
        let tree_btn = widgets::button_ex(
            ui,
            "End tree",
            Some(Icon::Processes),
            ButtonKind::DangerSoft,
            pal,
            has_kids && non_critical_desc > 0,
        )
        .on_hover_text(if has_kids {
            format!("End this process and its {descendant_count} descendant(s)")
        } else {
            "This process has no child processes".to_owned()
        });
        if tree_btn.clicked() {
            actions.push(RowAction::End(p.key, true));
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let eff_on = app.efficiency_overrides.contains(&p.key);
        let eff = widgets::button_ex(
            ui,
            "Efficiency mode",
            Some(Icon::Bolt),
            if eff_on { ButtonKind::Toggle } else { ButtonKind::Secondary },
            pal,
            true,
        )
        .on_hover_text("Lower this process's scheduling priority and place it in efficiency mode (Windows 11).");
        if eff.clicked() {
            actions.push(RowAction::Efficiency(p.key));
        }
        if widgets::button_ex(
            ui,
            "Properties",
            Some(Icon::Info),
            ButtonKind::Secondary,
            pal,
            true,
        )
        .clicked()
        {
            actions.push(RowAction::Properties(p.key));
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if widgets::button_ex(
            ui,
            "Open file location",
            Some(Icon::Folder),
            ButtonKind::Secondary,
            pal,
            p.path.is_some(),
        )
        .on_hover_text("Reveal the executable in File Explorer")
        .clicked()
        {
            actions.push(RowAction::Reveal(p.key));
        }
    });
    ui.add_space(10.0);
    widgets::hline(ui, pal);
    ui.add_space(10.0);

    // Priority
    ui.horizontal(|ui| {
        ui.label(RichText::new("Priority").size(12.0).color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut sel = p.priority_class;
            egui::ComboBox::from_id_salt("proc_priority_combo")
                .width(158.0)
                .selected_text(RichText::new(sel.as_str()).size(12.5).color(pal.text))
                .show_ui(ui, |ui| {
                    for class in [
                        PriorityClass::Idle,
                        PriorityClass::BelowNormal,
                        PriorityClass::Normal,
                        PriorityClass::AboveNormal,
                        PriorityClass::High,
                        PriorityClass::Realtime,
                    ] {
                        ui.selectable_value(&mut sel, class, class.as_str());
                    }
                });
            if sel != p.priority_class {
                app.send(AppCommand::SetPriority {
                    key: p.key,
                    name: p.display_name().to_owned(),
                    class: sel,
                });
            }
        });
    });
    ui.add_space(6.0);
    if widgets::button_ex(
        ui,
        "CPU affinity…",
        Some(Icon::Cpu),
        ButtonKind::Secondary,
        pal,
        true,
    )
    .clicked()
    {
        actions.push(RowAction::Affinity(p.key));
    }

    ui.add_space(10.0);
    widgets::hline(ui, pal);
    ui.add_space(10.0);

    // Facts
    ui.spacing_mut().item_spacing.y = 6.0;
    widgets::kv(ui, "User", p.user.as_deref().unwrap_or("—"), pal);
    widgets::kv(
        ui,
        "Integrity",
        &format!(
            "{}{}",
            p.integrity.as_str(),
            if p.is_elevated { " · elevated" } else { "" }
        ),
        pal,
    );
    widgets::kv(ui, "Started", &crate::app::format_start_time(p.key), pal);
    if let Some(parent_pid) = p.parent_pid {
        widgets::kv(
            ui,
            "Parent PID",
            &match snap.processes.iter().find(|q| q.pid == parent_pid && q.key != p.key) {
                Some(parent) => format!("{} ({})", parent.display_name(), parent_pid),
                None => parent_pid.to_string(),
            },
            pal,
        );
    }
    widgets::kv(
        ui,
        "Base priority",
        &p.base_priority.to_string(),
        pal,
    );
    widgets::kv(ui, "Threads", &p.thread_count.to_string(), pal);
    widgets::kv(ui, "Handles", &p.handle_count.to_string(), pal);
    widgets::kv(ui, "Working set", &format_bytes(p.working_set_bytes), pal);
    widgets::kv(ui, "Private bytes", &format_bytes(p.private_bytes), pal);
    widgets::kv(ui, "Commit size", &format_bytes(p.commit_bytes), pal);
    widgets::kv(
        ui,
        "Disk read",
        &format_bytes_per_sec(p.disk_read_bps),
        pal,
    );
    widgets::kv(
        ui,
        "Disk write",
        &format_bytes_per_sec(p.disk_write_bps),
        pal,
    );
    if let Some(gpu) = p.gpu_pct {
        widgets::kv(ui, "GPU", &format_percent(gpu), pal);
        widgets::kv(ui, "GPU memory", &format_bytes(p.gpu_memory_bytes), pal);
    }
    if let Some(net) = p.network_bps {
        widgets::kv(ui, "Network", &format_bps_compact(net), pal);
    }

    ui.add_space(10.0);
    widgets::hline(ui, pal);
    ui.add_space(10.0);

    // Path + command line
    ui.horizontal(|ui| {
        ui.label(RichText::new("Path").size(11.5).color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Copy, "Copy path", false, pal, p.path.is_some()).clicked() {
                actions.push(RowAction::CopyPath(p.key));
            }
        });
    });
    match p.path.as_deref() {
        Some(path) => {
            ui.add(
                Label::new(RichText::new(path).size(11.5).color(pal.text).monospace())
                    .wrap()
                    .selectable(true),
            );
        }
        None => {
            ui.label(
                RichText::new("Not available (access denied or protected process).")
                    .size(11.5)
                    .color(pal.faint),
            );
        }
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Command line").size(11.5).color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(
                ui,
                Icon::Copy,
                "Copy command line",
                false,
                pal,
                p.command_line.is_some(),
            )
            .clicked()
            {
                actions.push(RowAction::CopyCommand(p.key));
            }
        });
    });
    match p.command_line.as_deref() {
        Some(cmd) => {
            ui.add(
                Label::new(RichText::new(cmd).size(11.5).color(pal.text).monospace())
                    .wrap()
                    .selectable(true),
            );
        }
        None => {
            ui.label(
                RichText::new("Not available (access denied or protected process).")
                    .size(11.5)
                    .color(pal.faint),
            );
        }
    }

    if p.is_elevated && !elevated {
        ui.add_space(10.0);
        ui.add(
            Label::new(
                RichText::new("This process runs elevated. Some actions will be denied until Rust Task Manager is restarted as administrator.")
                    .size(11.5)
                    .color(pal.warn),
            )
            .wrap(),
        );
    }
    ui.add_space(8.0);
}

fn spark_box(ui: &mut Ui, pal: &Palette, label: &str, value: &str, series: &[f32], color: Color32) {
    Frame::NONE
        .fill(pal.elevated)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(10.5).color(pal.muted));
            ui.label(RichText::new(value).size(13.5).color(pal.text));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::hover());
            let painter = ui.painter_at(rect);
            if series.len() >= 2 {
                charts::paint_sparkline(&painter, rect, series, color, true);
            } else {
                let y = rect.bottom() - 2.0;
                painter.add(Shape::line(
                    vec![Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.2, Palette::soft(color, 0.45)),
                ));
            }
        });
}

// ---------------------------------------------------------------------------
// Action handling
// ---------------------------------------------------------------------------

fn handle_actions(
    app: &mut TaskManagerApp,
    snap: &SystemSnapshot,
    ui: &mut Ui,
    actions: &mut Vec<RowAction>,
) {
    for action in actions.drain(..) {
        match action {
            RowAction::Select(key) => {
                app.selected_proc = Some(key);
            }
            RowAction::ToggleCollapse(key) => {
                if !app.collapsed.remove(&key) {
                    app.collapsed.insert(key);
                }
                app.collapsed_rev = app.collapsed_rev.wrapping_add(1);
            }
            RowAction::End(key, tree_mode) => {
                request_end(app, snap, key, tree_mode);
            }
            RowAction::Efficiency(key) => {
                if let Some(p) = snap.find_process(key) {
                    let was_on = app.efficiency_overrides.contains(&key);
                    let enabled = !was_on;
                    if enabled {
                        app.efficiency_overrides.insert(key);
                    } else {
                        app.efficiency_overrides.remove(&key);
                    }
                    app.send(AppCommand::SetEfficiency {
                        key,
                        name: p.display_name().to_owned(),
                        enabled,
                    });
                }
            }
            RowAction::Affinity(key) => {
                if let Some(p) = snap.find_process(key) {
                    app.send(AppCommand::QueryAffinity {
                        key,
                        name: p.display_name().to_owned(),
                    });
                }
            }
            RowAction::Properties(key) => {
                app.properties_dialog = Some(key);
            }
            RowAction::Reveal(key) => {
                if let Some(path) = snap.find_process(key).and_then(|p| p.path.clone()) {
                    app.send(AppCommand::RevealPath { path });
                }
            }
            RowAction::CopyPath(key) => {
                if let Some(p) = snap.find_process(key) {
                    if let Some(path) = p.path.clone() {
                        ui.ctx().copy_text(path);
                        app.toast(true, "Path copied", p.display_name().to_owned());
                    }
                }
            }
            RowAction::CopyCommand(key) => {
                if let Some(p) = snap.find_process(key) {
                    if let Some(cmd) = p.command_line.clone() {
                        ui.ctx().copy_text(cmd);
                        app.toast(true, "Command line copied", p.display_name().to_owned());
                    }
                }
            }
        }
    }
}

pub fn request_end(app: &mut TaskManagerApp, snap: &SystemSnapshot, key: ProcKey, tree_mode: bool) {
    let Some(root) = snap.find_process(key) else {
        app.toast(false, "Process exited", "The process is no longer running.");
        return;
    };
    let mut skipped_critical = 0usize;
    let mut keys = Vec::new();
    if root.is_critical {
        skipped_critical += 1;
    } else {
        keys.push(key);
    }
    if tree_mode {
        let tree = build_process_tree(&snap.processes);
        for d in tree.descendants(&key) {
            if let Some(p) = snap.find_process(d) {
                if p.is_critical {
                    skipped_critical += 1;
                } else {
                    keys.push(d);
                }
            }
        }
    }
    if keys.is_empty() {
        app.toast(
            false,
            "Protected process",
            format!(
                "{} is marked critical by Windows and was not ended.",
                root.display_name()
            ),
        );
        return;
    }
    app.end_confirm = Some(EndConfirm {
        key,
        name: root.display_name().to_owned(),
        is_tree: tree_mode,
        keys,
        skipped_critical,
    });
}
