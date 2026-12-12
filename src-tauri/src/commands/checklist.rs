use crate::error::{GamePilotError, Result as GamePilotResult};
use crate::storage::{models::ChecklistItem, Database};
use rusqlite::params;
use tauri::State;

#[tauri::command]
pub async fn get_checklist_items(db: State<'_, Database>) -> GamePilotResult<Vec<ChecklistItem>> {
    let conn = db.get_conn();
    let mut statement = conn.prepare(
        "SELECT id, label, position, is_checked FROM pre_game_checklist ORDER BY position, created_at",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(ChecklistItem {
            id: row.get(0)?,
            label: row.get(1)?,
            position: row.get(2)?,
            is_checked: row.get(3)?,
        })
    })?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(GamePilotError::from)
}

#[tauri::command]
pub async fn save_checklist_item(
    db: State<'_, Database>,
    id: Option<String>,
    label: String,
    position: i64,
) -> GamePilotResult<ChecklistItem> {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 120 {
        return Err(GamePilotError::InvalidArgument(
            "Kontrol maddesi boş olamaz ve 120 karakteri aşamaz.".to_string(),
        ));
    }
    let conn = db.get_conn();
    let item_id = match id {
        Some(id) => {
            let affected = conn.execute(
                "UPDATE pre_game_checklist SET label = ?1, position = ?2 WHERE id = ?3",
                params![label, position, id],
            )?;
            if affected == 0 {
                return Err(GamePilotError::NotFound(
                    "Kontrol maddesi bulunamadı.".to_string(),
                ));
            }
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO pre_game_checklist (id, label, position) VALUES (?1, ?2, ?3)",
                params![id, label, position],
            )?;
            id
        }
    };
    conn.query_row(
        "SELECT id, label, position, is_checked FROM pre_game_checklist WHERE id = ?1",
        params![item_id],
        |row| {
            Ok(ChecklistItem {
                id: row.get(0)?,
                label: row.get(1)?,
                position: row.get(2)?,
                is_checked: row.get(3)?,
            })
        },
    )
    .map_err(GamePilotError::from)
}

#[tauri::command]
pub async fn set_checklist_item_checked(
    db: State<'_, Database>,
    id: String,
    checked: bool,
) -> GamePilotResult<()> {
    let conn = db.get_conn();
    let affected = conn.execute(
        "UPDATE pre_game_checklist SET is_checked = ?1 WHERE id = ?2",
        params![checked, id],
    )?;
    if affected == 0 {
        return Err(GamePilotError::NotFound(
            "Kontrol maddesi bulunamadı.".to_string(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn reorder_checklist_items(
    db: State<'_, Database>,
    ids: Vec<String>,
) -> GamePilotResult<()> {
    if ids.len() > 50 {
        return Err(GamePilotError::InvalidArgument(
            "En fazla 50 kontrol maddesi desteklenir.".to_string(),
        ));
    }
    let mut unique = std::collections::HashSet::new();
    if ids.iter().any(|id| !unique.insert(id)) {
        return Err(GamePilotError::InvalidArgument(
            "Sıralama listesinde yinelenen kayıt var.".to_string(),
        ));
    }
    let conn = db.get_conn();
    let existing: i64 = conn.query_row("SELECT COUNT(*) FROM pre_game_checklist", [], |row| {
        row.get(0)
    })?;
    if existing as usize != ids.len() {
        return Err(GamePilotError::InvalidArgument(
            "Sıralama, kayıtlı tüm maddeleri içermeli.".to_string(),
        ));
    }
    for (position, id) in ids.iter().enumerate() {
        let affected = conn.execute(
            "UPDATE pre_game_checklist SET position = ?1 WHERE id = ?2",
            params![position as i64, id],
        )?;
        if affected == 0 {
            return Err(GamePilotError::NotFound(
                "Kontrol maddesi bulunamadı.".to_string(),
            ));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_checklist_item(db: State<'_, Database>, id: String) -> GamePilotResult<()> {
    let conn = db.get_conn();
    let affected = conn.execute("DELETE FROM pre_game_checklist WHERE id = ?1", params![id])?;
    if affected == 0 {
        return Err(GamePilotError::NotFound(
            "Kontrol maddesi bulunamadı.".to_string(),
        ));
    }
    Ok(())
}
