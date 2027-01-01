//! Rust Task Manager — native Windows task manager and performance monitor.
//!
//! This crate wires the UI (`tm-ui`) to the platform collectors (`tm-platform`):
//! a collector thread samples the system into immutable snapshots, a worker
//! thread executes user actions, and the egui/eframe window renders snapshots.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use tm_core::SystemSnapshot;
use tm_platform::{SystemSampler, actions, autostart, services, startup};
use tm_ui::{AppCommand, AppEvent, Loadable, Page, PerfTab, ProcView, TaskManagerApp};

const APP_NAME: &str = "Rust Task Manager";

/// Developer / automation options: open the window on a given page or
/// performance tab (handy for screenshots and smoke tests).
#[derive(Default)]
struct Options {
    page: Option<Page>,
    tab: Option<PerfTab>,
    /// Pre-select a process or service whose name contains this text.
    select: Option<String>,
    /// Open the Processes page in tree view.
    tree: bool,
    /// Open a dialog for the selected process: properties, affinity, end, endtree.
    dialog: Option<String>,
    /// Keep scrollable pages (Settings) pinned to the bottom.
    scroll_bottom: bool,
}

fn parse_options(args: &[String]) -> Options {
    let mut opts = Options::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--select" => {
                opts.select = args.get(i + 1).cloned();
                i += 2;
            }
            "--tree" => {
                opts.tree = true;
                i += 1;
            }
            "--scroll-bottom" => {
                opts.scroll_bottom = true;
                i += 1;
            }
            "--dialog" => {
                opts.dialog = args.get(i + 1).cloned();
                i += 2;
            }
            "--page" => {
                opts.page = args.get(i + 1).and_then(|v| match v.as_str() {
                    "overview" => Some(Page::Overview),
                    "processes" => Some(Page::Processes),
                    "performance" => Some(Page::Performance),
                    "services" => Some(Page::Services),
                    "startup" => Some(Page::Startup),
                    "users" => Some(Page::Users),
                    "settings" => Some(Page::Settings),
                    _ => None,
                });
                i += 2;
            }
            "--tab" => {
                opts.tab = args.get(i + 1).and_then(|v| match v.as_str() {
                    "cpu" => Some(PerfTab::Cpu),
                    "memory" => Some(PerfTab::Memory),
                    "gpu" => Some(PerfTab::Gpu),
                    "disk" => Some(PerfTab::Disk),
                    "network" => Some(PerfTab::Network),
                    _ => None,
                });
                i += 2;
            }
            _ => i += 1,
        }
    }
    opts
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        println!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"));
        println!("A native Windows task manager and performance monitor.");
        println!();
        println!("Usage: rust-task-manager [--elevated] [options]");
        println!("  --elevated       Internal: marks a copy started through UAC.");
        println!("  --page <name>    Open on overview, processes, performance, services,");
        println!("                   startup, users or settings.");
        println!("  --tab <name>     Performance tab: cpu, memory, gpu, disk or network.");
        println!("  --select <text>  Pre-select the first process or service matching <text>.");
        println!("  --tree           Open the Processes page in tree view.");
        println!("  --dialog <name>  Open a process dialog: properties, affinity, end or endtree.");
        println!("  --scroll-bottom  Keep scrollable pages (Settings) scrolled to the bottom.");
        return;
    }

    let opts = parse_options(&args);
    if let Err(err) = run(opts) {
        tm_platform::win::show_error_dialog(
            &format!("{APP_NAME} could not start"),
            &format!("{err}\n\nIf the problem persists, check that your graphics driver supports Direct3D 12 / Vulkan (wgpu)."),
        );
    }
}

