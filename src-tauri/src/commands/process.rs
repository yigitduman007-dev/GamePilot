use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::process::ProcessManager;
use crate::profiles::ProfileManager;
use crate::storage::{models::*, Database};
use std::path::PathBuf;
use std::process::Command;
use tauri::State;

#[tauri::command]
pub async fn get_process_list(
    manager: State<'_, ProcessManager>,
) -> GamePilotResult<Vec<ProcessInfo>> {
    manager.get_process_list().await
}

#[tauri::command]
pub async fn get_process_details(
    manager: State<'_, ProcessManager>,
    pid: i32,
) -> GamePilotResult<ProcessInfo> {
    manager.get_process_details(pid).await
}

#[tauri::command]
pub async fn set_process_priority(
    db: State<'_, Database>,
    manager: State<'_, ProcessManager>,
    pid: i32,
    exe_path: String,
    start_time: u64,
    priority: String,
) -> GamePilotResult<String> {
    let current = manager.get_process_details(pid).await?;
    let current_path = current.exe_path.as_deref().ok_or_else(|| {
        GamePilotError::PermissionDenied("Process executable path is unavailable.".to_string())
    })?;
    if current.start_time != start_time || !current_path.eq_ignore_ascii_case(&exe_path) {
        return Err(GamePilotError::OperationFailed(
            "Process identity changed. Refresh the process list and try again.".to_string(),
        ));
    }

    let protected_processes = ProfileManager::new(&db)?.get_protected_processes().await?;
    let process_name = std::path::Path::new(current_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&current.name);
    if protected_processes.iter().any(|protected| {
        protected.process_name.eq_ignore_ascii_case(process_name)
            || protected
                .exe_path
                .as_deref()
                .is_some_and(|path| path.eq_ignore_ascii_case(current_path))
    }) {
        return Err(GamePilotError::PermissionDenied(
            "This process is in the protected-process list.".to_string(),
        ));
    }

    manager
        .set_priority(pid, &exe_path, start_time, &priority)
        .await?;
    Ok("Priority set successfully".to_string())
}

#[tauri::command]
pub fn open_windows_update() -> GamePilotResult<()> {
    let system_root = std::env::var_os("SystemRoot").ok_or_else(|| {
        GamePilotError::OperationFailed("Windows system directory is unavailable".to_string())
    })?;
    let explorer = PathBuf::from(system_root).join("explorer.exe");
    Command::new(explorer)
        .arg("ms-settings:windowsupdate")
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            GamePilotError::OperationFailed(format!("Windows Update could not be opened: {error}"))
        })
}

#[tauri::command]
pub fn open_task_manager() -> GamePilotResult<()> {
    let system_root = std::env::var_os("SystemRoot").ok_or_else(|| {
        GamePilotError::OperationFailed("Windows system directory is unavailable".to_string())
    })?;
    let task_manager = PathBuf::from(system_root)
        .join("System32")
        .join("Taskmgr.exe");
    Command::new(task_manager)
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            GamePilotError::OperationFailed(format!("Could not open Task Manager: {error}"))
        })
}
