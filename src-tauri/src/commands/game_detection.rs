use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::game_detection::GameDetector;
use crate::storage::{models::*, Database};
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::State;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory4, IDXGIOutput6,
};
use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

#[tauri::command]
pub async fn scan_games(db: State<'_, Database>) -> GamePilotResult<GameDetectionResult> {
    let detector = GameDetector::new(&db)?;
    let result = detector.scan_installed_games().await?;
    Ok(result)
}

#[tauri::command]
pub async fn discover_library_games() -> Vec<GameDiscoveryCandidate> {
    crate::game_detection::launcher_discovery::discover_installed_games()
}

#[tauri::command]
pub async fn import_library_games(
    db: State<'_, Database>,
    candidate_ids: Vec<String>,
) -> GamePilotResult<Vec<Game>> {
    if candidate_ids.is_empty() || candidate_ids.len() > 100 {
        return Err(GamePilotError::InvalidArgument(
            "Bir ile 100 arasında oyun seçin.".to_string(),
        ));
    }
    let candidates = crate::game_detection::launcher_discovery::discover_installed_games();
    let selected_candidates: Vec<&GameDiscoveryCandidate> = candidate_ids
        .iter()
        .map(|candidate_id| {
            candidates
                .iter()
                .find(|candidate| candidate.id == *candidate_id)
                .ok_or_else(|| {
                    GamePilotError::NotFound(
                        "Seçilen oyun başlatıcıda bulunamadı; yeniden tara.".to_string(),
                    )
                })
        })
        .collect::<GamePilotResult<Vec<_>>>()?;
    let mut conn = db.get_conn();
    let transaction = conn.transaction()?;
    let mut imported = Vec::new();
    for candidate in selected_candidates {
        imported.push(persist_discovered_candidate(&transaction, candidate)?);
    }
    transaction.commit()?;
    Ok(imported)
}

#[tauri::command]
pub async fn get_running_games(db: State<'_, Database>) -> GamePilotResult<GameDetectionResult> {
    let detector = GameDetector::new(&db)?;
    let result = detector.get_running_games().await?;
    Ok(result)
}

#[tauri::command]
pub async fn list_library_games(db: State<'_, Database>) -> GamePilotResult<Vec<Game>> {
    let conn = db.get_conn();
    let mut statement = conn.prepare(
        "SELECT id, name, executable_name, executable_path, install_path, launcher, detection_method, launch_target_kind, launcher_game_id, launch_args_json, working_directory, is_favorite, tags_json, notes, last_detected_at, created_at FROM games ORDER BY name COLLATE NOCASE",
    )?;
    let rows = statement.query_map([], game_from_row)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(GamePilotError::from)
}

