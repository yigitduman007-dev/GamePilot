use crate::error::Result as GamePilotResult;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory4};

pub fn get_gpu_adapters() -> GamePilotResult<Vec<GpuAdapterInfo>> {
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory1()?;
        let mut adapters = Vec::new();
        let mut index = 0;

        loop {
            let adapter_result: windows::core::Result<IDXGIAdapter1> = factory.EnumAdapters1(index);
            match adapter_result {
                Ok(adapter) => {
                    let desc = adapter.GetDesc1()?;
                    let name = String::from_utf16_lossy(&desc.Description)
                        .trim_end_matches('\0')
                        .to_string();

                    if !name.contains("Microsoft Basic Render") {
                        adapters.push(GpuAdapterInfo {
                            name,
                            dedicated_video_memory: desc.DedicatedVideoMemory as u64,
                        });
                    }
                    index += 1;
                }
                Err(_) => break,
            }
        }

        Ok(adapters)
    }
}

#[derive(Debug, Clone)]
pub struct GpuAdapterInfo {
    pub name: String,
    pub dedicated_video_memory: u64,
}
