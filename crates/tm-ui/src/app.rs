//! Application state, root layout (sidebar, top bar, content), dialogs and
//! toast notifications.

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, Label,
    Layout, Margin, Order, Pos2, Rect, Response, RichText, Sense, Shadow, Stroke, StrokeKind, Ui,
    Vec2,
};
use tm_core::{
    AutostartInfo, GlobalHistory, GlobalSample, ProcHistory, ProcKey, ServiceInfo, ServiceState,
    StartupEntry, SystemSnapshot,
};

use crate::icons::{Icon, paint_icon};
use crate::ipc::{AppCommand, AppEvent};
use crate::pages;
use crate::settings::{Accent, Settings, ThemeMode};
use crate::theme::{self, Palette, mix};
use crate::widgets::{self, ButtonKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Processes,
    Performance,
    Services,
    Startup,
    Users,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerfTab {
    Cpu,
    Memory,
    Gpu,
    Disk,
    Network,
}

#[derive(Clone, Debug)]
pub enum Loadable<T> {
    Idle,
    Loading,
    Ready(T),
    Failed(String),
}

impl<T> Loadable<T> {
    pub fn is_idle(&self) -> bool {
        matches!(self, Loadable::Idle)
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Loadable::Loading)
    }

    pub fn ready(&self) -> Option<&T> {
        match self {
            Loadable::Ready(v) => Some(v),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Pid,
    Cpu,
    Memory,
    Gpu,
    Disk,
    Network,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcView {
    List,
    Tree,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub ok: bool,
    pub title: String,
    pub detail: String,
    pub born: f64,
    pub ttl: f64,
}

#[derive(Clone, Debug)]
pub struct EndConfirm {
    pub key: ProcKey,
    pub name: String,
    pub is_tree: bool,
    pub keys: Vec<ProcKey>,
    pub skipped_critical: usize,
}

#[derive(Clone, Debug)]
pub struct AffinityDialog {
    pub key: ProcKey,
    pub name: String,
    pub system_mask: usize,
    pub selected: usize,
    pub logical_cores: usize,
}

pub struct TaskManagerApp {
    pub cmd_tx: Sender<AppCommand>,
    pub snap_rx: Receiver<SystemSnapshot>,
    pub event_rx: Receiver<AppEvent>,
    pub snapshot: Option<SystemSnapshot>,
    /// Incremented every time a new snapshot is accepted.
    pub snap_seq: u64,
    pub history: GlobalHistory,
    pub proc_history: ProcHistory,
    pub last_snap_at: Option<Instant>,
    /// Cached tree/sort/filter result for the Processes page so hover and
    /// scroll animations do not rebuild it on every frame.
    pub proc_cache: crate::pages::processes::ProcCache,
    /// Bumped whenever the collapsed-process set changes.
    pub collapsed_rev: u64,
    pub page: Page,
    pub perf_tab: PerfTab,
    /// Automation: keep the scrollable page pinned to its bottom (screenshots/tests).
    pub scroll_bottom: bool,
    pub perf_range_secs: u64,
    pub overview_range_secs: u64,
    pub services: Loadable<Vec<ServiceInfo>>,
    pub startup: Loadable<Vec<StartupEntry>>,
    pub autostart: Loadable<AutostartInfo>,
    pub autostart_busy: bool,
    pub settings: Settings,
    applied_theme: Option<(ThemeMode, Accent, egui::Theme)>,
    pub proc_view: ProcView,
    pub proc_filter: String,
    pub proc_sort: SortKey,
    pub proc_sort_dir: SortDir,
    pub selected_proc: Option<ProcKey>,
    pub collapsed: HashSet<ProcKey>,
    pub detail_open: bool,
    pub efficiency_overrides: HashSet<ProcKey>,
    pub service_filter: String,
    pub service_state_filter: usize,
    pub selected_service: Option<String>,
    pub service_busy: bool,
    pub startup_busy: HashSet<String>,
    pub end_confirm: Option<EndConfirm>,
    pub affinity_dialog: Option<AffinityDialog>,
    pub properties_dialog: Option<ProcKey>,
    pub toasts: Vec<Toast>,
    pub gpu_adapter_idx: usize,
    pub(crate) outbox: Vec<AppCommand>,
    pub(crate) frame_time: f64,
}

impl TaskManagerApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        cmd_tx: Sender<AppCommand>,
        snap_rx: Receiver<SystemSnapshot>,
        event_rx: Receiver<AppEvent>,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        theme::install_fonts(ctx);
        // Install our visuals/spacing right away so the first frame is styled.
        let settings = Settings::load();
        let mut app = Self {
            cmd_tx,
            snap_rx,
            event_rx,
            snapshot: None,
            snap_seq: 0,
            history: GlobalHistory::default(),
            proc_history: ProcHistory::default(),
            last_snap_at: None,
            proc_cache: crate::pages::processes::ProcCache::default(),
            collapsed_rev: 0,
            page: Page::Overview,
            perf_tab: PerfTab::Cpu,
            scroll_bottom: false,
            perf_range_secs: 60,
            overview_range_secs: 60,
            services: Loadable::Idle,
            startup: Loadable::Idle,
            autostart: Loadable::Idle,
            autostart_busy: false,
            settings,
            applied_theme: None,
            proc_view: ProcView::List,
            proc_filter: String::new(),
            proc_sort: SortKey::Cpu,
            proc_sort_dir: SortDir::Desc,
            selected_proc: None,
            collapsed: HashSet::new(),
            detail_open: true,
            efficiency_overrides: HashSet::new(),
            service_filter: String::new(),
            service_state_filter: 0,
            selected_service: None,
            service_busy: false,
            startup_busy: HashSet::new(),
            end_confirm: None,
            affinity_dialog: None,
            properties_dialog: None,
            toasts: Vec::new(),
            gpu_adapter_idx: 0,
            outbox: Vec::new(),
            frame_time: 0.0,
        };
        app.apply_theme(ctx);
        app.send(AppCommand::SetInterval(app.settings.interval_ms));
        // Load the on-demand datasets in the background right away.
        app.send(AppCommand::RefreshServices);
        app.services = Loadable::Loading;
        app.service_busy = true;
        app.send(AppCommand::RefreshStartup);
        app.startup = Loadable::Loading;
        app.refresh_autostart();
        app
    }

    pub fn palette(&self, ctx: &egui::Context) -> Palette {
        theme::palette(ctx.theme(), self.settings.accent)
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let mode = self.settings.theme;
        let accent = self.settings.accent;
        let resolved = match mode {
            ThemeMode::Dark => egui::Theme::Dark,
            ThemeMode::Light => egui::Theme::Light,
            ThemeMode::System => ctx.system_theme().unwrap_or(egui::Theme::Dark),
        };
        theme::apply(ctx, mode, accent, resolved);
        self.applied_theme = Some((mode, accent, resolved));
    }

    /// Queue a platform command. Starts an error toast if the worker is gone.
    pub fn send(&mut self, cmd: AppCommand) {
        if self.cmd_tx.send(cmd).is_err() {
            self.toast(
                false,
                "Background worker unavailable",
                "The worker thread that talks to Windows has stopped.",
            );
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        self.frame_time = ctx.input(|i| i.time);
        let now = self.frame_time;
        while let Ok(snap) = self.snap_rx.try_recv() {
            self.history.push(GlobalSample::from_snapshot(&snap));
            self.proc_history.record(&snap);
            if let Some(sel) = self.selected_proc {
                if !snap.processes.iter().any(|p| p.key == sel) {
                    self.selected_proc = None;
                }
            }
            if let Some(sel) = self.selected_service.clone() {
                if let Some(list) = self.services.ready() {
                    if !list.iter().any(|s| s.name == sel) {
                        self.selected_service = None;
                    }
                }
            }
            // Drop stale selection bookkeeping only when fresh data arrives
            // rather than rebuilding a key set on every rendered frame.
            let keys: HashSet<ProcKey> = snap.processes.iter().map(|p| p.key).collect();
            let before = self.collapsed.len();
            self.collapsed.retain(|k| keys.contains(k));
            if self.collapsed.len() != before {
                self.collapsed_rev = self.collapsed_rev.wrapping_add(1);
            }
            self.efficiency_overrides.retain(|k| keys.contains(k));
            if let Some(sel) = self.selected_proc {
                if !keys.contains(&sel) {
                    self.selected_proc = None;
                }
            }
            self.snap_seq = self.snap_seq.wrapping_add(1);
            self.snapshot = Some(snap);
            self.last_snap_at = Some(Instant::now());
        }
        while let Ok(ev) = self.event_rx.try_recv() {
            self.handle_event(ev, ctx, now);
        }
        // Prune expired toasts.
        self.toasts.retain(|t| now - t.born < t.ttl);
    }

    fn handle_event(&mut self, ev: AppEvent, ctx: &egui::Context, now: f64) {
        match ev {
            AppEvent::Services(result) => {
                self.service_busy = false;
                match result {
                    Ok(list) => {
                        if let Some(sel) = &self.selected_service {
                            if !list.iter().any(|s| &s.name == sel) {
                                self.selected_service = None;
                            }
                        }
                        self.services = Loadable::Ready(list);
                    }
                    Err(err) => {
                        self.services = Loadable::Failed(err.clone());
                        self.toasts.push(Toast {
                            ok: false,
                            title: "Could not load services".to_owned(),
                            detail: err,
                            born: now,
                            ttl: 8.5,
                        });
                    }
                }
            }
            AppEvent::Startup(result) => match result {
                Ok(list) => {
                    self.startup_busy.clear();
                    self.startup = Loadable::Ready(list);
                }
                Err(err) => {
                    self.startup_busy.clear();
                    self.startup = Loadable::Failed(err.clone());
                    self.toasts.push(Toast {
                        ok: false,
                        title: "Could not load startup apps".to_owned(),
                        detail: err,
                        born: now,
                        ttl: 8.5,
                    });
                }
            },
            AppEvent::Toast { ok, title, detail } => {
                if !ok {
                    self.startup_busy.clear();
                }
                self.toasts.push(Toast {
                    ok,
                    title,
                    detail,
                    born: now,
                    ttl: if ok { 5.0 } else { 8.5 },
                });
                if self.toasts.len() > 5 {
                    self.toasts.remove(0);
                }
            }
            AppEvent::Affinity { key, name, result } => match result {
                Ok((process_mask, system_mask)) => {
                    let logical_cores = self
                        .snapshot
                        .as_ref()
                        .map(|s| s.cpu.logical_cores)
                        .unwrap_or(64);
                    self.affinity_dialog = Some(AffinityDialog {
                        key,
                        name,
                        system_mask,
                        selected: process_mask & system_mask,
                        logical_cores,
                    });
                }
                Err(err) => {
                    self.toasts.push(Toast {
                        ok: false,
                        title: format!("Could not read CPU affinity for {name}"),
                        detail: err,
                        born: now,
                        ttl: 8.5,
                    });
                }
            },
            AppEvent::Elevate(result) => match result {
                Ok(()) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(err) => {
                    self.toasts.push(Toast {
                        ok: false,
                        title: "Could not relaunch as administrator".to_owned(),
                        detail: err,
                        born: now,
                        ttl: 8.5,
                    });
                }
            },
            AppEvent::Autostart(result) => {
                let user_action = self.autostart_busy;
                self.autostart_busy = false;
                match result {
                    Ok(info) => {
                        if user_action {
                            if info.enabled {
                                self.toast(
                                    true,
                                    "Starts with Windows",
                                    format!("Registered in the per-user Run key: {}", info.exe_path),
                                );
                            } else {
                                self.toast(
                                    true,
                                    "Autostart turned off",
                                    "Rust Task Manager will no longer launch at sign-in.".to_owned(),
                                );
                            }
                        }
                        self.autostart = Loadable::Ready(info);
                    }
                    Err(err) => {
                        // Keep whatever we showed before; surface the failure.
                        if self.autostart.ready().is_none() {
                            self.autostart = Loadable::Failed(err.clone());
                        }
                        self.toasts.push(Toast {
                            ok: false,
                            title: "Could not update sign-in setting".to_owned(),
                            detail: err,
                            born: now,
                            ttl: 8.5,
                        });
                    }
                }
            }
        }
    }

    fn flush_outbox(&mut self) {
        let cmds: Vec<AppCommand> = self.outbox.drain(..).collect();
        for cmd in cmds {
            if self.cmd_tx.send(cmd).is_err() {
                self.toasts.push(Toast {
                    ok: false,
                    title: "Background worker unavailable".to_owned(),
                    detail: "The worker thread that talks to Windows has stopped.".to_owned(),
                    born: self.frame_time,
                    ttl: 8.5,
                });
                break;
            }
        }
    }

    pub(crate) fn toast(&mut self, ok: bool, title: impl Into<String>, detail: impl Into<String>) {
        self.toasts.push(Toast {
            ok,
            title: title.into(),
            detail: detail.into(),
            born: self.frame_time,
            ttl: if ok { 5.0 } else { 8.5 },
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    fn set_page(&mut self, page: Page) {
        self.page = page;
        match page {
            Page::Services if self.services.is_idle() => self.refresh_services(),
            Page::Startup if self.startup.is_idle() => self.refresh_startup(),
            Page::Settings => self.refresh_autostart(),
            _ => {}
        }
    }

    pub fn refresh_services(&mut self) {
        if self.service_busy {
            return;
        }
        self.service_busy = true;
        if self.services.ready().is_none() {
            self.services = Loadable::Loading;
        }
        self.send(AppCommand::RefreshServices);
    }

    pub fn refresh_startup(&mut self) {
        if self.startup.ready().is_none() {
            self.startup = Loadable::Loading;
        }
        self.send(AppCommand::RefreshStartup);
    }

    pub fn refresh_autostart(&mut self) {
        if self.autostart_busy {
            return;
        }
        if self.autostart.is_idle() {
            self.autostart = Loadable::Loading;
        }
        self.send(AppCommand::QueryAutostart);
    }

    /// Ask the worker to add or remove the sign-in entry. The switch reflects
    /// the real registry state reported back in `AppEvent::Autostart`.
    pub fn set_autostart(&mut self, enabled: bool) {
        if self.autostart_busy {
            return;
        }
        self.autostart_busy = true;
        self.send(AppCommand::SetAutostart { enabled });
    }

    // -----------------------------------------------------------------------
    // Layout
    // -----------------------------------------------------------------------

    fn sidebar(&mut self, ui: &mut Ui, pal: &Palette) {
        // Floating frosted-glass slab inset from the window edge. The painted
        // slab and the content laid out on top of it share the same geometry:
        // everything sits `SIDEBAR_PAD` inside the slab on every side.
        let panel_rect = ui.max_rect();
        let slab = panel_rect.shrink2(Vec2::splat(SIDEBAR_SLAB_INSET));
        let slab_radius = CornerRadius::same(22);
        let painter = ui.painter();
        let shadow = Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: pal.shadow(if pal.dark { 76 } else { 28 }),
        };
        painter.add(shadow.as_shape(slab, slab_radius));
        painter.rect_filled(slab, slab_radius, pal.sidebar);
        painter.rect_stroke(
            slab,
            slab_radius,
            Stroke::new(1.0, pal.border),
            StrokeKind::Inside,
        );
        theme::paint_top_highlight(painter, slab, 22.0, pal.highlight);

        let elevated = self
            .snapshot
            .as_ref()
            .map(|s| s.identity.is_elevated)
            .unwrap_or(false);
        let inset = (SIDEBAR_SLAB_INSET + SIDEBAR_PAD) as i8;

        // Footer first: a frameless nested bottom panel measures its own height
        // and pins the live row + account card to the bottom of the slab, so
        // the navigation above can never collide with it or be pushed out,
        // whatever the window height or text wrapping.
        egui::Panel::bottom("sidebar_footer")
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.inner_margin(Margin {
                left: inset,
                right: inset,
                top: 2,
                bottom: inset,
            }))
            .show(ui, |ui| {
                self.sidebar_status(ui, pal, elevated);
            });

        // Brand and navigation fill the remaining top part of the slab.
        Frame::NONE
            .inner_margin(Margin {
                left: inset,
                right: inset,
                top: inset,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Brand
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                    paint_logo(ui.painter(), logo_rect, pal);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new("Rust Task Manager")
                                .font(theme::font_semibold(14.0))
                                .color(pal.text),
                        );
                        ui.label(RichText::new("Native Windows monitor").size(10.5).color(pal.faint));
                    });
                });
                ui.add_space(12.0);

                let process_count = self.snapshot.as_ref().map(|s| s.processes.len());
                let running_services = self.services.ready().map(|l| {
                    l.iter().filter(|s| s.state == ServiceState::Running).count()
                });

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                    nav_section_label(ui, "MONITOR", pal);
                    if nav_item(ui, "Overview", Icon::Overview, self.page == Page::Overview, None, pal).clicked() {
                        self.set_page(Page::Overview);
                    }
                    let count_label = process_count.map(|n| n.to_string());
                    if nav_item(ui, "Processes", Icon::Processes, self.page == Page::Processes, count_label, pal).clicked() {
                        self.set_page(Page::Processes);
                    }
                    if nav_item(ui, "Performance", Icon::Performance, self.page == Page::Performance, None, pal).clicked() {
                        self.set_page(Page::Performance);
                    }
                    ui.add_space(6.0);
                    nav_section_label(ui, "SYSTEM", pal);
                    if nav_item(ui, "Services", Icon::Services, self.page == Page::Services, running_services.map(|n| n.to_string()), pal).clicked() {
                        self.set_page(Page::Services);
                    }
                    if nav_item(ui, "Startup apps", Icon::Startup, self.page == Page::Startup, None, pal).clicked() {
                        self.set_page(Page::Startup);
                    }
                    if nav_item(ui, "Users", Icon::Users, self.page == Page::Users, None, pal).clicked() {
                        self.set_page(Page::Users);
                    }
                    ui.add_space(6.0);
                    nav_section_label(ui, "PREFERENCES", pal);
                    if nav_item(ui, "Settings", Icon::Settings, self.page == Page::Settings, None, pal).clicked() {
                        self.set_page(Page::Settings);
                    }
                });
            });
    }

    /// 0 → 1 over the ~0.8 s after a snapshot arrives. Drives the "fresh
    /// sample" ripple so animations only run when data actually changes.
    fn snap_pulse(&self) -> f32 {
        match self.last_snap_at {
            Some(at) => (at.elapsed().as_secs_f32() / 0.8).clamp(0.0, 1.0),
            None => 1.0,
        }
    }

    fn sidebar_status(&mut self, ui: &mut Ui, pal: &Palette, elevated: bool) {
        // Live status row
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
        let live = self.snapshot.is_some();
        let dot_color = if live { pal.good } else { pal.warn };
        let pulse = self.snap_pulse();
        let painter = ui.painter();
        let dot = Pos2::new(rect.left() + 7.0, rect.center().y);
        if live {
            // Expanding halo ring that fades out together with `pulse`.
            painter.circle_stroke(
                dot,
                4.5 + 6.0 * pulse,
                Stroke::new(1.4, Palette::soft(dot_color, (1.0 - pulse) * 0.55)),
            );
        }
        painter.circle_filled(dot, 4.0, Palette::soft(dot_color, 0.95));
        painter.text(
            Pos2::new(rect.left() + 18.0, rect.center().y),
            Align2::LEFT_CENTER,
            if live { "Live sampling" } else { "Starting collectors" },
            theme::font_medium(11.5),
            pal.muted,
        );
        painter.text(
            Pos2::new(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{}s", self.settings.interval_ms / 1000),
            FontId::new(11.0, FontFamily::Monospace),
            pal.faint,
        );
        ui.add_space(6.0);

        if elevated {
            Frame::NONE
                .fill(pal.elevated)
                .stroke(Stroke::new(1.0, Palette::soft(pal.good, 0.35)))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_icon(ui.painter(), icon_rect, Icon::ShieldCheck, pal.good, 1.1);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new("Administrator").font(theme::font_medium(12.5)).color(pal.text));
                            ui.label(RichText::new("Elevated session").size(10.5).color(pal.muted));
                        });
                    });
                });
        } else {
            Frame::NONE
                .fill(pal.elevated)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_icon(ui.painter(), icon_rect, Icon::Shield, pal.muted, 1.1);
                        ui.label(RichText::new("Standard user").font(theme::font_medium(12.5)).color(pal.text));
                    });
                    ui.add(
                        Label::new(
                            RichText::new("Some actions need administrator rights.")
                                .size(11.0)
                                .color(pal.muted),
                        )
                        .wrap(),
                    );
                    if widgets::button_ex(
                        ui,
                        "Run as administrator",
                        Some(Icon::Power),
                        ButtonKind::Secondary,
                        pal,
                        true,
                    )
                    .clicked()
                    {
                        self.send(AppCommand::RelaunchElevated);
                    }
                });
        }
    }

    fn page_header(&self) -> (String, String) {
        match self.page {
            Page::Overview => {
                let sub = self
                    .snapshot
                    .as_ref()
                    .map(|s| {
                        format!(
                            "{}  ·  {}  ·  up {}",
                            s.identity.hostname,
                            s.identity.os_name,
                            tm_core::units::format_uptime(s.cpu.uptime_secs)
                        )
                    })
                    .unwrap_or_else(|| "Waiting for the first sample".to_owned());
                ("Overview".to_owned(), sub)
            }
            Page::Processes => {
                let sub = self
                    .snapshot
                    .as_ref()
                    .map(|s| {
                        format!(
                            "{} processes  ·  {} threads  ·  {} handles",
                            tm_core::units::format_count(s.processes.len() as u64),
                            tm_core::units::format_count(s.cpu.thread_count as u64),
                            tm_core::units::format_count(s.cpu.handle_count as u64)
                        )
                    })
                    .unwrap_or_default();
                ("Processes".to_owned(), sub)
            }
            Page::Performance => {
                let sub = self
                    .snapshot
                    .as_ref()
                    .map(|s| {
                        format!(
                            "{}  ·  {} logical processors",
                            s.identity.cpu_brand, s.identity.logical_cores
                        )
                    })
                    .unwrap_or_default();
                ("Performance".to_owned(), sub)
            }
            Page::Services => {
                let sub = match &self.services {
                    Loadable::Ready(list) => {
                        let running = list.iter().filter(|s| s.state == ServiceState::Running).count();
                        format!("{} services  ·  {} running", list.len(), running)
                    }
                    Loadable::Loading => "Loading services…".to_owned(),
                    Loadable::Failed(_) => "Could not enumerate services".to_owned(),
                    Loadable::Idle => String::new(),
                };
                ("Services".to_owned(), sub)
            }
            Page::Startup => {
                let sub = match &self.startup {
                    Loadable::Ready(list) => {
                        let enabled = list.iter().filter(|s| s.enabled).count();
                        format!("{} startup items  ·  {} enabled", list.len(), enabled)
                    }
                    Loadable::Loading => "Reading Run keys and Startup folders…".to_owned(),
                    Loadable::Failed(_) => "Could not read startup items".to_owned(),
                    Loadable::Idle => String::new(),
                };
                ("Startup apps".to_owned(), sub)
            }
            Page::Users => {
                let count = self
                    .snapshot
                    .as_ref()
                    .map(|s| {
                        let set: HashSet<u32> = s.processes.iter().map(|p| p.session_id).collect();
                        set.len()
                    })
                    .unwrap_or(0);
                (
                    "Users".to_owned(),
                    format!("{count} active sessions  ·  derived from running processes"),
                )
            }
            Page::Settings => (
                "Settings".to_owned(),
                "Startup, appearance, sampling and application information".to_owned(),
            ),
        }
    }

    fn topbar(&mut self, ui: &mut Ui, pal: &Palette) {
        let (title, subtitle) = self.page_header();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new(title)
                        .font(theme::font_semibold(22.0))
                        .color(pal.text),
                );
                ui.label(RichText::new(subtitle).size(12.0).color(pal.muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                live_pill(
                    ui,
                    pal,
                    self.snapshot.is_some(),
                    self.settings.interval_ms,
                    self.snap_pulse(),
                );
            });
        });
    }

    fn content(&mut self, ui: &mut Ui, pal: &Palette) {
        // Take the live data out of `self` so page functions can freely mutate
        // selection, filters and dialogs while borrowing it immutably.
        let snapshot = self.snapshot.take();
        let history = std::mem::take(&mut self.history);
        let proc_history = std::mem::take(&mut self.proc_history);

        match self.page {
            Page::Overview => {
                pages::overview::show(self, ui, pal, snapshot.as_ref(), &history);
            }
            Page::Processes => {
                if snapshot.is_none() {
                    self.content_loading(ui, pal);
                } else {
                    pages::processes::show(self, ui, pal, snapshot.as_ref(), &proc_history);
                }
            }
            Page::Performance => {
                pages::performance::show(self, ui, pal, snapshot.as_ref(), &history);
            }
            Page::Services => {
                pages::services::show(self, ui, pal);
            }
            Page::Startup => {
                pages::startup::show(self, ui, pal);
            }
            Page::Users => {
                pages::users::show(self, ui, pal, snapshot.as_ref());
            }
            Page::Settings => {
                pages::settings::show(self, ui, pal, snapshot.as_ref());
            }
        }

        self.snapshot = snapshot;
        self.history = history;
        self.proc_history = proc_history;
    }

    fn content_loading(&mut self, ui: &mut Ui, pal: &Palette) {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            widgets::spinner(ui, 34.0, pal.accent, pal);
            ui.add_space(12.0);
            ui.label(RichText::new("Collecting the first sample…").size(14.0).color(pal.text));
            ui.label(
                RichText::new("CPU, memory, disk, GPU and network counters are being primed.")
                    .size(12.0)
                    .color(pal.muted),
            );
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context, pal: &Palette) {
        if let Some(dlg) = self.end_confirm.take() {
            let mut confirm = false;
            let title = if dlg.is_tree {
                format!("End {} processes?", dlg.keys.len())
            } else {
                format!("End {}", dlg.name)
            };
            let body = if dlg.is_tree {
                format!(
                    "This ends {} and {} child process{}. Unsaved work in those apps will be lost.",
                    dlg.name,
                    dlg.keys.len().saturating_sub(1),
                    if dlg.keys.len() == 2 { "" } else { "es" }
                )
            } else {
                format!(
                    "{} (PID {}) will be terminated immediately. Unsaved work in this app will be lost.",
                    dlg.name, dlg.key.pid
                )
            };
            let modal = egui::Modal::new(Id::unique("end_task_modal"))
                .backdrop_color(Color32::from_black_alpha(150))
                .frame(modal_frame(pal))
                .show(ctx, |ui| {
                    ui.set_width(440.0);
                    dialog_title(ui, Icon::Warning, "End task", pal);
                    ui.add_space(12.0);
                    ui.label(RichText::new(title).size(16.0).color(pal.text));
                    ui.add_space(4.0);
                    ui.add(Label::new(RichText::new(body).size(12.5).color(pal.muted)).wrap());
                    if dlg.skipped_critical > 0 {
                        ui.add_space(6.0);
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "{} protected or critical {} will be left running.",
                                    dlg.skipped_critical,
                                    if dlg.skipped_critical == 1 { "process" } else { "processes" }
                                ))
                                .size(12.0)
                                .color(pal.warn),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(18.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button_ex(
                            ui,
                            if dlg.is_tree { "End process tree" } else { "End task" },
                            Some(Icon::Trash),
                            ButtonKind::Danger,
                            pal,
                            !dlg.keys.is_empty(),
                        )
                        .clicked()
                        {
                            confirm = true;
                        }
                        if widgets::button(ui, "Cancel", ButtonKind::Secondary, pal, true).clicked() {
                            confirm = false;
                        }
                    });
                });
            let dismissed = modal.should_close();
            if confirm && !dlg.keys.is_empty() {
                self.outbox.push(AppCommand::EndProcesses {
                    root: dlg.key,
                    name: dlg.name.clone(),
                    keys: dlg.keys.clone(),
                });
            } else if !dismissed {
                self.end_confirm = Some(dlg);
            }
        }

        if let Some(mut dlg) = self.affinity_dialog.take() {
            let mut apply = false;
            let mut cancel = false;
            let modal = egui::Modal::new(Id::unique("affinity_modal"))
                .backdrop_color(Color32::from_black_alpha(150))
                .frame(modal_frame(pal))
                .show(ctx, |ui| {
                    ui.set_width(500.0);
                    dialog_title(ui, Icon::Cpu, "CPU affinity", pal);
                    ui.add_space(8.0);
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "Choose which logical processors {} (PID {}) may run on.",
                                dlg.name, dlg.key.pid
                            ))
                            .size(12.5)
                            .color(pal.muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    let cores = dlg.logical_cores.min(64);
                    let count = cores.max((usize::BITS - dlg.system_mask.leading_zeros()) as usize).min(64);
                    egui::ScrollArea::vertical()
                        .id_salt("affinity_scroll")
                        .max_height(286.0)
                        .auto_shrink([false, true])
                        .scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                        )
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                for cpu in 0..count {
                                    let bit = 1usize << cpu;
                                    if dlg.system_mask & bit == 0 {
                                        continue;
                                    }
                                    let on = dlg.selected & bit != 0;
                                    if widgets::chip_toggle(ui, &format!("CPU {cpu}"), on, pal).clicked() {
                                        dlg.selected ^= bit;
                                    }
                                }
                            });
                        });
                    if cores < 64 && dlg.logical_cores > 64 {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Process affinity is limited to the first 64 logical processors.")
                                .size(11.0)
                                .color(pal.faint),
                        );
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if widgets::button(ui, "Select all", ButtonKind::Ghost, pal, true).clicked() {
                            dlg.selected = dlg.system_mask;
                        }
                        if widgets::button(ui, "Clear", ButtonKind::Ghost, pal, dlg.selected != 0).clicked() {
                            dlg.selected = 0;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::button(
                                ui,
                                "Apply",
                                ButtonKind::Primary,
                                pal,
                                dlg.selected != 0 && dlg.selected != u64::MAX as usize,
                            )
                            .clicked()
                            {
                                apply = true;
                            }
                            if widgets::button(ui, "Cancel", ButtonKind::Secondary, pal, true).clicked() {
                                cancel = true;
                            }
                        });
                    });
                });
            let dismissed = modal.should_close();
            if apply && dlg.selected != 0 {
                self.outbox.push(AppCommand::SetAffinity {
                    key: dlg.key,
                    name: dlg.name.clone(),
                    mask: dlg.selected,
                });
            } else if !dismissed && !cancel {
                self.affinity_dialog = Some(dlg);
            }
        }

        if let Some(key) = self.properties_dialog.take() {
            let proc = self
                .snapshot
                .as_ref()
                .and_then(|s| s.find_process(key))
                .cloned();
            let Some(p) = proc else {
                self.toast(false, "Process exited", "The process is no longer running.");
                return;
            };
            let mut close = false;
            let mut open_location: Option<String> = None;
            let mut copy_path: Option<String> = None;
            let mut copy_cmd: Option<String> = None;
            let modal = egui::Modal::new(Id::unique("properties_modal"))
                .backdrop_color(Color32::from_black_alpha(150))
                .frame(modal_frame(pal))
                .show(ctx, |ui| {
                    ui.set_width(560.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(9), Palette::soft(pal.accent, 0.14));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(r.center(), Vec2::splat(18.0)),
                            Icon::Processes,
                            pal.accent,
                            1.15,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(p.display_name()).size(16.0).color(pal.text));
                            ui.label(
                                RichText::new(format!("Process properties  ·  PID {}", p.pid))
                                    .size(11.5)
                                    .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    egui::ScrollArea::vertical()
                        .id_salt("props_scroll")
                        .max_height(430.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            props_section(ui, "Identity", pal);
                            if let Some(parent) = p.parent_pid {
                                widgets::kv(ui, "Parent PID", &parent.to_string(), pal);
                            }
                            widgets::kv(ui, "Started", &format_start_time(p.key), pal);
                            widgets::kv(ui, "User", p.user.as_deref().unwrap_or("—"), pal);
                            widgets::kv(ui, "Session", &p.session_id.to_string(), pal);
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
                            widgets::kv(
                                ui,
                                "Priority",
                                &format!("{} (base {})", p.priority_class.as_str(), p.base_priority),
                                pal,
                            );
                            if p.is_critical {
                                widgets::kv(ui, "Critical", "Yes — protected by Windows", pal);
                            }
                            ui.add_space(8.0);
                            props_section(ui, "Resource usage", pal);
                            widgets::kv(ui, "CPU", &tm_core::units::format_percent(p.cpu_pct), pal);
                            widgets::kv(
                                ui,
                                "Private WS",
                                &format!(
                                    "{}  ({} B)",
                                    tm_core::units::format_bytes(p.memory_bytes),
                                    tm_core::units::format_count(p.memory_bytes)
                                ),
                                pal,
                            );
                            widgets::kv(ui, "Working set", &tm_core::units::format_bytes(p.working_set_bytes), pal);
                            widgets::kv(ui, "Private bytes", &tm_core::units::format_bytes(p.private_bytes), pal);
                            widgets::kv(ui, "Commit size", &tm_core::units::format_bytes(p.commit_bytes), pal);
                            if let Some(gpu) = p.gpu_pct {
                                widgets::kv(
                                    ui,
                                    "GPU",
                                    &format!(
                                        "{}  ·  {} dedicated",
                                        tm_core::units::format_percent(gpu),
                                        tm_core::units::format_bytes(p.gpu_memory_bytes)
                                    ),
                                    pal,
                                );
                            }
                            widgets::kv(
                                ui,
                                "Disk",
                                &format!(
                                    "{} read  ·  {} write",
                                    tm_core::units::format_bytes_per_sec(p.disk_read_bps),
                                    tm_core::units::format_bytes_per_sec(p.disk_write_bps)
                                ),
                                pal,
                            );
                            widgets::kv(ui, "Threads", &p.thread_count.to_string(), pal);
                            widgets::kv(ui, "Handles", &p.handle_count.to_string(), pal);
                            ui.add_space(8.0);
                            props_section(ui, "File", pal);
                            match p.path.as_deref() {
                                Some(path) => {
                                    let value = RichText::new(path).size(12.0).color(pal.text).monospace();
                                    ui.add(Label::new(value).wrap().selectable(true));
                                    ui.horizontal(|ui| {
                                        if widgets::button_ex(ui, "Open file location", Some(Icon::Folder), ButtonKind::Secondary, pal, true).clicked() {
                                            open_location = Some(path.to_owned());
                                        }
                                        if widgets::button_ex(ui, "Copy path", Some(Icon::Copy), ButtonKind::Ghost, pal, true).clicked() {
                                            copy_path = Some(path.to_owned());
                                        }
                                    });
                                }
                                None => {
                                    ui.label(RichText::new("Path is not available for this process.").size(12.0).color(pal.muted));
                                }
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new("Command line").size(11.5).color(pal.muted));
                            match p.command_line.as_deref() {
                                Some(cmd) => {
                                    let value = RichText::new(cmd).size(12.0).color(pal.text).monospace();
                                    ui.add(Label::new(value).wrap().selectable(true));
                                    if widgets::button_ex(ui, "Copy command line", Some(Icon::Copy), ButtonKind::Ghost, pal, true).clicked() {
                                        copy_cmd = Some(cmd.to_owned());
                                    }
                                }
                                None => {
                                    ui.label(
                                        RichText::new("Not available (access denied or protected process).")
                                            .size(12.0)
                                            .color(pal.muted),
                                    );
                                }
                            }
                        });
                    ui.add_space(12.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::button(ui, "Close", ButtonKind::Secondary, pal, true).clicked() {
                            close = true;
                        }
                    });
                });
            let dismissed = modal.should_close();
            if let Some(path) = open_location {
                self.outbox.push(AppCommand::RevealPath { path });
            }
            if let Some(path) = copy_path {
                ctx.copy_text(path);
                self.toast(true, "Path copied", p.display_name().to_owned());
            }
            if let Some(cmd) = copy_cmd {
                ctx.copy_text(cmd);
                self.toast(true, "Command line copied", p.display_name().to_owned());
            }
            if !close && !dismissed {
                self.properties_dialog = Some(key);
            }
        }
    }

    fn toast_layer(&mut self, ctx: &egui::Context, pal: &Palette) {
        if self.toasts.is_empty() {
            return;
        }
        let now = self.frame_time;
        egui::Area::new(Id::unique("toast_layer"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -18.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for t in self.toasts.iter().rev() {
                        let age = (now - t.born) as f32;
                        let remaining = t.ttl as f32 - age;
                        if remaining <= 0.0 {
                            continue;
                        }
                        let alpha = (remaining / 0.5).clamp(0.0, 1.0);
                        ui.scope(|ui| {
                            ui.set_opacity(alpha);
                            toast_card(ui, t, pal);
                        });
                    }
                });
            });
    }

    /// Event-driven repaint scheduling: the collector pushes a repaint when a
    /// new snapshot arrives, so we only need timers for toasts, the first
    /// sample and the short "fresh sample" ripple.
    fn request_repaint(&self, ctx: &egui::Context) {
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.snapshot.is_none() {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self.snap_pulse() < 1.0 {
            ctx.request_repaint();
        }
    }
}

