use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub executable_name: String,
    pub executable_path: Option<String>,
    pub install_path: Option<String>,
    pub launcher: Option<String>,
    pub detection_method: Option<String>,
    pub launch_target_kind: String,
    pub launcher_game_id: Option<String>,
    pub launch_args: Vec<String>,
    pub working_directory: Option<String>,
    pub is_favorite: bool,
    pub tags: Vec<String>,
    pub notes: Option<String>,
    pub last_detected_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDiscoveryCandidate {
    pub id: String,
    pub launcher: String,
    pub launcher_game_id: String,
    pub name: String,
    pub install_path: String,
    pub executable_path: Option<String>,
    pub launch_target_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDiskSpace {
    pub volume: String,
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub install_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayConfirmationInfo {
    pub width: u32,
    pub height: u32,
    pub refresh_rate_hz: u32,
    pub hdr_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: String,
    pub label: String,
    pub position: i64,
    pub is_checked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub description: Option<String>,
    pub cpu_priority: String,
    pub power_plan_guid: Option<String>,
    pub gpu_settings: Option<String>,
    pub memory_settings: Option<String>,
    pub network_settings: Option<String>,
    pub custom_args: Option<String>,
    pub env_vars: Option<String>,
    pub is_active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub id: Option<i64>,
    pub timestamp: i64,
    pub cpu_usage: f64,
    pub cpu_temp: Option<f64>,
    pub cpu_freq: Option<f64>,
    pub ram_total: i64,
    pub ram_used: i64,
    pub ram_available: i64,
    pub gpu_usage: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_vram_total: Option<i64>,
    pub gpu_vram_used: Option<i64>,
    pub gpu_vram_available: Option<i64>,
    pub disk_read_bytes: i64,
    pub disk_write_bytes: i64,
    pub net_recv_bytes: i64,
    pub net_sent_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessSnapshot {
    pub id: Option<i64>,
    pub timestamp: i64,
    pub pid: i32,
    pub name: String,
    pub exe_path: Option<String>,
    pub cpu_usage: f64,
    pub ram_usage: i64,
    pub vram_usage: Option<i64>,
    pub read_bytes: i64,
    pub write_bytes: i64,
    pub thread_count: i32,
    pub handle_count: i32,
    pub priority_class: Option<String>,
    pub is_game: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsBackup {
    pub id: Option<i64>,
    pub category: String,
    pub key: String,
    pub value: String,
    pub previous_value: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareDevice {
    pub id: String,
    pub device_type: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
    pub driver_version: Option<String>,
    pub device_id: Option<String>,
    pub pnp_device_id: Option<String>,
    pub capabilities: Option<String>,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceSession {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub game_id: Option<String>,
    pub profile_id: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_seconds: Option<i64>,
    pub baseline_snapshot_id: Option<i64>,
    pub final_snapshot_id: Option<i64>,
    pub metrics_before: Option<String>,
    pub metrics_after: Option<String>,
    pub notes: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameModeProfile {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_default: bool,
    pub action_on_start: String,
    pub action_on_end: String,
    pub auto_activate: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationRule {
    pub id: String,
    pub profile_id: String,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub rule_type: String,
    pub match_type: String,
    pub priority: i32,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtectedProcess {
    pub id: String,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub reason: Option<String>,
    pub is_system: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameModeCloseTarget {
    pub pid: i32,
    pub process_name: String,
    pub exe_path: String,
    pub start_time: u64,
    pub visible_window_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameModeSession {
    pub id: String,
    pub profile_id: String,
    pub game_id: Option<String>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub actions_taken: Option<String>,
    pub processes_affected: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAction {
    pub id: Option<i64>,
    pub session_id: String,
    pub action_type: String,
    pub target_process: String,
    pub target_pid: Option<i32>,
    pub previous_state: Option<String>,
    pub new_state: Option<String>,
    pub timestamp: i64,
    pub success: bool,
    pub error_message: Option<String>,
}

// Request/Response types for commands
#[derive(Debug, Serialize, Deserialize)]
pub struct SystemInfo {
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub cpu_threads: usize,
    pub total_memory: u64,
    pub gpu_name: Option<String>,
    pub gpu_vram: Option<u64>,
    pub os_version: String,
    pub os_build: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CpuUsage {
    pub usage: f64,
    pub cores: Vec<f64>,
    pub frequency: f64,
    pub usage_source: String,
    pub usage_status: String,
    pub usage_updated_at: i64,
    pub temperature: Option<f64>,
    pub temperature_sensor: Option<String>,
    pub temperature_status: String,
    pub temperature_sampled_at: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RamUsage {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub usage_percent: f64,
    pub source: String,
    pub status: String,
    pub updated_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GpuUsage {
    pub usage: Option<f64>,
    pub usage_source: String,
    pub usage_status: String,
    pub usage_updated_at: i64,
    pub temperature: Option<f64>,
    pub temperature_status: String,
    pub vram_total: Option<u64>,
    pub vram_used: Option<u64>,
    pub vram_available: Option<u64>,
    pub vram_usage_status: String,
    pub frequency: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: i32,
    pub name: String,
    pub exe_path: Option<String>,
    pub start_time: u64,
    pub cpu_usage: f64,
    pub ram_usage: u64,
    pub vram_usage: Option<u64>,
    pub thread_count: Option<u32>,
    pub handle_count: Option<u32>,
    pub priority_class: Option<String>,
    pub is_game: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub description: String,
    pub is_active: bool,
    pub is_default: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameDetectionResult {
    pub games: Vec<DetectedGame>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DetectedGame {
    pub id: String,
    pub name: String,
    pub executable_name: String,
    pub executable_path: String,
    pub pid: i32,
    pub cpu_usage: f64,
    pub ram_usage: u64,
    pub is_running: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Settings {
    pub general: GeneralSettings,
    pub telemetry: TelemetrySettings,
    pub game_mode: GameModeSettings,
    pub ui: UiSettings,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub start_minimized: bool,
    pub start_with_windows: bool,
    pub check_updates: bool,
    pub language: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TelemetrySettings {
    pub interval_ms: u32,
    pub history_retention_days: u32,
    pub enable_gpu_monitoring: bool,
    pub enable_network_monitoring: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GameModeSettings {
    pub enable_notifications: bool,
    pub auto_activate_on_game_launch: bool,
    pub restore_on_game_exit: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UiSettings {
    pub theme: String,
    pub compact_mode: bool,
    pub show_temperatures: bool,
    pub graph_refresh_rate: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: GeneralSettings {
                start_minimized: false,
                start_with_windows: false,
                check_updates: true,
                language: "en".to_string(),
            },
            telemetry: TelemetrySettings {
                interval_ms: 1000,
                history_retention_days: 30,
                enable_gpu_monitoring: true,
                enable_network_monitoring: false,
            },
            game_mode: GameModeSettings {
                enable_notifications: true,
                auto_activate_on_game_launch: true,
                restore_on_game_exit: true,
            },
            ui: UiSettings {
                theme: "dark".to_string(),
                compact_mode: false,
                show_temperatures: true,
                graph_refresh_rate: 1000,
            },
        }
    }
}
