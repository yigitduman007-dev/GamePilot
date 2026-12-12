use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::power::PowerManager;
use crate::process::ProcessManager;
use crate::storage::{models::*, Database};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

pub struct ProfileManager {
    db: Database,
}

fn profile_paths_equal(left: &str, right: &str) -> bool {
    fn normalize(path: &str) -> String {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| std::path::PathBuf::from(path));
        path.to_string_lossy()
            .replace('/', "\\")
            .trim_start_matches(r"\\?\")
            .to_ascii_lowercase()
    }
    normalize(left) == normalize(right)
}

impl ProfileManager {
    pub fn new(db: &Database) -> GamePilotResult<Self> {
        Ok(Self { db: db.clone() })
    }

    pub async fn get_profiles(&self, game_id: Option<String>) -> GamePilotResult<Vec<GameProfile>> {
        let conn = self.db.get_conn();
        let mut stmt = if game_id.is_some() {
            conn.prepare("SELECT * FROM game_profiles WHERE game_id = ? ORDER BY created_at DESC")?
        } else {
            conn.prepare("SELECT * FROM game_profiles ORDER BY created_at DESC")?
        };

        let profiles = stmt
            .query_map(params![game_id.as_deref()], |row| self.row_to_profile(row))?
            .map(|row| row.map_err(GamePilotError::from))
            .collect::<GamePilotResult<Vec<_>>>()?;

        Ok(profiles)
    }

    pub async fn create_profile(&self, mut profile: GameProfile) -> GamePilotResult<GameProfile> {
        profile.id = Uuid::new_v4().to_string();
        profile.created_at = Utc::now().timestamp();
        profile.updated_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            INSERT INTO game_profiles (
                id, game_id, name, description, cpu_priority, power_plan_guid,
                gpu_settings, memory_settings, network_settings, custom_args, env_vars,
                is_active, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                profile.id,
                profile.game_id,
                profile.name,
                profile.description,
                profile.cpu_priority,
                profile.power_plan_guid,
                profile.gpu_settings,
                profile.memory_settings,
                profile.network_settings,
                profile.custom_args,
                profile.env_vars,
                profile.is_active as i32,
                profile.created_at,
                profile.updated_at
            ],
        )?;