impl eframe::App for TaskManagerApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let window_rect = ui.max_rect();
        self.pump(&ctx);

        let mode = self.settings.theme;
        let accent = self.settings.accent;
        let resolved = ctx.theme();
        if self.applied_theme != Some((mode, accent, resolved)) {
            theme::apply(&ctx, mode, accent, resolved);
            self.applied_theme = Some((mode, accent, resolved));
        }
        let pal = theme::palette(resolved, accent);

        // Ambient glass backdrop, added to the root layer before any panel
        // content so every translucent sidebar/card floats above it.
        let bg_painter = ui.painter().clone();
        theme::paint_backdrop(&bg_painter, window_rect, &pal);

        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE)
            .show(ui, |ui| self.sidebar(ui, &pal));

        let top_frame = Frame::NONE.inner_margin(Margin {
            left: 24,
            right: 24,
            top: 12,
            bottom: 8,
        });
        egui::Panel::top("topbar")
            .exact_size(72.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(top_frame)
            .show(ui, |ui| self.topbar(ui, &pal));

        let central_frame = Frame::NONE.inner_margin(Margin {
            left: 24,
            right: 24,
            top: 6,
            bottom: 14,
        });
        egui::CentralPanel::no_frame()
            .frame(central_frame)
            .show(ui, |ui| self.content(ui, &pal));

        self.dialogs(&ctx, &pal);
        self.toast_layer(&ctx, &pal);
        self.flush_outbox();
        self.request_repaint(&ctx);
    }
}

