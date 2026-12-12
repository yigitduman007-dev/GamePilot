use crate::error::Result as GamePilotResult;
use crate::power::PowerManager;
use crate::storage::{models::*, Database};
use tauri::State;

#[tauri::command]
pub async fn get_power_plans(_db: State<'_, Database>) -> GamePilotResult<Vec<PowerPlan>> {
    let manager = PowerManager::new()?;
    manager.get_power_plans().await
}

#[tauri::command]
pub async fn get_active_power_plan(_db: State<'_, Database>) -> GamePilotResult<PowerPlan> {
    let manager = PowerManager::new()?;
    manager.get_active_power_plan().await
}

#[tauri::command]
pub async fn set_power_plan(_db: State<'_, Database>, guid: String) -> GamePilotResult<String> {
    let manager = PowerManager::new()?;
    manager.set_power_plan(&guid).await
}
