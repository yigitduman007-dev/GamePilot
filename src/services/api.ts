// GamePilot API Service - Tauri IPC Commands
import { invoke } from '@tauri-apps/api/core';
import type {
  SystemInfo,
  CpuUsage,
  RamUsage,
  GpuUsage,
  SystemSnapshot,
  ProcessInfo,
  PowerPlan,
  GameDetectionResult,
  Game,
  GameDiscoveryCandidate,
  GameDiskSpace,
  DisplayConfirmationInfo,
  ChecklistItem,
  GameProfile,
  Settings,
  PerformanceSession,
  GameModeProfile,
  ApplicationRule,
  ProtectedProcess,
  GameModeSession,
  GameModeCloseTarget,
  SessionAction,
} from '../types';

class ApiService {
  // System Info
  async getSystemInfo(): Promise<SystemInfo> {
    return invoke('get_system_info');
  }

  // Telemetry
  async getCpuUsage(): Promise<CpuUsage> {
    return invoke('get_cpu_usage');
  }

  async getRamUsage(): Promise<RamUsage> {
    return invoke('get_ram_usage');
  }

  async getGpuUsage(): Promise<GpuUsage> {
    return invoke('get_gpu_usage');
  }

  async getSystemSnapshot(): Promise<SystemSnapshot> {
    return invoke('get_system_snapshot');
  }

  // Process Management
  async getProcessList(): Promise<ProcessInfo[]> {
    return invoke('get_process_list');
  }

  async getProcessDetails(pid: number): Promise<ProcessInfo> {
    return invoke('get_process_details', { pid });
  }

  async setProcessPriority(pid: number, exePath: string, startTime: number, priority: string): Promise<string> {
    return invoke('set_process_priority', { pid, exePath, startTime, priority });
  }

  async openTaskManager(): Promise<void> {
    return invoke('open_task_manager');
  }

  // Power Management
  async getPowerPlans(): Promise<PowerPlan[]> {
    return invoke('get_power_plans');
  }

  async getActivePowerPlan(): Promise<PowerPlan> {
    return invoke('get_active_power_plan');
  }

  async setPowerPlan(guid: string): Promise<string> {
    return invoke('set_power_plan', { guid });
  }

  // Game Detection
  async scanGames(): Promise<GameDetectionResult> {
    return invoke('scan_games');
  }

  async getRunningGames(): Promise<GameDetectionResult> {
    return invoke('get_running_games');
  }

  async discoverLibraryGames(): Promise<GameDiscoveryCandidate[]> {
    return invoke('discover_library_games');
  }

  async importLibraryGames(candidateIds: string[]): Promise<Game[]> {
    return invoke('import_library_games', { candidateIds });
  }

  async listLibraryGames(): Promise<Game[]> {
    return invoke('list_library_games');
  }

  async saveLibraryGame(input: { id?: string; name: string; executablePath?: string; overrideExecutable?: boolean; restoreLauncher?: boolean; launcher?: string; launchArgs?: string[]; workingDirectory?: string; isFavorite?: boolean; tags?: string[]; notes?: string }): Promise<Game> {
    return invoke('save_library_game', input);
  }

  async deleteLibraryGame(id: string): Promise<void> {
    return invoke('delete_library_game', { id });
  }

  async launchLibraryGame(id: string): Promise<void> {
    return invoke('launch_library_game', { id });
  }

  async getLibraryGameDiskSpace(id: string): Promise<GameDiskSpace> {
    return invoke('get_library_game_disk_space', { id });
  }

  async openLibraryGameFolder(id: string): Promise<void> {
    return invoke('open_library_game_folder', { id });
  }

  async getDisplayConfirmationInfo(): Promise<DisplayConfirmationInfo> {
    return invoke('get_display_confirmation_info');
  }

  async getChecklistItems(): Promise<ChecklistItem[]> {
    return invoke('get_checklist_items');
  }

  async saveChecklistItem(item: { id?: string; label: string; position: number }): Promise<ChecklistItem> {
    return invoke('save_checklist_item', item);
  }

  async setChecklistItemChecked(id: string, checked: boolean): Promise<void> {
    return invoke('set_checklist_item_checked', { id, checked });
  }

  async reorderChecklistItems(ids: string[]): Promise<void> {
    return invoke('reorder_checklist_items', { ids });
  }

  async deleteChecklistItem(id: string): Promise<void> {
    return invoke('delete_checklist_item', { id });
  }

  async openWindowsUpdate(): Promise<void> {
    return invoke('open_windows_update');
  }