// ---------------------------------------------------------------------------
// Free helpers used by the root layout
// ---------------------------------------------------------------------------

/// Total width of the left navigation panel (including the floating slab inset).
const SIDEBAR_WIDTH: f32 = 240.0;
/// Gap between the window edge and the floating sidebar slab.
const SIDEBAR_SLAB_INSET: f32 = 10.0;
/// Padding between the slab edge and the sidebar content on every side.
const SIDEBAR_PAD: f32 = 16.0;

fn paint_logo(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    let r = CornerRadius::same(10);
    painter.rect_filled(rect, r, Palette::soft(pal.accent, 0.16));
    painter.rect_stroke(
        rect,
        r,
        Stroke::new(1.0, Palette::soft(pal.accent, 0.45)),
        StrokeKind::Inside,
    );
    // Gauge arc
    let center = rect.center();
    let radius = rect.width() * 0.27;
    let pts: Vec<Pos2> = (0..=24)
        .map(|i| {
            let a = (135.0 + 270.0 * i as f32 / 24.0).to_radians();
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin() + 1.0)
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.2, pal.accent)));
    painter.circle_filled(Pos2::new(center.x, center.y + 1.0), 2.4, pal.accent);
}

/// Section caption aligned with the left edge of the nav icons.
fn nav_section_label(ui: &mut Ui, text: &str, pal: &Palette) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(NAV_ICON_LEFT);
        ui.label(RichText::new(text).size(10.0).color(pal.faint));
    });
    ui.add_space(2.0);
}

