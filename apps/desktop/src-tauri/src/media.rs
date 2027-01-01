use goftar_core::{
    persian::{auto_punct::strip_pause_markers, process_persian_with_options},
    stt::Transcriber,
    GoftarConfig,
};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const FFMPEG_LGPL_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-lgpl.zip";
const YTDLP_WIN_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const DENO_WIN_URL: &str =
    "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

#[derive(Clone, Serialize)]
pub struct MediaToolsStatus {
    pub ffmpeg_ready: bool,
    pub ytdlp_ready: bool,
    pub deno_ready: bool,
}

#[derive(Clone, Serialize)]
pub struct MediaProgress {
    pub stage: String,
    pub percent: u8,
    pub partial_text: String,
}

#[derive(Clone, Serialize)]
pub struct MediaResult {
    pub full_text: String,
    pub srt_text: String,
    pub duration_ms: u128,
    pub audio_sec: f64,
    pub segment_count: usize,
}

pub fn media_tools_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("tools")
        .join("media")
}

fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join(exe_name);
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    None
}

fn resolve_ffmpeg(app: &tauri::AppHandle) -> Option<PathBuf> {
    let local = media_tools_dir(app).join("ffmpeg.exe");
    if local.exists() {
        Some(local)
    } else {
        find_in_path("ffmpeg.exe")
    }
}

fn resolve_ytdlp(app: &tauri::AppHandle) -> Option<PathBuf> {
    let local = media_tools_dir(app).join("yt-dlp.exe");
    if local.exists() {
        Some(local)
    } else {
        find_in_path("yt-dlp.exe")
    }
}

fn resolve_deno(app: &tauri::AppHandle) -> Option<PathBuf> {
    let local = media_tools_dir(app).join("deno.exe");
    if local.exists() {
        Some(local)
    } else {
        find_in_path("deno.exe")
    }
}

pub fn get_tools_status(app: &tauri::AppHandle) -> MediaToolsStatus {
    MediaToolsStatus {
        ffmpeg_ready: resolve_ffmpeg(app).is_some(),
        ytdlp_ready: resolve_ytdlp(app).is_some(),
        deno_ready: resolve_deno(app).is_some(),
    }
}

fn download_tool(
    app: &tauri::AppHandle,
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &PathBuf,
    label: &str,
) -> Result<(), String> {
    let mut resp = client
        .get(url)
        .header("User-Agent", "Goftar-Media/0.4.5")
        .send()
        .map_err(|e| format!("خطا در دانلود {label}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("خطای سرور هنگام دانلود {label}: HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let part = dest.with_extension("part");
    let mut file = File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last = std::time::Instant::now();

    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded += n as u64;
        if last.elapsed().as_millis() >= 150 {
            let pct = if total > 0 {
                ((downloaded as f64 / total as f64) * 100.0).min(99.0) as u8
            } else {
                0
            };
            let _ = app.emit(
                "media-progress",
                MediaProgress {
                    stage: format!("در حال دانلود {label}..."),
                    percent: pct,
                    partial_text: String::new(),
                },
            );
            last = std::time::Instant::now();
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn install_media_tools(app: &tauri::AppHandle) -> Result<(), String> {
    let dir = media_tools_dir(app);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 25))
        .build()
        .map_err(|e| e.to_string())?;

    if resolve_ffmpeg(app).is_none() {
        let zip_path = dir.join("ffmpeg.zip");
        download_tool(app, &client, FFMPEG_LGPL_URL, &zip_path, "FFmpeg (LGPL)")?;
        let zfile = File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zfile).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_file() {
                if let Some(fname) = entry.enclosed_name().and_then(|p| p.file_name().map(|s| s.to_os_string())) {
                    if fname.to_string_lossy().eq_ignore_ascii_case("ffmpeg.exe") {
                        let out_path = dir.join("ffmpeg.exe");
                        let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                        std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                        break;
                    }
                }
            }
        }
        let _ = fs::remove_file(&zip_path);
    }

    if resolve_ytdlp(app).is_none() {
        let ytdlp_path = dir.join("yt-dlp.exe");
        download_tool(app, &client, YTDLP_WIN_URL, &ytdlp_path, "yt-dlp")?;
    }

    if resolve_deno(app).is_none() {
        let zip_path = dir.join("deno.zip");
        download_tool(app, &client, DENO_WIN_URL, &zip_path, "Deno Runtime")?;
        let zfile = File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zfile).map_err(|e| e.to_string())?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if entry.is_file() {
                if let Some(fname) = entry.enclosed_name().and_then(|p| p.file_name().map(|s| s.to_os_string())) {
                    if fname.to_string_lossy().eq_ignore_ascii_case("deno.exe") {
                        let out_path = dir.join("deno.exe");
                        let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                        std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
                        break;
                    }
                }
            }
        }
        let _ = fs::remove_file(&zip_path);
    }

    let _ = app.emit(
        "media-progress",
        MediaProgress {
            stage: "ابزارها آماده هستند ✓".to_string(),
            percent: 100,
            partial_text: String::new(),
        },
    );
    Ok(())
}

