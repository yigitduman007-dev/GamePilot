use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::game_detection::GameDetector;
use crate::power::PowerManager;
use crate::process::ProcessManager;
use crate::profiles::ProfileManager;
use crate::storage::{models::*, Database};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PrioritySnapshot {
    exe_path: String,
    start_time: u64,
    previous_priority: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PowerPlanSnapshot {
    original_guid: String,
    applied_guid: String,
}

#[derive(Clone, Default)]
pub struct GameModeRuntime {
    enabled: Arc<AtomicBool>,
    changed: Arc<Notify>,
}

impl GameModeRuntime {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn set_enabled(&self, enabled: bool) {
        if self.enabled.swap(enabled, Ordering::SeqCst) != enabled {
            self.changed.notify_one();
        }
    }

    pub async fn wait_until_enabled(&self) {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self.is_enabled() {
                return;
            }
            changed.await;
        }
    }

    pub async fn wait_while_enabled(&self, duration: Duration) {
        let changed = self.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        if !self.is_enabled() {
            return;
        }

        tokio::select! {
            _ = tokio::time::sleep(duration) => {}
            _ = changed => {}
        }
    }
}

pub async fn preview_close_targets(
    db: &Database,
    process_manager: &ProcessManager,
    profile_id: &str,
) -> GamePilotResult<Vec<GameModeCloseTarget>> {
    let profiles = ProfileManager::new(db)?;
    let rules = profiles.get_game_mode_rules(profile_id).await?;
    let protected = profiles.get_protected_processes().await?;
    let processes = process_manager.get_process_list().await?;
    let mut targets = Vec::new();
    let mut seen = HashSet::new();

    for process in processes {
        let Some(path) = process.exe_path.as_deref() else {
            continue;
        };
        if !matches_close_rule(&rules, &process.name, path)
            || is_close_protected(&process, &protected)
        {
            continue;
        }

        let mut target = GameModeCloseTarget {
            pid: process.pid,
            process_name: process.name.clone(),
            exe_path: path.to_string(),
            start_time: process.start_time,
            visible_window_count: 0,
        };
        if seen.contains(&(target.pid, target.start_time)) {
            continue;
        }
        let window_count = match process_manager
            .count_visible_windows_for_target(&target)
            .await
        {
            Ok(count) if count > 0 => count,
            _ => continue,
        };
        target.visible_window_count = window_count;
        seen.insert((target.pid, target.start_time));
        targets.push(target);
    }

    targets.sort_by(|left, right| {
        left.process_name
            .to_lowercase()
            .cmp(&right.process_name.to_lowercase())
    });
    Ok(targets)
}

pub async fn start_session(
    db: &Database,
    process_manager: &ProcessManager,
    profile_id: String,
    game_id: Option<String>,
    confirmed_targets: Vec<GameModeCloseTarget>,
) -> GamePilotResult<GameModeSession> {
    let profiles = ProfileManager::new(db)?;
    let rules = profiles.get_game_mode_rules(&profile_id).await?;
    let protected = profiles.get_protected_processes().await?;
    let session = profiles
        .start_game_mode_session(profile_id, game_id)
        .await?;

    if let Err(error) = apply_best_performance_plan(&profiles, &session.id).await {
        let _ = end_session(db, process_manager, &session.id).await;
        return Err(error);
    }

    // Only close targets that the UI previewed and the user explicitly confirmed.
    for confirmed in confirmed_targets {
        let action_snapshot = serde_json::to_string(&confirmed).ok();
        let result = apply_confirmed_close(
            &profiles,
            process_manager,
            &session.id,
            &rules,
            &protected,
            &confirmed,
        )
        .await;
        if let Err(error) = result {
            record_action(
                &profiles,
                &session.id,
                "wm_close",
                &confirmed.process_name,
                Some(confirmed.pid),
                action_snapshot,
                Some("skipped".to_string()),
                false,
                Some(error.to_string()),
            )
            .await?;
        }
    }

    if let Err(error) = reconcile_session(db, process_manager, &session.id).await {
        return match end_session(db, process_manager, &session.id).await {
            Ok(_) => Err(error),
            Err(restore_error) => Err(GamePilotError::OperationFailed(format!(
                "Game Mode setup failed: {error}. Partial changes could not be fully restored: {restore_error}"
            ))),
        };
    }
    Ok(session)
}

