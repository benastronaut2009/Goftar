use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use goftar_core::GoftarConfig;
use serde::Serialize;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const PIPER_WIN_URL: &str =
    "https://github.com/rhasspy/piper/releases/latest/download/piper_windows_amd64.zip";

#[derive(Clone, Serialize)]
pub struct PiperVoiceItem {
    pub id: String,
    pub label: String,
    pub onnx_url: String,
    pub json_url: String,
    pub installed: bool,
}

#[derive(Clone, Serialize)]
pub struct TtsStatus {
    pub engine_installed: bool,
    pub voices: Vec<PiperVoiceItem>,
}

#[derive(Clone, Serialize)]
pub struct TtsDownloadProgress {
    pub stage: String,
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

pub struct TtsPlaybackState {
    stop_flag: Mutex<Option<Arc<AtomicBool>>>,
    last_wav: Mutex<Option<Vec<u8>>>,
}

impl TtsPlaybackState {
    pub fn new() -> Self {
        Self {
            stop_flag: Mutex::new(None),
            last_wav: Mutex::new(None),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut g) = self.stop_flag.lock() {
            if let Some(flag) = g.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
    }
}

pub fn piper_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tools")
        .join("piper")
}

pub fn piper_voices_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("voices_tts")
}

pub fn voice_catalog(app: &tauri::AppHandle) -> Vec<PiperVoiceItem> {
    let vdir = piper_voices_dir(app);
    let mut items = vec![
        PiperVoiceItem {
            id: "fa_IR-mana-medium".to_string(),
            label: "مانا — صدای زن فارسی".to_string(),
            onnx_url: "https://huggingface.co/MahtaFetrat/Mana-Persian-Piper/resolve/main/fa_IR-mana-medium.onnx?download=true".to_string(),
            json_url: "https://huggingface.co/MahtaFetrat/Mana-Persian-Piper/resolve/main/fa_IR-mana-medium.onnx.json?download=true".to_string(),
            installed: vdir.join("fa_IR-mana-medium.onnx").exists()
                && vdir.join("fa_IR-mana-medium.onnx.json").exists(),
        },
    ];
    let specs = [
        ("fa_IR-amir-medium", "امیر — صدای مرد فارسی", "amir"),
        ("fa_IR-ganji-medium", "گنجی — صدای مرد فارسی", "ganji"),
        ("fa_IR-gyro-medium", "ژیرو — صدای مرد فارسی", "gyro"),
    ];
    for (id, label, folder) in specs {
        let onnx_exists = vdir.join(format!("{id}.onnx")).exists();
        let json_exists = vdir.join(format!("{id}.onnx.json")).exists();
        items.push(PiperVoiceItem {
            id: id.to_string(),
            label: label.to_string(),
            onnx_url: format!("https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/{folder}/medium/{id}.onnx?download=true"),
            json_url: format!("https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/{folder}/medium/{id}.onnx.json?download=true"),
            installed: onnx_exists && json_exists,
        });
    }
    items
}

pub fn get_tts_status(app: &tauri::AppHandle) -> TtsStatus {
    let exe = piper_dir(app).join("piper.exe");
    TtsStatus {
        engine_installed: exe.exists(),
        voices: voice_catalog(app),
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
        .header("User-Agent", "Goftar-TTS/0.4.0")
        .send()
        .map_err(|e| format!("خطا در اتصال برای دریافت {stage}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("خطای سرور دانلود ({stage}): HTTP {}", resp.status()));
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
                "tts-download-progress",
                TtsDownloadProgress {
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
        "tts-download-progress",
        TtsDownloadProgress {
            stage: stage.to_string(),
            percent: 100,
            downloaded_bytes,
            total_bytes: downloaded_bytes,
        },
    );
    Ok(())
}

pub fn install_piper_voice(app: &tauri::AppHandle, voice_id: &str) -> Result<(), String> {
    let p_dir = piper_dir(app);
    let v_dir = piper_voices_dir(app);
    fs::create_dir_all(&p_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&v_dir).map_err(|e| e.to_string())?;

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 20))
        .build()
        .map_err(|e| e.to_string())?;

    // ۱) دانلود و اکسترکت piper.exe + espeak-ng-data با حفظ ساختار پوشه
    if !p_dir.join("piper.exe").exists() {
        let zip_path = p_dir.join("piper.zip");
        download_stream(app, &client, PIPER_WIN_URL, &zip_path, "Piper TTS Engine")?;

        let zfile = File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zfile).map_err(|e| format!("خطا در باز کردن زیپ: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) {
                let rel = enclosed.strip_prefix("piper").unwrap_or(&enclosed);
                if rel.as_os_str().is_empty() {
                    continue;
                }
                let out_path = p_dir.join(rel);
                if entry.is_dir() {
                    let _ = fs::create_dir_all(&out_path);
                } else {
                    if let Some(parent) = out_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                }
            }
        }
        let _ = fs::remove_file(&zip_path);
    }

    // ۲) دانلود فایل مدل صدا و json همراه آن
    let item = voice_catalog(app)
        .into_iter()
        .find(|v| v.id == voice_id)
        .ok_or_else(|| format!("صدای {voice_id} پیدا نشد"))?;

    let json_path = v_dir.join(format!("{voice_id}.onnx.json"));
    if !json_path.exists() {
        download_stream(app, &client, &item.json_url, &json_path, "Voice Config")?;
    }
    let onnx_path = v_dir.join(format!("{voice_id}.onnx"));
    if !onnx_path.exists() {
        download_stream(app, &client, &item.onnx_url, &onnx_path, &item.id)?;
    }

    Ok(())
}