fn format_srt_time(ms: u64) -> String {
    let total_s = ms / 1000;
    let rem_ms = ms % 1000;
    let h = total_s / 3600;
    let m = (total_s % 3600) / 60;
    let s = total_s % 60;
    format!("{h:02}:{m:02}:{s:02},{rem_ms:03}")
}

fn split_pcm_for_srt(samples: &[f32]) -> Vec<(u64, u64, &[f32])> {
    const SR: usize = 16_000;
    const MIN_SEG: usize = 3 * SR;
    const MAX_SEG: usize = 8 * SR;
    const WIN: usize = 640; // 40ms

    if samples.is_empty() {
        return Vec::new();
    }
    if samples.len() <= MAX_SEG {
        let end_ms = ((samples.len() as f64 / SR as f64) * 1000.0).round() as u64;
        return vec![(0, end_ms, samples)];
    }

    let mut segs = Vec::new();
    let mut start = 0usize;

    while start < samples.len() {
        let remaining = samples.len() - start;
        if remaining <= MAX_SEG {
            let s_ms = ((start as f64 / SR as f64) * 1000.0).round() as u64;
            let e_ms = ((samples.len() as f64 / SR as f64) * 1000.0).round() as u64;
            segs.push((s_ms, e_ms, &samples[start..]));
            break;
        }

        let search_from = start + MIN_SEG;
        let search_to = (start + MAX_SEG).min(samples.len());
        let mut best_pos = search_to;
        let mut lowest_energy = f32::MAX;

        let mut pos = search_from;
        while pos + WIN <= search_to {
            let energy: f32 = samples[pos..pos + WIN].iter().map(|s| s * s).sum();
            if energy < lowest_energy {
                lowest_energy = energy;
                best_pos = pos + WIN / 2;
            }
            pos += WIN / 2;
        }

        let s_ms = ((start as f64 / SR as f64) * 1000.0).round() as u64;
        let e_ms = ((best_pos as f64 / SR as f64) * 1000.0).round() as u64;
        segs.push((s_ms, e_ms, &samples[start..best_pos]));
        start = best_pos;
    }

    segs
}

fn decode_media_to_16khz_pcm(ffmpeg: &Path, input_file: &Path) -> Result<Vec<f32>, String> {
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-nostdin")
        .arg("-i")
        .arg(input_file)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("16000")
        .arg("-f")
        .arg("f32le")
        .arg("pipe:1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("خطا در اجرای FFmpeg: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("خطای FFmpeg در استخراج صوت: {}", err.chars().take(220).collect::<String>()));
    }

    let samples: Vec<f32> = out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    Ok(samples)
}

