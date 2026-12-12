use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::game_mode::{self, GameModeRuntime};
use crate::process::ProcessManager;
use crate::profiles::ProfileManager;
use crate::startup;
use crate::storage::{models::*, Database};
use crate::tray;
use tauri::{AppHandle, Manager, State};

async fn reconcile_startup_policy(
    profiles: &ProfileManager,
    pro_resume: bool,
) -> GamePilotResult<()> {
    let settings = profiles.get_settings().await?;
    startup::reconcile_startup(startup::StartupPolicy {
        general_autostart: settings.general.start_with_windows,
        pro_resume,
    })
    .map_err(GamePilotError::OperationFailed)
}

#[tauri::command]
pub async fn get_game_profiles(
    db: State<'_, Database>,
    game_id: Option<String>,
) -> GamePilotResult<Vec<GameProfile>> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_profiles(game_id).await
}

#[tauri::command]
pub async fn create_game_profile(
    db: State<'_, Database>,
    profile: GameProfile,
) -> GamePilotResult<GameProfile> {
    let mgr = ProfileManager::new(&db)?;
    mgr.create_profile(profile).await
}

#[tauri::command]
pub async fn update_game_profile(
    db: State<'_, Database>,
    profile: GameProfile,
) -> GamePilotResult<GameProfile> {
    let mgr = ProfileManager::new(&db)?;
    mgr.update_profile(profile).await
}

#[tauri::command]
pub async fn delete_game_profile(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let mgr = ProfileManager::new(&db)?;
    mgr.delete_profile(&id).await
}

#[tauri::command]
pub async fn apply_game_profile(
    db: State<'_, Database>,
    manager: State<'_, ProcessManager>,
    profile_id: String,
) -> GamePilotResult<String> {
    let mgr = ProfileManager::new(&db)?;
    mgr.apply_profile(&profile_id, &manager).await
}

#[tauri::command]
pub async fn get_settings(db: State<'_, Database>) -> GamePilotResult<Settings> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_settings().await
}

#[tauri::command]
pub async fn update_settings(
    db: State<'_, Database>,
    settings: Settings,
) -> GamePilotResult<Settings> {
    let mgr = ProfileManager::new(&db)?;
    let previous = mgr.get_settings().await?;
    let startup_changed =
        settings.general.start_with_windows != previous.general.start_with_windows;
    let pro_resume = mgr.get_active_game_mode_session().await?.is_some();
    if startup_changed {
        startup::reconcile_startup(startup::StartupPolicy {
            general_autostart: settings.general.start_with_windows,
            pro_resume,
        })
        .map_err(GamePilotError::OperationFailed)?;
    }

    match mgr.update_settings(settings).await {
        Ok(updated) => Ok(updated),
        Err(error) => {
            if startup_changed {
                if let Err(rollback_error) = startup::reconcile_startup(startup::StartupPolicy {
                    general_autostart: previous.general.start_with_windows,
                    pro_resume,
                }) {
                    tracing::error!(
                        "Could not restore startup policy after settings save failed: {rollback_error}"
                    );
                }
            }
            Err(error)
        }
    }
}

// Stubs for performance history and benchmark
#[tauri::command]
pub async fn get_performance_history(
    db: State<'_, Database>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> GamePilotResult<Vec<PerformanceSession>> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_performance_history(limit, offset).await
}

#[tauri::command]
pub async fn start_benchmark_session(
    db: State<'_, Database>,
    name: String,
    game_id: Option<String>,
    profile_id: Option<String>,
) -> GamePilotResult<PerformanceSession> {
    let mgr = ProfileManager::new(&db)?;
    mgr.start_benchmark_session(name, game_id, profile_id).await
}

#[tauri::command]
pub async fn end_benchmark_session(
    db: State<'_, Database>,
    session_id: String,
) -> GamePilotResult<PerformanceSession> {
    let mgr = ProfileManager::new(&db)?;
    mgr.end_benchmark_session(&session_id).await
}