/// Left inset of the nav icons (and section captions) inside a nav row.
const NAV_ICON_LEFT: f32 = 9.0;
/// Centre of the nav icons inside a nav row.
const NAV_ICON_CENTER: f32 = NAV_ICON_LEFT + 8.5;
/// Left edge of the nav labels inside a nav row.
const NAV_LABEL_LEFT: f32 = 35.0;
/// Height of a single navigation row. Kept compact enough that the full list
/// still fits between the brand and the footer at the minimum window height.
const NAV_ROW_HEIGHT: f32 = 34.0;

fn nav_item(
    ui: &mut Ui,
    label: &str,
    icon: Icon,
    active: bool,
    trailing: Option<String>,
    pal: &Palette,
) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, NAV_ROW_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("nav_hover"), hovered && !active);
    let active_t = ui.ctx().animate_bool_responsive(resp.id.with("nav_active"), active);
    let painter = ui.painter();
    if hover_t > 0.001 {
        painter.rect_filled(rect, CornerRadius::same(11), Palette::soft(pal.control_hover, 0.55 * hover_t));
    }
    if active_t > 0.001 {
        painter.rect_filled(
            rect,
            CornerRadius::same(11),
            Palette::soft(pal.accent, 0.17 * active_t),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(11),
            Stroke::new(1.0, Palette::soft(pal.accent, 0.34 * active_t)),
            StrokeKind::Inside,
        );
        let bar = Rect::from_center_size(
            Pos2::new(rect.left() + 1.5, rect.center().y),
            Vec2::new(3.0, 17.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), Palette::soft(pal.accent, active_t));
    }
    let idle_fg = mix(pal.muted, pal.text, hover_t.max(active_t * 0.85));
    let fg = mix(idle_fg, mix(pal.text, pal.accent, 0.75), active_t * (1.0 - hover_t * 0.6));
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + NAV_ICON_CENTER, rect.center().y),
        Vec2::splat(17.0),
    );
    paint_icon(painter, icon_rect, icon, fg, 1.12);
    painter.text(
        Pos2::new(rect.left() + NAV_LABEL_LEFT, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(13.5, theme::font_medium(13.5).family),
        fg,
    );
    if let Some(extra) = trailing {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            extra,
            FontId::new(11.0, FontFamily::Monospace),
            if active { pal.accent } else { pal.faint },
        );
    }
    resp
}

