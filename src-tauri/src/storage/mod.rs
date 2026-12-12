use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::Manager;

pub mod migrations;
pub mod models;

use migrations::run_migrations;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub async fn init(app_handle: &tauri::AppHandle) -> Result<()> {
        let app_dir = app_handle
            .path()
            .app_data_dir()
            .expect("Failed to get app data directory");

        std::fs::create_dir_all(&app_dir)?;

        let db_path = app_dir.join("gamepilot.db");

        let conn = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
        )?;

        // Enable WAL mode for better concurrency
        // journal_mode returns a row, so use pragma_update rather than execute.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;

        // Migrations use IF NOT EXISTS, so rerun them to repair a previously
        // created-but-uninitialized database as well as to apply schema safely.
        run_migrations(&conn)?;

        // Store connection in app state
        app_handle.manage(Database {
            conn: Arc::new(Mutex::new(conn)),
        });

        Ok(())
    }

    pub fn get_conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }
}