  // Profiles
  async getGameProfiles(gameId?: string): Promise<GameProfile[]> {
    return invoke('get_game_profiles', { gameId });
  }

  async createGameProfile(profile: GameProfile): Promise<GameProfile> {
    return invoke('create_game_profile', { profile });
  }

  async updateGameProfile(profile: GameProfile): Promise<GameProfile> {
    return invoke('update_game_profile', { profile });
  }

  async deleteGameProfile(id: string): Promise<void> {
    return invoke('delete_game_profile', { id });
  }

  async applyGameProfile(profileId: string): Promise<string> {
    return invoke('apply_game_profile', { profileId });
  }

  // Settings
  async getSettings(): Promise<Settings> {
    return invoke('get_settings');
  }

  async updateSettings(settings: Settings): Promise<Settings> {
    return invoke('update_settings', { settings });
  }

  // Performance History (stubs)
  async getPerformanceHistory(limit?: number, offset?: number): Promise<PerformanceSession[]> {
    return invoke('get_performance_history', { limit, offset });
  }

  async startBenchmarkSession(name: string, gameId?: string, profileId?: string): Promise<PerformanceSession> {
    return invoke('start_benchmark_session', { name, gameId, profileId });
  }

  async endBenchmarkSession(sessionId: string): Promise<PerformanceSession> {
    return invoke('end_benchmark_session', { sessionId });
  }

  async deletePerformanceSession(sessionId: string): Promise<void> {
    return invoke('delete_performance_session', { sessionId });
  }

  // Pro Game Mode (stubs)
  async getGameModeProfiles(): Promise<GameModeProfile[]> {
    return invoke('get_game_mode_profiles');
  }

  async createGameModeProfile(profile: GameModeProfile): Promise<GameModeProfile> {
    return invoke('create_game_mode_profile', { profile });
  }

  async updateGameModeProfile(profile: GameModeProfile): Promise<GameModeProfile> {
    return invoke('update_game_mode_profile', { profile });
  }

  async deleteGameModeProfile(id: string): Promise<void> {
    return invoke('delete_game_mode_profile', { id });
  }

  async previewProGameModeCloseTargets(): Promise<GameModeCloseTarget[]> {
    return invoke('preview_pro_game_mode_close_targets');
  }

  async getProGameModeStartupStatus(): Promise<boolean> {
    return invoke('get_pro_game_mode_startup_status');
  }

  async setProGameModeEnabled(
    enabled: boolean,
    confirmedTargets: GameModeCloseTarget[] = [],
  ): Promise<GameModeSession | null> {
    return invoke('set_pro_game_mode_enabled', {
      enabled,
      confirmedTargets,
    });
  }

  async previewGameModeCloseTargets(profileId: string): Promise<GameModeCloseTarget[]> {
    return invoke('preview_game_mode_close_targets', { profileId });
  }

  async startGameModeSession(
    profileId: string,
    gameId: string | undefined,
    confirmedTargets: GameModeCloseTarget[],
  ): Promise<GameModeSession> {
    return invoke('start_game_mode_session', {
      profileId,
      gameId,
      confirmedTargets,
    });
  }

  async getActiveGameModeSession(): Promise<GameModeSession | null> {
    return invoke('get_active_game_mode_session');
  }

  async getGameModeSessionActions(sessionId: string): Promise<SessionAction[]> {
    return invoke('get_game_mode_session_actions', { sessionId });
  }

  async syncGameMode(): Promise<void> {
    return invoke('sync_game_mode');
  }

  async endGameModeSession(sessionId: string): Promise<GameModeSession> {
    return invoke('end_game_mode_session', { sessionId });
  }

  async getGameModeRules(profileId: string): Promise<ApplicationRule[]> {
    return invoke('get_game_mode_rules', { profileId });
  }

  async createGameModeRule(rule: ApplicationRule): Promise<ApplicationRule> {
    return invoke('create_game_mode_rule', { rule });
  }

  async updateGameModeRule(rule: ApplicationRule): Promise<ApplicationRule> {
    return invoke('update_game_mode_rule', { rule });
  }

  async deleteGameModeRule(id: string): Promise<void> {
    return invoke('delete_game_mode_rule', { id });
  }

  async getProtectedProcesses(): Promise<ProtectedProcess[]> {
    return invoke('get_protected_processes');
  }

  async addProtectedProcess(process: ProtectedProcess): Promise<ProtectedProcess> {
    return invoke('add_protected_process', { process });
  }

  async removeProtectedProcess(id: string): Promise<void> {
    return invoke('remove_protected_process', { id });
  }
}

export const api = new ApiService();