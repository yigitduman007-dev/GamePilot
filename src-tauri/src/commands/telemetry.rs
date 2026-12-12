use crate::error::Result as GamePilotResult;
use crate::storage::{models::*, Database};
use crate::telemetry::SystemTelemetry;
use rusqlite::params;
use tauri::State;

#[tauri::command]
pub async fn get_system_info(telemetry: State<'_, SystemTelemetry>) -> GamePilotResult<SystemInfo> {
    let info = telemetry.get_system_info().await?;
    Ok(info)
}

#[tauri::command]
pub async fn get_cpu_usage(telemetry: State<'_, SystemTelemetry>) -> GamePilotResult<CpuUsage> {
    let usage = telemetry.get_cpu_usage().await?;
    Ok(usage)
}

#[tauri::command]
pub async fn get_ram_usage(telemetry: State<'_, SystemTelemetry>) -> GamePilotResult<RamUsage> {
    let usage = telemetry.get_ram_usage().await?;
    Ok(usage)
}

#[tauri::command]
pub async fn get_gpu_usage(telemetry: State<'_, SystemTelemetry>) -> GamePilotResult<GpuUsage> {
    let usage = telemetry.get_gpu_usage().await?;
    Ok(usage)
}

#[tauri::command]
pub async fn get_system_snapshot(
    db: State<'_, Database>,
    telemetry: State<'_, SystemTelemetry>,
) -> GamePilotResult<SystemSnapshot> {
    let snapshot = telemetry.get_full_snapshot().await?;

    // Store in database
    let conn = db.get_conn();
    conn.execute(
        r#"
        INSERT INTO system_snapshots (
            timestamp, cpu_usage, cpu_temp, cpu_freq,
            ram_total, ram_used, ram_available,
            gpu_usage, gpu_temp, gpu_vram_total, gpu_vram_used, gpu_vram_available,
            disk_read_bytes, disk_write_bytes, net_recv_bytes, net_sent_bytes
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
        params![
            snapshot.timestamp,
            snapshot.cpu_usage,
            snapshot.cpu_temp,
            snapshot.cpu_freq,
            snapshot.ram_total,
            snapshot.ram_used,
            snapshot.ram_available,
            snapshot.gpu_usage,
            snapshot.gpu_temp,
            snapshot.gpu_vram_total,
            snapshot.gpu_vram_used,
            snapshot.gpu_vram_available,
            snapshot.disk_read_bytes,
            snapshot.disk_write_bytes,
            snapshot.net_recv_bytes,
            snapshot.net_sent_bytes,
        ],
    )?;

    Ok(snapshot)
}