async fn apply_best_performance_plan(
    profiles: &ProfileManager,
    session_id: &str,
) -> GamePilotResult<()> {
    let power = PowerManager::new()?;
    let original = match power.get_active_plan().await {
        Ok(plan) => plan,
        Err(error) => {
            record_action(
                profiles,
                session_id,
                "set_power_plan",
                "Windows power plan",
                None,
                None,
                Some("unchanged".to_string()),
                false,
                Some(error.to_string()),
            )
            .await?;
            return Ok(());
        }
    };
    let Some(target) = power.get_best_performance_plan().await? else {
        record_action(
            profiles,
            session_id,
            "set_power_plan",
            "Windows power plan",
            None,
            Some(original.guid),
            Some("unchanged_no_supported_plan".to_string()),
            false,
            Some("No known high-performance power plan is installed".to_string()),
        )
        .await?;
        return Ok(());
    };

    let snapshot = PowerPlanSnapshot {
        original_guid: original.guid,
        applied_guid: target.guid.clone(),
    };
    let snapshot_json = serde_json::to_string(&snapshot).map_err(|error| {
        GamePilotError::OperationFailed(format!(
            "Could not record the original power plan: {error}"
        ))
    })?;
    if snapshot
        .original_guid
        .eq_ignore_ascii_case(&snapshot.applied_guid)
    {
        record_action(
            profiles,
            session_id,
            "set_power_plan",
            "Windows power plan",
            None,
            Some(snapshot_json),
            Some("already_active".to_string()),
            true,
            None,
        )
        .await?;
        return Ok(());
    }

    let action = record_action(
        profiles,
        session_id,
        "set_power_plan",
        "Windows power plan",
        None,
        Some(snapshot_json),
        Some("pending".to_string()),
        false,
        None,
    )
    .await?;
    match power.set_active_plan(&snapshot.applied_guid).await {
        Ok(()) => {
            update_action(profiles, action.id, true, Some(snapshot.applied_guid), None).await?;
        }
        Err(error) => {
            update_action(
                profiles,
                action.id,
                false,
                Some("failed".to_string()),
                Some(error.to_string()),
            )
            .await?;
        }
    }
    Ok(())
}

async fn apply_confirmed_close(
    profiles: &ProfileManager,
    process_manager: &ProcessManager,
    session_id: &str,
    rules: &[ApplicationRule],
    protected: &[ProtectedProcess],
    confirmed: &GameModeCloseTarget,
) -> GamePilotResult<()> {
    let process = process_manager.get_process_details(confirmed.pid).await?;
    let path = process.exe_path.as_deref().ok_or_else(|| {
        GamePilotError::OperationFailed("Target executable path is unavailable".to_string())
    })?;
    if process.start_time != confirmed.start_time
        || !process.name.eq_ignore_ascii_case(&confirmed.process_name)
        || !same_path(path, &confirmed.exe_path)
    {
        return Err(GamePilotError::OperationFailed(
            "Process identity changed after preview; no close request was sent".to_string(),
        ));
    }
    if !matches_close_rule(rules, &process.name, path) || is_close_protected(&process, protected) {
        return Err(GamePilotError::OperationFailed(
            "The target is no longer eligible under this profile's safety rules".to_string(),
        ));
    }

    let snapshot = serde_json::to_string(confirmed).ok();
    let action = record_action(
        profiles,
        session_id,
        "wm_close",
        &process.name,
        Some(process.pid),
        snapshot.clone(),
        Some("pending".to_string()),
        false,
        None,
    )
    .await?;

    match process_manager.request_graceful_close(confirmed).await {
        Ok(window_count) => {
            update_action(
                profiles,
                action.id,
                true,
                Some(format!("wm_close_requested:{window_count}")),
                None,
            )
            .await?;
        }
        Err(error) => {
            update_action(
                profiles,
                action.id,
                false,
                Some("skipped".to_string()),
                Some(error.to_string()),
            )
            .await?;
        }
    }
    Ok(())
}

pub async fn reconcile_active_session(
    db: &Database,
    process_manager: &ProcessManager,
) -> GamePilotResult<()> {
    let profiles = ProfileManager::new(db)?;
    if let Some(session) = profiles.get_active_game_mode_session().await? {
        reconcile_session(db, process_manager, &session.id).await?;
    }
    Ok(())
}