pub fn live_pill(ui: &mut Ui, pal: &Palette, live: bool, interval_ms: u64, pulse: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 28.0), Sense::hover());
    let r = CornerRadius::same(14);
    let painter = ui.painter();
    painter.rect_filled(rect, r, pal.elevated);
    painter.rect_stroke(rect, r, Stroke::new(1.0, pal.border), StrokeKind::Inside);
    let color = if live { pal.good } else { pal.warn };
    let dot = Pos2::new(rect.left() + 15.0, rect.center().y);
    if live {
        // Purely event-driven: a halo expands once per arriving sample and
        // fades out, so nothing animates while the app is idle.
        painter.circle_stroke(
            dot,
            4.0 + 6.5 * pulse,
            Stroke::new(1.4, Palette::soft(color, (1.0 - pulse) * 0.6)),
        );
    }
    painter.circle_filled(dot, 3.6, Palette::soft(color, 0.95));
    painter.text(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        if live { "Live" } else { "Starting" },
        theme::font_medium(12.0),
        pal.text,
    );
    if live {
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{}s", interval_ms / 1000),
            FontId::new(11.0, FontFamily::Monospace),
            pal.faint,
        );
    }
}

fn modal_frame(pal: &Palette) -> Frame {
    Frame::NONE
        .fill(pal.popup)
        .stroke(Stroke::new(1.0, pal.border_strong))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .shadow(Shadow {
            offset: [0, 16],
            blur: 44,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 165 } else { 56 }),
        })
}