        Ok(profile)
    }

    pub async fn update_profile(&self, mut profile: GameProfile) -> GamePilotResult<GameProfile> {
        profile.updated_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            UPDATE game_profiles SET
                game_id = ?, name = ?, description = ?, cpu_priority = ?,
                power_plan_guid = ?, gpu_settings = ?, memory_settings = ?,
                network_settings = ?, custom_args = ?, env_vars = ?,
                is_active = ?, updated_at = ?
            WHERE id = ?
            "#,
            params![
                profile.game_id,
                profile.name,
                profile.description,
                profile.cpu_priority,
                profile.power_plan_guid,
                profile.gpu_settings,
                profile.memory_settings,
                profile.network_settings,
                profile.custom_args,
                profile.env_vars,
                profile.is_active as i32,
                profile.updated_at,
                profile.id
            ],
        )?;

        Ok(profile)
    }

    pub async fn delete_profile(&self, id: &str) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        conn.execute("DELETE FROM game_profiles WHERE id = ?", params![id])?;
        Ok(())
    }

    pub async fn apply_profile(
        &self,
        profile_id: &str,
        process_manager: &ProcessManager,
    ) -> GamePilotResult<String> {
        let (profile, executable_path) = {
            let conn = self.db.get_conn();
            let profile: GameProfile = conn.query_row(
                "SELECT * FROM game_profiles WHERE id = ?",
                params![profile_id],
                |row| self.row_to_profile(row),
            )?;
            let executable_path = conn
                .query_row(
                    "SELECT executable_path FROM games WHERE id = ?",
                    params![profile.game_id],
                    |row| row.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten()
                .ok_or_else(|| {
                    GamePilotError::NotFound(
                        "The profile's game has no configured executable.".to_string(),
                    )
                })?;
            (profile, executable_path)
        };

        let unsupported = [
            (
                "GPU settings",
                profile
                    .gpu_settings
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty()),
            ),
            (
                "memory settings",
                profile
                    .memory_settings
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty()),
            ),
            (
                "network settings",
                profile
                    .network_settings
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty()),
            ),
            (
                "custom launch arguments",
                profile
                    .custom_args
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty()),
            ),
            (
                "environment variables",
                profile
                    .env_vars
                    .as_deref()
                    .is_some_and(|value| !value.trim().is_empty()),
            ),
        ]
        .into_iter()
        .filter_map(|(name, configured)| configured.then_some(name))
        .collect::<Vec<_>>();
        if !unsupported.is_empty() {
            return Err(GamePilotError::OperationFailed(format!(
                "This profile contains settings GamePilot cannot apply yet: {}. No changes were made.",
                unsupported.join(", ")
            )));
        }

        let priority = profile
            .cpu_priority
            .trim()
            .to_ascii_lowercase()
            .replace(' ', "_");
        if !["idle", "below_normal", "normal", "above_normal", "high"].contains(&priority.as_str())
        {
            return Err(GamePilotError::InvalidArgument(
                "The profile uses an unsupported CPU priority. No changes were made.".to_string(),
            ));
        }

        let processes = process_manager.get_process_list().await?;
        let target = processes
            .into_iter()
            .find(|process| {
                process.exe_path.as_deref().is_some_and(|path| {
                    profile_paths_equal(path, &executable_path)
                })
            })
            .ok_or_else(|| {
                GamePilotError::NotFound(
                    "The profile's exact game executable is not running. Start the game first; no changes were made.".to_string(),
                )
            })?;
        let current_priority = target.priority_class.as_deref().ok_or_else(|| {
            GamePilotError::OperationFailed(
                "The game's current priority could not be read. No changes were made.".to_string(),
            )
        })?;
        if current_priority == "unknown" {
            return Err(GamePilotError::OperationFailed(
                "The game's current priority could not be verified. No changes were made."
                    .to_string(),
            ));
        }
        let target_path = target.exe_path.as_deref().expect("matched executable path");
        let process_name = std::path::Path::new(target_path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&target.name);
        if self
            .get_protected_processes()
            .await?
            .iter()
            .any(|protected| {
                protected.process_name.eq_ignore_ascii_case(process_name)
                    || protected
                        .exe_path
                        .as_deref()
                        .is_some_and(|path| profile_paths_equal(path, target_path))
            })
        {
            return Err(GamePilotError::PermissionDenied(
                "This game process is in the protected-process list. No changes were made."
                    .to_string(),
            ));
        }

        let power_manager = PowerManager::new()?;
        let current_plan = if profile.power_plan_guid.is_some() {
            Some(power_manager.get_active_plan().await?)
        } else {
            None
        };
        if let Some(requested_guid) = profile.power_plan_guid.as_deref() {
            let available = power_manager.get_power_plans().await?;
            if !available
                .iter()
                .any(|plan| plan.guid.eq_ignore_ascii_case(requested_guid))
            {
                return Err(GamePilotError::InvalidArgument(
                    "The profile's power plan is not available. No changes were made.".to_string(),
                ));
            }
        }

        let change_plan = current_plan
            .as_ref()
            .zip(profile.power_plan_guid.as_deref())
            .is_some_and(|(current, requested)| !requested.eq_ignore_ascii_case(&current.guid));
        if change_plan {
            power_manager
                .set_active_plan(profile.power_plan_guid.as_deref().expect("checked above"))
                .await?;
        }

        if current_priority != priority {
            let exe_path = target.exe_path.as_deref().expect("matched executable path");
            if let Err(priority_error) = process_manager
                .set_priority(target.pid, exe_path, target.start_time, &priority)
                .await
            {
                if change_plan {
                    if let Err(restore_error) = power_manager
                        .set_active_plan(
                            &current_plan
                                .as_ref()
                                .expect("plan change requires an original plan")
                                .guid,
                        )
                        .await
                    {
                        return Err(GamePilotError::OperationFailed(format!(
                            "CPU priority failed ({}); restoring the original power plan also failed ({}).",
                            priority_error, restore_error
                        )));
                    }
                }
                return Err(GamePilotError::OperationFailed(format!(
                    "CPU priority could not be applied; no profile changes were retained: {}",
                    priority_error
                )));
            }
        }

        let mut applied = vec![format!("CPU priority: {priority}")];
        if let Some(guid) = profile.power_plan_guid.as_deref() {
            applied.push(format!("power plan: {guid}"));
        }
        Ok(format!("Applied {}.", applied.join("; ")))
    }

    pub async fn get_settings(&self) -> GamePilotResult<Settings> {
        let conn = self.db.get_conn();
        let mut stmt = conn.prepare("SELECT category, key, value FROM settings_backup")?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;

        let mut settings = Settings::default();

        for row in rows {
            let (category, key, value) = row?;
            match category.as_str() {
                "general" => Self::apply_general_setting(&mut settings.general, &key, &value),
                "telemetry" => Self::apply_telemetry_setting(&mut settings.telemetry, &key, &value),
                "game_mode" => Self::apply_game_mode_setting(&mut settings.game_mode, &key, &value),
                "ui" => Self::apply_ui_setting(&mut settings.ui, &key, &value),
                _ => {}
            }
        }

        Ok(settings)
    }

    pub async fn update_settings(&self, settings: Settings) -> GamePilotResult<Settings> {
        let mut conn = self.db.get_conn();
        let transaction = conn.transaction()?;
        let now = Utc::now().timestamp();

        Self::store_settings(
            &transaction,
            "general",
            &[
                (
                    "start_minimized",
                    settings.general.start_minimized.to_string(),
                ),
                (
                    "start_with_windows",
                    settings.general.start_with_windows.to_string(),
                ),
                ("check_updates", settings.general.check_updates.to_string()),
                ("language", settings.general.language.clone()),
            ],
            now,
        )?;

        Self::store_settings(
            &transaction,
            "telemetry",
            &[
                ("interval_ms", settings.telemetry.interval_ms.to_string()),
                (
                    "history_retention_days",
                    settings.telemetry.history_retention_days.to_string(),
                ),
                (
                    "enable_gpu_monitoring",
                    settings.telemetry.enable_gpu_monitoring.to_string(),
                ),
                (
                    "enable_network_monitoring",
                    settings.telemetry.enable_network_monitoring.to_string(),
                ),
            ],
            now,
        )?;

        Self::store_settings(
            &transaction,
            "game_mode",
            &[
                (
                    "enable_notifications",
                    settings.game_mode.enable_notifications.to_string(),
                ),
                (
                    "auto_activate_on_game_launch",
                    settings.game_mode.auto_activate_on_game_launch.to_string(),
                ),
                (
                    "restore_on_game_exit",
                    settings.game_mode.restore_on_game_exit.to_string(),
                ),
            ],
            now,
        )?;

        Self::store_settings(
            &transaction,
            "ui",
            &[
                ("theme", settings.ui.theme.clone()),
                ("compact_mode", settings.ui.compact_mode.to_string()),
                (
                    "show_temperatures",
                    settings.ui.show_temperatures.to_string(),
                ),
                (
                    "graph_refresh_rate",
                    settings.ui.graph_refresh_rate.to_string(),
                ),
            ],
            now,
        )?;

        transaction.commit()?;
        Ok(settings)
    }

    fn store_settings(
        conn: &rusqlite::Connection,
        category: &str,
        settings: &[(&str, String)],
        now: i64,
    ) -> GamePilotResult<()> {
        for (key, value) in settings {
            conn.execute(
                r#"
                INSERT INTO settings_backup (category, key, value, created_at)
                VALUES (?, ?, ?, ?)
                ON CONFLICT(category, key) DO UPDATE SET
                    value = excluded.value,
                    created_at = excluded.created_at
                "#,
                params![category, key, value, now],
            )?;
        }
        Ok(())
    }

    fn apply_general_setting(settings: &mut GeneralSettings, key: &str, value: &str) {
        match key {
            "start_minimized" => settings.start_minimized = value.parse().unwrap_or(false),
            "start_with_windows" => settings.start_with_windows = value.parse().unwrap_or(false),
            "check_updates" => settings.check_updates = value.parse().unwrap_or(true),
            "language" => settings.language = value.to_string(),
            _ => {}
        }
    }

    fn apply_telemetry_setting(settings: &mut TelemetrySettings, key: &str, value: &str) {
        match key {
            "interval_ms" => settings.interval_ms = value.parse().unwrap_or(1000),
            "history_retention_days" => {
                settings.history_retention_days = value.parse().unwrap_or(30)
            }
            "enable_gpu_monitoring" => {
                settings.enable_gpu_monitoring = value.parse().unwrap_or(true)
            }
            "enable_network_monitoring" => {
                settings.enable_network_monitoring = value.parse().unwrap_or(false)
            }
            _ => {}
        }
    }

    fn apply_game_mode_setting(settings: &mut GameModeSettings, key: &str, value: &str) {
        match key {
            "enable_notifications" => settings.enable_notifications = value.parse().unwrap_or(true),
            "auto_activate_on_game_launch" => {
                settings.auto_activate_on_game_launch = value.parse().unwrap_or(true)
            }
            "restore_on_game_exit" => settings.restore_on_game_exit = value.parse().unwrap_or(true),
            _ => {}
        }
    }

    fn apply_ui_setting(settings: &mut UiSettings, key: &str, value: &str) {
        match key {
            "theme" => settings.theme = value.to_string(),
            "compact_mode" => settings.compact_mode = value.parse().unwrap_or(false),
            "show_temperatures" => settings.show_temperatures = value.parse().unwrap_or(true),
            "graph_refresh_rate" => settings.graph_refresh_rate = value.parse().unwrap_or(1000),
            _ => {}
        }
    }

    pub async fn get_performance_history(
        &self,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> GamePilotResult<Vec<PerformanceSession>> {
        let conn = self.db.get_conn();
        let limit = limit.unwrap_or(50) as i64;
        let offset = offset.unwrap_or(0) as i64;

        let mut stmt = conn.prepare(
            "SELECT * FROM performance_sessions ORDER BY started_at DESC LIMIT ? OFFSET ?",
        )?;

        let sessions = stmt
            .query_map(params![limit, offset], |row| {
                self.row_to_performance_session(row)
            })?
            .map(|r| r.map_err(GamePilotError::from))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(sessions)
    }

    pub async fn start_benchmark_session(
        &self,
        name: String,
        game_id: Option<String>,
        profile_id: Option<String>,
    ) -> GamePilotResult<PerformanceSession> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();

        let conn = self.db.get_conn();
        let active_session_exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM performance_sessions WHERE ended_at IS NULL)",
            [],
            |row| row.get(0),
        )?;
        if active_session_exists {
            return Err(GamePilotError::OperationFailed(
                "Bir benchmark oturumu zaten çalışıyor.".to_string(),
            ));
        }
        conn.execute(
            r#"
            INSERT INTO performance_sessions (id, name, game_id, profile_id, started_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
            params![id, name, game_id, profile_id, now],
        )?;

        Ok(PerformanceSession {
            id,
            name,
            description: None,
            game_id,
            profile_id,
            started_at: now,
            ended_at: None,
            duration_seconds: None,
            baseline_snapshot_id: None,
            final_snapshot_id: None,
            metrics_before: None,
            metrics_after: None,
            notes: None,
            created_at: now,
        })
    }

    pub async fn end_benchmark_session(
        &self,
        session_id: &str,
    ) -> GamePilotResult<PerformanceSession> {
        let conn = self.db.get_conn();
        let now = Utc::now().timestamp();

        // Get the session
        let mut session: PerformanceSession = conn.query_row(
            "SELECT * FROM performance_sessions WHERE id = ?",
            params![session_id],
            |row| self.row_to_performance_session(row),
        )?;

        let duration = now - session.started_at;

        conn.execute(
            "UPDATE performance_sessions SET ended_at = ?, duration_seconds = ? WHERE id = ?",
            params![now, duration, session_id],
        )?;

        session.ended_at = Some(now);
        session.duration_seconds = Some(duration);

        Ok(session)
    }

    pub async fn delete_performance_session(&self, session_id: &str) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        let affected = conn.execute(
            "DELETE FROM performance_sessions WHERE id = ?1 AND ended_at IS NOT NULL",
            params![session_id],
        )?;
        if affected > 0 {
            return Ok(());
        }
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM performance_sessions WHERE id = ?1)",
            params![session_id],
            |row| row.get(0),
        )?;
        if exists {
            return Err(GamePilotError::InvalidArgument(
                "Devam eden benchmark oturumu silinemez.".to_string(),
            ));
        }
        Err(GamePilotError::NotFound(
            "Performans oturumu bulunamadı.".to_string(),
        ))
    }

    // Pro Game Mode methods
    pub async fn get_game_mode_profiles(&self) -> GamePilotResult<Vec<GameModeProfile>> {
        let conn = self.db.get_conn();
        let mut stmt = conn.prepare("SELECT * FROM game_mode_profiles ORDER BY created_at DESC")?;

        let profiles = stmt
            .query_map([], |row| self.row_to_game_mode_profile(row))?
            .map(|r| r.map_err(GamePilotError::from))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(profiles)
    }

    pub async fn get_game_mode_profile(
        &self,
        profile_id: &str,
    ) -> GamePilotResult<GameModeProfile> {
        let conn = self.db.get_conn();
        conn.query_row(
            "SELECT * FROM game_mode_profiles WHERE id = ?",
            params![profile_id],
            |row| self.row_to_game_mode_profile(row),
        )
        .map_err(GamePilotError::from)
    }

    pub async fn get_pro_game_mode_profile(&self) -> GamePilotResult<GameModeProfile> {
        const MANAGED_PROFILE_ID: &str = "gamepilot-managed-pro-mode";
        {
            let conn = self.db.get_conn();
            let default_profile = conn
                .query_row(
                    "SELECT * FROM game_mode_profiles WHERE is_default = 1 ORDER BY created_at DESC LIMIT 1",
                    [],
                    |row| self.row_to_game_mode_profile(row),
                )
                .optional()?;
            if let Some(profile) = default_profile {
                return Ok(profile);
            }

            let now = Utc::now().timestamp();
            conn.execute(
                "INSERT OR IGNORE INTO game_mode_profiles (id, name, description, is_default, action_on_start, action_on_end, auto_activate, created_at, updated_at) VALUES (?, ?, ?, 1, 'ask', 'restore', 0, ?, ?)",
                params![
                    MANAGED_PROFILE_ID,
                    "GamePilot Pro Mode",
                    "Managed automatically by the Pro Game Mode switch",
                    now,
                    now
                ],
            )?;
        }
        self.get_game_mode_profile(MANAGED_PROFILE_ID).await
    }

    pub async fn get_active_game_mode_session(&self) -> GamePilotResult<Option<GameModeSession>> {
        let conn = self.db.get_conn();
        conn.query_row(
            "SELECT * FROM game_mode_sessions WHERE ended_at IS NULL ORDER BY started_at DESC LIMIT 1",
            [],
            |row| self.row_to_game_mode_session(row),
        )
        .optional()
        .map_err(GamePilotError::from)
    }

    pub async fn get_game_mode_session_actions(
        &self,
        session_id: &str,
    ) -> GamePilotResult<Vec<SessionAction>> {
        let conn = self.db.get_conn();
        let mut stmt = conn.prepare(
            "SELECT id, session_id, action_type, target_process, target_pid, previous_state, new_state, timestamp, success, error_message FROM session_actions WHERE session_id = ? ORDER BY timestamp, id"
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(SessionAction {
                id: row.get(0)?,
                session_id: row.get(1)?,
                action_type: row.get(2)?,
                target_process: row.get(3)?,
                target_pid: row.get(4)?,
                previous_state: row.get(5)?,
                new_state: row.get(6)?,
                timestamp: row.get(7)?,
                success: row.get::<_, i32>(8)? != 0,
                error_message: row.get(9)?,
            })
        })?;
        let actions = rows.map(|row| row.map_err(GamePilotError::from)).collect();
        actions
    }

    pub async fn record_game_mode_action(
        &self,
        mut action: SessionAction,
    ) -> GamePilotResult<SessionAction> {
        let conn = self.db.get_conn();
        conn.execute(
            "INSERT INTO session_actions (session_id, action_type, target_process, target_pid, previous_state, new_state, timestamp, success, error_message) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                action.session_id, action.action_type, action.target_process, action.target_pid,
                action.previous_state, action.new_state, action.timestamp, action.success as i32,
                action.error_message
            ],
        )?;
        action.id = Some(conn.last_insert_rowid());
        Ok(action)
    }

    pub async fn has_restore_action(
        &self,
        session_id: &str,
        pid: i32,
        previous_state: &str,
    ) -> GamePilotResult<bool> {
        let conn = self.db.get_conn();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM session_actions WHERE session_id = ? AND action_type = 'restore_priority' AND target_pid = ? AND previous_state = ? AND success = 1",
            params![session_id, pid, previous_state],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub async fn has_power_plan_restore_action(
        &self,
        session_id: &str,
        snapshot: &str,
    ) -> GamePilotResult<bool> {
        let conn = self.db.get_conn();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM session_actions WHERE session_id = ? AND action_type = 'restore_power_plan' AND previous_state = ? AND success = 1",
            params![session_id, snapshot],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub async fn update_game_mode_action(
        &self,
        id: i64,
        success: bool,
        new_state: Option<&str>,
        error_message: Option<&str>,
    ) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        conn.execute(
            "UPDATE session_actions SET success = ?, new_state = ?, error_message = ? WHERE id = ?",
            params![success as i32, new_state, error_message, id],
        )?;
        Ok(())
    }

    pub async fn create_game_mode_profile(
        &self,
        mut profile: GameModeProfile,
    ) -> GamePilotResult<GameModeProfile> {
        profile.id = Uuid::new_v4().to_string();
        profile.created_at = Utc::now().timestamp();
        profile.updated_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            INSERT INTO game_mode_profiles (id, name, description, is_default, action_on_start, action_on_end, auto_activate, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                profile.id, profile.name, profile.description, profile.is_default as i32,
                profile.action_on_start, profile.action_on_end, profile.auto_activate as i32,
                profile.created_at, profile.updated_at
            ],
        )?;

        // If this is set as default, unset others
        if profile.is_default {
            conn.execute(
                "UPDATE game_mode_profiles SET is_default = 0 WHERE id != ?",
                params![profile.id],
            )?;
        }

        Ok(profile)
    }

    pub async fn update_game_mode_profile(
        &self,
        mut profile: GameModeProfile,
    ) -> GamePilotResult<GameModeProfile> {
        profile.updated_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            UPDATE game_mode_profiles SET
                name = ?, description = ?, is_default = ?, action_on_start = ?,
                action_on_end = ?, auto_activate = ?, updated_at = ?
            WHERE id = ?
            "#,
            params![
                profile.name,
                profile.description,
                profile.is_default as i32,
                profile.action_on_start,
                profile.action_on_end,
                profile.auto_activate as i32,
                profile.updated_at,
                profile.id
            ],
        )?;

        if profile.is_default {
            conn.execute(
                "UPDATE game_mode_profiles SET is_default = 0 WHERE id != ?",
                params![profile.id],
            )?;
        }

        Ok(profile)
    }

    pub async fn delete_game_mode_profile(&self, id: &str) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        if conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM game_mode_sessions WHERE profile_id = ? AND ended_at IS NULL)",
            params![id],
            |row| row.get::<_, i32>(0),
        )? != 0
        {
            return Err(GamePilotError::OperationFailed(
                "Stop the active Game Mode session before deleting its profile".to_string(),
            ));
        }
        conn.execute("DELETE FROM game_mode_profiles WHERE id = ?", params![id])?;
        Ok(())
    }

    pub async fn start_game_mode_session(
        &self,
        profile_id: String,
        game_id: Option<String>,
    ) -> GamePilotResult<GameModeSession> {
        if self.get_active_game_mode_session().await?.is_some() {
            return Err(GamePilotError::OperationFailed(
                "A Pro Game Mode session is already active".to_string(),
            ));
        }
        self.get_game_mode_profile(&profile_id).await?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            INSERT INTO game_mode_sessions (id, profile_id, game_id, started_at)
            VALUES (?, ?, ?, ?)
            "#,
            params![id, profile_id, game_id, now],
        )?;

        Ok(GameModeSession {
            id,
            profile_id,
            game_id,
            started_at: now,
            ended_at: None,
            actions_taken: None,
            processes_affected: None,
            created_at: now,
        })
    }

    pub async fn end_game_mode_session(
        &self,
        session_id: &str,
    ) -> GamePilotResult<GameModeSession> {
        let conn = self.db.get_conn();
        let now = Utc::now().timestamp();

        let mut session: GameModeSession = conn.query_row(
            "SELECT * FROM game_mode_sessions WHERE id = ?",
            params![session_id],
            |row| self.row_to_game_mode_session(row),
        )?;

        if session.ended_at.is_none() {
            conn.execute(
                "UPDATE game_mode_sessions SET ended_at = ? WHERE id = ?",
                params![now, session_id],
            )?;
            session.ended_at = Some(now);
        }

        Ok(session)
    }

    pub async fn get_game_mode_rules(
        &self,
        profile_id: &str,
    ) -> GamePilotResult<Vec<ApplicationRule>> {
        let conn = self.db.get_conn();
        let mut stmt = conn.prepare(
            "SELECT * FROM application_rules WHERE profile_id = ? ORDER BY priority DESC",
        )?;

        let rules = stmt
            .query_map(params![profile_id], |row| self.row_to_application_rule(row))?
            .map(|r| r.map_err(GamePilotError::from))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(rules)
    }

    pub async fn create_game_mode_rule(
        &self,
        mut rule: ApplicationRule,
    ) -> GamePilotResult<ApplicationRule> {
        rule.id = Uuid::new_v4().to_string();
        rule.created_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            INSERT INTO application_rules (id, profile_id, process_name, exe_path, rule_type, match_type, priority, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                rule.id, rule.profile_id, rule.process_name, rule.exe_path,
                rule.rule_type, rule.match_type, rule.priority, rule.created_at
            ],
        )?;

        Ok(rule)
    }

    pub async fn update_game_mode_rule(
        &self,
        rule: ApplicationRule,
    ) -> GamePilotResult<ApplicationRule> {
        let conn = self.db.get_conn();
        conn.execute(
            r#"
            UPDATE application_rules SET
                profile_id = ?, process_name = ?, exe_path = ?, rule_type = ?,
                match_type = ?, priority = ?
            WHERE id = ?
            "#,
            params![
                rule.profile_id,
                rule.process_name,
                rule.exe_path,
                rule.rule_type,
                rule.match_type,
                rule.priority,
                rule.id
            ],
        )?;

        Ok(rule)
    }

    pub async fn delete_game_mode_rule(&self, id: &str) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        conn.execute("DELETE FROM application_rules WHERE id = ?", params![id])?;
        Ok(())
    }

    pub async fn get_protected_processes(&self) -> GamePilotResult<Vec<ProtectedProcess>> {
        let conn = self.db.get_conn();
        let mut stmt =
            conn.prepare("SELECT * FROM protected_processes ORDER BY created_at DESC")?;

        let processes = stmt
            .query_map([], |row| self.row_to_protected_process(row))?
            .map(|r| r.map_err(GamePilotError::from))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(processes)
    }

    pub async fn add_protected_process(
        &self,
        mut process: ProtectedProcess,
    ) -> GamePilotResult<ProtectedProcess> {
        process.id = Uuid::new_v4().to_string();
        process.created_at = Utc::now().timestamp();

        let conn = self.db.get_conn();
        conn.execute(
            r#"
            INSERT INTO protected_processes (id, process_name, exe_path, reason, is_system, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
            params![
                process.id, process.process_name, process.exe_path,
                process.reason, process.is_system as i32, process.created_at
            ],
        )?;

        Ok(process)
    }

    pub async fn remove_protected_process(&self, id: &str) -> GamePilotResult<()> {
        let conn = self.db.get_conn();
        conn.execute("DELETE FROM protected_processes WHERE id = ?", params![id])?;
        Ok(())
    }

    // Row mapping helpers
    fn row_to_profile(&self, row: &rusqlite::Row) -> rusqlite::Result<GameProfile> {
        Ok(GameProfile {
            id: row.get(0)?,
            game_id: row.get(1)?,
            name: row.get(2)?,
            description: row.get(3)?,
            cpu_priority: row.get(4)?,
            power_plan_guid: row.get(5)?,
            gpu_settings: row.get(6)?,
            memory_settings: row.get(7)?,
            network_settings: row.get(8)?,
            custom_args: row.get(9)?,
            env_vars: row.get(10)?,
            is_active: row.get::<_, i32>(11)? != 0,
            created_at: row.get(12)?,
            updated_at: row.get(13)?,
        })
    }

    fn row_to_performance_session(
        &self,
        row: &rusqlite::Row,
    ) -> rusqlite::Result<PerformanceSession> {
        Ok(PerformanceSession {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            game_id: row.get(3)?,
            profile_id: row.get(4)?,
            started_at: row.get(5)?,
            ended_at: row.get(6)?,
            duration_seconds: row.get(7)?,
            baseline_snapshot_id: row.get(8)?,
            final_snapshot_id: row.get(9)?,
            metrics_before: row.get(10)?,
            metrics_after: row.get(11)?,
            notes: row.get(12)?,
            created_at: row.get(13)?,
        })
    }

    fn row_to_game_mode_profile(&self, row: &rusqlite::Row) -> rusqlite::Result<GameModeProfile> {
        Ok(GameModeProfile {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            is_default: row.get::<_, i32>(3)? != 0,
            action_on_start: row.get(4)?,
            action_on_end: row.get(5)?,
            auto_activate: row.get::<_, i32>(6)? != 0,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
    }

    fn row_to_game_mode_session(&self, row: &rusqlite::Row) -> rusqlite::Result<GameModeSession> {
        Ok(GameModeSession {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            game_id: row.get(2)?,
            started_at: row.get(3)?,
            ended_at: row.get(4)?,
            actions_taken: row.get(5)?,
            processes_affected: row.get(6)?,
            created_at: row.get(7)?,
        })
    }

    fn row_to_application_rule(&self, row: &rusqlite::Row) -> rusqlite::Result<ApplicationRule> {
        Ok(ApplicationRule {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            process_name: row.get(2)?,
            exe_path: row.get(3)?,
            rule_type: row.get(4)?,
            match_type: row.get(5)?,
            priority: row.get(6)?,
            created_at: row.get(7)?,
        })
    }

    fn row_to_protected_process(&self, row: &rusqlite::Row) -> rusqlite::Result<ProtectedProcess> {
        Ok(ProtectedProcess {
            id: row.get(0)?,
            process_name: row.get(1)?,
            exe_path: row.get(2)?,
            reason: row.get(3)?,
            is_system: row.get::<_, i32>(4)? != 0,
            created_at: row.get(5)?,
        })
    }
}
