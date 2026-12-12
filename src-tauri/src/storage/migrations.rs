use anyhow::Result;
use rusqlite::Connection;

pub fn run_migrations(conn: &Connection) -> Result<()> {
    let migrations = vec![
        // Migration 1: Core tables
        r#"
        CREATE TABLE IF NOT EXISTS games (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            executable_name TEXT NOT NULL,
            executable_path TEXT,
            install_path TEXT,
            launcher TEXT,
            detection_method TEXT,
            last_detected_at INTEGER,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
        );

        CREATE TABLE IF NOT EXISTS game_profiles (
            id TEXT PRIMARY KEY,
            game_id TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT,
            cpu_priority TEXT NOT NULL DEFAULT 'normal',
            power_plan_guid TEXT,
            gpu_settings TEXT,
            memory_settings TEXT,
            network_settings TEXT,
            custom_args TEXT,
            env_vars TEXT,
            is_active INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_game_profiles_game_id ON game_profiles(game_id);
        "#,
        // Migration 2: System and process snapshots
        r#"
        CREATE TABLE IF NOT EXISTS system_snapshots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp INTEGER NOT NULL,
            cpu_usage REAL NOT NULL,
            cpu_temp REAL,
            cpu_freq REAL,
            ram_total INTEGER NOT NULL,
            ram_used INTEGER NOT NULL,
            ram_available INTEGER NOT NULL,
            gpu_usage REAL,
            gpu_temp REAL,
            gpu_vram_total INTEGER,
            gpu_vram_used INTEGER,
            gpu_vram_available INTEGER,
            disk_read_bytes INTEGER,
            disk_write_bytes INTEGER,
            net_recv_bytes INTEGER,
            net_sent_bytes INTEGER
        );

        CREATE INDEX IF NOT EXISTS idx_system_snapshots_timestamp ON system_snapshots(timestamp);

        CREATE TABLE IF NOT EXISTS process_snapshots (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            timestamp INTEGER NOT NULL,
            pid INTEGER NOT NULL,
            name TEXT NOT NULL,
            exe_path TEXT,
            cpu_usage REAL NOT NULL,
            ram_usage INTEGER NOT NULL,
            vram_usage INTEGER,
            read_bytes INTEGER,
            write_bytes INTEGER,
            thread_count INTEGER,
            handle_count INTEGER,
            priority_class TEXT,
            is_game INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX IF NOT EXISTS idx_process_snapshots_timestamp ON process_snapshots(timestamp);
        CREATE INDEX IF NOT EXISTS idx_process_snapshots_pid ON process_snapshots(pid);
        "#,
        // Migration 3: Settings and backups
        r#"
        CREATE TABLE IF NOT EXISTS settings_backup (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category TEXT NOT NULL,
            key TEXT NOT NULL,
            value TEXT NOT NULL,
            previous_value TEXT,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_settings_backup_category_key ON settings_backup(category, key);

        CREATE TABLE IF NOT EXISTS hardware_devices (
            id TEXT PRIMARY KEY,
            device_type TEXT NOT NULL,
            name TEXT NOT NULL,
            manufacturer TEXT,
            model TEXT,
            serial_number TEXT,
            driver_version TEXT,
            device_id TEXT,
            pnp_device_id TEXT,
            capabilities TEXT,
            first_seen_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            last_seen_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            is_active INTEGER NOT NULL DEFAULT 1
        );

        CREATE INDEX IF NOT EXISTS idx_hardware_devices_type ON hardware_devices(device_type);
        "#,
        // Migration 4: Performance sessions
        r#"
        CREATE TABLE IF NOT EXISTS performance_sessions (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT,
            game_id TEXT,
            profile_id TEXT,
            started_at INTEGER NOT NULL,
            ended_at INTEGER,
            duration_seconds INTEGER,
            baseline_snapshot_id INTEGER,
            final_snapshot_id INTEGER,
            metrics_before TEXT,
            metrics_after TEXT,
            notes TEXT,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE SET NULL,
            FOREIGN KEY (profile_id) REFERENCES game_profiles(id) ON DELETE SET NULL
        );

        CREATE INDEX IF NOT EXISTS idx_performance_sessions_started_at ON performance_sessions(started_at);
        "#,
        // Migration 5: Pro Game Mode
        r#"
        CREATE TABLE IF NOT EXISTS game_mode_profiles (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT,
            is_default INTEGER NOT NULL DEFAULT 0,
            action_on_start TEXT NOT NULL DEFAULT 'ask',
            action_on_end TEXT NOT NULL DEFAULT 'restore',
            auto_activate INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            updated_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
        );

        CREATE TABLE IF NOT EXISTS application_rules (
            id TEXT PRIMARY KEY,
            profile_id TEXT NOT NULL,
            process_name TEXT NOT NULL,
            exe_path TEXT,
            rule_type TEXT NOT NULL DEFAULT 'close',
            match_type TEXT NOT NULL DEFAULT 'exact',
            priority INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            FOREIGN KEY (profile_id) REFERENCES game_mode_profiles(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_application_rules_profile_id ON application_rules(profile_id);

        CREATE TABLE IF NOT EXISTS protected_processes (
            id TEXT PRIMARY KEY,
            process_name TEXT NOT NULL,
            exe_path TEXT,
            reason TEXT,
            is_system INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
        );

        CREATE INDEX IF NOT EXISTS idx_protected_processes_name ON protected_processes(process_name);

        CREATE TABLE IF NOT EXISTS game_mode_sessions (
            id TEXT PRIMARY KEY,
            profile_id TEXT NOT NULL,
            game_id TEXT,
            started_at INTEGER NOT NULL,
            ended_at INTEGER,
            actions_taken TEXT,
            processes_affected TEXT,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            FOREIGN KEY (profile_id) REFERENCES game_mode_profiles(id) ON DELETE CASCADE,
            FOREIGN KEY (game_id) REFERENCES games(id) ON DELETE SET NULL
        );

        CREATE INDEX IF NOT EXISTS idx_game_mode_sessions_started_at ON game_mode_sessions(started_at);

        CREATE TABLE IF NOT EXISTS session_actions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            session_id TEXT NOT NULL,
            action_type TEXT NOT NULL,
            target_process TEXT NOT NULL,
            target_pid INTEGER,
            previous_state TEXT,
            new_state TEXT,
            timestamp INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
            success INTEGER NOT NULL DEFAULT 1,
            error_message TEXT,
            FOREIGN KEY (session_id) REFERENCES game_mode_sessions(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_session_actions_session_id ON session_actions(session_id);
        "#,
        // Migration 6: User-managed pre-game checklist
        r#"
        CREATE TABLE IF NOT EXISTS pre_game_checklist (
            id TEXT PRIMARY KEY,
            label TEXT NOT NULL,
            position INTEGER NOT NULL,
            is_checked INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
        );
        CREATE INDEX IF NOT EXISTS idx_pre_game_checklist_position ON pre_game_checklist(position);
        "#,
    ];

    for migration in migrations {
        conn.execute_batch(migration)?;
    }

    ensure_game_column(conn, "launch_target_kind", "TEXT NOT NULL DEFAULT 'exe'")?;
    ensure_game_column(conn, "launcher_game_id", "TEXT")?;
    ensure_game_column(conn, "launch_args_json", "TEXT NOT NULL DEFAULT '[]'")?;
    ensure_game_column(conn, "working_directory", "TEXT")?;
    ensure_game_column(conn, "is_favorite", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_game_column(conn, "tags_json", "TEXT NOT NULL DEFAULT '[]'")?;
    ensure_game_column(conn, "notes", "TEXT")?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_games_launcher_identity ON games(launcher, launcher_game_id) WHERE launcher_game_id IS NOT NULL;",
    )?;

    Ok(())
}

fn ensure_game_column(conn: &Connection, column: &str, definition: &str) -> Result<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('games') WHERE name = ?1)",
        [column],
        |row| row.get(0),
    )?;
    if !exists {
        conn.execute_batch(&format!(
            "ALTER TABLE games ADD COLUMN {column} {definition};"
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_migrations;
    use rusqlite::Connection;

    #[test]
    fn migrations_are_idempotent_and_create_checklist_storage() {
        let connection = Connection::open_in_memory().expect("create in-memory database");
        run_migrations(&connection).expect("apply initial schema");
        run_migrations(&connection).expect("reapply schema safely");
        let table_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'pre_game_checklist'",
                [],
                |row| row.get(0),
            )
            .expect("query checklist table");
        assert_eq!(table_count, 1);

        let launcher_column_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name IN ('launch_target_kind', 'launcher_game_id')",
                [],
                |row| row.get(0),
            )
            .expect("query launcher target columns");
        assert_eq!(launcher_column_count, 2);

        let library_metadata_column_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name IN ('launch_args_json', 'working_directory', 'is_favorite', 'tags_json', 'notes')",
                [],
                |row| row.get(0),
            )
            .expect("query library metadata columns");
        assert_eq!(library_metadata_column_count, 5);
    }
}
