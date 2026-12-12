use crate::error::{GamePilotError, Result};
use crate::storage::models::*;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tauri::AppHandle;
use tauri_plugin_shell::{
    process::{CommandChild, CommandEvent},
    ShellExt,
};
use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W,
};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const PDH_FMT_DOUBLE: PDH_FMT = PDH_FMT(0x0000_0200);
const PDH_MORE_DATA: u32 = 0x8000_07D2;

pub struct SystemTelemetry {
    sys: Arc<Mutex<System>>,
    gpu_counter: Mutex<Option<PdhGpuCounter>>,
    gpu_vram_total: Option<u64>,
    cpu_temperature: Arc<RwLock<CpuTemperatureState>>,
}

#[derive(Clone)]
struct CpuTemperatureState {
    value_celsius: Option<f64>,
    sensor_name: Option<String>,
    status: String,
    sampled_at: Option<Instant>,
    sampled_at_unix_ms: Option<i64>,
}

impl Default for CpuTemperatureState {
    fn default() -> Self {
        Self {
            value_celsius: None,
            sensor_name: None,
            status: "starting".to_string(),
            sampled_at: None,
            sampled_at_unix_ms: None,
        }
    }
}

#[derive(serde::Deserialize)]
struct SensorBridgeReport {
    status: String,
    temperature_c: Option<f64>,
    sensor_name: Option<String>,
}

struct PdhGpuCounter {
    query: isize,
    counter: isize,
}

impl PdhGpuCounter {
    fn new() -> Option<Self> {
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
            .encode_utf16()
            .collect();
        let mut query: isize = 0;
        let mut counter: isize = 0;
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) != 0 {
                let _ = PdhCloseQuery(query);
                return None;
            }
            // Prime PDH; a later sample has a real interval to calculate over.
            let _ = PdhCollectQueryData(query);
        }
        Some(Self { query, counter })
    }

    fn sample(&mut self) -> Option<f64> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut bytes = 0u32;
            let mut count = 0u32;
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            );
            if status != PDH_MORE_DATA || bytes == 0 {
                return None;
            }
            let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let capacity = (bytes as usize + item_size - 1) / item_size;
            let mut items: Vec<std::mem::MaybeUninit<PDH_FMT_COUNTERVALUE_ITEM_W>> =
                Vec::with_capacity(capacity);
            let result = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(items.as_mut_ptr().cast()),
            );
            if result != 0 || count == 0 || count as usize > capacity {
                return None;
            }
            items.set_len(count as usize);
            let mut peak = 0.0f64;
            let mut valid_samples = 0usize;
            for item in items.iter().map(|item| item.assume_init_ref()) {
                if item.FmtValue.CStatus <= 1 {
                    peak = peak.max(item.FmtValue.Anonymous.doubleValue);
                    valid_samples += 1;
                }
            }
            if valid_samples > 0 && peak.is_finite() {
                Some(peak.clamp(0.0, 100.0))
            } else {
                None
            }
        }
    }
}

impl Drop for PdhGpuCounter {
    fn drop(&mut self) {
        unsafe {
            let _ = PdhCloseQuery(self.query);
        }
    }
}

impl SystemTelemetry {
    pub fn new() -> Result<Self> {
        let mut sys = System::new_with_specifics(
            RefreshKind::new()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        );
        sys.refresh_cpu();
        sys.refresh_memory();
        let gpu_vram_total = crate::windows::get_gpu_adapters()
            .ok()
            .and_then(|adapters| {
                adapters
                    .first()
                    .map(|adapter| adapter.dedicated_video_memory)
            })
            .filter(|&bytes| bytes > 0);

        Ok(Self {
            sys: Arc::new(Mutex::new(sys)),
            gpu_counter: Mutex::new(PdhGpuCounter::new()),
            gpu_vram_total,
            cpu_temperature: Arc::new(RwLock::new(CpuTemperatureState::default())),
        })
    }

    pub fn start_cpu_temperature_provider(&self, app: &AppHandle) {
        let shared_state = Arc::clone(&self.cpu_temperature);
        let command = match app.shell().sidecar("gamepilot-sensor") {
            Ok(command) => command.kill_on_drop(true),
            Err(error) => {
                tracing::warn!("CPU sensor sidecar is unavailable: {error}");
                set_cpu_sensor_status(&shared_state, "provider_unavailable");
                return;
            }
        };
        let (mut events, child) = match command.spawn() {
            Ok(result) => result,
            Err(error) => {
                tracing::warn!("Could not start CPU sensor sidecar: {error}");
                set_cpu_sensor_status(&shared_state, "provider_unavailable");
                return;
            }
        };

        tauri::async_runtime::spawn(async move {
            let _child: CommandChild = child;
            while let Some(event) = events.recv().await {
                if let CommandEvent::Stdout(bytes) = event {
                    let output = String::from_utf8_lossy(&bytes);
                    for line in output
                        .lines()
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                    {
                        match serde_json::from_str::<SensorBridgeReport>(line) {
                            Ok(report) => update_cpu_temperature(&shared_state, report),
                            Err(error) => {
                                tracing::debug!("Ignoring invalid CPU sensor report: {error}");
                                set_cpu_sensor_status(&shared_state, "provider_error");
                            }
                        }
                    }
                }
            }
            set_cpu_sensor_status(&shared_state, "provider_stopped");
        });
    }

