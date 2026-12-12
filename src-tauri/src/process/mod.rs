use crate::error::{GamePilotError, Result};
use crate::storage::models::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, RefreshKind, System};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM, WPARAM};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetPriorityClass, GetProcessTimes, OpenProcess,
    QueryFullProcessImageNameW, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS,
    BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    REALTIME_PRIORITY_CLASS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};

#[derive(Clone)]
pub struct ProcessManager {
    sys: std::sync::Arc<Mutex<System>>,
    priority_map: HashMap<String, u32>,
}

impl ProcessManager {
    pub fn new() -> Result<Self> {
        let mut sys = System::new_with_specifics(
            RefreshKind::new().with_processes(ProcessRefreshKind::everything()),
        );
        sys.refresh_processes();

        let mut priority_map = HashMap::new();
        priority_map.insert("idle".to_string(), IDLE_PRIORITY_CLASS.0);
        priority_map.insert("below_normal".to_string(), BELOW_NORMAL_PRIORITY_CLASS.0);
        priority_map.insert("normal".to_string(), NORMAL_PRIORITY_CLASS.0);
        priority_map.insert("above_normal".to_string(), ABOVE_NORMAL_PRIORITY_CLASS.0);
        priority_map.insert("high".to_string(), HIGH_PRIORITY_CLASS.0);

        Ok(Self {
            sys: std::sync::Arc::new(Mutex::new(sys)),
            priority_map,
        })
    }

    pub async fn get_process_list(&self) -> Result<Vec<ProcessInfo>> {
        let mut sys = self.sys.lock().map_err(|_| {
            GamePilotError::OperationFailed("Process sampler lock was poisoned".to_string())
        })?;
        sys.refresh_processes();

        let mut processes = Vec::new();

        for (pid, process) in sys.processes() {
            let pid_u32 = pid.as_u32() as i32;
            let name = process.name().to_string();
            let exe_path = process.exe().map(|p| p.to_string_lossy().to_string());
            let start_time = process.start_time();
            let cpu_usage = process.cpu_usage() as f64;
            let ram_usage = process.memory();

            // sysinfo 0.30 does not expose thread/handle counts for Windows.
            let thread_count = None;

            // Get priority class via Windows API
            let priority_class = Self::get_priority_class(pid_u32).ok();

            // Check if it's a known game process
            let is_game = Self::is_known_game(&name);

            processes.push(ProcessInfo {
                pid: pid_u32,
                name,
                exe_path,
                start_time,
                cpu_usage,
                ram_usage,
                vram_usage: None, // Would need GPU process tracking
                thread_count,
                handle_count: None,
                priority_class,
                is_game,
            });
        }

        // Sort by CPU usage descending
        processes.sort_by(|a, b| b.cpu_usage.partial_cmp(&a.cpu_usage).unwrap());

        Ok(processes)
    }

    pub async fn get_process_details(&self, pid: i32) -> Result<ProcessInfo> {
        let mut sys = self.sys.lock().map_err(|_| {
            GamePilotError::OperationFailed("Process sampler lock was poisoned".to_string())
        })?;
        sys.refresh_processes();

        if let Some(process) = sys.process(Pid::from_u32(pid as u32)) {
            let name = process.name().to_string();
            let exe_path = process.exe().map(|p| p.to_string_lossy().to_string());
            let start_time = process.start_time();
            let cpu_usage = process.cpu_usage() as f64;
            let ram_usage = process.memory();
            let thread_count = None;
            let priority_class = Self::get_priority_class(pid).ok();
            let is_game = Self::is_known_game(&name);

            Ok(ProcessInfo {
                pid,
                name,
                exe_path,
                start_time,
                cpu_usage,
                ram_usage,
                vram_usage: None,
                thread_count,
                handle_count: None,
                priority_class,
                is_game,
            })
        } else {
            Err(GamePilotError::NotFound(format!(
                "Process with PID {} not found",
                pid
            )))
        }
    }

    pub async fn count_visible_windows_for_target(
        &self,
        target: &GameModeCloseTarget,
    ) -> Result<u32> {
        let current = self.get_process_details(target.pid).await?;
        let current_path = current.exe_path.as_deref().ok_or_else(|| {
            GamePilotError::OperationFailed("Target executable path is unavailable".to_string())
        })?;
        if current.start_time != target.start_time
            || !current.name.eq_ignore_ascii_case(&target.process_name)
            || !paths_equal(current_path, &target.exe_path)
        {
            return Err(GamePilotError::OperationFailed(
                "Process identity changed while preparing the preview".to_string(),
            ));
        }
        ensure_current_user_session(target.pid as u32)?;
        Ok(visible_windows_for_process(target.pid as u32)?.len() as u32)
    }