fn run(opts: Options) -> Result<(), String> {
    // ---- Channels and shared state ----------------------------------------
    let (cmd_tx, cmd_rx) = mpsc::channel::<AppCommand>();
    let (event_tx, event_rx) = mpsc::channel::<AppEvent>();
    let (snap_tx, snap_rx) = mpsc::sync_channel::<SystemSnapshot>(2);
    let interval = Arc::new(AtomicU64::new(1000));
    // The UI is purely event-driven: background threads wake it through this
    // handle whenever a snapshot or action result is ready, so an idle window
    // does not repaint at all.
    let repaint: RepaintHandle = Arc::new(Mutex::new(None));

    // The sampler is built inside the collector thread: some collectors own
    // COM objects (DXGI, PDH) that are neither `Send` nor safe to move between
    // threads.
    spawn_collector(snap_tx, Arc::clone(&interval), Arc::clone(&repaint))?;
    spawn_worker(cmd_rx, event_tx, interval, Arc::clone(&repaint))?;

    // ---- Window ------------------------------------------------------------
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id("RustTaskManager")
            .with_inner_size([1380.0, 880.0])
            // 48dp navigation rows plus the licensing footer and status bar
            // need a little more vertical room than before.
            .with_min_inner_size([1020.0, 720.0])
            .with_icon(Arc::new(app_icon())),
        centered: true,
        persist_window: false,
        // Noto Sans (bundled) covers Latin/Greek/Cyrillic; egui's own fonts
        // supply emoji. No need to enumerate system fonts at startup.
        system_font_fallback: false,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            if let Ok(mut slot) = repaint.lock() {
                *slot = Some(cc.egui_ctx.clone());
            }
            let mut app = TaskManagerApp::new(cc, cmd_tx, snap_rx, event_rx);
            if let Some(page) = opts.page {
                app.page = page;
            }
            if let Some(tab) = opts.tab {
                app.perf_tab = tab;
            }
            app.scroll_bottom = opts.scroll_bottom;
            let pending = Pending {
                select: opts.select,
                tree: opts.tree,
                dialog: opts.dialog,
                done: false,
            };
            Ok(Box::new(RootApp { inner: app, pending }))
        }),
    )
    .map_err(|e| format!("eframe failed: {e}"))
}

/// Wraps the task manager window and applies one-shot startup options (page
/// selection, process/service selection, dialogs) as soon as the data they
/// depend on has arrived. With no options set this is a transparent wrapper.
struct RootApp {
    inner: TaskManagerApp,
    pending: Pending,
}

struct Pending {
    select: Option<String>,
    tree: bool,
    dialog: Option<String>,
    done: bool,
}

impl RootApp {
    fn apply_pending(&mut self) {
        if self.pending.done {
            return;
        }
        // Service selection needs the asynchronously loaded service list.
        if matches!(self.inner.page, Page::Services) && !self.pending.tree && self.pending.dialog.is_none() {
            let Loadable::Ready(list) = &self.inner.services else {
                return;
            };
            if let Some(needle) = &self.pending.select {
                let needle = needle.to_ascii_lowercase();
                let found = list
                    .iter()
                    .find(|s| {
                        s.display_name.to_ascii_lowercase().contains(&needle)
                            || s.name.to_ascii_lowercase().contains(&needle)
                    })
                    .map(|s| s.name.clone());
                if let Some(name) = found {
                    self.inner.selected_service = Some(name);
                }
            }
            self.pending.done = true;
            return;
        }

        let Some(snap) = self.inner.snapshot.as_ref() else {
            return;
        };
        let want_children = self.pending.tree
            || matches!(self.pending.dialog.as_deref(), Some("endtree"));
        let tree = tm_core::build_process_tree(&snap.processes);
        let picked: Option<(tm_core::ProcKey, String)> = if let Some(needle) = &self.pending.select {
            let needle = needle.to_ascii_lowercase();
            snap.processes
                .iter()
                .filter(|p| {
                    !p.is_critical
                        && (p.name.to_ascii_lowercase().contains(&needle)
                            || p.display_name().to_ascii_lowercase().contains(&needle))
                })
                .max_by_key(|p| {
                    (
                        want_children && tree.has_children(&p.key),
                        p.memory_bytes,
                    )
                })
                .map(|p| (p.key, p.display_name().to_owned()))
        } else {
            None
        };
        self.pending.done = true;

        if self.pending.tree {
            self.inner.proc_view = ProcView::Tree;
        }
        if let Some((key, name)) = picked {
            self.inner.selected_proc = Some(key);
            match self.pending.dialog.as_deref() {
                Some("properties") => self.inner.properties_dialog = Some(key),
                Some("affinity") => self.inner.send(AppCommand::QueryAffinity { key, name }),
                Some("end") | Some("endtree") => {
                    let is_tree = self.pending.dialog.as_deref() == Some("endtree");
                    if let Some(snap) = self.inner.snapshot.take() {
                        tm_ui::pages::processes::request_end(&mut self.inner, &snap, key, is_tree);
                        self.inner.snapshot = Some(snap);
                    }
                }
                _ => {}
            }
        }
    }
}

