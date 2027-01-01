//! Egui user interface for Rust Task Manager: theme, icons, custom-painted
//! widgets and charts, pages, dialogs and toasts.

pub mod app;
pub mod charts;
pub mod icons;
pub mod ipc;
pub mod license;
pub mod pages;
pub mod settings;
pub mod theme;
pub mod widgets;

pub use app::{Loadable, Page, PerfTab, ProcView, TaskManagerApp};
pub use ipc::{AppCommand, AppEvent};
pub use settings::{Accent, Settings, ThemeMode};
