// GamePilot TypeScript types matching Rust backend models

export interface SystemInfo {
  cpu_name: string;
  cpu_cores: number;
  cpu_threads: number;
  total_memory: number;
  gpu_name?: string;
  gpu_vram?: number;
  os_version: string;
  os_build: string;
}

export interface CpuUsage {
  usage: number;
  cores: number[];
  frequency: number;
  usage_source: string;
  usage_status: string;
  usage_updated_at: number;
  temperature?: number | null;
  temperature_sensor?: string | null;
  temperature_status: string;
  temperature_sampled_at?: number | null;
}

export interface RamUsage {
  total: number;
  used: number;
  available: number;
  usage_percent: number;
  source: string;
  status: string;
  updated_at: number;
}

export interface GpuUsage {
  usage?: number;
  usage_source: string;
  usage_status: string;
  usage_updated_at: number;
  temperature?: number;
  temperature_status: string;
  vram_total?: number;
  vram_used?: number;
  vram_available?: number;
  vram_usage_status: string;
  frequency?: number;
}

export interface SystemSnapshot {
  id?: number;
  timestamp: number;
  cpu_usage: number;
  cpu_temp?: number;
  cpu_freq?: number;
  ram_total: number;
  ram_used: number;
  ram_available: number;
  gpu_usage?: number;
  gpu_temp?: number;
  gpu_vram_total?: number;
  gpu_vram_used?: number;
  gpu_vram_available?: number;
  disk_read_bytes: number;
  disk_write_bytes: number;
  net_recv_bytes: number;
  net_sent_bytes: number;
}

export interface ProcessInfo {
  pid: number;
  name: string;
  exe_path?: string;
  start_time: number;
  cpu_usage: number;
  ram_usage: number;
  vram_usage?: number;
  thread_count?: number | null;
  handle_count?: number | null;
  priority_class?: string;
  is_game: boolean;
}

export interface PowerPlan {
  guid: string;
  name: string;
  description: string;
  is_active: boolean;
  is_default: boolean;
}

export interface DetectedGame {
  id: string;
  name: string;
  executable_name: string;
  executable_path: string;
  pid: number;
  cpu_usage: number;
  ram_usage: number;
  is_running: boolean;
}

export interface GameDetectionResult {
  games: DetectedGame[];
}

export interface Game {
  id: string;
  name: string;
  executable_name: string;
  executable_path?: string;
  install_path?: string;
  launcher?: string;
  detection_method?: string;
  launch_target_kind: 'exe' | 'steam_appid' | 'manual_exe';
  launcher_game_id?: string;
  launch_args: string[];
  working_directory?: string;
  is_favorite: boolean;
  tags: string[];
  notes?: string;
  last_detected_at?: number;
  created_at: number;
}

export interface GameDiscoveryCandidate {
  id: string;
  launcher: string;
  launcher_game_id: string;
  name: string;
  install_path: string;
  executable_path?: string;
  launch_target_kind: 'exe' | 'steam_appid' | 'manual_exe';
}

export interface GameDiskSpace {
  volume: string;
  available_bytes: number;
  total_bytes: number;
  install_size_bytes: number;
}

export interface DisplayConfirmationInfo {
  width: number;
  height: number;
  refresh_rate_hz: number;
  hdr_enabled: boolean | null;
}

export interface ChecklistItem {
  id: string;
  label: string;
  position: number;
  is_checked: boolean;
}

export interface GameProfile {
  id: string;
  game_id: string;
  name: string;
  description?: string;
  cpu_priority: string;
  power_plan_guid?: string;
  gpu_settings?: string;
  memory_settings?: string;
  network_settings?: string;
  custom_args?: string;
  env_vars?: string;
  is_active: boolean;
  created_at: number;
  updated_at: number;
}

export interface Settings {
  general: GeneralSettings;
  telemetry: TelemetrySettings;
  game_mode: GameModeSettings;
  ui: UiSettings;
}

export interface GeneralSettings {
  start_minimized: boolean;
  start_with_windows: boolean;
  check_updates: boolean;
  language: string;
}

export interface TelemetrySettings {
  interval_ms: number;
  history_retention_days: number;
  enable_gpu_monitoring: boolean;
  enable_network_monitoring: boolean;
}

export interface GameModeSettings {
  enable_notifications: boolean;
  auto_activate_on_game_launch: boolean;
  restore_on_game_exit: boolean;
}

export interface UiSettings {
  theme: string;
  compact_mode: boolean;
  show_temperatures: boolean;
  graph_refresh_rate: number;
}

export interface PerformanceSession {
  id: string;
  name: string;
  description?: string;
  game_id?: string;
  profile_id?: string;
  started_at: number;
  ended_at?: number;
  duration_seconds?: number;
  baseline_snapshot_id?: number;
  final_snapshot_id?: number;
  metrics_before?: string;
  metrics_after?: string;
  notes?: string;
  created_at: number;
}

export interface GameModeProfile {
  id: string;
  name: string;
  description?: string;
  is_default: boolean;
  action_on_start: string;
  action_on_end: string;
  auto_activate: boolean;
  created_at: number;
  updated_at: number;
}

export interface ApplicationRule {
  id: string;
  profile_id: string;
  process_name: string;
  exe_path?: string;
  rule_type: string;
  match_type: string;
  priority: number;
  created_at: number;
}

export interface ProtectedProcess {
  id: string;
  process_name: string;
  exe_path?: string;
  reason?: string;
  is_system: boolean;
  created_at: number;
}

export interface GameModeCloseTarget {
  pid: number;
  process_name: string;
  exe_path: string;
  start_time: number;
  visible_window_count: number;
}

export interface GameModeSession {
  id: string;
  profile_id: string;
  game_id?: string;
  started_at: number;
  ended_at?: number;
  actions_taken?: string;
  processes_affected?: string;
  created_at: number;
}

export interface SessionAction {
  id?: number;
  session_id: string;
  action_type: string;
  target_process: string;
  target_pid?: number;
  previous_state?: string;
  new_state?: string;
  timestamp: number;
  success: boolean;
  error_message?: string;
}

export type PriorityClass = 'idle' | 'below normal' | 'normal' | 'above normal' | 'high';

export const PRIORITY_CLASSES: PriorityClass[] = ['idle', 'below normal', 'normal', 'above normal', 'high'];

export interface ApiError {
  message: string;
  code?: string;
}

export interface ToastMessage {
  id: string;
  type: 'success' | 'error' | 'warning' | 'info';
  title: string;
  message?: string;
  duration?: number;
}