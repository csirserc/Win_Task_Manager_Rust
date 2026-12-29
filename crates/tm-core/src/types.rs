use serde::{Deserialize, Serialize};

pub type Pid = u32;

/// Stable identity for a process. A PID alone is never enough on Windows
/// because PIDs are reused; the creation timestamp disambiguates them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProcKey {
    pub pid: Pid,
    /// Windows FILETIME (100 ns ticks since 1601-01-01 UTC).
    pub create_time_100ns: u64,
}

impl ProcKey {
    pub fn new(pid: Pid, create_time_100ns: u64) -> Self {
        Self {
            pid,
            create_time_100ns,
        }
    }

    /// Creation time as milliseconds since the Unix epoch.
    pub fn create_time_unix_ms(&self) -> i64 {
        filetime_to_unix_ms(self.create_time_100ns)
    }
}

/// Convert a Windows FILETIME value to Unix milliseconds.
pub fn filetime_to_unix_ms(filetime_100ns: u64) -> i64 {
    const EPOCH_DIFFERENCE_MS: i64 = 11_644_473_600_000;
    (filetime_100ns / 10_000) as i64 - EPOCH_DIFFERENCE_MS
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuStats {
    /// Total CPU utilisation across all logical processors, 0..=100.
    pub total_pct: f32,
    /// Time spent executing user-mode code, 0..=100.
    pub user_pct: f32,
    /// Time spent executing kernel-mode code (excluding idle), 0..=100.
    pub kernel_pct: f32,
    /// Utilisation of each logical processor, 0..=100.
    pub per_core_pct: Vec<f32>,
    pub current_mhz: u32,
    pub max_mhz: u32,
    pub logical_cores: usize,
    pub physical_cores: Option<u32>,
    pub base_mhz: Option<u32>,
    pub process_count: u32,
    pub thread_count: u32,
    pub handle_count: u32,
    pub uptime_secs: u64,
    /// Whether the CPU counters have produced at least one valid delta.
    pub valid: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryStats {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub committed_bytes: u64,
    pub commit_limit_bytes: u64,
    /// System cache as reported by `GetPerformanceInfo`.
    pub cached_bytes: u64,
    pub paged_pool_bytes: u64,
    pub nonpaged_pool_bytes: u64,
    pub page_size: u64,
    /// Physical memory in use, 0..=100.
    pub percent: f32,
    pub valid: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuAdapter {
    pub name: String,
    /// Combined 64-bit LUID (high << 32 | low).
    pub luid: u64,
    pub utilization_pct: f32,
    pub dedicated_used: u64,
    pub dedicated_total: u64,
    pub shared_used: u64,
    pub shared_total: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuEngine {
    pub adapter_luid: u64,
    pub engine_type: String,
    pub utilization_pct: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuStats {
    /// False when Windows does not expose GPU performance counters on this machine.
    pub available: bool,
    pub adapters: Vec<GpuAdapter>,
    /// Sum of engine utilisation, capped at 100.
    pub utilization_pct: f32,
    pub dedicated_used: u64,
    pub dedicated_total: u64,
    pub shared_used: u64,
    pub shared_total: u64,
    pub engines: Vec<GpuEngine>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VolumeInfo {
    /// e.g. `C:\`
    pub mount_point: String,
    pub label: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DiskDeviceInfo {
    /// PhysicalDisk performance counter instance, e.g. `0 C: D:`.
    pub name: String,
    pub active_pct: f32,
    pub read_bps: f64,
    pub write_bps: f64,
    pub queue_length: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DiskStats {
    pub volumes: Vec<VolumeInfo>,
    pub devices: Vec<DiskDeviceInfo>,
    pub active_pct: f32,
    pub read_bps: f64,
    pub write_bps: f64,
    /// False when physical disk performance counters are unavailable.
    pub counters_available: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetworkAdapter {
    pub name: String,
    pub description: String,
    pub up_bps: f64,
    pub down_bps: f64,
    pub total_sent_bytes: u64,
    pub total_received_bytes: u64,
    pub link_speed_bps: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetworkStats {
    pub adapters: Vec<NetworkAdapter>,
    pub up_bps: f64,
    pub down_bps: f64,
    pub valid: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriorityClass {
    Idle,
    BelowNormal,
    #[default]
    Normal,
    AboveNormal,
    High,
    Realtime,
    Unknown,
}

impl PriorityClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "Low",
            Self::BelowNormal => "Below normal",
            Self::Normal => "Normal",
            Self::AboveNormal => "Above normal",
            Self::High => "High",
            Self::Realtime => "Realtime",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegrityLevel {
    Low,
    #[default]
    Medium,
    High,
    System,
    Unknown,
}

impl IntegrityLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::System => "System",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessStatus {
    #[default]
    Running,
    Suspended,
}

impl ProcessStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Suspended => "Suspended",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub key: ProcKey,
    pub pid: Pid,
    pub parent_pid: Option<Pid>,
    pub name: String,
    pub path: Option<String>,
    pub command_line: Option<String>,
    pub user: Option<String>,
    pub session_id: u32,
    /// Normalised across all logical processors (0..=100), matching Task Manager.
    pub cpu_pct: f32,
    /// Private working set, the value shown as "Memory" in Task Manager.
    pub memory_bytes: u64,
    pub working_set_bytes: u64,
    /// Private committed bytes.
    pub private_bytes: u64,
    pub commit_bytes: u64,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub other_io_bps: f64,
    /// `None` means per-process network accounting was not collected.
    pub network_bps: Option<f64>,
    /// `None` means GPU counters are unavailable on this system.
    pub gpu_pct: Option<f32>,
    pub gpu_memory_bytes: u64,
    pub handle_count: u32,
    pub thread_count: u32,
    pub base_priority: i32,
    pub priority_class: PriorityClass,
    pub integrity: IntegrityLevel,
    pub is_elevated: bool,
    pub status: ProcessStatus,
    /// Whether the process is marked critical by Windows.
    pub is_critical: bool,
}

impl ProcessInfo {
    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            "(unknown)"
        } else {
            &self.name
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemIdentity {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub cpu_brand: String,
    pub logical_cores: usize,
    pub physical_cores: Option<u32>,
    pub total_memory_bytes: u64,
    pub is_elevated: bool,
    pub is_admin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub seq: u64,
    pub sampled_at_unix_ms: u64,
    pub sample_duration_ms: f32,
    pub identity: SystemIdentity,
    pub cpu: CpuStats,
    pub memory: MemoryStats,
    pub gpu: GpuStats,
    pub disk: DiskStats,
    pub network: NetworkStats,
    pub processes: Vec<ProcessInfo>,
}

impl SystemSnapshot {
    pub fn find_process(&self, key: ProcKey) -> Option<&ProcessInfo> {
        self.processes.iter().find(|p| p.key == key)
    }

    pub fn process_count(&self) -> usize {
        self.processes.len()
    }
}

// ---------------------------------------------------------------------------
// Services, startup entries, and sessions (loaded on demand, not per tick)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceState {
    Running,
    Stopped,
    StartPending,
    StopPending,
    Paused,
    PausePending,
    ContinuePending,
    #[default]
    Unknown,
}

impl ServiceState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Stopped => "Stopped",
            Self::StartPending => "Starting",
            Self::StopPending => "Stopping",
            Self::Paused => "Paused",
            Self::PausePending => "Pausing",
            Self::ContinuePending => "Resuming",
            Self::Unknown => "Unknown",
        }
    }

    pub fn is_busy(self) -> bool {
        matches!(
            self,
            Self::StartPending | Self::StopPending | Self::PausePending | Self::ContinuePending
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceStartType {
    Boot,
    System,
    Automatic,
    AutomaticDelayed,
    Manual,
    Disabled,
    #[default]
    Unknown,
}

impl ServiceStartType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Boot => "Boot",
            Self::System => "System",
            Self::Automatic => "Automatic",
            Self::AutomaticDelayed => "Automatic (Delayed)",
            Self::Manual => "Manual",
            Self::Disabled => "Disabled",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub state: ServiceState,
    pub start_type: ServiceStartType,
    pub pid: Option<u32>,
    pub binary_path: String,
    pub can_stop: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupSource {
    #[default]
    RegistryRun,
    StartupFolder,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: StartupSource,
    pub scope: String,
    pub location: String,
    pub enabled: bool,
    /// Machine-wide entries need elevation to toggle.
    pub requires_admin: bool,
    /// Registry value name used for the StartupApproved state.
    pub approved_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UserSession {
    pub user: String,
    pub session_id: u32,
    pub process_count: usize,
    pub total_cpu_pct: f32,
    pub total_memory_bytes: u64,
    pub is_current: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemOverview {
    pub identity: SystemIdentity,
    pub uptime_secs: u64,
    pub process_count: usize,
    pub thread_count: u32,
    pub handle_count: u32,
}

/// State of this app's per-user sign-in entry (`HKCU\...\Run`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutostartInfo {
    /// True when the entry exists, points at this executable and has not been
    /// disabled from Windows' Startup Apps settings.
    pub enabled: bool,
    /// A Run value with our name exists (even if it is stale or disabled).
    pub registered: bool,
    /// False when the entry was turned off in Windows' Startup Apps settings.
    pub approved: bool,
    /// True when the registered command launches this executable.
    pub matches_current_exe: bool,
    /// The command currently stored in the registry, if any.
    pub registered_command: Option<String>,
    /// Full path of the running executable, which is what gets registered.
    pub exe_path: String,
}
