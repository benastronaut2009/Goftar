use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct GpuInfo {
    pub index: i32,
    pub name: String,
    pub vram_mb: u64,
}

#[derive(Clone, Serialize)]
pub struct SystemHardware {
    pub total_ram_gb: f64,
    pub gpus: Vec<GpuInfo>,
    pub recommended_model: String,
    pub recommended_gpu_index: i32,
    pub recommendation_reason: String,
}

#[cfg(windows)]
pub fn detect_hardware() -> SystemHardware {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut mem);
    }
    let total_ram_gb = (mem.ullTotalPhys as f64) / (1024.0 * 1024.0 * 1024.0);

    let mut gpus = Vec::new();
    if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        let mut i = 0u32;
        while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
            if let Ok(desc) = unsafe { adapter.GetDesc1() } {
                let is_software = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
                if !is_software {
                    let end = desc
                        .Description
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(desc.Description.len());
                    let name = String::from_utf16_lossy(&desc.Description[..end]);
                    let vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
                    gpus.push(GpuInfo {
                        index: gpus.len() as i32,
                        name,
                        vram_mb,
                    });
                }
            }
            i += 1;
        }
    }

    // پیدا کردن بهترین کارت گرافیک مجزا (NVIDIA/AMD با بالاترین VRAM)
    let best_gpu = gpus.iter().max_by_key(|g| {
        let bonus = if g.name.to_lowercase().contains("nvidia") {
            10_000
        } else {
            0
        };
        g.vram_mb + bonus
    });

    let best_vram = best_gpu.map(|g| g.vram_mb).unwrap_or(0);
    // ترتیب Vulkan روی لپ‌تاپ‌های دوگرافیکه معمولاً iGPU=0 و dGPU=1 است؛ اگر بیش از ۱ GPU باشد اندیس مناسب را پیشنهاد می‌دهیم
    let recommended_gpu_index = if gpus.len() > 1 {
        gpus.iter()
            .position(|g| g.name.to_lowercase().contains("nvidia"))
            .map(|p| p as i32)
            .unwrap_or_else(|| best_gpu.map(|g| g.index).unwrap_or(0))
    } else {
        0
    };

    let (recommended_model, recommendation_reason) = if best_vram >= 5500 && total_ram_gb >= 11.5 {
        (
            "ggml-taraneh-wlarge-q5_0.bin".to_string(),
            format!(
                "سیستم قدرتمند شناسایی شد ({:.1} GB RAM و گرافیک {} MB VRAM) — بالاترین دقت با Taraneh-WLarge",
                total_ram_gb, best_vram
            ),
        )
    } else if best_vram >= 3500 || total_ram_gb >= 7.5 {
        (
            "ggml-taraneh-wmedium-q5_0.bin".to_string(),
            format!(
                "سیستم متعادل شناسایی شد ({:.1} GB RAM) — بهترین تعادل سرعت و دقت با Taraneh-WMedium",
                total_ram_gb
            ),
        )
    } else {
        (
            "ggml-taraneh-wbase-q8_0.bin".to_string(),
            format!(
                "سیستم سبک ({:.1} GB RAM) — بهترین سرعت و سبکی با Taraneh-WBase",
                total_ram_gb
            ),
        )
    };

    SystemHardware {
        total_ram_gb,
        gpus,
        recommended_model,
        recommended_gpu_index,
        recommendation_reason,
    }
}

#[cfg(not(windows))]
pub fn detect_hardware() -> SystemHardware {
    SystemHardware {
        total_ram_gb: 8.0,
        gpus: vec![],
        recommended_model: "ggml-taraneh-wbase-q8_0.bin".to_string(),
        recommended_gpu_index: 0,
        recommendation_reason: "پیشنهاد پیش‌فرض: Taraneh-WBase".to_string(),
    }
}