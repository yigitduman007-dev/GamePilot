#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod commands;
mod error;
mod game_detection;
mod game_mode;
mod power;
mod process;
mod profiles;
mod startup;
mod storage;
mod telemetry;
mod tray;
mod windows;

use commands::*;
use game_mode::GameModeRuntime;
use process::ProcessManager;
use profiles::ProfileManager;
use storage::Database;
use tauri::Manager;
use telemetry::SystemTelemetry;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        // .plugin(tauri_plugin_updater::init())
        // .plugin(tauri_plugin_global_shortcut::init())
        .setup(|app| {
            // Complete initialization before the frontend can invoke database commands.
            tauri::async_runtime::block_on(Database::init(app.handle()))?;
            let telemetry = SystemTelemetry::new()?;
            telemetry.start_cpu_temperature_provider(app.handle());
            app.manage(telemetry);
            app.manage(ProcessManager::new()?);
            app.manage(GameModeRuntime::default());

            let db = app.state::<Database>().inner().clone();
            let processes = app.state::<ProcessManager>().inner().clone();
            let profiles = ProfileManager::new(&db)?;
            let settings = tauri::async_runtime::block_on(profiles.get_settings())?;
            let active_session =
                tauri::async_runtime::block_on(profiles.get_active_game_mode_session())?;
            let mut mode_enabled = active_session.is_some();
            let desired_startup = startup::StartupPolicy {
                general_autostart: settings.general.start_with_windows,
                pro_resume: mode_enabled,
            };
            if let Err(error) = startup::reconcile_startup(desired_startup) {
                tracing::warn!("Could not reconcile GamePilot startup state: {error}");
                if mode_enabled {
                    if let Err(recovery_error) = tauri::async_runtime::block_on(
                        game_mode::recover_abandoned_session(&db, &processes),
                    ) {
                        tracing::warn!(
                            "Pro Game Mode recovery will remain available: {recovery_error}"
                        );
                    } else {
                        mode_enabled = false;
                    }
                }
            }

            app.state::<GameModeRuntime>().set_enabled(mode_enabled);
            tray::register_pro_mode_tray(app, db.clone(), processes.clone(), mode_enabled)?;

            let background_start = std::env::args().any(|arg| arg == "--background");
            if let Some(window) = app.get_webview_window("main") {
                if background_start && (mode_enabled || settings.general.start_minimized) {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                }
            }

            let monitor_db = db.clone();
            let monitor_processes = processes.clone();
            let monitor_runtime = app.state::<GameModeRuntime>().inner().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    monitor_runtime.wait_until_enabled().await;
                    if let Err(error) =
                        game_mode::reconcile_active_session(&monitor_db, &monitor_processes).await
                    {
                        tracing::warn!("Pro Game Mode reconciliation failed: {error}");
                    }
                    monitor_runtime
                        .wait_while_enabled(std::time::Duration::from_secs(3))
                        .await;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.app_handle().state::<GameModeRuntime>().is_enabled() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // System info
            get_system_info,
            // Telemetry
            get_cpu_usage,
            get_ram_usage,
            get_gpu_usage,
            get_system_snapshot,
            // Process management
            get_process_list,
            set_process_priority,
            open_task_manager,
            get_process_details,
            // Power management
            get_power_plans,
            get_active_power_plan,
            set_power_plan,
            // Game detection
            scan_games,
            get_running_games,
            discover_library_games,
            import_library_games,
            list_library_games,
            save_library_game,
            delete_library_game,
            launch_library_game,
            get_library_game_disk_space,
            open_library_game_folder,
            get_display_confirmation_info,
            // Pre-game checklist
            get_checklist_items,
            save_checklist_item,
            set_checklist_item_checked,
            reorder_checklist_items,
            delete_checklist_item,
            open_windows_update,
            // Profiles
            get_game_profiles,
            create_game_profile,
            update_game_profile,
            delete_game_profile,
            apply_game_profile,
            // Settings
            get_settings,
            update_settings,
            // Performance history
            get_performance_history,
            start_benchmark_session,
            end_benchmark_session,
            delete_performance_session,
            // Pro Game Mode
            preview_pro_game_mode_close_targets,
            get_pro_game_mode_startup_status,
            set_pro_game_mode_enabled,
            get_game_mode_profiles,
            create_game_mode_profile,
            update_game_mode_profile,
            delete_game_mode_profile,
            start_game_mode_session,
            end_game_mode_session,
            preview_game_mode_close_targets,
            get_active_game_mode_session,
            get_game_mode_session_actions,
            sync_game_mode,
            get_game_mode_rules,
            create_game_mode_rule,
            update_game_mode_rule,
            delete_game_mode_rule,
            get_protected_processes,
            add_protected_process,
            remove_protected_process,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main() {
    run();
}