async fn reconcile_session(
    db: &Database,
    process_manager: &ProcessManager,
    session_id: &str,
) -> GamePilotResult<()> {
    let profiles = ProfileManager::new(db)?;
    let detector = GameDetector::new(db)?;
    let detected = detector.get_running_games_with(process_manager).await?;
    let mut running_identities = HashSet::new();
    let actions = profiles.get_game_mode_session_actions(session_id).await?;

    for game in detected
        .games
        .into_iter()
        .filter(|game| game.is_running && game.pid > 0)
    {
        let process = match process_manager.get_process_details(game.pid).await {
            Ok(process) => process,
            Err(_) => continue,
        };
        let Some(path) = process.exe_path.as_deref() else {
            continue;
        };
        if !same_path(path, &game.executable_path)
            || !ProcessManager::is_validated_game_executable(&game.executable_name)
        {
            continue;
        }
        let identity = (process.pid, process.start_time, normalized_path(path));
        running_identities.insert(identity.clone());
        let already_tracked = actions.iter().any(|action| {
            action.action_type == "set_priority"
                && action.target_pid == Some(process.pid)
                && action
                    .previous_state
                    .as_deref()
                    .and_then(parse_priority_snapshot)
                    .is_some_and(|snapshot| {
                        snapshot.start_time == process.start_time
                            && same_path(&snapshot.exe_path, path)
                    })
        });
        if already_tracked
            || process
                .priority_class
                .as_deref()
                .is_none_or(|priority| matches!(priority, "high" | "realtime" | "unknown"))
        {
            continue;
        }
        let Some(previous_priority) = process.priority_class.clone().filter(|p| p != "unknown")
        else {
            continue;
        };
        let snapshot = PrioritySnapshot {
            exe_path: path.to_string(),
            start_time: process.start_time,
            previous_priority,
        };
        let snapshot_json = serde_json::to_string(&snapshot).map_err(|error| {
            GamePilotError::OperationFailed(format!("Could not record original priority: {error}"))
        })?;
        let action = record_action(
            &profiles,
            session_id,
            "set_priority",
            &process.name,
            Some(process.pid),
            Some(snapshot_json),
            Some("pending".to_string()),
            false,
            None,
        )
        .await?;
        match process_manager
            .set_priority(process.pid, &snapshot.exe_path, snapshot.start_time, "high")
            .await
        {
            Ok(()) => {
                update_action(&profiles, action.id, true, Some("high".to_string()), None).await?
            }
            Err(error) => {
                update_action(
                    &profiles,
                    action.id,
                    false,
                    Some("failed".to_string()),
                    Some(error.to_string()),
                )
                .await?
            }
        }
    }

    // Restore priorities for processes that have left the validated game set.
    for action in actions.iter().filter(|action| {
        action.action_type == "set_priority"
            && ((action.success && action.new_state.as_deref() == Some("high"))
                || action.new_state.as_deref() == Some("pending"))
    }) {
        let Some(pid) = action.target_pid else {
            continue;
        };
        let Some(snapshot_text) = action.previous_state.as_deref() else {
            continue;
        };
        if profiles
            .has_restore_action(session_id, pid, snapshot_text)
            .await?
        {
            continue;
        }
        let Some(snapshot) = parse_priority_snapshot(snapshot_text) else {
            continue;
        };
        if running_identities.contains(&(
            pid,
            snapshot.start_time,
            normalized_path(&snapshot.exe_path),
        )) {
            continue;
        }
        restore_priority_action(&profiles, process_manager, session_id, action, &snapshot).await?;
    }
    Ok(())
}

pub async fn end_session(
    db: &Database,
    process_manager: &ProcessManager,
    session_id: &str,
) -> GamePilotResult<GameModeSession> {
    let profiles = ProfileManager::new(db)?;
    let actions = profiles.get_game_mode_session_actions(session_id).await?;

    // Restore the plan first. If Windows cannot restore it, keep the mode active so the user can retry.
    for action in actions
        .iter()
        .filter(|action| action.action_type == "set_power_plan")
    {
        let Some(snapshot_text) = action.previous_state.as_deref() else {
            continue;
        };
        let Some(snapshot) = parse_power_plan_snapshot(snapshot_text) else {
            continue;
        };
        if profiles
            .has_power_plan_restore_action(session_id, snapshot_text)
            .await?
        {
            continue;
        }
        restore_power_plan_action(&profiles, session_id, action, &snapshot).await?;
    }

    for action in actions.iter().filter(|action| {
        action.action_type == "set_priority"
            && ((action.success && action.new_state.as_deref() == Some("high"))
                || action.new_state.as_deref() == Some("pending"))
    }) {
        let (Some(pid), Some(snapshot_text)) =
            (action.target_pid, action.previous_state.as_deref())
        else {
            continue;
        };
        if profiles
            .has_restore_action(session_id, pid, snapshot_text)
            .await?
        {
            continue;
        }
        if let Some(snapshot) = parse_priority_snapshot(snapshot_text) {
            restore_priority_action(&profiles, process_manager, session_id, action, &snapshot)
                .await?;
        }
    }
    profiles.end_game_mode_session(session_id).await
}