#[tauri::command]
pub async fn save_library_game(
    db: State<'_, Database>,
    id: Option<String>,
    name: String,
    executable_path: Option<String>,
    override_executable: Option<bool>,
    restore_launcher: Option<bool>,
    launcher: Option<String>,
    launch_args: Option<Vec<String>>,
    working_directory: Option<String>,
    is_favorite: Option<bool>,
    tags: Option<Vec<String>>,
    notes: Option<String>,
) -> GamePilotResult<Game> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(GamePilotError::InvalidArgument(
            "Oyun adı boş olamaz ve 100 karakteri aşamaz.".to_string(),
        ));
    }
    let override_executable = override_executable.unwrap_or(false);
    let restore_launcher = restore_launcher.unwrap_or(false);
    if override_executable && restore_launcher {
        return Err(GamePilotError::InvalidArgument(
            "Choose either a custom executable or the launcher target, not both.".to_string(),
        ));
    }
    let canonical_path = if override_executable {
        executable_path
            .as_deref()
            .filter(|path| !path.trim().is_empty())
            .map(validate_executable)
            .transpose()?
    } else {
        None
    };
    if override_executable && canonical_path.is_none() {
        return Err(GamePilotError::InvalidArgument(
            "Seçili EXE yolu boş olamaz.".to_string(),
        ));
    }
    let executable_name = canonical_path
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string();
    let install_path = canonical_path
        .as_ref()
        .and_then(|path| path.parent())
        .map(|parent| parent.to_string_lossy().to_string());
    let launch_args = launch_args.unwrap_or_default();
    if launch_args.len() > 128
        || launch_args
            .iter()
            .any(|arg| arg.len() > 4096 || arg.contains('\0'))
    {
        return Err(GamePilotError::InvalidArgument(
            "Başlatma argümanları çok uzun.".to_string(),
        ));
    }
    let launch_args_json = serde_json::to_string(&launch_args)
        .map_err(|error| GamePilotError::InvalidArgument(error.to_string()))?;
    let working_directory = working_directory
        .filter(|path| !path.trim().is_empty())
        .map(|path| {
            let canonical = std::fs::canonicalize(&path).map_err(|error| {
                GamePilotError::InvalidArgument(format!("Çalışma klasörü geçersiz: {error}"))
            })?;
            if !canonical.is_dir() {
                return Err(GamePilotError::InvalidArgument(
                    "Çalışma yolu bir klasör değil.".to_string(),
                ));
            }
            Ok(canonical.to_string_lossy().to_string())
        })
        .transpose()?;
    let tags: Vec<String> = tags
        .unwrap_or_default()
        .into_iter()
        .map(|tag| tag.trim().chars().take(40).collect::<String>())
        .filter(|tag| !tag.is_empty())
        .take(30)
        .collect();
    let tags_json = serde_json::to_string(&tags)
        .map_err(|error| GamePilotError::InvalidArgument(error.to_string()))?;
    let notes = notes.map(|value| value.chars().take(4000).collect::<String>());
    let mut conn = db.get_conn();
    let existing_for_path: Option<String> = if let Some(path) = canonical_path.as_ref() {
        conn.query_row(
            "SELECT id FROM games WHERE lower(executable_path) = lower(?1) LIMIT 1",
            params![path.to_string_lossy()],
            |row| row.get(0),
        )
        .optional()?
    } else {
        None
    };
    let id = id.filter(|value| !value.trim().is_empty());
    if id.is_none() && existing_for_path.is_some() {
        return Err(GamePilotError::InvalidArgument(
            "Bu EXE zaten kütüphanede. Var olan kaydı düzenleyin.".to_string(),
        ));
    }
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let restored_target = if restore_launcher {
        Some(find_current_launcher_candidate(&conn, &id)?)
    } else {
        None
    };
    let executable_path_value = canonical_path
        .as_ref()
        .map(|path| path.to_string_lossy().to_string());
    let favorite = is_favorite.unwrap_or(false);
    let now = chrono::Utc::now().timestamp();
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM games WHERE id = ?1)",
        params![id],
        |row| row.get(0),
    )?;
    let transaction = conn.transaction()?;
    if exists {
        transaction.execute(
            "UPDATE games SET name = ?1, executable_name = CASE WHEN ?12 THEN CASE WHEN ?2 = '' THEN executable_name ELSE ?2 END ELSE executable_name END, executable_path = CASE WHEN ?12 THEN COALESCE(?3, executable_path) ELSE executable_path END, install_path = CASE WHEN ?12 THEN COALESCE(?4, install_path) ELSE install_path END, launcher = COALESCE(?5, launcher), detection_method = CASE WHEN ?12 THEN 'manual' ELSE detection_method END, launch_target_kind = CASE WHEN ?12 THEN 'manual_exe' ELSE launch_target_kind END, launch_args_json = ?6, working_directory = ?7, is_favorite = ?8, tags_json = ?9, notes = ?10 WHERE id = ?11",
            params![name, executable_name, executable_path_value, install_path, launcher, launch_args_json, working_directory, favorite, tags_json, notes, id, override_executable],
        )?;
        if let Some(candidate) = restored_target.as_ref() {
            restore_launcher_target(&transaction, &id, candidate)?;
        }
    } else {
        if executable_path_value.is_none() {
            return Err(GamePilotError::InvalidArgument(
                "Yeni bir oyuna önce EXE dosyası seçin.".to_string(),
            ));
        }
        transaction.execute(
            "INSERT INTO games (id, name, executable_name, executable_path, install_path, launcher, detection_method, launch_target_kind, launch_args_json, working_directory, is_favorite, tags_json, notes, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'manual', 'manual_exe', ?7, ?8, ?9, ?10, ?11, ?12)",
            params![id, name, executable_name, executable_path_value, install_path, launcher, launch_args_json, working_directory, favorite, tags_json, notes, now],
        )?;
    }
    let game = transaction.query_row(
        "SELECT id, name, executable_name, executable_path, install_path, launcher, detection_method, launch_target_kind, launcher_game_id, launch_args_json, working_directory, is_favorite, tags_json, notes, last_detected_at, created_at FROM games WHERE id = ?1",
        params![id],
        game_from_row,
    ).map_err(GamePilotError::from)?;
    transaction.commit()?;
    Ok(game)
}

