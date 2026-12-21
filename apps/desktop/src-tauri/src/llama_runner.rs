use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use tauri::{Emitter, Manager};

pub const BUILTIN_LLM_PORT: u16 = 18432;
pub const DEFAULT_GGUF_ID: &str = "qwen2.5-1.5b-instruct-q4_k_m.gguf";
const DEFAULT_GGUF_URL: &str = "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf?download=true";
const LLAMA_RELEASE_API: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=15";

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Clone, Serialize)]
pub struct LlamaStatus {
    pub engine_installed: bool,
    pub model_installed: bool,
    pub running: bool,
    pub model_name: String,
    pub engine_path: String,
}

#[derive(Clone, Serialize)]
pub struct LlamaDownloadProgress {
    pub stage: String,
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

pub struct LlamaProcess {
    child: Mutex<Option<Child>>,
}

impl LlamaProcess {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
        }
    }

    pub fn is_running(&self) -> bool {
        if let Ok(mut g) = self.child.lock() {
            if let Some(ch) = g.as_mut() {
                if let Ok(None) = ch.try_wait() {
                    return true;
                }
            }
            *g = None;
        }
        false
    }

    pub fn stop(&self) {
        if let Ok(mut g) = self.child.lock() {
            if let Some(mut ch) = g.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
}

pub fn llama_tools_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tools")
        .join("llama")
}

pub fn llm_models_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("models_llm")
}

pub fn get_status(app: &tauri::AppHandle, proc_state: &LlamaProcess) -> LlamaStatus {
    let exe = llama_tools_dir(app).join("llama-server.exe");
    let model = llm_models_dir(app).join(DEFAULT_GGUF_ID);
    LlamaStatus {
        engine_installed: exe.exists(),
        model_installed: model.exists(),
        running: proc_state.is_running(),
        model_name: DEFAULT_GGUF_ID.to_string(),
        engine_path: exe.to_string_lossy().to_string(),
    }
}

fn download_stream(
    app: &tauri::AppHandle,
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &PathBuf,
    stage: &str,
) -> Result<(), String> {
    let mut resp = client
        .get(url)
        .header("User-Agent", "Goftar-LlamaSetup/0.3.2")
        .send()
        .map_err(|e| format!("خطا در اتصال برای دریافت {stage}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("خطای سرور هنگام دریافت {stage}: HTTP {}", resp.status()));
    }
    let total_bytes = resp.content_length().unwrap_or(0);
    let part = dest.with_extension("part");
    let mut file = File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded_bytes += n as u64;
        if last_emit.elapsed().as_millis() >= 150 {
            let percent = if total_bytes > 0 {
                ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(99.0) as u8
            } else {
                0
            };
            let _ = app.emit(
                "llama-setup-progress",
                LlamaDownloadProgress {
                    stage: stage.to_string(),
                    percent,
                    downloaded_bytes,
                    total_bytes,
                },
            );
            last_emit = std::time::Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| e.to_string())?;
    let _ = app.emit(
        "llama-setup-progress",
        LlamaDownloadProgress {
            stage: stage.to_string(),
            percent: 100,
            downloaded_bytes,
            total_bytes: downloaded_bytes,
        },
    );
    Ok(())
}

pub fn setup_builtin_llama(app: &tauri::AppHandle) -> Result<(), String> {
    let tools_dir = llama_tools_dir(app);
    let models_dir = llm_models_dir(app);
    fs::create_dir_all(&tools_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 30))
        .build()
        .map_err(|e| e.to_string())?;

    // ۱) دریافت llama-server.exe رسمی ویندوز (Vulkan) اگر موجود نیست
    let server_exe = tools_dir.join("llama-server.exe");
    if !server_exe.exists() {
        let releases: Vec<GhRelease> = client
            .get(LLAMA_RELEASE_API)
            .header("User-Agent", "Goftar-LlamaSetup/0.3.2")
            .send()
            .map_err(|e| format!("خطا در دریافت لیست llama.cpp: {e}"))?
            .json()
            .map_err(|e| format!("خطا در خواندن JSON ریلیز llama.cpp: {e}"))?;

        let asset = releases
            .iter()
            .filter(|r| !r.draft)
            .find_map(|r| {
                r.assets
                    .iter()
                    .find(|a| a.name.contains("win-vulkan-x64") && a.name.ends_with(".zip"))
            })
            .or_else(|| {
                releases.iter().filter(|r| !r.draft).find_map(|r| {
                    r.assets
                        .iter()
                        .find(|a| a.name.contains("win-cpu-x64") && a.name.ends_with(".zip"))
                })
            })
            .ok_or_else(|| "فایل باینری ویندوز در ریلیزهای اخیر llama.cpp پیدا نشد".to_string())?;

        let zip_path = tools_dir.join("llama-bin.zip");
        download_stream(app, &client, &asset.browser_download_url, &zip_path, "llama-server (Vulkan)")?;

        let zfile = File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zfile).map_err(|e| format!("خطا در باز کردن زیپ: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_file() {
                if let Some(fname) = entry.enclosed_name().and_then(|p| p.file_name().map(|s| s.to_os_string())) {
                    let name_str = fname.to_string_lossy();
                    if name_str.ends_with(".exe") || name_str.ends_with(".dll") {
                        let out_path = tools_dir.join(&fname);
                        let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                        std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        let _ = fs::remove_file(&zip_path);
    }

    // ۲) دریافت مدل Qwen2.5-1.5B-Instruct Q4_K_M (~1.12 GB)
    let model_path = models_dir.join(DEFAULT_GGUF_ID);
    if !model_path.exists() {
        download_stream(app, &client, DEFAULT_GGUF_URL, &model_path, DEFAULT_GGUF_ID)?;
    }

    Ok(())
}

pub fn ensure_server_running(app: &tauri::AppHandle, proc_state: &LlamaProcess) -> Result<(), String> {
    if proc_state.is_running() {
        return Ok(());
    }

    let server_exe = llama_tools_dir(app).join("llama-server.exe");
    let model_path = llm_models_dir(app).join(DEFAULT_GGUF_ID);

    if !server_exe.exists() || !model_path.exists() {
        return Err("موتور داخلی llama-server یا مدل Qwen هنوز دانلود نشده‌اند.".to_string());
    }

    let mut cmd = Command::new(&server_exe);
    cmd.current_dir(llama_tools_dir(app))
        .arg("-m")
        .arg(&model_path)
        .arg("--host")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(BUILTIN_LLM_PORT.to_string())
        .arg("-ngl")
        .arg("99")
        .arg("-c")
        .arg("2048");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    let child = cmd.spawn().map_err(|e| format!("خطا در اجرای llama-server: {e}"))?;
    if let Ok(mut g) = proc_state.child.lock() {
        *g = Some(child);
    }

    // صبر حداکثر ۱۵ ثانیه تا سرور داخلی آماده شود
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(1))
        .build()
        .map_err(|e| e.to_string())?;
    let health_url = format!("http://127.0.0.1:{BUILTIN_LLM_PORT}/health");

    for _ in 0..50 {
        if let Ok(r) = client.get(&health_url).send() {
            if r.status().is_success() {
                return Ok(());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    Err("سرور داخلی llama-server در زمان مقرر آماده نشد".to_string())
}