#[tauri::command]
pub async fn delete_performance_session(
    db: State<'_, Database>,
    session_id: String,
) -> GamePilotResult<()> {
    let mgr = ProfileManager::new(&db)?;
    mgr.delete_performance_session(&session_id).await
}

// Stubs for Pro Game Mode
#[tauri::command]
pub async fn get_game_mode_profiles(
    db: State<'_, Database>,
) -> GamePilotResult<Vec<GameModeProfile>> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_game_mode_profiles().await
}

#[tauri::command]
pub async fn create_game_mode_profile(
    db: State<'_, Database>,
    profile: GameModeProfile,
) -> GamePilotResult<GameModeProfile> {
    let mgr = ProfileManager::new(&db)?;
    mgr.create_game_mode_profile(profile).await
}

#[tauri::command]
pub async fn update_game_mode_profile(
    db: State<'_, Database>,
    profile: GameModeProfile,
) -> GamePilotResult<GameModeProfile> {
    let mgr = ProfileManager::new(&db)?;
    mgr.update_game_mode_profile(profile).await
}

#[tauri::command]
pub async fn delete_game_mode_profile(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let mgr = ProfileManager::new(&db)?;
    mgr.delete_game_mode_profile(&id).await
}

#[tauri::command]
pub async fn preview_pro_game_mode_close_targets(
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
) -> GamePilotResult<Vec<GameModeCloseTarget>> {
    let profiles = ProfileManager::new(&db)?;
    let profile = profiles.get_pro_game_mode_profile().await?;
    game_mode::preview_close_targets(&db, &process_manager, &profile.id).await
}

#[tauri::command]
pub async fn get_pro_game_mode_startup_status(db: State<'_, Database>) -> GamePilotResult<bool> {
    let profiles = ProfileManager::new(&db)?;
    if profiles.get_active_game_mode_session().await?.is_none() {
        return Ok(false);
    }
    startup::has_pro_mode_startup().map_err(GamePilotError::OperationFailed)
}

#[tauri::command]
pub async fn set_pro_game_mode_enabled(
    app: AppHandle,
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
    enabled: bool,
    confirmed_targets: Vec<GameModeCloseTarget>,
) -> GamePilotResult<Option<GameModeSession>> {
    let profiles = ProfileManager::new(&db)?;
    if enabled {
        if let Some(session) = profiles.get_active_game_mode_session().await? {
            reconcile_startup_policy(&profiles, true).await?;
            app.state::<GameModeRuntime>().set_enabled(true);
            let _ = tray::set_mode_tray_visible(&app, true);
            return Ok(Some(session));
        }

        let profile = profiles.get_pro_game_mode_profile().await?;
        reconcile_startup_policy(&profiles, true).await?;
        match game_mode::start_session(&db, &process_manager, profile.id, None, confirmed_targets)
            .await
        {
            Ok(session) => {
                app.state::<GameModeRuntime>().set_enabled(true);
                let _ = tray::set_mode_tray_visible(&app, true);
                Ok(Some(session))
            }
            Err(error) => {
                if let Err(reconcile_error) = reconcile_startup_policy(&profiles, false).await {
                    tracing::error!("Could not restore startup policy after Pro Game Mode start failed: {reconcile_error}");
                }
                Err(error)
            }
        }
    } else {
        let ended = if let Some(session) = profiles.get_active_game_mode_session().await? {
            Some(game_mode::end_session(&db, &process_manager, &session.id).await?)
        } else {
            None
        };
        app.state::<GameModeRuntime>().set_enabled(false);
        reconcile_startup_policy(&profiles, false).await?;
        let _ = tray::set_mode_tray_visible(&app, true);
        Ok(ended)
    }
}

