use crate::game_mode::{self, GameModeRuntime};
use crate::process::ProcessManager;
use crate::profiles::ProfileManager;
use crate::startup::{self, StartupPolicy};
use crate::storage::Database;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager};

const TRAY_ID: &str = "gamepilot-app";

pub fn register_pro_mode_tray(
    app: &App,
    db: Database,
    process_manager: ProcessManager,
    _pro_enabled: bool,
) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open GamePilot", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Turn off Pro Game Mode", true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", "Exit GamePilot", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &stop, &exit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .expect("GamePilot must have a default window icon");
    let menu_db = db;
    let menu_processes = process_manager;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "stop" => {
                let app = app.clone();
                let db = menu_db.clone();
                let processes = menu_processes.clone();
                tauri::async_runtime::spawn(async move {
                    stop_pro_mode_from_tray(app, db, processes).await;
                });
            }
            "exit" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    Ok(())
}

pub fn set_mode_tray_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let tray = app
        .tray_by_id(TRAY_ID)
        .ok_or_else(|| "GamePilot tray icon is unavailable".to_string())?;
    tray.set_visible(visible)
        .map_err(|error| format!("Could not update tray icon visibility: {error}"))
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

async fn stop_pro_mode_from_tray(app: AppHandle, db: Database, process_manager: ProcessManager) {
    let profiles = match ProfileManager::new(&db) {
        Ok(profiles) => profiles,
        Err(error) => {
            tracing::error!("Could not open Pro Game Mode state from tray: {error}");
            show_main_window(&app);
            return;
        }
    };
    match profiles.get_active_game_mode_session().await {
        Ok(Some(session)) => {
            if let Err(error) = game_mode::end_session(&db, &process_manager, &session.id).await {
                tracing::error!("Could not restore Pro Game Mode settings from tray: {error}");
                show_main_window(&app);
                return;
            }
        }
        Ok(None) => {}
        Err(error) => {
            tracing::error!("Could not read Pro Game Mode state from tray: {error}");
            show_main_window(&app);
            return;
        }
    }

    app.state::<GameModeRuntime>().set_enabled(false);
    match profiles.get_settings().await {
        Ok(settings) => {
            if let Err(error) = startup::reconcile_startup(StartupPolicy {
                general_autostart: settings.general.start_with_windows,
                pro_resume: false,
            }) {
                tracing::error!(
                    "Could not reconcile GamePilot startup after stopping Pro Mode: {error}"
                );
                show_main_window(&app);
                return;
            }
        }
        Err(error) => {
            tracing::error!("Could not read settings while stopping Pro Mode: {error}");
            show_main_window(&app);
            return;
        }
    }

    app.state::<GameModeRuntime>().set_enabled(false);
    if let Err(error) = set_mode_tray_visible(&app, true) {
        tracing::warn!("Could not ensure the GamePilot tray icon remains visible: {error}");
    }
    show_main_window(&app);
}