    pub async fn request_graceful_close(&self, target: &GameModeCloseTarget) -> Result<u32> {
        let current = self.get_process_details(target.pid).await?;
        let current_path = current.exe_path.as_deref().ok_or_else(|| {
            GamePilotError::OperationFailed("Target executable path is unavailable".to_string())
        })?;
        if current.start_time != target.start_time
            || !current.name.eq_ignore_ascii_case(&target.process_name)
            || !paths_equal(current_path, &target.exe_path)
        {
            return Err(GamePilotError::OperationFailed(
                "Process identity changed after preview; no close request was sent".to_string(),
            ));
        }
        ensure_current_user_session(target.pid as u32)?;

        let windows = visible_windows_for_process(target.pid as u32)?;
        if windows.is_empty() {
            return Err(GamePilotError::NotFound(
                "The selected process has no visible window to close".to_string(),
            ));
        }

        let mut sent = 0;
        for window in windows {
            unsafe {
                PostMessageW(window, WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|error| {
                    GamePilotError::OperationFailed(format!(
                        "Could not request a normal close: {error}"
                    ))
                })?;
            }
            sent += 1;
        }
        Ok(sent)
    }

    pub async fn set_priority(
        &self,
        pid: i32,
        expected_exe_path: &str,
        expected_start_time: u64,
        priority: &str,
    ) -> Result<()> {
        if pid <= 4 || pid as u32 == unsafe { GetCurrentProcessId() } {
            return Err(GamePilotError::PermissionDenied(
                "System and GamePilot processes cannot be reprioritized.".to_string(),
            ));
        }
        ensure_current_user_session(pid as u32)?;
        if expected_exe_path.trim().is_empty() || is_protected_priority_target(expected_exe_path) {
            return Err(GamePilotError::PermissionDenied(
                "System, protected, or unidentified processes cannot be reprioritized.".to_string(),
            ));
        }

        let normalized_priority = normalize_priority(priority);
        let priority_class = self
            .priority_map
            .get(normalized_priority.as_str())
            .ok_or_else(|| {
                GamePilotError::InvalidArgument(format!(
                    "Invalid or unsupported priority: {}",
                    priority
                ))
            })?;

        let handle = unsafe {
            OpenProcess(
                PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid as u32,
            )?
        };
        let result = (|| {
            let mut image_path = vec![0u16; 32_768];
            let mut image_path_len = image_path.len() as u32;
            unsafe {
                QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(image_path.as_mut_ptr()),
                    &mut image_path_len,
                )?;
            }
            let actual_path = String::from_utf16_lossy(&image_path[..image_path_len as usize]);

            let mut created = FILETIME::default();
            let mut exited = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            unsafe {
                GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user)?;
            }
            let created_filetime =
                ((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64;
            const WINDOWS_TO_UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
            let actual_start_time =
                created_filetime.saturating_sub(WINDOWS_TO_UNIX_EPOCH_TICKS) / 10_000_000;
            if actual_start_time != expected_start_time
                || !paths_equal(&actual_path, expected_exe_path)
            {
                return Err(GamePilotError::OperationFailed(
                    "Process identity changed; priority was not changed.".to_string(),
                ));
            }

            unsafe {
                SetPriorityClass(
                    handle,
                    windows::Win32::System::Threading::PROCESS_CREATION_FLAGS(*priority_class),
                )?;
            }
            Ok(())
        })();
        let close_result = unsafe { CloseHandle(handle) };
        result?;
        close_result?;
        Ok(())
    }

    fn get_priority_class(pid: i32) -> Result<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid as u32)?;
            let class = GetPriorityClass(handle);
            CloseHandle(handle)?;

            let name = match class {
                c if c == IDLE_PRIORITY_CLASS.0 => "idle",
                c if c == BELOW_NORMAL_PRIORITY_CLASS.0 => "below_normal",
                c if c == NORMAL_PRIORITY_CLASS.0 => "normal",
                c if c == ABOVE_NORMAL_PRIORITY_CLASS.0 => "above_normal",
                c if c == HIGH_PRIORITY_CLASS.0 => "high",
                c if c == REALTIME_PRIORITY_CLASS.0 => "realtime",
                _ => "unknown",
            };

            Ok(name.to_string())
        }
    }

    fn is_known_game(process_name: &str) -> bool {
        const GAME_EXECUTABLES: &[&str] = &[
            "valorant.exe",
            "valorant-win64-shipping.exe",
            "league of legends.exe",
            "cs2.exe",
            "csgo.exe",
            "dota2.exe",
            "r5apex.exe",
            "apex.exe",
            "fortniteclient-win64-shipping.exe",
            "warzone.exe",
            "cod.exe",
            "bf2042.exe",
            "bfv.exe",
            "bf1.exe",
            "cyberpunk2077.exe",
            "rdr2.exe",
            "gta5.exe",
            "gta_v.exe",
            "witcher3.exe",
            "eldenring.exe",
            "sekiro.exe",
            "ds3.exe",
            "ds2.exe",
            "ds1.exe",
            "minecraft.exe",
            "robloxplayer.exe",
            "robloxplayerbeta.exe",
        ];

        let basename = Path::new(process_name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(process_name)
            .to_lowercase();
        GAME_EXECUTABLES.iter().any(|&game| basename == game)
    }

    pub fn is_validated_game_executable(process_name: &str) -> bool {
        Self::is_known_game(process_name)
    }
}