impl eframe::App for RootApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.apply_pending();
        self.inner.ui(ui, frame);
    }
}

type RepaintHandle = Arc<Mutex<Option<egui::Context>>>;

/// Ask the UI thread to redraw as soon as it can. Cheap and safe to call from
/// any thread; becomes a no-op before the window exists.
fn wake(repaint: &RepaintHandle) {
    if let Ok(slot) = repaint.lock() {
        if let Some(ctx) = slot.as_ref() {
            ctx.request_repaint();
        }
    }
}

fn spawn_collector(
    snap_tx: SyncSender<SystemSnapshot>,
    interval: Arc<AtomicU64>,
    repaint: RepaintHandle,
) -> Result<(), String> {
    thread::Builder::new()
        .name("tm-collector".to_owned())
        .spawn(move || {
            // The first sample only primes rate-based counters (CPU, disk,
            // network, GPU); its values are discarded. The next tick produces
            // the first snapshot with real rates.
            let mut sampler = SystemSampler::new();
            let _prime = sampler.sample();
            let mut last = Instant::now();
            loop {
                // Sleep until the next tick, waking periodically so that an
                // interval change from the UI takes effect promptly.
                loop {
                    let ms = interval.load(Ordering::Relaxed).clamp(250, 10_000);
                    let target = Duration::from_millis(ms);
                    let elapsed = last.elapsed();
                    if elapsed >= target {
                        break;
                    }
                    thread::sleep((target - elapsed).min(Duration::from_millis(50)));
                }
                last = Instant::now();
                let snap = sampler.sample();
                if snap_tx.send(snap).is_err() {
                    // UI closed: exit the thread.
                    break;
                }
                wake(&repaint);
            }
        })
        .map(|_| ())
        .map_err(|e| format!("Could not start the collector thread: {e}"))
}

fn spawn_worker(
    cmd_rx: Receiver<AppCommand>,
    event_tx: Sender<AppEvent>,
    interval: Arc<AtomicU64>,
    repaint: RepaintHandle,
) -> Result<(), String> {
    thread::Builder::new()
        .name("tm-worker".to_owned())
        .spawn(move || worker_loop(cmd_rx, event_tx, interval, repaint))
        .map(|_| ())
        .map_err(|e| format!("Could not start the action worker thread: {e}"))
}

fn send_event(tx: &Sender<AppEvent>, ev: AppEvent) -> bool {
    tx.send(ev).is_ok()
}

fn toast(tx: &Sender<AppEvent>, ok: bool, title: impl Into<String>, detail: impl Into<String>) -> bool {
    send_event(
        tx,
        AppEvent::Toast {
            ok,
            title: title.into(),
            detail: detail.into(),
        },
    )
}

fn toast_result(tx: &Sender<AppEvent>, result: Result<(), String>, ok_title: &str, ok_detail: &str, err_title: &str) -> bool {
    match result {
        Ok(()) => toast(tx, true, ok_title, ok_detail),
        Err(err) => toast(tx, false, err_title, err),
    }
}

fn refresh_services(tx: &Sender<AppEvent>) -> bool {
    send_event(tx, AppEvent::Services(services::list_services()))
}

fn refresh_startup(tx: &Sender<AppEvent>) -> bool {
    send_event(tx, AppEvent::Startup(Ok(startup::list_startup())))
}