#[tauri::command]
pub async fn delete_library_game(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let conn = db.get_conn();
    let affected = conn.execute("DELETE FROM games WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(GamePilotError::NotFound(
            "Kayıtlı oyun bulunamadı.".to_string(),
        ));
    }
    Ok(())
}

fn find_current_launcher_candidate(
    conn: &rusqlite::Connection,
    game_id: &str,
) -> GamePilotResult<GameDiscoveryCandidate> {
    let identity: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT launcher, launcher_game_id FROM games WHERE id = ?1",
            params![game_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (launcher, launcher_game_id) = identity
        .ok_or_else(|| GamePilotError::NotFound("Kütüphane oyunu bulunamadı.".to_string()))?;
    let launcher = launcher.ok_or_else(|| {
        GamePilotError::InvalidArgument("Bu oyun için başlatıcı kaydı bulunmuyor.".to_string())
    })?;
    let launcher_game_id = launcher_game_id.ok_or_else(|| {
        GamePilotError::InvalidArgument("Bu oyun için başlatıcı kimliği bulunmuyor.".to_string())
    })?;

    crate::game_detection::launcher_discovery::discover_installed_games()
        .into_iter()
        .find(|candidate| {
            candidate.launcher.eq_ignore_ascii_case(&launcher)
                && candidate
                    .launcher_game_id
                    .eq_ignore_ascii_case(&launcher_game_id)
        })
        .ok_or_else(|| {
            GamePilotError::NotFound(
                "Oyun başlatıcı kayıtlarında bulunamadı. Değişiklik yapılmadı; yeniden tara."
                    .to_string(),
            )
        })
}

fn restore_launcher_target(
    conn: &rusqlite::Connection,
    game_id: &str,
    candidate: &GameDiscoveryCandidate,
) -> GamePilotResult<()> {
    let executable_name = candidate
        .executable_path
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let affected = conn.execute(
        "UPDATE games SET executable_name = ?1, executable_path = ?2, install_path = ?3, launcher = ?4, detection_method = 'launcher_manifest', launch_target_kind = ?5, launcher_game_id = ?6 WHERE id = ?7",
        params![executable_name, candidate.executable_path, candidate.install_path, candidate.launcher, candidate.launch_target_kind, candidate.launcher_game_id, game_id],
    )?;
    if affected == 0 {
        return Err(GamePilotError::NotFound(
            "Kütüphane oyunu bulunamadı.".to_string(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn launch_library_game(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let (target_kind, launcher_game_id, path, args_json, working_directory) = {
        let conn = db.get_conn();
        conn.query_row(
            "SELECT launch_target_kind, launcher_game_id, executable_path, launch_args_json, working_directory FROM games WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            },
        )?
    };
    if target_kind == "steam_appid" {
        let args: Vec<String> = serde_json::from_str(&args_json).unwrap_or_default();
        let uri = steam_game_uri(launcher_game_id.as_deref().unwrap_or(""), &args)?;
        let windows_dir = std::env::var_os("WINDIR").ok_or_else(|| {
            GamePilotError::OperationFailed("Windows klasörü belirlenemedi.".to_string())
        })?;
        let explorer = PathBuf::from(windows_dir).join("explorer.exe");
        return Command::new(explorer)
            .arg(uri)
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                GamePilotError::OperationFailed(format!("Steam oyunu açılamadı: {error}"))
            });
    }
    if target_kind != "exe" && target_kind != "manual_exe" {
        return Err(GamePilotError::InvalidArgument(
            "Kayıtlı başlatma hedefi desteklenmiyor.".to_string(),
        ));
    }
    let path = path.ok_or_else(|| {
        GamePilotError::NotFound("Bu oyun için çalıştırılabilir dosya seçilmemiş.".to_string())
    })?;
    let executable = validate_executable(&path)?;
    let args: Vec<String> = serde_json::from_str(&args_json).unwrap_or_default();
    let working_dir = if let Some(directory) = working_directory {
        let directory = std::fs::canonicalize(directory).map_err(|error| {
            GamePilotError::InvalidArgument(format!("Çalışma klasörü açılamadı: {error}"))
        })?;
        if !directory.is_dir() {
            return Err(GamePilotError::InvalidArgument(
                "Çalışma yolu bir klasör değil.".to_string(),
            ));
        }
        directory
    } else {
        executable
            .parent()
            .ok_or_else(|| {
                GamePilotError::InvalidArgument("Oyun klasörü belirlenemedi.".to_string())
            })?
            .to_path_buf()
    };
    Command::new(&executable)
        .args(args)
        .current_dir(working_dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| GamePilotError::OperationFailed(format!("Oyun başlatılamadı: {error}")))
}

#[tauri::command]
pub async fn open_library_game_folder(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let path = {
        let conn = db.get_conn();
        conn.query_row(
            "SELECT COALESCE(install_path, executable_path) FROM games WHERE id = ?1",
            params![id],
            |row| row.get::<_, Option<String>>(0),
        )?
        .ok_or_else(|| GamePilotError::NotFound("Oyun klasörü bulunamadı.".to_string()))?
    };
    let folder = std::fs::canonicalize(path).map_err(|error| {
        GamePilotError::OperationFailed(format!("Oyun klasörü açılamadı: {error}"))
    })?;
    let folder = if folder.is_file() {
        folder.parent().map(Path::to_path_buf).ok_or_else(|| {
            GamePilotError::InvalidArgument("Oyun klasörü belirlenemedi.".to_string())
        })?
    } else {
        folder
    };
    Command::new("explorer.exe")
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            GamePilotError::OperationFailed(format!("Dosya Gezgini açılamadı: {error}"))
        })
}

#[tauri::command]
pub async fn get_display_confirmation_info() -> GamePilotResult<DisplayConfirmationInfo> {
    let mut mode = DEVMODEW::default();
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let found = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) };
    if !found.as_bool() {
        return Err(GamePilotError::OperationFailed(
            "Ekran bilgisi okunamadı.".to_string(),
        ));
    }
    let hdr_enabled = unsafe {
        let factory_result: windows::core::Result<IDXGIFactory4> = CreateDXGIFactory1();
        let mut hdr = None;
        if let Ok(factory) = factory_result {
            'adapters: for adapter_index in 0..16 {
                let Ok(adapter): windows::core::Result<IDXGIAdapter1> =
                    factory.EnumAdapters1(adapter_index)
                else {
                    break;
                };
                for output_index in 0..16 {
                    let Ok(output) = adapter.EnumOutputs(output_index) else {
                        break;
                    };
                    if let Ok(output6) = output.cast::<IDXGIOutput6>() {
                        if let Ok(desc) = output6.GetDesc1() {
                            if desc.DeviceName == mode.dmDeviceName {
                                hdr =
                                    Some(matches!(desc.ColorSpace.0, 12 | 13 | 14 | 16 | 18 | 19));
                                break 'adapters;
                            }
                        }
                    }
                }
            }
        }
        hdr
    };
    Ok(DisplayConfirmationInfo {
        width: mode.dmPelsWidth,
        height: mode.dmPelsHeight,
        refresh_rate_hz: mode.dmDisplayFrequency,
        hdr_enabled,
    })
}