async fn record_or_update_restore_action(
    profiles: &ProfileManager,
    session_id: &str,
    action_type: &str,
    target_process: &str,
    target_pid: Option<i32>,
    previous_state: &str,
    new_state: &str,
    success: bool,
    error_message: Option<String>,
) -> GamePilotResult<()> {
    let existing_failed = profiles
        .get_game_mode_session_actions(session_id)
        .await?
        .into_iter()
        .rev()
        .find(|action| {
            !action.success
                && action.action_type == action_type
                && action.target_pid == target_pid
                && action.previous_state.as_deref() == Some(previous_state)
        });
    if let Some(action) = existing_failed.and_then(|action| action.id) {
        profiles
            .update_game_mode_action(action, success, Some(new_state), error_message.as_deref())
            .await
    } else {
        record_action(
            profiles,
            session_id,
            action_type,
            target_process,
            target_pid,
            Some(previous_state.to_string()),
            Some(new_state.to_string()),
            success,
            error_message,
        )
        .await?;
        Ok(())
    }
}

async fn restore_power_plan_action(
    profiles: &ProfileManager,
    session_id: &str,
    original_action: &SessionAction,
    snapshot: &PowerPlanSnapshot,
) -> GamePilotResult<()> {
    let Some(snapshot_text) = original_action.previous_state.clone() else {
        return Ok(());
    };
    let power = PowerManager::new()?;
    let (success, new_state, error) = match power.get_active_plan().await {
        Err(error) => (false, "restore_failed".to_string(), Some(error.to_string())),
        Ok(current) if current.guid.eq_ignore_ascii_case(&snapshot.original_guid) => {
            (true, "already_original".to_string(), None)
        }
        Ok(current) if !current.guid.eq_ignore_ascii_case(&snapshot.applied_guid) => {
            (true, "external_change_preserved".to_string(), None)
        }
        Ok(_) => match power.set_active_plan(&snapshot.original_guid).await {
            Ok(()) => (true, format!("restored:{}", snapshot.original_guid), None),
            Err(error) => (false, "restore_failed".to_string(), Some(error.to_string())),
        },
    };
    record_or_update_restore_action(
        profiles,
        session_id,
        "restore_power_plan",
        "Windows power plan",
        None,
        &snapshot_text,
        &new_state,
        success,
        error.clone(),
    )
    .await?;
    if success {
        Ok(())
    } else {
        Err(GamePilotError::OperationFailed(error.unwrap_or_else(
            || "Could not restore the previous power plan".to_string(),
        )))
    }
}

fn parse_power_plan_snapshot(value: &str) -> Option<PowerPlanSnapshot> {
    serde_json::from_str(value).ok()
}

async fn restore_priority_action(
    profiles: &ProfileManager,
    process_manager: &ProcessManager,
    session_id: &str,
    original_action: &SessionAction,
    snapshot: &PrioritySnapshot,
) -> GamePilotResult<()> {
    let Some(pid) = original_action.target_pid else {
        return Ok(());
    };
    let Some(snapshot_text) = original_action.previous_state.clone() else {
        return Ok(());
    };
    let current = process_manager.get_process_details(pid).await;
    let (success, new_state, error) = match current {
        Err(_) => (true, "process_exited".to_string(), None),
        Ok(process) => {
            let identity_matches = process.start_time == snapshot.start_time
                && process
                    .exe_path
                    .as_deref()
                    .is_some_and(|path| same_path(path, &snapshot.exe_path));
            if !identity_matches {
                (true, "identity_changed_preserved".to_string(), None)
            } else if process.priority_class.as_deref() != Some("high") {
                (true, "external_priority_change_preserved".to_string(), None)
            } else {
                match process_manager
                    .set_priority(
                        pid,
                        &snapshot.exe_path,
                        snapshot.start_time,
                        &snapshot.previous_priority,
                    )
                    .await
                {
                    Ok(()) => (
                        true,
                        format!("restored:{}", snapshot.previous_priority),
                        None,
                    ),
                    Err(error) => (false, "restore_failed".to_string(), Some(error.to_string())),
                }
            }
        }
    };
    record_or_update_restore_action(
        profiles,
        session_id,
        "restore_priority",
        &original_action.target_process,
        Some(pid),
        &snapshot_text,
        &new_state,
        success,
        error.clone(),
    )
    .await?;
    if success {
        Ok(())
    } else {
        Err(GamePilotError::OperationFailed(error.unwrap_or_else(
            || "Could not restore the previous process priority".to_string(),
        )))
    }
}