fn worker_loop(
    cmd_rx: Receiver<AppCommand>,
    event_tx: Sender<AppEvent>,
    interval: Arc<AtomicU64>,
    repaint: RepaintHandle,
) {
    while let Ok(cmd) = cmd_rx.recv() {
        let alive = match cmd {
            AppCommand::SetInterval(ms) => {
                // Read by the collector thread on its next wake-up.
                interval.store(ms.clamp(250, 10_000), Ordering::Relaxed);
                true
            }
            AppCommand::RefreshServices => refresh_services(&event_tx),
            AppCommand::StartService { name } => {
                let result = services::start_service(&name);
                let ok = toast_result(
                    &event_tx,
                    result,
                    &format!("Started {name}"),
                    "The service is running.",
                    &format!("Could not start {name}"),
                );
                ok && refresh_services(&event_tx)
            }
            AppCommand::StopService { name } => {
                let result = services::stop_service(&name);
                let ok = toast_result(
                    &event_tx,
                    result,
                    &format!("Stopped {name}"),
                    "The service has stopped.",
                    &format!("Could not stop {name}"),
                );
                ok && refresh_services(&event_tx)
            }
            AppCommand::RestartService { name } => {
                let result = services::restart_service(&name);
                let ok = toast_result(
                    &event_tx,
                    result,
                    &format!("Restarted {name}"),
                    "The service was stopped and started again.",
                    &format!("Could not restart {name}"),
                );
                ok && refresh_services(&event_tx)
            }
            AppCommand::SetServiceStartType { name, start_type } => {
                let result = services::set_service_start_type(&name, start_type);
                let ok = toast_result(
                    &event_tx,
                    result,
                    &format!("Updated {name}"),
                    &format!("Startup type is now {}.", start_type.as_str()),
                    &format!("Could not change startup type for {name}"),
                );
                ok && refresh_services(&event_tx)
            }
            AppCommand::RefreshStartup => refresh_startup(&event_tx),
            AppCommand::QueryAutostart => {
                send_event(&event_tx, AppEvent::Autostart(Ok(autostart::query())))
            }
            AppCommand::SetAutostart { enabled } => {
                let result = autostart::set_enabled(enabled);
                send_event(&event_tx, AppEvent::Autostart(result))
            }
            AppCommand::SetStartupEnabled { entry, enabled } => {
                let display = entry.name.clone();
                let result = startup::set_startup_enabled(&entry, enabled);
                let ok = toast_result(
                    &event_tx,
                    result,
                    if enabled { "Enabled startup item" } else { "Disabled startup item" },
                    &display,
                    if enabled {
                        "Could not enable startup item"
                    } else {
                        "Could not disable startup item"
                    },
                );
                ok && refresh_startup(&event_tx)
            }
            AppCommand::EndProcesses { root, name, keys } => {
                let mut ended = 0usize;
                let mut errors: Vec<String> = Vec::new();
                for key in &keys {
                    match actions::end_process(*key, &name, false) {
                        Ok(()) => ended += 1,
                        Err(e) => {
                            if errors.len() < 2 {
                                errors.push(e);
                            }
                        }
                    }
                }
                let alive = if ended == keys.len() {
                    toast(
                        &event_tx,
                        true,
                        format!("Ended {name}"),
                        if keys.len() > 1 {
                            format!("{ended} processes were terminated.")
                        } else {
                            format!("Process {} (PID {}) was terminated.", name, root.pid)
                        },
                    )
                } else {
                    // The process may have exited on its own; the next
                    // snapshot will reflect that, so surface the error once.
                    let detail = if ended > 0 {
                        format!(
                            "{ended} of {} processes were terminated. {}",
                            keys.len(),
                            errors.join(" ")
                        )
                    } else if errors.is_empty() {
                        "The process could not be terminated.".to_owned()
                    } else {
                        errors.join(" ")
                    };
                    toast(&event_tx, false, format!("Could not end {name}"), detail)
                };
                alive
            }
            AppCommand::SetPriority { key, name, class } => {
                let result = actions::set_priority(key, class);
                toast_result(
                    &event_tx,
                    result,
                    &format!("Priority changed for {name}"),
                    &format!("New priority class: {}.", class.as_str()),
                    &format!("Could not change priority for {name}"),
                )
            }
            AppCommand::SetEfficiency { key, name, enabled } => {
                let result = actions::set_efficiency_mode(key, enabled);
                toast_result(
                    &event_tx,
                    result,
                    if enabled { "Efficiency mode enabled" } else { "Efficiency mode disabled" },
                    &name,
                    if enabled {
                        "Could not enable efficiency mode"
                    } else {
                        "Could not disable efficiency mode"
                    },
                )
            }
            AppCommand::QueryAffinity { key, name } => {
                let result = actions::query_affinity(key);
                send_event(&event_tx, AppEvent::Affinity { key, name, result })
            }
            AppCommand::SetAffinity { key, name, mask } => {
                let result = actions::set_affinity(key, mask);
                let detail = format!("Allowed processors: {}.", describe_mask(mask));
                toast_result(
                    &event_tx,
                    result,
                    &format!("CPU affinity updated for {name}"),
                    &detail,
                    &format!("Could not set CPU affinity for {name}"),
                )
            }
            AppCommand::RevealPath { path } => match actions::reveal_in_explorer(&path) {
                Ok(()) => true,
                Err(err) => toast(&event_tx, false, "Could not open File Explorer", err),
            },
            AppCommand::RelaunchElevated => match actions::relaunch_elevated() {
                Ok(()) => {
                    // The elevated copy is starting; the UI closes itself when
                    // it receives this event. Stop processing commands.
                    let _ = send_event(&event_tx, AppEvent::Elevate(Ok(())));
                    break;
                }
                Err(err) => send_event(&event_tx, AppEvent::Elevate(Err(err))),
            },
        };
        if !alive {
            break;
        }
        // Events queued by this command are waiting in the channel.
        wake(&repaint);
    }
}