#[tauri::command]
pub async fn get_library_game_disk_space(
    db: State<'_, Database>,
    id: String,
) -> GamePilotResult<GameDiskSpace> {
    let path = {
        let conn = db.get_conn();
        conn.query_row(
            "SELECT COALESCE(install_path, executable_path) FROM games WHERE id = ?1",
            params![id],
            |row| row.get::<_, Option<String>>(0),
        )?
        .ok_or_else(|| GamePilotError::NotFound("Oyun kurulum yolu bulunamadı.".to_string()))?
    };
    let canonical = std::fs::canonicalize(&path).map_err(|error| {
        GamePilotError::OperationFailed(format!("Oyun sürücüsü belirlenemedi: {error}"))
    })?;
    let drive_root = drive_root(&canonical)?;
    use std::os::windows::ffi::OsStrExt;
    let root_wide: Vec<u16> = drive_root
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut available = 0u64;
    let mut total = 0u64;
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(root_wide.as_ptr()),
            Some(&mut available),
            Some(&mut total),
            None,
        )
        .map_err(|error| {
            GamePilotError::OperationFailed(format!("Sürücü alanı okunamadı: {error}"))
        })?;
    }
    let install_size_bytes =
        tauri::async_runtime::spawn_blocking(move || calculate_folder_size(&canonical))
            .await
            .map_err(|error| {
                GamePilotError::OperationFailed(format!("Oyun boyutu hesaplanamadı: {error}"))
            })?;
    Ok(GameDiskSpace {
        volume: drive_root.to_string_lossy().to_string(),
        available_bytes: available,
        total_bytes: total,
        install_size_bytes,
    })
}