pub fn transcribe_media_source(
    app: &tauri::AppHandle,
    engine: Arc<dyn Transcriber>,
    cfg: &GoftarConfig,
    source: &str,
    cancel_flag: Arc<AtomicBool>,
) -> Result<MediaResult, String> {
    let t0 = std::time::Instant::now();
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("لطفاً یک فایل صوتی/ویدیویی یا لینک ویدیو وارد کنید".to_string());
    }

    let ffmpeg = resolve_ffmpeg(app)
        .ok_or_else(|| "ابزار FFmpeg هنوز نصب نشده است؛ ابتدا دکمه دانلود ابزارهای رسانه را بزنید.".to_string())?;

    let mut temp_download_dir: Option<PathBuf> = None;
    let target_file = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let ytdlp = resolve_ytdlp(app)
            .ok_or_else(|| "ابزار yt-dlp برای لینک‌های اینترنتی نصب نشده است؛ دکمه دانلود ابزارها را بزنید.".to_string())?;

        let _ = app.emit(
            "media-progress",
            MediaProgress {
                stage: "در حال دریافت صوت از لینک...".to_string(),
                percent: 5,
                partial_text: String::new(),
            },
        );

        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let tmp_dir = std::env::temp_dir().join(format!("goftar_yt_{ts}"));
        fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
        temp_download_dir = Some(tmp_dir.clone());

        let out_tmpl = tmp_dir.join("audio.%(ext)s");
        let cookie_file = media_tools_dir(app).join("yt_cookies.txt");

        let run_ytdlp = |use_cookie_file: bool, use_firefox: bool, use_vr: bool| -> Result<std::process::Output, String> {
            let mut cmd = Command::new(&ytdlp);
            cmd.arg("--no-playlist")
                .arg("--remote-components")
                .arg("ejs:github")
                .arg("-f")
                .arg("bestaudio/best")
                .arg("-o")
                .arg(&out_tmpl);
            if use_vr {
                cmd.arg("--extractor-args")
                    .arg("youtube:player_client=android_vr,web");
            }
            if use_cookie_file && cookie_file.exists() {
                cmd.arg("--cookies").arg(&cookie_file);
            } else if use_firefox {
                cmd.arg("--cookies-from-browser").arg("firefox");
            }
            if let Some(deno_path) = resolve_deno(app) {
                cmd.arg("--js-runtimes")
                    .arg(format!("deno:{}", deno_path.display()));
            }
            if let Some(ff_dir) = ffmpeg.parent() {
                cmd.arg("--ffmpeg-location").arg(ff_dir);
            }
            cmd.arg(trimmed)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());

            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            cmd.output().map_err(|e| format!("خطا در اجرای yt-dlp: {e}"))
        };

        let mut res = if cookie_file.exists() {
            run_ytdlp(true, false, false)?
        } else {
            run_ytdlp(false, false, true)?
        };

        if !res.status.success() {
            let err_check = String::from_utf8_lossy(&res.stderr);
            if err_check.contains("not a bot") || err_check.contains("Sign in") {
                if cookie_file.exists() {
                    if let Ok(r2) = run_ytdlp(true, false, true) {
                        res = r2;
                    }
                } else if let Ok(r_ff) = run_ytdlp(false, true, false) {
                    if r_ff.status.success() {
                        res = r_ff;
                    }
                }
            }
        }

        if !res.status.success() {
            let err = String::from_utf8_lossy(&res.stderr);
            let _ = fs::remove_dir_all(&tmp_dir);
            if err.contains("not a bot") || err.contains("Sign in") {
                return Err("یوتیوب روی این IP درخواست تایید هویت داد. لطفاً اکستنشن کروم گفتار را رفرش کنید و دکمه «گفتار · متن و SRT» را مستقیم از داخل صفحه یوتیوب در کروم بزنید تا با نشست مرورگر خودتان دریافت شود.".to_string());
            }
            return Err(format!("خطا در دریافت ویدیو با yt-dlp: {}", err.chars().take(240).collect::<String>()));
        }

        let downloaded = fs::read_dir(&tmp_dir)
            .ok()
            .and_then(|mut it| it.find_map(|e| e.ok().map(|x| x.path())))
            .ok_or_else(|| "فایل صوتی خروجی yt-dlp پیدا نشد".to_string())?;
        downloaded
    } else {
        let p = PathBuf::from(trimmed.trim_matches('"'));
        if !p.exists() {
            return Err(format!("فایل پیدا نشد: {}", p.display()));
        }
        p
    };

    let _ = app.emit(
        "media-progress",
        MediaProgress {
            stage: "در حال استخراج صوت ۱۶ کیلوهرتز...".to_string(),
            percent: 12,
            partial_text: String::new(),
        },
    );

    let pcm = decode_media_to_16khz_pcm(&ffmpeg, &target_file);
    if let Some(td) = temp_download_dir {
        let _ = fs::remove_dir_all(td);
    }
    let pcm = pcm?;

    if pcm.is_empty() {
        return Err("هیچ صدای قابل پردازشی در این فایل پیدا نشد".to_string());
    }

    let audio_sec = pcm.len() as f64 / 16_000.0;
    let segments = split_pcm_for_srt(&pcm);
    let total_segs = segments.len().max(1);

    let mut full_parts = Vec::new();
    let mut srt_blocks = Vec::new();
    let mut srt_idx = 1usize;

    for (idx, (s_ms, e_ms, chunk)) in segments.into_iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) {
            return Err("پردازش فایل لغو شد".to_string());
        }

        let raw_chunk = engine.transcribe_chunk(chunk, None)?;
        let clean_raw = strip_pause_markers(&raw_chunk);
        let processed = process_persian_with_options(&raw_chunk, &cfg.persian_options());

        if !processed.trim().is_empty() {
            full_parts.push(processed.clone());
            srt_blocks.push(format!(
                "{srt_idx}\n{} --> {}\n{}",
                format_srt_time(s_ms),
                format_srt_time(e_ms),
                processed
            ));
            srt_idx += 1;
        } else if !clean_raw.trim().is_empty() {
            full_parts.push(clean_raw.clone());
            srt_blocks.push(format!(
                "{srt_idx}\n{} --> {}\n{}",
                format_srt_time(s_ms),
                format_srt_time(e_ms),
                clean_raw
            ));
            srt_idx += 1;
        }

        let pct = 15 + (((idx + 1) as f64 / total_segs as f64) * 85.0).round() as u8;
        let _ = app.emit(
            "media-progress",
            MediaProgress {
                stage: format!("تبدیل بخش {} از {}...", idx + 1, total_segs),
                percent: pct.min(99),
                partial_text: full_parts.join(" "),
            },
        );
    }

    let _ = app.emit(
        "media-progress",
        MediaProgress {
            stage: "تکمیل شد ✓".to_string(),
            percent: 100,
            partial_text: full_parts.join(" "),
        },
    );

    Ok(MediaResult {
        full_text: full_parts.join(" "),
        srt_text: srt_blocks.join("\n\n"),
        duration_ms: t0.elapsed().as_millis(),
        audio_sec,
        segment_count: srt_idx - 1,
    })
}

pub fn save_text_file_to_downloads(app: &tauri::AppHandle, ext: &str, content: &str) -> Result<String, String> {
    if content.trim().is_empty() {
        return Err("متنی برای ذخیره وجود ندارد".to_string());
    }
    let dl_dir = app
        .path()
        .download_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let out_path = dl_dir.join(format!("Goftar-Transcript-{ts}.{ext}"));
    fs::write(&out_path, content).map_err(|e| format!("خطا در ذخیره فایل: {e}"))?;

    #[cfg(windows)]
    {
        let _ = Command::new("explorer")
            .args(["/select,", &out_path.to_string_lossy()])
            .spawn();
    }

    Ok(out_path.to_string_lossy().to_string())
}