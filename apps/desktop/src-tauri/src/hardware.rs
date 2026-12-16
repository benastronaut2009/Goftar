use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct GpuInfo {
    pub index: i32,
    pub name: String,
    pub vram_mb: u64,
    pub is_discrete: bool,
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
fn query_vulkan_gpus() -> Vec<GpuInfo> {
    use ash::vk;
    use std::ffi::CStr;

    let Ok(entry) = (unsafe { ash::Entry::load() }) else {
        return Vec::new();
    };
    let app_info = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let create_info = vk::InstanceCreateInfo::default().application_info(&app_info);
    let Ok(instance) = (unsafe { entry.create_instance(&create_info, None) }) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    if let Ok(devices) = unsafe { instance.enumerate_physical_devices() } {
        for (idx, pdev) in devices.into_iter().enumerate() {
            let props = unsafe { instance.get_physical_device_properties(pdev) };
            let mem = unsafe { instance.get_physical_device_memory_properties(pdev) };

            let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                .to_string_lossy()
                .into_owned();

            let heap_count = (mem.memory_heap_count as usize).min(mem.memory_heaps.len());
            let vram_mb: u64 = mem.memory_heaps[..heap_count]
                .iter()
                .filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL))
                .map(|h| h.size / (1024 * 1024))
                .sum();

            let is_discrete = props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU;
            out.push(GpuInfo {
                index: idx as i32,
                name,
                vram_mb,
                is_discrete,
            });
        }
    }

    unsafe {
        instance.destroy_instance(None);
    }
    out
}

#[cfg(windows)]
fn query_dxgi_gpus() -> Vec<GpuInfo> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };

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
                    let is_discrete = name.to_lowercase().contains("nvidia") || vram_mb >= 3500;
                    gpus.push(GpuInfo {
                        index: gpus.len() as i32,
                        name,
                        vram_mb,
                        is_discrete,
                    });
                }
            }
            i += 1;
        }
    }
    gpus
}

#[cfg(windows)]
pub fn detect_hardware() -> SystemHardware {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut mem);
    }
    let total_ram_gb = (mem.ullTotalPhys as f64) / (1024.0 * 1024.0 * 1024.0);

    let mut gpus = query_vulkan_gpus();
    if gpus.is_empty() {
        gpus = query_dxgi_gpus();
    }

    let best_gpu = gpus.iter().max_by_key(|g| {
        let discrete_bonus = if g.is_discrete { 100_000 } else { 0 };
        let nvidia_bonus = if g.name.to_lowercase().contains("nvidia") { 10_000 } else { 0 };
        g.vram_mb + discrete_bonus + nvidia_bonus
    });

    let best_vram = best_gpu.map(|g| g.vram_mb).unwrap_or(0);
    let recommended_gpu_index = best_gpu.map(|g| g.index).unwrap_or(0);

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