fn describe_mask(mask: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut start: Option<usize> = None;
    for cpu in 0..usize::BITS as usize {
        let on = mask & (1usize << cpu) != 0;
        match (on, start) {
            (true, None) => start = Some(cpu),
            (false, Some(s)) => {
                parts.push(if cpu - 1 == s {
                    format!("CPU {s}")
                } else {
                    format!("CPU {s}-{}", cpu - 1)
                });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        let last = usize::BITS as usize - 1;
        parts.push(if last == s {
            format!("CPU {s}")
        } else {
            format!("CPU {s}-{last}")
        });
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join(", ")
    }
}

/// Paint the application icon (64x64 RGBA) at startup: a rounded dark tile
/// with a 270° accent gauge arc, matching the logo in the sidebar.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let subs = [(0.25f32, 0.25f32), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    let arc = [0x4Cu8, 0xC2, 0xFF];
    let bg_top = [0x16u8, 0x22, 0x2F];
    let bg_bottom = [0x0Bu8, 0x13, 0x1C];
    let dot = [0xEAu8, 0xF4, 0xFF];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0.0f32; 4];
            let mut covered = 0.0f32;
            for (sx, sy) in subs {
                let px = x as f32 + sx;
                let py = y as f32 + sy;
                // Rounded rectangle SDF: half extents 30, corner radius 14.
                let qx = (px - 32.0).abs() - 16.0;
                let qy = (py - 32.0).abs() - 16.0;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
                let sdf = outside + qx.max(qy).min(0.0) - 14.0;
                if sdf > 0.0 {
                    continue;
                }
                covered += 1.0;
                let t = ((py - 4.0) / 56.0).clamp(0.0, 1.0);
                let mut c = [0.0f32; 3];
                for i in 0..3 {
                    c[i] = bg_top[i] as f32 + (bg_bottom[i] as f32 - bg_top[i] as f32) * t;
                }
                let dx = px - 32.0;
                let dy = py - 33.5;
                let r = (dx * dx + dy * dy).sqrt();
                let ang = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                let delta = (ang - 135.0).rem_euclid(360.0);
                let on_arc = delta <= 270.0 && (r - 15.5).abs() <= 2.4;
                let on_dot = r <= 3.3;
                if on_arc {
                    c = [arc[0] as f32, arc[1] as f32, arc[2] as f32];
                } else if on_dot {
                    c = [dot[0] as f32, dot[1] as f32, dot[2] as f32];
                }
                for i in 0..3 {
                    sum[i] += c[i];
                }
                sum[3] += 1.0;
            }
            let alpha = covered / subs.len() as f32;
            let idx = ((y * SIZE + x) * 4) as usize;
            if sum[3] > 0.0 {
                for i in 0..3 {
                    rgba[idx + i] = (sum[i] / sum[3]).round().clamp(0.0, 255.0) as u8;
                }
            }
            rgba[idx + 3] = (alpha * 255.0).round() as u8;
        }
    }
    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}