#[tauri::command]
pub async fn start_game_mode_session(
    app: AppHandle,
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
    profile_id: String,
    game_id: Option<String>,
    confirmed_targets: Vec<GameModeCloseTarget>,
) -> GamePilotResult<GameModeSession> {
    let profiles = ProfileManager::new(&db)?;
    reconcile_startup_policy(&profiles, true).await?;
    match game_mode::start_session(
        &db,
        &process_manager,
        profile_id,
        game_id,
        confirmed_targets,
    )
    .await
    {
        Ok(session) => {
            app.state::<GameModeRuntime>().set_enabled(true);
            let _ = tray::set_mode_tray_visible(&app, true);
            Ok(session)
        }
        Err(error) => {
            if let Err(reconcile_error) = reconcile_startup_policy(&profiles, false).await {
                tracing::error!("Could not restore startup policy after Pro session start failed: {reconcile_error}");
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn end_game_mode_session(
    app: AppHandle,
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
    session_id: String,
) -> GamePilotResult<GameModeSession> {
    let ended = game_mode::end_session(&db, &process_manager, &session_id).await?;
    let profiles = ProfileManager::new(&db)?;
    app.state::<GameModeRuntime>().set_enabled(false);
    reconcile_startup_policy(&profiles, false).await?;
    let _ = tray::set_mode_tray_visible(&app, true);
    Ok(ended)
}

#[tauri::command]
pub async fn preview_game_mode_close_targets(
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
    profile_id: String,
) -> GamePilotResult<Vec<GameModeCloseTarget>> {
    game_mode::preview_close_targets(&db, &process_manager, &profile_id).await
}

#[tauri::command]
pub async fn get_active_game_mode_session(
    db: State<'_, Database>,
) -> GamePilotResult<Option<GameModeSession>> {
    ProfileManager::new(&db)?
        .get_active_game_mode_session()
        .await
}

#[tauri::command]
pub async fn get_game_mode_session_actions(
    db: State<'_, Database>,
    session_id: String,
) -> GamePilotResult<Vec<SessionAction>> {
    ProfileManager::new(&db)?
        .get_game_mode_session_actions(&session_id)
        .await
}

#[tauri::command]
pub async fn sync_game_mode(
    db: State<'_, Database>,
    process_manager: State<'_, ProcessManager>,
) -> GamePilotResult<()> {
    game_mode::reconcile_active_session(&db, &process_manager).await
}

#[tauri::command]
pub async fn get_game_mode_rules(
    db: State<'_, Database>,
    profile_id: String,
) -> GamePilotResult<Vec<ApplicationRule>> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_game_mode_rules(&profile_id).await
}

#[tauri::command]
pub async fn create_game_mode_rule(
    db: State<'_, Database>,
    rule: ApplicationRule,
) -> GamePilotResult<ApplicationRule> {
    let mgr = ProfileManager::new(&db)?;
    mgr.create_game_mode_rule(rule).await
}

#[tauri::command]
pub async fn update_game_mode_rule(
    db: State<'_, Database>,
    rule: ApplicationRule,
) -> GamePilotResult<ApplicationRule> {
    let mgr = ProfileManager::new(&db)?;
    mgr.update_game_mode_rule(rule).await
}

#[tauri::command]
pub async fn delete_game_mode_rule(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let mgr = ProfileManager::new(&db)?;
    mgr.delete_game_mode_rule(&id).await
}

#[tauri::command]
pub async fn get_protected_processes(
    db: State<'_, Database>,
) -> GamePilotResult<Vec<ProtectedProcess>> {
    let mgr = ProfileManager::new(&db)?;
    mgr.get_protected_processes().await
}

#[tauri::command]
pub async fn add_protected_process(
    db: State<'_, Database>,
    process: ProtectedProcess,
) -> GamePilotResult<ProtectedProcess> {
    let mgr = ProfileManager::new(&db)?;
    mgr.add_protected_process(process).await
}

#[tauri::command]
pub async fn remove_protected_process(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let mgr = ProfileManager::new(&db)?;
    mgr.remove_protected_process(&id).await
}