fn build_wav_bytes(pcm_i16_le: &[u8], sample_rate: u32) -> Vec<u8> {
    let data_len = pcm_i16_le.len() as u32;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + pcm_i16_le.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm_i16_le);
    wav
}

fn parse_wav_i16(wav: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" {
        return Err("فایل WAV خروجی نامعتبر است".to_string());
    }
    let sample_rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
    let mut pos = 12usize;
    while pos + 8 <= wav.len() {
        let id = &wav[pos..pos + 4];
        let sz = u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]]) as usize;
        pos += 8;
        if id == b"data" {
            let end = (pos + sz).min(wav.len());
            let samples: Vec<f32> = wav[pos..end]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
            return Ok((samples, sample_rate));
        }
        pos = pos.saturating_add(sz);
    }
    Err("بخش صوتی در WAV پیدا نشد".to_string())
}

fn synthesize_piper_wav(app: &tauri::AppHandle, cfg: &GoftarConfig, text: &str) -> Result<Vec<u8>, String> {
    let exe = piper_dir(app).join("piper.exe");
    let model = piper_voices_dir(app).join(format!("{}.onnx", cfg.tts_piper_voice));
    if !exe.exists() || !model.exists() {
        return Err("موتور Piper یا صدای فارسی انتخاب‌شده هنوز دانلود نشده است.".to_string());
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let out_wav = std::env::temp_dir().join(format!("goftar_tts_{ts}.wav"));

    let mut cmd = Command::new(&exe);
    cmd.current_dir(piper_dir(app))
        .arg("--model")
        .arg(&model)
        .arg("--output_file")
        .arg(&out_wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let mut child = cmd.spawn().map_err(|e| format!("خطا در اجرای Piper: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let err_s = String::from_utf8_lossy(&output.stderr);
        let _ = fs::remove_file(&out_wav);
        return Err(format!("خطای Piper: {err_s}"));
    }

    let bytes = fs::read(&out_wav).map_err(|e| format!("خطا در خواندن فایل خروجی Piper: {e}"))?;
    let _ = fs::remove_file(&out_wav);
    Ok(bytes)
}

fn synthesize_gemini_wav(cfg: &GoftarConfig, text: &str) -> Result<Vec<u8>, String> {
    let key = cfg.layer4_api_key.trim();
    if key.is_empty() {
        return Err("برای استفاده از Gemini TTS، ابتدا کلید API جمینای خود را در بخش آزمایشگاه (یا همین جا) وارد کنید.".to_string());
    }
    let model = if cfg.tts_gemini_model.trim().is_empty() {
        "gemini-2.5-flash-preview-tts"
    } else {
        cfg.tts_gemini_model.trim()
    };
    let voice = if cfg.tts_gemini_voice.trim().is_empty() {
        "Kore"
    } else {
        cfg.tts_gemini_voice.trim()
    };

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}"
    );
    let body = json!({
        "contents": [{ "parts": [{ "text": text }] }],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "voiceConfig": {
                    "prebuiltVoiceConfig": {
                        "voiceName": voice
                    }
                }
            }
        }
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .map_err(|e| format!("خطا در اتصال به Gemini TTS: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let err_body = resp.text().unwrap_or_default();
        return Err(format!("خطای Gemini TTS (HTTP {status}): {}", err_body.chars().take(200).collect::<String>()));
    }

    let val: Value = resp.json().map_err(|e| e.to_string())?;
    let b64 = val["candidates"][0]["content"]["parts"][0]["inlineData"]["data"]
        .as_str()
        .ok_or_else(|| "داده صوتی معتبری از Gemini TTS دریافت نشد".to_string())?;

    let pcm_bytes = BASE64
        .decode(b64)
        .map_err(|e| format!("خطا در دیکد Base64 صدا: {e}"))?;
    Ok(build_wav_bytes(&pcm_bytes, 24_000))
}

fn resample_linear(input: &[f32], src_rate: f64, dst_rate: f64) -> Vec<f32> {
    if input.is_empty() || (src_rate - dst_rate).abs() < 1.0 {
        return input.to_vec();
    }
    let ratio = src_rate / dst_rate;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = input[idx];
        let s1 = input.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

pub fn synthesize_and_play(
    app: &tauri::AppHandle,
    tts_state: &TtsPlaybackState,
    cfg: &GoftarConfig,
    text: &str,
) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("متنی برای خواندن وارد نشده است".to_string());
    }

    tts_state.stop();
    let _ = app.emit("tts-state", "synthesizing");

    let wav_bytes = if cfg.tts_engine == "gemini" {
        synthesize_gemini_wav(cfg, text)?
    } else {
        synthesize_piper_wav(app, cfg, text)?
    };

    if let Ok(mut lw) = tts_state.last_wav.lock() {
        *lw = Some(wav_bytes.clone());
    }

    let (samples, src_rate) = parse_wav_i16(&wav_bytes)?;
    let speed = (cfg.tts_speed as f64).clamp(0.7, 1.6);

    let stop_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut sf) = tts_state.stop_flag.lock() {
        *sf = Some(Arc::clone(&stop_flag));
    }

    let app_clone = app.clone();
    let _ = thread::Builder::new().name("goftar-tts-play".into()).stack_size(4 * 1024 * 1024).spawn(move || {
        let _ = app_clone.emit("tts-state", "playing");

        let host = cpal::default_host();
        if let Some(device) = host.default_output_device() {
            if let Ok(supported) = device.default_output_config() {
                let dst_rate = supported.sample_rate() as f64;
                let channels = supported.channels() as usize;
                let fmt = supported.sample_format();
                let config: cpal::StreamConfig = supported.into();

                let resampled = Arc::new(resample_linear(&samples, (src_rate as f64) * speed, dst_rate));
                let len = resampled.len();
                let cursor = Arc::new(AtomicUsize::new(0));
                let finished = Arc::new(AtomicBool::new(false));

                let r1 = Arc::clone(&resampled);
                let c1 = Arc::clone(&cursor);
                let f1 = Arc::clone(&finished);
                let err_fn = |_| {};

                let stream_res = match fmt {
                    cpal::SampleFormat::F32 => device.build_output_stream(
                        &config,
                        move |out: &mut [f32], _| {
                            let mut pos = c1.load(Ordering::Relaxed);
                            for frame in out.chunks_mut(channels) {
                                let s = if pos < r1.len() { r1[pos] } else { 0.0 };
                                pos += 1;
                                for ch in frame.iter_mut() {
                                    *ch = s;
                                }
                            }
                            c1.store(pos, Ordering::Relaxed);
                            if pos >= r1.len() {
                                f1.store(true, Ordering::Relaxed);
                            }
                        },
                        err_fn,
                        None,
                    ),
                    cpal::SampleFormat::I16 => device.build_output_stream(
                        &config,
                        move |out: &mut [i16], _| {
                            let mut pos = c1.load(Ordering::Relaxed);
                            for frame in out.chunks_mut(channels) {
                                let s = if pos < r1.len() { (r1[pos] * 32767.0) as i16 } else { 0 };
                                pos += 1;
                                for ch in frame.iter_mut() {
                                    *ch = s;
                                }
                            }
                            c1.store(pos, Ordering::Relaxed);
                            if pos >= r1.len() {
                                f1.store(true, Ordering::Relaxed);
                            }
                        },
                        err_fn,
                        None,
                    ),
                    _ => return,
                };

                if let Ok(stream) = stream_res {
                    if stream.play().is_ok() {
                        while !stop_flag.load(Ordering::Relaxed) && !finished.load(Ordering::Relaxed) {
                            thread::sleep(Duration::from_millis(40));
                        }
                        if !stop_flag.load(Ordering::Relaxed) && len > 0 {
                            thread::sleep(Duration::from_millis(80));
                        }
                    }
                    drop(stream);
                }
            }
        }

        let _ = app_clone.emit("tts-state", "idle");
    });

    Ok(())
}

pub fn save_last_wav_to_downloads(app: &tauri::AppHandle, tts_state: &TtsPlaybackState) -> Result<String, String> {
    let bytes = tts_state
        .last_wav
        .lock()
        .map_err(|_| "خطا در قفل حافظه صوت".to_string())?
        .clone()
        .ok_or_else(|| "ابتدا یک متن را پخش کنید تا فایل صوتی آن ساخته شود.".to_string())?;

    let dl_dir = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let out_path = dl_dir.join(format!("Goftar-TTS-{ts}.wav"));
    fs::write(&out_path, bytes).map_err(|e| format!("خطا در ذخیره فایل WAV: {e}"))?;

    #[cfg(windows)]
    {
        let _ = Command::new("explorer")
            .args(["/select,", &out_path.to_string_lossy()])
            .spawn();
    }

    Ok(out_path.to_string_lossy().to_string())
}