struct WindowSearch {
    pid: u32,
    windows: Vec<HWND>,
}

unsafe extern "system" fn collect_visible_window(window: HWND, context: LPARAM) -> BOOL {
    let search = &mut *(context.0 as *mut WindowSearch);
    let mut window_pid = 0u32;
    GetWindowThreadProcessId(window, Some(&mut window_pid));
    if window_pid == search.pid && IsWindowVisible(window).as_bool() {
        search.windows.push(window);
    }
    BOOL(1)
}

fn visible_windows_for_process(pid: u32) -> Result<Vec<HWND>> {
    let mut search = WindowSearch {
        pid,
        windows: Vec::new(),
    };
    unsafe {
        EnumWindows(
            Some(collect_visible_window),
            LPARAM(&mut search as *mut WindowSearch as isize),
        )
        .map_err(|error| {
            GamePilotError::OperationFailed(format!("Could not inspect process windows: {error}"))
        })?;
    }
    Ok(search.windows)
}

fn is_protected_priority_target(executable_path: &str) -> bool {
    const PROTECTED_NAMES: &[&str] = &[
        "system",
        "system idle process",
        "registry",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "services.exe",
        "lsass.exe",
        "winlogon.exe",
        "svchost.exe",
        "dwm.exe",
    ];
    let executable = Path::new(executable_path);
    let name = executable
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if PROTECTED_NAMES.contains(&name.as_str()) {
        return true;
    }
    let Some(windows_dir) = std::env::var_os("WINDIR") else {
        return false;
    };
    let windows_dir = std::fs::canonicalize(windows_dir)
        .unwrap_or_else(|_| Path::new(&std::env::var("WINDIR").unwrap_or_default()).to_path_buf());
    let candidate =
        std::fs::canonicalize(executable_path).unwrap_or_else(|_| executable.to_path_buf());
    candidate.starts_with(windows_dir)
}

fn ensure_current_user_session(pid: u32) -> Result<()> {
    unsafe {
        let mut app_session = 0u32;
        let mut target_session = 0u32;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut app_session).is_err()
            || ProcessIdToSessionId(pid, &mut target_session).is_err()
            || app_session != target_session
        {
            return Err(GamePilotError::PermissionDenied(
                "Only processes in the current interactive session can be changed.".to_string(),
            ));
        }
    }
    Ok(())
}

fn paths_equal(left: &str, right: &str) -> bool {
    fn canonical(path: &str) -> String {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| Path::new(path).to_path_buf());
        let normalized = path.to_string_lossy().replace('/', "\\");
        normalized
            .strip_prefix(r"\\?\\")
            .unwrap_or(&normalized)
            .to_lowercase()
    }
    canonical(left) == canonical(right)
}

fn normalize_priority(priority: &str) -> String {
    priority.trim().to_lowercase().replace(' ', "_")
}

#[cfg(test)]
mod tests {
    use super::{normalize_priority, ProcessManager};

    #[test]
    fn normalizes_priority_values_from_ui() {
        assert_eq!(normalize_priority("below normal"), "below_normal");
        assert_eq!(normalize_priority("above_normal"), "above_normal");
        assert_eq!(normalize_priority(" HIGH "), "high");
    }

    #[test]
    fn game_detection_requires_exact_known_executable_name() {
        assert!(ProcessManager::is_validated_game_executable("cs2.exe"));
        assert!(ProcessManager::is_validated_game_executable(
            "C:\\Games\\Valorant.exe"
        ));
        assert!(!ProcessManager::is_validated_game_executable("steam.exe"));
        assert!(!ProcessManager::is_validated_game_executable("javaw.exe"));
        assert!(!ProcessManager::is_validated_game_executable("my-cs2.exe"));
    }

    #[test]
    fn realtime_priority_is_not_available_for_manual_changes() {
        let manager = ProcessManager::new().expect("create process manager");
        assert!(!manager.priority_map.contains_key("realtime"));
        assert!(manager.priority_map.contains_key("high"));
    }

    #[test]
    fn core_windows_process_names_are_protected() {
        assert!(super::is_protected_priority_target(
            r"C:\Windows\System32\csrss.exe"
        ));
        assert!(super::is_protected_priority_target(
            r"C:\Windows\System32\svchost.exe"
        ));
        assert!(!super::is_protected_priority_target(r"D:\Games\game.exe"));
    }
}