fn parse_priority_snapshot(value: &str) -> Option<PrioritySnapshot> {
    serde_json::from_str(value).ok()
}

fn matches_close_rule(rules: &[ApplicationRule], process_name: &str, exe_path: &str) -> bool {
    rules.iter().any(|rule| {
        if rule.rule_type != "close" || rule.match_type != "exact" {
            return false;
        }
        let rule_name = Path::new(rule.process_name.trim())
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(rule.process_name.trim());
        if !rule_name.eq_ignore_ascii_case(process_name) {
            return false;
        }
        rule.exe_path
            .as_deref()
            .filter(|path| !path.trim().is_empty())
            .is_none_or(|rule_path| same_path(rule_path, exe_path))
    })
}

fn is_close_protected(process: &ProcessInfo, protected: &[ProtectedProcess]) -> bool {
    if process.pid <= 4 {
        return true;
    }
    let name = process.name.to_lowercase();
    const DENIED_NAMES: &[&str] = &[
        "system",
        "registry",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "lsass.exe",
        "svchost.exe",
        "dwm.exe",
        "explorer.exe",
        "audiodg.exe",
        "taskmgr.exe",
        "gamepilot.exe",
        "gamepilot-sensor-x86_64-pc-windows-msvc.exe",
        "msmpeng.exe",
        "nissrv.exe",
        "securityhealthservice.exe",
        "windefend.exe",
        "mbam.exe",
        "mbamservice.exe",
        "mbamtray.exe",
        "avp.exe",
        "avastsvc.exe",
        "avastui.exe",
        "avgsvc.exe",
        "avgnt.exe",
        "avgui.exe",
        "avguard.exe",
        "mfevtps.exe",
        "mcshield.exe",
        "wrsa.exe",
        "nahimicsvc64.exe",
        "rtkauduservice64.exe",
        "dolbydax2api.exe",
        "steam.exe",
        "epicgameslauncher.exe",
        "eaapp.exe",
        "eadesktop.exe",
        "ubisoftconnect.exe",
        "battle.net.exe",
        "goggalaxy.exe",
        "origin.exe",
        "uplay.exe",
        "riotclientservices.exe",
    ];
    if DENIED_NAMES.contains(&name.as_str()) {
        return true;
    }
    let Some(path) = process.exe_path.as_deref() else {
        return true;
    };
    if let Some(windows_dir) = std::env::var_os("WINDIR") {
        if path_is_within(path, &PathBuf::from(windows_dir)) {
            return true;
        }
    }
    if std::env::current_exe()
        .ok()
        .is_some_and(|own_exe| same_path(path, &own_exe.to_string_lossy()))
    {
        return true;
    }
    protected.iter().any(|item| {
        item.process_name.eq_ignore_ascii_case(&process.name)
            && (item
                .exe_path
                .as_deref()
                .is_none_or(|protected_path| same_path(protected_path, path)))
    })
}

fn path_is_within(path: &str, parent: &Path) -> bool {
    let path = normalized_path(path);
    let parent = normalized_path(&parent.to_string_lossy());
    path == parent || path.starts_with(&format!("{}\\", parent.trim_end_matches('\\')))
}

fn same_path(left: &str, right: &str) -> bool {
    normalized_path(left) == normalized_path(right)
}

fn normalized_path(path: &str) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let normalized = canonical.to_string_lossy().replace('/', "\\");
    normalized
        .strip_prefix(r"\\?\")
        .unwrap_or(&normalized)
        .to_lowercase()
}

async fn record_action(
    profiles: &ProfileManager,
    session_id: &str,
    action_type: &str,
    process_name: &str,
    pid: Option<i32>,
    previous_state: Option<String>,
    new_state: Option<String>,
    success: bool,
    error_message: Option<String>,
) -> GamePilotResult<SessionAction> {
    profiles
        .record_game_mode_action(SessionAction {
            id: None,
            session_id: session_id.to_string(),
            action_type: action_type.to_string(),
            target_process: process_name.to_string(),
            target_pid: pid,
            previous_state,
            new_state,
            timestamp: Utc::now().timestamp(),
            success,
            error_message,
        })
        .await
}