fn dialog_title(ui: &mut Ui, icon: Icon, title: &str, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(10), Palette::soft(pal.accent, 0.14));
        paint_icon(
            ui.painter(),
            Rect::from_center_size(r.center(), Vec2::splat(17.0)),
            icon,
            pal.accent,
            1.15,
        );
        ui.label(
            RichText::new(title)
                .font(theme::font_semibold(16.0))
                .color(pal.text),
        );
    });
}

fn props_section(ui: &mut Ui, title: &str, pal: &Palette) {
    ui.add_space(2.0);
    ui.label(RichText::new(title).size(11.0).color(pal.accent));
    ui.add_space(2.0);
}

fn toast_card(ui: &mut Ui, t: &Toast, pal: &Palette) {
    let accent = if t.ok { pal.good } else { pal.danger };
    Frame::NONE
        .fill(pal.popup)
        .stroke(Stroke::new(1.0, Palette::soft(accent, 0.50)))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::same(12))
        .shadow(Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 140 } else { 40 }),
        })
        .show(ui, |ui| {
            ui.set_width(336.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 13.0, Palette::soft(accent, 0.18));
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(14.0)),
                    if t.ok { Icon::Check } else { Icon::Warning },
                    accent,
                    1.25,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(
                        Label::new(
                            RichText::new(&t.title)
                                .font(theme::font_semibold(13.0))
                                .color(pal.text),
                        )
                        .wrap(),
                    );
                    if !t.detail.is_empty() {
                        ui.add(
                            Label::new(RichText::new(&t.detail).size(12.0).color(pal.muted)).wrap(),
                        );
                    }
                });
            });
        });
}

pub fn format_start_time(key: ProcKey) -> String {
    let unix_ms = key.create_time_unix_ms();
    if unix_ms <= 0 {
        return "—".to_owned();
    }
    // Convert Unix seconds to a civil date/time without external crates.
    let secs = unix_ms / 1000;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// Howard Hinnant's days-from-civil inverse (UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
