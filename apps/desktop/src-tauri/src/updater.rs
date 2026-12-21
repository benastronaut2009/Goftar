use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use tauri::Emitter;

pub const CURRENT_VERSION: &str = "0.3.3-beta";
const RELEASES_API: &str = "https://api.github.com/repos/benastronaut2009/Goftar/releases?per_page=8";

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    draft: bool,
    assets: Vec<GhAsset>,
}

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub notes: String,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_size: u64,
    pub has_update: bool,
}

#[derive(Clone, Serialize)]
pub struct UpdateProgress {
    pub percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

fn parse_semver(v: &str) -> ((u32, u32, u32), Option<String>) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let (nums, pre) = match clean.split_once('-') {
        Some((a, b)) => (a, Some(b.to_string())),
        None => (clean, None),
    };
    let mut it = nums.split('.');
    let maj = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let min = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let pat = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    ((maj, min, pat), pre)
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let (c_num, c_pre) = parse_semver(candidate);
    let (cur_num, cur_pre) = parse_semver(current);
    if c_num != cur_num {
        return c_num > cur_num;
    }
    match (cur_pre, c_pre) {
        (Some(_), None) => true,        // نسخه پایدار از بتای هم‌شماره جدیدتر است
        (None, Some(_)) => false,
        (Some(a), Some(b)) => b > a,    // مثلاً rc.1 > beta
        (None, None) => false,
    }
}

pub fn fetch_latest_release() -> Result<UpdateInfo, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت شبکه: {e}"))?;

    let resp = client
        .get(RELEASES_API)
        .header("User-Agent", format!("Goftar/{CURRENT_VERSION}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("خطا در اتصال به گیت‌هاب: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("پاسخ نامعتبر گیت‌هاب: HTTP {}", resp.status()));
    }

    let body_text = resp
        .text()
        .map_err(|e| format!("خطا در خواندن اطلاعات ریلیز: {e}"))?;
    let releases: Vec<GhRelease> = serde_json::from_str(&body_text)
        .map_err(|e| format!("خطا در پردازش JSON ریلیز: {e}"))?;

    let newest = releases
        .into_iter()
        .filter(|r| !r.draft)
        .max_by(|a, b| {
            let pa = parse_semver(&a.tag_name);
            let pb = parse_semver(&b.tag_name);
            pa.0.cmp(&pb.0).then_with(|| match (&pa.1, &pb.1) {
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(x), Some(y)) => x.cmp(y),
                (None, None) => std::cmp::Ordering::Equal,
            })
        })
        .ok_or_else(|| "هیچ ریلیزی در گیت‌هاب پیدا نشد".to_string())?;

    let has_update = is_newer_version(&newest.tag_name, CURRENT_VERSION);
    let setup_asset = newest
        .assets
        .iter()
        .find(|a| a.name.ends_with("-setup.exe"))
        .or_else(|| newest.assets.iter().find(|a| a.name.ends_with(".exe")));

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: newest.tag_name.clone(),
        release_name: newest.name.unwrap_or(newest.tag_name),
        notes: newest.body.unwrap_or_default(),
        release_url: newest.html_url,
        download_url: setup_asset.map(|a| a.browser_download_url.clone()),
        asset_size: setup_asset.map(|a| a.size).unwrap_or(0),
        has_update,
    })
}

pub fn download_and_launch_installer(app: &tauri::AppHandle, url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("آدرس دانلود معتبر نیست".to_string());
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 20))
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت دانلود: {e}"))?;

    let mut resp = client
        .get(url)
        .header("User-Agent", format!("Goftar/{CURRENT_VERSION}"))
        .send()
        .map_err(|e| format!("خطا در دانلود نصاب: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("خطای دانلود آپدیت: HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let target = std::env::temp_dir().join("Goftar-update-setup.exe");
    let mut file = File::create(&target).map_err(|e| format!("خطا در ساخت فایل موقت آپدیت: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    loop {
        let n = resp.read(&mut buf).map_err(|e| format!("خطا در دریافت آپدیت: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded_bytes += n as u64;
        if last_emit.elapsed().as_millis() >= 120 {
            let percent = if total_bytes > 0 {
                ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(99.0) as u8
            } else {
                0
            };
            let _ = app.emit(
                "update-download-progress",
                UpdateProgress {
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

    let _ = app.emit(
        "update-download-progress",
        UpdateProgress {
            percent: 100,
            downloaded_bytes,
            total_bytes: downloaded_bytes,
        },
    );

    #[cfg(windows)]
    {
        std::process::Command::new(&target)
            .spawn()
            .map_err(|e| format!("خطا در اجرای نصاب جدید: {e}"))?;
    }

    Ok(())
}