fn calculate_folder_size(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_file() {
            total = total.saturating_add(metadata.len());
        } else if metadata.is_dir() {
            let Ok(entries) = std::fs::read_dir(path) else {
                continue;
            };
            for entry in entries.flatten() {
                pending.push(entry.path());
            }
        }
    }
    total
}

fn steam_game_uri(app_id: &str, launch_args: &[String]) -> GamePilotResult<String> {
    let app_id = app_id
        .parse::<u32>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| GamePilotError::InvalidArgument("Steam App ID geçersiz.".to_string()))?;
    if launch_args.is_empty() {
        return Ok(format!("steam://rungameid/{app_id}"));
    }
    let encoded_args = launch_args
        .iter()
        .map(|arg| {
            let mut encoded = String::new();
            for byte in arg.bytes() {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    encoded.push(byte as char);
                } else {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
            encoded
        })
        .collect::<Vec<_>>()
        .join("%20");
    Ok(format!("steam://run/{app_id}//{encoded_args}"))
}

fn persist_discovered_candidate(
    conn: &rusqlite::Connection,
    candidate: &GameDiscoveryCandidate,
) -> GamePilotResult<Game> {
    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM games WHERE launcher = ?1 AND launcher_game_id = ?2 LIMIT 1",
            params![candidate.launcher, candidate.launcher_game_id],
            |row| row.get(0),
        )
        .optional()?;
    let id = if let Some(id) = existing_id {
        id
    } else {
        let existing_primary: Option<String> = conn
            .query_row(
                "SELECT id FROM games WHERE id = ?1",
                params![candidate.id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing_primary {
            id
        } else {
            let executable_name = candidate
                .executable_path
                .as_deref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("");
            conn.execute(
                "INSERT INTO games (id, name, executable_name, executable_path, install_path, launcher, detection_method, launch_target_kind, launcher_game_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'launcher_manifest', ?7, ?8, ?9)",
                params![candidate.id, candidate.name, executable_name, candidate.executable_path, candidate.install_path, candidate.launcher, candidate.launch_target_kind, candidate.launcher_game_id, chrono::Utc::now().timestamp()],
            )?;
            candidate.id.clone()
        }
    };
    let executable_name = candidate
        .executable_path
        .as_deref()
        .and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or("");
    conn.execute(
        "UPDATE games SET name = CASE WHEN detection_method = 'manual' THEN name ELSE ?1 END, executable_name = CASE WHEN detection_method = 'manual' THEN executable_name ELSE ?2 END, executable_path = CASE WHEN detection_method = 'manual' THEN executable_path ELSE ?3 END, install_path = CASE WHEN detection_method = 'manual' THEN install_path ELSE ?4 END, launcher = CASE WHEN detection_method = 'manual' THEN launcher ELSE ?5 END, launch_target_kind = CASE WHEN detection_method = 'manual' THEN launch_target_kind ELSE ?6 END, launcher_game_id = CASE WHEN detection_method = 'manual' THEN launcher_game_id ELSE ?7 END, last_detected_at = CASE WHEN detection_method = 'manual' THEN last_detected_at ELSE ?8 END WHERE id = ?9",
        params![candidate.name, executable_name, candidate.executable_path, candidate.install_path, candidate.launcher, candidate.launch_target_kind, candidate.launcher_game_id, chrono::Utc::now().timestamp(), id],
    )?;
    conn.query_row(
        "SELECT id, name, executable_name, executable_path, install_path, launcher, detection_method, launch_target_kind, launcher_game_id, launch_args_json, working_directory, is_favorite, tags_json, notes, last_detected_at, created_at FROM games WHERE id = ?1",
        params![id],
        game_from_row,
    )
    .map_err(GamePilotError::from)
}

fn game_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    Ok(Game {
        id: row.get(0)?,
        name: row.get(1)?,
        executable_name: row.get(2)?,
        executable_path: row.get(3)?,
        install_path: row.get(4)?,
        launcher: row.get(5)?,
        detection_method: row.get(6)?,
        launch_target_kind: row.get(7)?,
        launcher_game_id: row.get(8)?,
        launch_args: serde_json::from_str(&row.get::<_, String>(9)?).unwrap_or_default(),
        working_directory: row.get(10)?,
        is_favorite: row.get(11)?,
        tags: serde_json::from_str(&row.get::<_, String>(12)?).unwrap_or_default(),
        notes: row.get(13)?,
        last_detected_at: row.get(14)?,
        created_at: row.get(15)?,
    })
}