async fn update_action(
    profiles: &ProfileManager,
    id: Option<i64>,
    success: bool,
    new_state: Option<String>,
    error_message: Option<String>,
) -> GamePilotResult<()> {
    let Some(id) = id else { return Ok(()) };
    profiles
        .update_game_mode_action(id, success, new_state.as_deref(), error_message.as_deref())
        .await
}

pub async fn recover_abandoned_session(
    db: &Database,
    process_manager: &ProcessManager,
) -> GamePilotResult<()> {
    let profiles = ProfileManager::new(db)?;
    if let Some(session) = profiles.get_active_game_mode_session().await? {
        end_session(db, process_manager, &session.id).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_close_protected, matches_close_rule, Duration, GameModeRuntime};
    use crate::storage::models::{ApplicationRule, ProcessInfo, ProtectedProcess};

    fn rule(
        rule_type: &str,
        match_type: &str,
        process_name: &str,
        exe_path: Option<&str>,
    ) -> ApplicationRule {
        ApplicationRule {
            id: "rule".to_string(),
            profile_id: "profile".to_string(),
            process_name: process_name.to_string(),
            exe_path: exe_path.map(str::to_string),
            rule_type: rule_type.to_string(),
            match_type: match_type.to_string(),
            priority: 0,
            created_at: 0,
        }
    }

    fn process(pid: i32, name: &str, exe_path: Option<&str>) -> ProcessInfo {
        ProcessInfo {
            pid,
            name: name.to_string(),
            exe_path: exe_path.map(str::to_string),
            start_time: 1,
            cpu_usage: 0.0,
            ram_usage: 0,
            vram_usage: None,
            thread_count: None,
            handle_count: None,
            priority_class: Some("normal".to_string()),
            is_game: false,
        }
    }

    #[tokio::test]
    async fn runtime_waits_until_enabled_and_wakes_when_disabled() {
        let runtime = GameModeRuntime::default();
        let waiting_runtime = runtime.clone();
        let waiting = tokio::spawn(async move {
            waiting_runtime.wait_until_enabled().await;
        });
        tokio::task::yield_now().await;
        runtime.set_enabled(true);
        tokio::time::timeout(Duration::from_secs(1), waiting)
            .await
            .expect("enable notification should wake the runtime")
            .expect("wait task should complete");

        let waiting_runtime = runtime.clone();
        let waiting = tokio::spawn(async move {
            waiting_runtime
                .wait_while_enabled(Duration::from_secs(30))
                .await;
        });
        tokio::task::yield_now().await;
        runtime.set_enabled(false);
        tokio::time::timeout(Duration::from_secs(1), waiting)
            .await
            .expect("disable notification should interrupt the active wait")
            .expect("wait task should complete");
    }

    #[test]
    fn close_rules_require_exact_match_and_optional_exact_path() {
        let exact_rule = rule("close", "exact", "notepad.exe", None);
        assert!(matches_close_rule(
            &[exact_rule.clone()],
            "NOTEPAD.EXE",
            r"C:\Apps\notepad.exe"
        ));

        let path_rule = rule(
            "close",
            "exact",
            "notepad.exe",
            Some(r"C:\Apps\notepad.exe"),
        );
        assert!(matches_close_rule(
            &[path_rule.clone()],
            "notepad.exe",
            r"C:\Apps\notepad.exe"
        ));
        assert!(!matches_close_rule(
            &[path_rule],
            "notepad.exe",
            r"C:\Other\notepad.exe"
        ));

        let contains_rule = rule("close", "contains", "note", None);
        let regex_rule = rule("close", "regex", ".*", None);
        assert!(!matches_close_rule(
            &[contains_rule, regex_rule],
            "notepad.exe",
            r"C:\Apps\notepad.exe"
        ));
    }

    #[test]
    fn protected_processes_and_game_launchers_cannot_be_close_targets() {
        let launcher = process(500, "steam.exe", Some(r"C:\Program Files\Steam\steam.exe"));
        assert!(is_close_protected(&launcher, &[]));

        let app = process(900, "editor.exe", Some(r"C:\Tools\editor.exe"));
        let protected = ProtectedProcess {
            id: "protected".to_string(),
            process_name: "EDITOR.EXE".to_string(),
            exe_path: Some(r"C:\Tools\editor.exe".to_string()),
            reason: None,
            is_system: false,
            created_at: 0,
        };
        assert!(is_close_protected(&app, &[protected]));
        assert!(!is_close_protected(&app, &[]));
    }
}
