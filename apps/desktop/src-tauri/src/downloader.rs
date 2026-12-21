use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::Emitter;

#[derive(Clone, Serialize)]
pub struct ModelCatalogItem {
    pub id: String,
    pub title: String,
    pub size_label: String,
    pub wer_label: String,
    pub license_label: String,
    pub url: String,
    pub extra_files: Vec<(String, String)>,
}

#[derive(Clone, Serialize)]
pub struct DownloadProgress {
    pub model_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub done: bool,
}

pub fn catalog() -> Vec<ModelCatalogItem> {
    vec![
        ModelCatalogItem {
            id: "fastconformer-fa-ctc-int8.onnx".to_string(),
            title: "انویدیا فست‌کانفورمر فارسی (NVIDIA FastConformer INT8)".to_string(),
            size_label: "~132 MB".to_string(),
            wer_label: "سرعت فوق‌العاده زیر ۰.۱ ثانیه · خطا: 2.65%".to_string(),
            license_label: "CC BY 4.0 (NVIDIA NeMo)".to_string(),
            url: "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/fastconformer-fa-ctc-int8.onnx?download=true".to_string(),
            extra_files: vec![(
                "fastconformer-fa-ctc.meta.json".to_string(),
                "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/fastconformer-fa-ctc.meta.json?download=true".to_string(),
            )],
        },
        ModelCatalogItem {
            id: "ggml-taraneh-wbase-q8_0.bin".to_string(),
            title: "ترانه پایه (Taraneh-WBase Q8_0)".to_string(),
            size_label: "~77 MB".to_string(),
            wer_label: "خطا: 7.88% · بسیار سبک".to_string(),
            license_label: "MIT".to_string(),
            url: "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/ggml-taraneh-wbase-q8_0.bin?download=true".to_string(),
            extra_files: vec![],
        },
        ModelCatalogItem {
            id: "ggml-whisper-large-v3-turbo-persian-q5_0.bin".to_string(),
            title: "ویسپر توربو فارسی (Givia V3-Turbo Q5_0)".to_string(),
            size_label: "~560 MB".to_string(),
            wer_label: "۴ برابر سریع‌تر · محاوره‌ای".to_string(),
            license_label: "CC BY 4.0".to_string(),
            url: "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/ggml-whisper-large-v3-turbo-persian-q5_0.bin?download=true".to_string(),
            extra_files: vec![],
        },
        ModelCatalogItem {
            id: "ggml-taraneh-wmedium-q5_0.bin".to_string(),
            title: "ترانه متوسط (Taraneh-WMedium Q5_0)".to_string(),
            size_label: "~530 MB".to_string(),
            wer_label: "خطا: 5.21% · متعادل".to_string(),
            license_label: "MIT".to_string(),
            url: "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/ggml-taraneh-wmedium-q5_0.bin?download=true".to_string(),
            extra_files: vec![],
        },
        ModelCatalogItem {
            id: "ggml-taraneh-wlarge-q5_0.bin".to_string(),
            title: "ترانه بزرگ (Taraneh-WLarge Q5_0)".to_string(),
            size_label: "~1.08 GB".to_string(),
            wer_label: "خطا: 3.86% · بالاترین دقت".to_string(),
            license_label: "MIT".to_string(),
            url: "https://huggingface.co/Astronaut2364/goftar-models/resolve/main/ggml-taraneh-wlarge-q5_0.bin?download=true".to_string(),
            extra_files: vec![],
        },
    ]
}

fn download_single_file(
    app: &tauri::AppHandle,
    client: &reqwest::blocking::Client,
    url: &str,
    final_path: &PathBuf,
    display_name: &str,
    emit_progress: bool,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    let part_path = final_path.with_extension("part");
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("خطا در اتصال به Hugging Face: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("خطای سرور دانلود: HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = File::create(&part_path).map_err(|e| format!("خطا در ساخت فایل موقت: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err("دانلود لغو شد".to_string());
        }

        let n = resp.read(&mut buf).map_err(|e| format!("خطا در دریافت داده: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("خطا در نوشتن فایل: {e}"))?;
        downloaded_bytes += n as u64;

        if emit_progress && last_emit.elapsed().as_millis() >= 150 {
            let percent = if total_bytes > 0 {
                ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(99.0) as u8
            } else {
                0
            };
            let _ = app.emit(
                "model-download-progress",
                DownloadProgress {
                    model_name: display_name.to_string(),
                    downloaded_bytes,
                    total_bytes,
                    percent,
                    done: false,
                },
            );
            last_emit = std::time::Instant::now();
        }
    }

    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    if final_path.exists() {
        let _ = fs::remove_file(final_path);
    }
    fs::rename(&part_path, final_path).map_err(|e| format!("خطا در نهایی‌سازی فایل مدل: {e}"))?;

    if emit_progress {
        let _ = app.emit(
            "model-download-progress",
            DownloadProgress {
                model_name: display_name.to_string(),
                downloaded_bytes,
                total_bytes: downloaded_bytes,
                percent: 100,
                done: true,
            },
        );
    }
    Ok(())
}

pub fn download_model_sync(
    app: &tauri::AppHandle,
    model_name: &str,
    target_dir: PathBuf,
    cancel_flag: Arc<AtomicBool>,
) -> Result<PathBuf, String> {
    let item = catalog()
        .into_iter()
        .find(|m| m.id == model_name)
        .ok_or_else(|| format!("مدل {model_name} در کاتالوگ پیدا نشد"))?;

    fs::create_dir_all(&target_dir).map_err(|e| format!("خطا در ساخت پوشه مدل: {e}"))?;

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 60))
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت دانلود: {e}"))?;

    for (extra_name, extra_url) in &item.extra_files {
        let extra_path = target_dir.join(extra_name);
        download_single_file(app, &client, extra_url, &extra_path, extra_name, false, &cancel_flag)?;
    }

    let final_path = target_dir.join(&item.id);
    download_single_file(app, &client, &item.url, &final_path, &item.id, true, &cancel_flag)?;
    Ok(final_path)
}