fn validate_executable(path: &str) -> GamePilotResult<PathBuf> {
    let supplied = Path::new(path.trim());
    if supplied
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|ext| !ext.eq_ignore_ascii_case("exe"))
        .unwrap_or(true)
    {
        return Err(GamePilotError::InvalidArgument(
            "Yalnızca .exe dosyaları eklenebilir veya başlatılabilir.".to_string(),
        ));
    }
    let canonical = std::fs::canonicalize(supplied).map_err(|error| {
        GamePilotError::OperationFailed(format!("EXE dosyasına erişilemiyor: {error}"))
    })?;
    if !canonical.is_file() {
        return Err(GamePilotError::InvalidArgument(
            "Seçilen yol bir dosya değil.".to_string(),
        ));
    }
    Ok(canonical)
}

fn drive_root(path: &Path) -> GamePilotResult<PathBuf> {
    use std::path::Component;
    let prefix = path
        .components()
        .find_map(|component| match component {
            Component::Prefix(prefix) => Some(prefix.as_os_str()),
            _ => None,
        })
        .ok_or_else(|| {
            GamePilotError::InvalidArgument("Yalnızca yerel sürücüler desteklenir.".to_string())
        })?;
    let mut root = PathBuf::from(prefix);
    root.push("\\");
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::{
        persist_discovered_candidate, restore_launcher_target, steam_game_uri, validate_executable,
    };
    use crate::storage::{migrations::run_migrations, models::GameDiscoveryCandidate};
    use rusqlite::Connection;

    #[test]
    fn steam_launch_target_accepts_only_positive_numeric_app_ids() {
        assert_eq!(
            steam_game_uri("730", &[]).expect("valid app id"),
            "steam://rungameid/730"
        );
        let launch_args = vec!["-windowed".to_string(), "language=en US".to_string()];
        assert_eq!(
            steam_game_uri("730", &launch_args).expect("valid app id with arguments"),
            "steam://run/730//-windowed%20language%3Den%20US"
        );
        assert!(steam_game_uri("0", &[]).is_err());
        assert!(steam_game_uri("730&run", &[]).is_err());
    }

    #[test]
    fn importing_candidate_is_idempotent_and_preserves_manual_edits() {
        let connection = Connection::open_in_memory().expect("create in-memory database");
        run_migrations(&connection).expect("create schema");
        let candidate = GameDiscoveryCandidate {
            id: "steam:730".to_string(),
            launcher: "Steam".to_string(),
            launcher_game_id: "730".to_string(),
            name: "Counter-Strike 2".to_string(),
            install_path: "C:\\Games\\CS2".to_string(),
            executable_path: None,
            launch_target_kind: "steam_appid".to_string(),
        };
        let first =
            persist_discovered_candidate(&connection, &candidate).expect("import candidate");
        assert_eq!(first.launch_target_kind, "steam_appid");
        connection
            .execute(
                "UPDATE games SET name = ?1, executable_path = ?2, detection_method = 'manual', launcher_game_id = NULL WHERE id = ?3",
                rusqlite::params!["My custom name", r"C:\Custom\game.exe", first.id],
            )
            .expect("simulate user edits");
        let second =
            persist_discovered_candidate(&connection, &candidate).expect("reimport candidate");
        assert_eq!(second.id, first.id);
        assert_eq!(second.name, "My custom name");
        assert_eq!(
            second.executable_path.as_deref(),
            Some("C:\\Custom\\game.exe")
        );
        let game_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM games", [], |row| row.get(0))
            .expect("count imported games");
        assert_eq!(game_count, 1);
    }

    #[test]
    fn restoring_launcher_target_clears_stale_custom_executable() {
        let connection = Connection::open_in_memory().expect("create in-memory database");
        run_migrations(&connection).expect("create schema");
        let imported = GameDiscoveryCandidate {
            id: "epic:sample".to_string(),
            launcher: "Epic Games".to_string(),
            launcher_game_id: "sample-app".to_string(),
            name: "Sample Game".to_string(),
            install_path: r"C:\Games\Sample".to_string(),
            executable_path: Some(r"C:\Games\Sample\Game.exe".to_string()),
            launch_target_kind: "exe".to_string(),
        };
        let game = persist_discovered_candidate(&connection, &imported)
            .expect("import launcher candidate");
        connection
            .execute(
                "UPDATE games SET executable_name = 'Custom.exe', executable_path = ?1, detection_method = 'manual', launch_target_kind = 'manual_exe' WHERE id = ?2",
                rusqlite::params![r"C:\Custom\OldGame.exe", game.id],
            )
            .expect("simulate choosing a custom executable");

        let restored = GameDiscoveryCandidate {
            executable_path: None,
            launch_target_kind: "manual_exe".to_string(),
            ..imported
        };
        restore_launcher_target(&connection, &game.id, &restored)
            .expect("restore current launcher target");
        let (executable_name, executable_path, detection_method, target_kind): (
            String,
            Option<String>,
            String,
            String,
        ) = connection
            .query_row(
                "SELECT executable_name, executable_path, detection_method, launch_target_kind FROM games WHERE id = ?1",
                rusqlite::params![game.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("read restored target");

        assert!(executable_name.is_empty());
        assert!(executable_path.is_none());
        assert_eq!(detection_method, "launcher_manifest");
        assert_eq!(target_kind, "manual_exe");
    }

    #[test]
    fn executable_validation_accepts_existing_exe_files() {
        let path = std::env::temp_dir().join(format!("gamepilot-{}.EXE", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"test file").expect("create test executable path");
        let result = validate_executable(&path.to_string_lossy());
        let _ = std::fs::remove_file(&path);
        assert!(result.is_ok());
    }

    #[test]
    fn executable_validation_rejects_non_exe_paths() {
        assert!(validate_executable("C:\\Games\\readme.txt").is_err());
    }

    #[test]
    fn executable_validation_rejects_directories_named_exe() {
        let path = std::env::temp_dir().join(format!("gamepilot-{}.exe", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).expect("create directory test path");
        let result = validate_executable(&path.to_string_lossy());
        let _ = std::fs::remove_dir(&path);
        assert!(result.is_err());
    }
}