    pub async fn get_system_info(&self) -> Result<SystemInfo> {
        let (cpu_name, cpu_cores, cpu_threads, total_memory) = {
            let sys = self.sys.lock().unwrap();
            (
                sys.cpus()
                    .first()
                    .map(|c| c.brand().to_string())
                    .unwrap_or_default(),
                sys.physical_core_count().unwrap_or(0),
                sys.cpus().len(),
                sys.total_memory(),
            )
        };

        // Query optional GPU details after releasing the system lock.
        let gpu_name = Self::get_gpu_name().await.ok();
        let gpu_vram = Self::get_gpu_vram().await.ok();

        // Get OS version
        let os_version = Self::get_windows_version();

        Ok(SystemInfo {
            cpu_name,
            cpu_cores,
            cpu_threads,
            total_memory,
            gpu_name,
            gpu_vram,
            os_version: os_version.0,
            os_build: os_version.1,
        })
    }

    pub async fn get_cpu_usage(&self) -> Result<CpuUsage> {
        let mut sys = self.sys.lock().unwrap();
        sys.refresh_cpu();

        // Calculate global CPU usage as average of all cores.
        let cpus = sys.cpus();
        let global_usage = if cpus.is_empty() {
            0.0
        } else {
            cpus.iter().map(|c| c.cpu_usage() as f64).sum::<f64>() / cpus.len() as f64
        };
        let cores: Vec<f64> = cpus.iter().map(|c| c.cpu_usage() as f64).collect();
        let frequency = cpus.first().map(|c| c.frequency() as f64).unwrap_or(0.0);
        let usage_status = if cpus.is_empty() {
            "unavailable"
        } else {
            "available"
        };

        let (temperature, temperature_sensor, temperature_status, temperature_sampled_at) = self
            .cpu_temperature
            .read()
            .map(|sample| {
                let is_stale = sample.value_celsius.is_some()
                    && sample
                        .sampled_at
                        .map(|sampled_at| sampled_at.elapsed() > std::time::Duration::from_secs(5))
                        .unwrap_or(true);
                if is_stale {
                    (
                        None,
                        sample.sensor_name.clone(),
                        "stale".to_string(),
                        sample.sampled_at_unix_ms,
                    )
                } else {
                    (
                        sample.value_celsius,
                        sample.sensor_name.clone(),
                        sample.status.clone(),
                        sample.sampled_at_unix_ms,
                    )
                }
            })
            .unwrap_or((None, None, "provider_error".to_string(), None));

        Ok(CpuUsage {
            usage: global_usage,
            cores,
            frequency,
            usage_source: "Windows system telemetry (sysinfo)".to_string(),
            usage_status: usage_status.to_string(),
            usage_updated_at: chrono::Utc::now().timestamp_millis(),
            temperature,
            temperature_sensor,
            temperature_status,
            temperature_sampled_at,
        })
    }

    pub async fn get_ram_usage(&self) -> Result<RamUsage> {
        let mut sys = self.sys.lock().unwrap();
        sys.refresh_memory();

        let total = sys.total_memory();
        let used = sys.used_memory();
        let available = sys.available_memory();
        let usage_percent = (used as f64 / total as f64) * 100.0;

        Ok(RamUsage {
            total,
            used,
            available,
            usage_percent,
            source: "Windows system memory (sysinfo)".to_string(),
            status: "available".to_string(),
            updated_at: chrono::Utc::now().timestamp_millis(),
        })
    }

    pub async fn get_gpu_usage(&self) -> Result<GpuUsage> {
        let (usage, usage_status) = match self.gpu_counter.lock() {
            Err(_) => (None, "provider_error"),
            Ok(mut counter) => match counter.as_mut() {
                None => (None, "provider_unavailable"),
                Some(counter) => match counter.sample() {
                    Some(usage) => (Some(usage), "available"),
                    None => (None, "sample_unavailable"),
                },
            },
        };
        Ok(GpuUsage {
            usage,
            usage_source: "Windows Performance Counters (GPU Engine / PDH)".to_string(),
            usage_status: usage_status.to_string(),
            usage_updated_at: chrono::Utc::now().timestamp_millis(),
            temperature: None,
            temperature_status: "not_collected".to_string(),
            vram_total: self.gpu_vram_total,
            vram_used: None,
            vram_available: None,
            vram_usage_status: "not_collected".to_string(),
            frequency: None,
        })
    }

