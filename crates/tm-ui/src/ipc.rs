//! Commands sent from the UI to the platform worker and events coming back.

use tm_core::{
    AutostartInfo, PriorityClass, ProcKey, ServiceInfo, ServiceStartType, StartupEntry,
};

#[derive(Clone, Debug)]
pub enum AppCommand {
    /// Re-enumerate services via the Service Control Manager.
    RefreshServices,
    StartService { name: String },
    StopService { name: String },
    RestartService { name: String },
    SetServiceStartType { name: String, start_type: ServiceStartType },
    /// Re-read Run keys and Startup folders.
    RefreshStartup,
    SetStartupEnabled { entry: StartupEntry, enabled: bool },
    /// End one or more processes (a tree includes the root and its descendants).
    EndProcesses { root: ProcKey, name: String, keys: Vec<ProcKey> },
    SetPriority { key: ProcKey, name: String, class: PriorityClass },
    SetEfficiency { key: ProcKey, name: String, enabled: bool },
    QueryAffinity { key: ProcKey, name: String },
    SetAffinity { key: ProcKey, name: String, mask: usize },
    RevealPath { path: String },
    SetInterval(u64),
    RelaunchElevated,
    /// Re-read whether the app is registered to start at sign-in.
    QueryAutostart,
    /// Add or remove the per-user sign-in entry.
    SetAutostart { enabled: bool },
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    Services(Result<Vec<ServiceInfo>, String>),
    Startup(Result<Vec<StartupEntry>, String>),
    Toast {
        ok: bool,
        title: String,
        detail: String,
    },
    Affinity {
        key: ProcKey,
        name: String,
        result: Result<(usize, usize), String>,
    },
    Elevate(Result<(), String>),
    Autostart(Result<AutostartInfo, String>),
}