    pub async fn get_full_snapshot(&self) -> Result<SystemSnapshot> {
        let cpu = self.get_cpu_usage().await?;
        let ram = self.get_ram_usage().await?;
        let gpu = self.get_gpu_usage().await?;
        let timestamp = chrono::Utc::now().timestamp();

        Ok(SystemSnapshot {
            id: None,
            timestamp,
            cpu_usage: cpu.usage,
            cpu_temp: cpu.temperature,
            cpu_freq: Some(cpu.frequency),
            ram_total: ram.total as i64,
            ram_used: ram.used as i64,
            ram_available: ram.available as i64,
            gpu_usage: gpu.usage,
            gpu_temp: gpu.temperature,
            gpu_vram_total: gpu.vram_total.map(|v| v as i64),
            gpu_vram_used: gpu.vram_used.map(|v| v as i64),
            gpu_vram_available: gpu.vram_available.map(|v| v as i64),
            disk_read_bytes: 0, // Would need additional implementation
            disk_write_bytes: 0,
            net_recv_bytes: 0,
            net_sent_bytes: 0,
        })
    }

    async fn get_gpu_name() -> Result<String> {
        crate::windows::get_gpu_adapters()?
            .into_iter()
            .next()
            .map(|adapter| adapter.name)
            .ok_or_else(|| GamePilotError::NotFound("No display adapter found".to_string()))
    }

    async fn get_gpu_vram() -> Result<u64> {
        crate::windows::get_gpu_adapters()?
            .into_iter()
            .map(|adapter| adapter.dedicated_video_memory)
            .find(|&bytes| bytes > 0)
            .ok_or_else(|| {
                GamePilotError::NotFound("Dedicated GPU memory is unavailable".to_string())
            })
    }

    fn get_windows_version() -> (String, String) {
        let current_version = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let Ok(current_version) = current_version else {
            return (
                "Windows sürümü okunamadı".to_string(),
                "Kullanılamıyor".to_string(),
            );
        };
        let product: String = current_version
            .get_value("ProductName")
            .unwrap_or_else(|_| "Windows".to_string());
        let build: String = current_version
            .get_value("CurrentBuildNumber")
            .unwrap_or_else(|_| "".to_string());
        // Windows 11 may still report "Windows 10" in ProductName; use the NT build to disambiguate.
        let product = if build
            .parse::<u32>()
            .map(|value| value >= 22_000)
            .unwrap_or(false)
            && product.starts_with("Windows 10")
        {
            product.replacen("Windows 10", "Windows 11", 1)
        } else {
            product
        };
        let display: Option<String> = current_version
            .get_value("DisplayVersion")
            .ok()
            .or_else(|| current_version.get_value("ReleaseId").ok());
        let revision: Option<u32> = current_version.get_value("UBR").ok();
        let version = display
            .map(|value| format!("{product} {value}"))
            .unwrap_or(product);
        let build = if build.is_empty() {
            "Kullanılamıyor".to_string()
        } else if let Some(revision) = revision {
            format!("{build}.{revision}")
        } else {
            build
        };
        (version, build)
    }
}

fn set_cpu_sensor_status(state: &Arc<RwLock<CpuTemperatureState>>, status: &str) {
    if let Ok(mut sample) = state.write() {
        sample.value_celsius = None;
        sample.sensor_name = None;
        sample.status = status.to_string();
    }
}

fn update_cpu_temperature(state: &Arc<RwLock<CpuTemperatureState>>, report: SensorBridgeReport) {
    let requested_status = match report.status.as_str() {
        "available" => "available",
        "sensor_unavailable" => "sensor_unavailable",
        "permission_denied" => "permission_denied",
        _ => "provider_error",
    };
    let temperature = report
        .temperature_c
        .filter(|value| value.is_finite() && (0.0..=130.0).contains(value));
    let status = if requested_status == "available" && temperature.is_none() {
        "sensor_unavailable"
    } else {
        requested_status
    };

    if let Ok(mut sample) = state.write() {
        sample.value_celsius = if status == "available" {
            temperature
        } else {
            None
        };
        sample.sensor_name = if status == "available" {
            report.sensor_name.filter(|name| !name.trim().is_empty())
        } else {
            None
        };
        sample.status = status.to_string();
        if status == "available" {
            sample.sampled_at = Some(Instant::now());
            sample.sampled_at_unix_ms = Some(chrono::Utc::now().timestamp_millis());
        }
    }
}
