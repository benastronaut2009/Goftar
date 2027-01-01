mod audio_fx;
mod bridge;
mod downloader;
mod hardware;
mod hotkey_hook;
mod layer4;
mod llama_runner;
mod media;
mod meetings;
mod mic_watch;
mod paste;
mod tts;
mod updater;

use arboard::Clipboard;
use downloader::{catalog, download_model_sync, ModelCatalogItem};
use goftar_core::{
    audio::list_input_devices,
    persian::{auto_punct::strip_pause_markers, process_persian_with_options, pure_persian::{analyze_pure_persian, EquivalenceSpan}},
    streaming::StreamingSession,
    onnx_stt::OnnxFastConformerTranscriber, stt::{Transcriber, WhisperTranscriber},
    DictationState, GoftarConfig, HotkeyMode,
};
use hardware::{detect_hardware, SystemHardware};
use hotkey_hook::HookAction;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, State, WindowEvent,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct HistoryItem {
    id: u64,
    timestamp_ms: u64,
    text: String,
    raw_text: String,
    duration_ms: u128,
    audio_duration_ms: u64,
    model_name: String,
    word_count: usize,
    char_count: usize,
}

impl Default for HistoryItem {
    fn default() -> Self {
        Self {
            id: 0,
            timestamp_ms: 0,
            text: String::new(),
            raw_text: String::new(),
            duration_ms: 0,
            audio_duration_ms: 0,
            model_name: String::new(),
            word_count: 0,
            char_count: 0,
        }
    }
}

struct AppState {
    session: Mutex<Option<StreamingSession>>,
    transcriber: Mutex<Option<(String, bool, i32, Arc<dyn Transcriber>)>>,
    config: Mutex<GoftarConfig>,
    history: Mutex<Vec<HistoryItem>>,
    is_busy: AtomicBool,
    meter_active: Arc<AtomicBool>,
    meter_level: Arc<AtomicU32>,
    download_cancel: Mutex<Option<Arc<AtomicBool>>>,
    llama: Arc<llama_runner::LlamaProcess>,
    audio_restore: Mutex<Option<audio_fx::AudioRestoreState>>,
    tts_state: Arc<tts::TtsPlaybackState>,
    media_cancel: Mutex<Option<Arc<AtomicBool>>>,
    meetings: meetings::MeetingsState,
    dismissed_call_app: Mutex<Option<String>>,
    pending_call_app: Mutex<Option<String>>,
}

#[derive(Clone, Serialize)]
struct TranscriptionResult {
    raw_text: String,
    processed_text: String,
    duration_ms: u128,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn run_with_large_stack<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce() -> Result<R, String> + Send + 'static,
    R: Send + 'static,
{
    let handle = std::thread::Builder::new()
        .name("goftar-whisper".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(f)
        .map_err(|e| format!("خطا در ساخت ترد پردازش: {e}"))?;
    handle
        .join()
        .map_err(|_| "ترد پردازش صوت با خطا متوقف شد".to_string())?
}

fn writable_models_dir(app: &tauri::AppHandle) -> PathBuf {
    let dev_models = [PathBuf::from("models"), PathBuf::from("../../../models")]
        .into_iter()
        .find(|d| d.exists());
    if let Some(d) = dev_models {
        d
    } else if let Ok(data_dir) = app.path().app_data_dir() {
        data_dir.join("models")
    } else {
        PathBuf::from("models")
    }
}

fn model_search_dirs(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("models"),
        PathBuf::from("../../models"),
        PathBuf::from("../../../models"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            dirs.push(parent.join("models"));
        }
    }
    if let Ok(data_dir) = app.path().app_data_dir() {
        dirs.push(data_dir.join("models"));
    }
    dirs
}

fn find_model_path(app: &tauri::AppHandle, file_name: &str) -> Option<PathBuf> {
    model_search_dirs(app)
        .into_iter()
        .map(|d| d.join(file_name))
        .find(|p| p.exists())
}

fn config_file_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("config.json"))
}

fn history_file_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("history.json"))
}

fn load_config_from_disk(app: &tauri::AppHandle) -> GoftarConfig {
    let hw = detect_hardware();
    if let Ok(path) = config_file_path(app) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(mut cfg) = serde_json::from_str::<GoftarConfig>(&raw) {
                // اصلاح خودکار اگر config قبلی روی گرافیک مجتمع 0 مانده باشد ولی کارت مجزا در اندیس دیگری باشد
                if !hw.gpus.is_empty() {
                    let invalid_idx = (cfg.gpu_device as usize) >= hw.gpus.len();
                    if !cfg.gpu_user_override || invalid_idx {
                        let changed = !cfg.use_gpu || cfg.gpu_device != hw.recommended_gpu_index;
                        cfg.use_gpu = true;
                        cfg.gpu_device = hw.recommended_gpu_index;
                        if changed {
                            let _ = save_config_to_disk(app, &cfg);
                        }
                    }
                }
                return cfg;
            }
        }
    }
    GoftarConfig {
        gpu_device: hw.recommended_gpu_index,
        ..GoftarConfig::default()
    }
}

fn save_config_to_disk(app: &tauri::AppHandle, cfg: &GoftarConfig) -> Result<(), String> {
    let path = config_file_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn load_history_from_disk(app: &tauri::AppHandle) -> Vec<HistoryItem> {
    if let Ok(path) = history_file_path(app) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(items) = serde_json::from_str::<Vec<HistoryItem>>(&raw) {
                return items;
            }
        }
    }
    Vec::new()
}

fn save_history_to_disk(app: &tauri::AppHandle, items: &[HistoryItem]) -> Result<(), String> {
    let path = history_file_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn prune_history_vec(items: &mut Vec<HistoryItem>, retention: &str) -> bool {
    let before = items.len();
    match retention {
        "off" => items.clear(),
        "24h" => {
            let cutoff = now_millis().saturating_sub(24 * 3600 * 1000);
            items.retain(|i| i.timestamp_ms >= cutoff);
        }
        "7d" => {
            let cutoff = now_millis().saturating_sub(7 * 24 * 3600 * 1000);
            items.retain(|i| i.timestamp_ms >= cutoff);
        }
        "30d" => {
            let cutoff = now_millis().saturating_sub(30 * 24 * 3600 * 1000);
            items.retain(|i| i.timestamp_ms >= cutoff);
        }
        _ => {}
    }
    items.len() != before
}

fn append_history_item(app: &tauri::AppHandle, item: HistoryItem) {
    let state = app.state::<AppState>();
    let retention = state
        .config
        .lock()
        .map(|c| c.history_retention.clone())
        .unwrap_or_else(|_| "30d".to_string());
    if retention == "off" {
        return;
    }
    let updated = {
        let mut guard = match state.history.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.insert(0, item);
        prune_history_vec(&mut guard, &retention);
        if guard.len() > 100 {
            guard.truncate(100);
        }
        guard.clone()
    };
    let _ = save_history_to_disk(app, &updated);
    let _ = app.emit("history-updated", updated);
}

#[cfg(windows)]
fn style_main_window_titlebar(_theme: &str) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "گفتار | Goftar\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            // گوشه گرد ویندوز ۱۱ (DWMWCP_ROUND = 2) برای پنجره بدون نوار عنوان
            let round: u32 = 2;
            let _ = DwmSetWindowAttribute(hwnd, 33, &round as *const u32 as *const _, 4);
        }
    }
}

#[cfg(windows)]
fn make_overlay_circular_glass(_overlay: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "Goftar HUD\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            let no_round: u32 = 1;
            let no_border: u32 = 0xFFFFFFFE;
            let no_backdrop: u32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, 33, &no_round as *const u32 as *const _, 4);
            let _ = DwmSetWindowAttribute(hwnd, 34, &no_border as *const u32 as *const _, 4);
            let _ = DwmSetWindowAttribute(hwnd, 38, &no_backdrop as *const u32 as *const _, 4);
        }
    }
}

fn position_overlay(app: &tauri::AppHandle, overlay: &tauri::WebviewWindow) {
    let pos_mode = app
        .state::<AppState>()
        .config
        .lock()
        .map(|c| c.hud_position.clone())
        .unwrap_or_else(|_| "bottom".to_string());

    if let Ok(Some(monitor)) = overlay.current_monitor() {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        if let Ok(win_size) = overlay.outer_size() {
            let x = mon_pos.x + (mon_size.width as i32 - win_size.width as i32) / 2;
            let y = if pos_mode == "top" {
                mon_pos.y + 22
            } else {
                mon_pos.y + mon_size.height as i32 - win_size.height as i32 - 74
            };
            let _ = overlay.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn emit_state(app: &tauri::AppHandle, state: DictationState) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        match &state {
            DictationState::Idle => {
                let _ = overlay.hide();
                hotkey_hook::set_recording_active(false);
            }
            DictationState::Cancelled => {
                hotkey_hook::set_recording_active(false);
                #[cfg(windows)]
                make_overlay_circular_glass(&overlay);
                position_overlay(app, &overlay);
                let _ = overlay.show();
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(380));
                    if let Some(ov) = app_clone.get_webview_window("overlay") {
                        let _ = ov.hide();
                    }
                    let _ = app_clone.emit("dictation-state", DictationState::Idle);
                });
            }
            DictationState::Error(_) => {
                hotkey_hook::set_recording_active(false);
                #[cfg(windows)]
                make_overlay_circular_glass(&overlay);
                position_overlay(app, &overlay);
                let _ = overlay.show();
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                    if let Some(ov) = app_clone.get_webview_window("overlay") {
                        let _ = ov.hide();
                    }
                });
            }
            _ => {
                #[cfg(windows)]
                make_overlay_circular_glass(&overlay);
                position_overlay(app, &overlay);
                let _ = overlay.show();
            }
        }
    }
    app.emit("dictation-state", state).map_err(|e| e.to_string())
}

async fn get_or_load_transcriber(
    app: &tauri::AppHandle,
    model_name: &str,
    use_gpu: bool,
    gpu_device: i32,
) -> Result<Arc<dyn Transcriber>, String> {
    let state = app.state::<AppState>();
    {
        let guard = state
            .transcriber
            .lock()
            .map_err(|_| "خطا در قفل مدل".to_string())?;
        if let Some((loaded_name, loaded_gpu, loaded_dev, existing)) = guard.as_ref() {
            if loaded_name == model_name && *loaded_gpu == use_gpu && *loaded_dev == gpu_device {
                return Ok(Arc::clone(existing));
            }
        }
    }

    let model_path = find_model_path(app, model_name)
        .ok_or_else(|| format!("مدل {model_name} پیدا نشد؛ لطفاً از بخش مدل‌ها دانلود کنید."))?;

    let hw = detect_hardware();
    let is_integrated_amd = hw
        .gpus
        .iter()
        .find(|g| g.index == gpu_device)
        .is_some_and(|g| !g.is_discrete && g.name.to_lowercase().contains("amd"));

    let is_onnx = model_name.ends_with(".onnx");
    let loaded: Arc<dyn Transcriber> = tauri::async_runtime::spawn_blocking(move || {
        run_with_large_stack(move || -> Result<Arc<dyn Transcriber>, String> {
            if is_onnx {
                let meta_path = model_path.with_file_name("fastconformer-fa-ctc.meta.json");
                eprintln!("Loading ONNX FastConformer {:?} (meta {:?})", model_path, meta_path);
                let onnx_eng = OnnxFastConformerTranscriber::from_files(&model_path, &meta_path)?;
                return Ok(Arc::new(onnx_eng));
            }
            eprintln!(
                "Loading Whisper model {:?} (use_gpu={}, gpu_device={})",
                model_path, use_gpu, gpu_device
            );
            if use_gpu && is_integrated_amd {
                unsafe {
                    std::env::set_var("GGML_VK_DISABLE_COOPMAT", "1");
                }
            }
            match WhisperTranscriber::from_file_with_options(&model_path, use_gpu, gpu_device) {
                Ok(t) => Ok(Arc::new(t)),
                Err(gpu_err) if use_gpu => {
                    eprintln!("GPU init failed ({gpu_err}), falling back to CPU...");
                    let cpu_t = WhisperTranscriber::from_file_with_options(&model_path, false, 0)?;
                    Ok(Arc::new(cpu_t))
                }
                Err(e) => Err(e),
            }
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut guard = state
        .transcriber
        .lock()
        .map_err(|_| "خطا در قفل مدل".to_string())?;
    *guard = Some((model_name.to_string(), use_gpu, gpu_device, Arc::clone(&loaded)));
    Ok(loaded)
}

async fn start_streaming_session(app: &tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در خواندن تنظیمات".to_string())?
        .clone();

    if !cfg.mic_enabled {
        return Err("میکروفون به صورت دستی خاموش شده است".to_string());
    }

    if state.session.lock().map_err(|_| "قفل سشن".to_string())?.is_some() {
        return Err("ضبط در حال انجام است".to_string());
    }

    let engine = get_or_load_transcriber(app, &cfg.model_name, cfg.use_gpu, cfg.gpu_device).await?;
    audio_fx::play_cue(true, cfg.sound_preset.clone(), cfg.sound_volume);
    let restore = audio_fx::begin_dictation_audio_action(&cfg.dictation_audio_action);
    if let Ok(mut ar) = state.audio_restore.lock() {
        *ar = Some(restore);
    }

    state.meter_level.store(0.0_f32.to_bits(), Ordering::Relaxed);
    state.meter_active.store(true, Ordering::Relaxed);

    let session = match StreamingSession::start_with_meter(
        cfg.input_device,
        engine,
        None,
        Some(Arc::clone(&state.meter_level)),
    ) {
        Ok(s) => s,
        Err(e) => {
            if let Ok(mut ar) = state.audio_restore.lock() {
                if let Some(prev) = ar.take() {
                    audio_fx::restore_dictation_audio_action(prev);
                }
            }
            return Err(e);
        }
    };

    {
        let mut guard = state.session.lock().map_err(|_| "قفل سشن".to_string())?;
        *guard = Some(session);
    }

    let meter_app = app.clone();
    let meter_active = Arc::clone(&state.meter_active);
    let meter_level = Arc::clone(&state.meter_level);
    std::thread::spawn(move || {
        while meter_active.load(Ordering::Relaxed) {
            let lvl = f32::from_bits(meter_level.load(Ordering::Relaxed));
            let _ = meter_app.emit("audio-level", lvl);
            std::thread::sleep(std::time::Duration::from_millis(35));
        }
        let _ = meter_app.emit("audio-level", 0.0_f32);
    });

    hotkey_hook::set_recording_active(true);
    emit_state(app, DictationState::Listening)?;
    Ok(())
}

async fn run_stop_and_transcribe(
    app: &tauri::AppHandle,
    allow_auto_paste: bool,
) -> Result<TranscriptionResult, String> {
    hotkey_hook::set_recording_active(false);
    let state = app.state::<AppState>();
    state.meter_active.store(false, Ordering::Relaxed);

    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در خواندن تنظیمات".to_string())?
        .clone();

    let session = {
        let mut guard = state.session.lock().map_err(|_| "قفل سشن".to_string())?;
        guard
            .take()
            .ok_or_else(|| "هیچ ضبط فعالی وجود ندارد".to_string())?
    };

    audio_fx::play_cue(false, cfg.sound_preset.clone(), cfg.sound_volume);
    if let Ok(mut ar) = state.audio_restore.lock() {
        if let Some(prev) = ar.take() {
            std::thread::spawn(move || audio_fx::restore_dictation_audio_action(prev));
        }
    }

    emit_state(app, DictationState::Processing)?;

    let (raw_text, duration_ms, audio_duration_ms) =
        tauri::async_runtime::spawn_blocking(move || session.stop())
            .await
            .map_err(|e| e.to_string())??;

    // حداقل ۲۰۰ms مکث تا انیمیشن فیروزه‌ای جمع‌شدن به مرکز دیده شود
    if duration_ms < 200 {
        std::thread::sleep(std::time::Duration::from_millis((200 - duration_ms) as u64));
    }

    let mut processed_text = process_persian_with_options(&raw_text, &cfg.persian_options());
    let clean_raw = strip_pause_markers(&raw_text);

    if cfg.layer4_enabled && !processed_text.trim().is_empty() {
        if cfg.layer4_provider == "builtin_llama" {
            let app_l = app.clone();
            let proc_l = Arc::clone(&state.llama);
            let _ = tauri::async_runtime::spawn_blocking(move || {
                llama_runner::ensure_server_running(&app_l, &proc_l)
            })
            .await;
        }
        let cfg_l4 = cfg.clone();
        let txt_l4 = processed_text.clone();
        if let Ok(Ok(rewritten)) =
            tauri::async_runtime::spawn_blocking(move || layer4::rewrite_with_layer4(&cfg_l4, &txt_l4))
                .await
        {
            if !rewritten.trim().is_empty() {
                processed_text = rewritten;
            }
        }
    }

    // انیمیشن جمع‌شدن نرم HUD از لبه به مرکز قبل از بسته شدن
    let _ = app.emit("hud-closing", ());
    let _ = tauri::async_runtime::spawn_blocking(|| {
        std::thread::sleep(std::time::Duration::from_millis(230));
    })
    .await;

    emit_state(app, DictationState::Idle)?;

    if !processed_text.trim().is_empty() {
        let ts = now_millis();
        let word_count = processed_text.split_whitespace().count();
        let char_count = processed_text.chars().count();
        append_history_item(
            app,
            HistoryItem {
                id: ts,
                timestamp_ms: ts,
                text: processed_text.clone(),
                raw_text: clean_raw.clone(),
                duration_ms,
                audio_duration_ms,
                model_name: cfg.model_name.clone(),
                word_count,
                char_count,
            },
        );
    }

    if allow_auto_paste && cfg.auto_paste && !processed_text.trim().is_empty() {
        let to_paste = processed_text.clone();
        let _ =
            tauri::async_runtime::spawn_blocking(move || paste::paste_text_at_cursor(&to_paste))
                .await;
    }

    let res = TranscriptionResult {
        raw_text: clean_raw,
        processed_text,
        duration_ms,
    };
    let _ = app.emit("last-transcription", res.clone());
    Ok(res)
}

fn handle_hook_action(app: tauri::AppHandle, action: HookAction) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        match action {
            HookAction::Cancel => {
                state.meter_active.store(false, Ordering::Relaxed);
                if let Ok(mut ar) = state.audio_restore.lock() {
                    if let Some(prev) = ar.take() {
                        std::thread::spawn(move || audio_fx::restore_dictation_audio_action(prev));
                    }
                }
                let session = state.session.lock().ok().and_then(|mut g| g.take());
                if let Some(s) = session {
                    s.cancel();
                }
                let _ = emit_state(&app, DictationState::Cancelled);
                let _ = app.emit("dictation-cancelled", ());
            }
            HookAction::Start => {
                if state.is_busy.swap(true, Ordering::SeqCst) {
                    return;
                }
                if let Err(e) = start_streaming_session(&app).await {
                    let _ = emit_state(&app, DictationState::Error(e));
                }
                state.is_busy.store(false, Ordering::SeqCst);
            }
            HookAction::Stop => {
                while state.is_busy.swap(true, Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                if state.session.lock().map(|g| g.is_some()).unwrap_or(false) {
                    if let Err(e) = run_stop_and_transcribe(&app, true).await {
                        let _ = emit_state(&app, DictationState::Error(e));
                    }
                } else {
                    let _ = emit_state(&app, DictationState::Idle);
                }
                state.is_busy.store(false, Ordering::SeqCst);
            }
        }
    });
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Result<GoftarConfig, String> {
    state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "خطا در خواندن تنظیمات".to_string())
}

#[tauri::command]
fn get_history(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Vec<HistoryItem>, String> {
    let retention = state
        .config
        .lock()
        .map(|c| c.history_retention.clone())
        .unwrap_or_else(|_| "30d".to_string());
    let mut guard = state
        .history
        .lock()
        .map_err(|_| "خطا در خواندن تاریخچه".to_string())?;
    if prune_history_vec(&mut guard, &retention) {
        let _ = save_history_to_disk(&app, &guard);
    }
    Ok(guard.clone())
}

#[tauri::command]
fn get_system_locale() -> String {
    audio_fx::detect_system_ui_language()
}

#[tauri::command]
fn preview_sound(preset: String, volume: u8) {
    audio_fx::play_cue(true, preset, volume);
}

#[tauri::command]
fn get_tts_status(app: tauri::AppHandle) -> tts::TtsStatus {
    tts::get_tts_status(&app)
}

#[tauri::command]
async fn install_piper_voice(app: tauri::AppHandle, voice_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || tts::install_piper_voice(&app, &voice_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn speak_text(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    let tts_st = Arc::clone(&state.tts_state);
    tauri::async_runtime::spawn_blocking(move || run_with_large_stack(move || tts::synthesize_and_play(&app, &tts_st, &cfg, &text)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn stop_tts(app: tauri::AppHandle, state: State<'_, AppState>) {
    state.tts_state.stop();
    let _ = app.emit("tts-state", "idle");
}

#[tauri::command]
fn save_tts_wav(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    tts::save_last_wav_to_downloads(&app, &state.tts_state)
}

#[tauri::command]
fn get_media_tools_status(app: tauri::AppHandle) -> media::MediaToolsStatus {
    media::get_tools_status(&app)
}

#[tauri::command]
async fn install_media_tools(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::install_media_tools(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn pick_media_file() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter(
                "Audio & Video",
                &["mp3", "wav", "m4a", "ogg", "opus", "flac", "mp4", "mkv", "mov", "webm", "avi"],
            )
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
async fn transcribe_media_source(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    source: String,
) -> Result<media::MediaResult, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    let engine = get_or_load_transcriber(&app, &cfg.model_name, cfg.use_gpu, cfg.gpu_device).await?;

    let cancel_flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut g) = state.media_cancel.lock() {
        if let Some(old) = g.take() {
            old.store(true, Ordering::Relaxed);
        }
        *g = Some(Arc::clone(&cancel_flag));
    }

    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_with_large_stack(move || {
            media::transcribe_media_source(&app_clone, engine, &cfg, &source, cancel_flag)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_media_transcription(state: State<'_, AppState>) {
    if let Ok(mut g) = state.media_cancel.lock() {
        if let Some(flag) = g.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
fn save_media_output(app: tauri::AppHandle, ext: String, content: String) -> Result<String, String> {
    media::save_text_file_to_downloads(&app, &ext, &content)
}

#[tauri::command]
fn get_meetings(state: State<'_, AppState>) -> Result<Vec<meetings::MeetingRecord>, String> {
    state
        .meetings
        .list
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "خطا در خواندن جلسات".to_string())
}

#[tauri::command]
async fn start_meeting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    title: String,
    source: String,
) -> Result<meetings::MeetingRecord, String> {
    use goftar_core::streaming::MeetingAudioSource;

    let cfg = state.config.lock().map_err(|_| "قفل تنظیمات".to_string())?.clone();
    let audio_src = match source.as_str() {
        "system" => MeetingAudioSource::System,
        "both" => MeetingAudioSource::Both,
        _ => MeetingAudioSource::Mic,
    };

    if matches!(audio_src, MeetingAudioSource::Mic | MeetingAudioSource::Both) && !cfg.mic_enabled {
        return Err("میکروفون به صورت دستی خاموش شده است (برای ضبط صدای کامپیوتر گزینه صدای سیستم را انتخاب کنید)".to_string());
    }
    if state.meetings.active.lock().map_err(|_| "قفل جلسه".to_string())?.is_some() {
        return Err("یک جلسه در حال ضبط است".to_string());
    }
    let engine = get_or_load_transcriber(&app, &cfg.model_name, cfg.use_gpu, cfg.gpu_device).await?;
    let ts = now_millis();
    let rec = meetings::MeetingRecord {
        id: ts,
        title: if title.trim().is_empty() { "جلسه بدون عنوان".to_string() } else { title.trim().to_string() },
        created_at_ms: ts,
        duration_ms: 0,
        segments: Vec::new(),
        summary: String::new(),
    };

    let app_seg = app.clone();
    let cfg_opts = cfg.persian_options();
    let stream = goftar_core::streaming::MeetingStream::start_with_source(
        cfg.input_device,
        audio_src,
        engine,
        move |offset_ms, speaker, raw| {
            let processed = process_persian_with_options(&raw, &cfg_opts);
            if processed.trim().is_empty() {
                return;
            }
            let seg = meetings::MeetingSegment {
                offset_ms,
                speaker,
                text: processed,
            };
            let st = app_seg.state::<AppState>();
            if let Ok(mut act) = st.meetings.active.lock() {
                if let Some(a) = act.as_mut() {
                    a.record.segments.push(seg.clone());
                }
            }
            let _ = app_seg.emit("meeting-segment", seg);
        },
    )?;

    if let Ok(mut act) = state.meetings.active.lock() {
        *act = Some(meetings::ActiveMeeting {
            record: rec.clone(),
            stream: Some(stream),
        });
    }
    Ok(rec)
}

#[tauri::command]
async fn stop_meeting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<meetings::MeetingRecord, String> {
    let stream = {
        let mut act = state.meetings.active.lock().map_err(|_| "قفل جلسه".to_string())?;
        let Some(a) = act.as_mut() else {
            return Err("هیچ جلسه فعالی وجود ندارد".to_string());
        };
        a.stream.take()
    };

    let dur = if let Some(st) = stream {
        tauri::async_runtime::spawn_blocking(move || st.stop())
            .await
            .map_err(|e| e.to_string())??
    } else {
        0
    };

    let finished = {
        let mut act = state.meetings.active.lock().map_err(|_| "قفل جلسه".to_string())?;
        let Some(mut a) = act.take() else {
            return Err("جلسه پیدا نشد".to_string());
        };
        a.record.duration_ms = dur;
        a.record
    };

    let updated = {
        let mut list = state.meetings.list.lock().map_err(|_| "قفل لیست جلسات".to_string())?;
        list.insert(0, finished.clone());
        list.clone()
    };
    let _ = meetings::save_meetings(&app, &updated);
    let _ = app.emit("meetings-updated", updated);
    Ok(finished)
}

#[tauri::command]
fn rename_meeting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: u64,
    new_title: String,
) -> Result<Vec<meetings::MeetingRecord>, String> {
    let trimmed = new_title.trim();
    if trimmed.is_empty() {
        return Err("عنوان جلسه نمی‌تواند خالی باشد".to_string());
    }
    let updated = {
        let mut list = state.meetings.list.lock().map_err(|_| "قفل لیست جلسات".to_string())?;
        if let Some(m) = list.iter_mut().find(|m| m.id == id) {
            m.title = trimmed.to_string();
        }
        list.clone()
    };
    meetings::save_meetings(&app, &updated)?;
    let _ = app.emit("meetings-updated", updated.clone());
    Ok(updated)
}

#[tauri::command]
fn delete_meeting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: u64,
) -> Result<Vec<meetings::MeetingRecord>, String> {
    let updated = {
        let mut list = state.meetings.list.lock().map_err(|_| "قفل لیست".to_string())?;
        list.retain(|m| m.id != id);
        list.clone()
    };
    meetings::save_meetings(&app, &updated)?;
    let _ = app.emit("meetings-updated", updated.clone());
    Ok(updated)
}

#[tauri::command]
async fn summarize_meeting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: u64,
) -> Result<meetings::MeetingRecord, String> {
    let cfg = state.config.lock().map_err(|_| "قفل تنظیمات".to_string())?.clone();
    if cfg.layer4_provider == "builtin_llama" {
        let proc_l = Arc::clone(&state.llama);
        let app_l = app.clone();
        tauri::async_runtime::spawn_blocking(move || llama_runner::ensure_server_running(&app_l, &proc_l))
            .await
            .map_err(|e| e.to_string())??;
    }

    let target = {
        let list = state.meetings.list.lock().map_err(|_| "قفل لیست".to_string())?;
        list.iter().find(|m| m.id == id).cloned().ok_or_else(|| "جلسه پیدا نشد".to_string())?
    };

    let cfg_c = cfg.clone();
    let rec_c = target.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        meetings::summarize_meeting_with_ai(&cfg_c, &rec_c)
    })
    .await
    .map_err(|e| e.to_string())??;

    let (updated_rec, updated_list) = {
        let mut list = state.meetings.list.lock().map_err(|_| "قفل لیست".to_string())?;
        if let Some(m) = list.iter_mut().find(|m| m.id == id) {
            m.summary = summary;
        }
        let rec = list.iter().find(|m| m.id == id).cloned().unwrap();
        (rec, list.clone())
    };
    meetings::save_meetings(&app, &updated_list)?;
    let _ = app.emit("meetings-updated", updated_list);
    Ok(updated_rec)
}

#[cfg(windows)]
fn strip_meeting_hud_border() {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
    let title: Vec<u16> = "Goftar Meeting Prompt\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            let no_round: u32 = 1;
            let no_border: u32 = 0xFFFFFFFE;
            let no_backdrop: u32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, 33, &no_round as *const u32 as *const _, 4);
            let _ = DwmSetWindowAttribute(hwnd, 34, &no_border as *const u32 as *const _, 4);
            let _ = DwmSetWindowAttribute(hwnd, 38, &no_backdrop as *const u32 as *const _, 4);
        }
    }
}

fn position_meeting_hud_top(win: &tauri::WebviewWindow) {
    if let Ok(Some(monitor)) = win.current_monitor() {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        if let Ok(win_size) = win.outer_size() {
            let x = mon_pos.x + (mon_size.width as i32 - win_size.width as i32) / 2;
            let y = mon_pos.y + 18;
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
}

#[tauri::command]
fn get_pending_meeting_prompt(state: State<'_, AppState>) -> Option<String> {
    state.pending_call_app.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
fn dismiss_meeting_prompt(app: tauri::AppHandle, state: State<'_, AppState>, app_name: String) {
    let resolved = if app_name.trim().is_empty() {
        state.pending_call_app.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
    } else {
        app_name
    };
    if !resolved.is_empty() {
        if let Ok(mut g) = state.dismissed_call_app.lock() {
            *g = Some(resolved);
        }
    }
    if let Ok(mut p) = state.pending_call_app.lock() {
        *p = None;
    }
    if let Some(w) = app.get_webview_window("meeting_hud") {
        let _ = w.hide();
    }
}

#[tauri::command]
async fn accept_meeting_prompt(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    app_name: String,
) -> Result<(), String> {
    let resolved = if app_name.trim().is_empty() {
        state
            .pending_call_app
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| "Meeting".to_string())
    } else {
        app_name
    };
    if let Ok(mut g) = state.dismissed_call_app.lock() {
        *g = Some(resolved.clone());
    }
    if let Ok(mut p) = state.pending_call_app.lock() {
        *p = None;
    }
    if let Some(w) = app.get_webview_window("meeting_hud") {
        let _ = w.hide();
    }
    let _ = start_meeting(app.clone(), state, resolved, "both".to_string()).await?;
    let _ = app.emit("meeting-auto-started", ());
    Ok(())
}

#[tauri::command]
fn export_meeting_md(app: tauri::AppHandle, state: State<'_, AppState>, id: u64) -> Result<String, String> {
    let rec = {
        let list = state.meetings.list.lock().map_err(|_| "قفل لیست".to_string())?;
        list.iter().find(|m| m.id == id).cloned().ok_or_else(|| "جلسه پیدا نشد".to_string())?
    };
    let md = meetings::format_meeting_markdown(&rec);
    media::save_text_file_to_downloads(&app, "md", &md)
}

#[tauri::command]
fn delete_history_item(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: u64,
) -> Result<Vec<HistoryItem>, String> {
    let updated = {
        let mut guard = state
            .history
            .lock()
            .map_err(|_| "خطا در قفل تاریخچه".to_string())?;
        guard.retain(|item| item.id != id);
        guard.clone()
    };
    save_history_to_disk(&app, &updated)?;
    let _ = app.emit("history-updated", updated.clone());
    Ok(updated)
}

#[tauri::command]
fn clear_history(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<HistoryItem>, String> {
    {
        let mut guard = state
            .history
            .lock()
            .map_err(|_| "خطا در قفل تاریخچه".to_string())?;
        guard.clear();
    }
    save_history_to_disk(&app, &[])?;
    let _ = app.emit("history-updated", Vec::<HistoryItem>::new());
    Ok(Vec::new())
}

#[tauri::command]
fn copy_to_clipboard(text: String) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("خطا در دسترسی به کلیپ‌بورد: {e}"))?;
    cb.set_text(text)
        .map_err(|e| format!("خطا در کپی کردن متن: {e}"))
}

#[tauri::command]
fn pause_hotkey() -> Result<(), String> {
    hotkey_hook::start_capture();
    Ok(())
}

#[tauri::command]
fn resume_hotkey() -> Result<(), String> {
    hotkey_hook::stop_capture();
    Ok(())
}

#[tauri::command]
fn save_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut new_config: GoftarConfig,
) -> Result<GoftarConfig, String> {
    hotkey_hook::set_system_enabled(new_config.system_enabled);
    hotkey_hook::update_binding(&new_config.hotkey, new_config.hotkey_mode.clone())?;
    hotkey_hook::stop_capture();

    // نگهداری حداکثر ۳ مدل اخیرِ استفاده‌شده
    let mut recents: Vec<String> = Vec::new();
    if !new_config.model_name.trim().is_empty() {
        recents.push(new_config.model_name.clone());
    }
    for m in &new_config.recent_models {
        if !recents.contains(m) && recents.len() < 3 {
            recents.push(m.clone());
        }
    }
    for def_m in goftar_core::default_recent_models() {
        if !recents.contains(&def_m) && recents.len() < 3 {
            recents.push(def_m);
        }
    }
    new_config.recent_models = recents;

    save_config_to_disk(&app, &new_config)?;

    // اگر کاربر بازه نگهداری تاریخچه را تغییر داد، فوراً اعمال شود
    if let Ok(mut h_guard) = state.history.lock() {
        if prune_history_vec(&mut h_guard, &new_config.history_retention) {
            let _ = save_history_to_disk(&app, &h_guard);
            let _ = app.emit("history-updated", h_guard.clone());
        }
    }

    if let Some(tray) = app.tray_by_id("main-tray") {
        let mode_str = match new_config.hotkey_mode {
            HotkeyMode::Hold => "نگه‌داشتن",
            HotkeyMode::Toggle => "ضربه",
        };
        let _ = tray.set_tooltip(Some(format!(
            "گفتار | Goftar ({} - {})",
            new_config.hotkey, mode_str
        )));
    }

    #[cfg(windows)]
    style_main_window_titlebar(&new_config.ui_theme);

    {
        let mut guard = state
            .config
            .lock()
            .map_err(|_| "خطا در قفل تنظیمات".to_string())?;
        *guard = new_config.clone();
    }
    Ok(new_config)
}

#[tauri::command]
fn get_system_hardware() -> SystemHardware {
    detect_hardware()
}

#[tauri::command]
fn get_model_catalog() -> Vec<ModelCatalogItem> {
    catalog()
}

#[tauri::command]
async fn download_model(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    model_name: String,
) -> Result<String, String> {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut g = state
            .download_cancel
            .lock()
            .map_err(|_| "قفل دانلود".to_string())?;
        if let Some(old) = g.take() {
            old.store(true, Ordering::Relaxed);
        }
        *g = Some(Arc::clone(&cancel_flag));
    }

    let target_dir = writable_models_dir(&app);
    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        download_model_sync(&app_clone, &model_name, target_dir, cancel_flag)
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(res.to_string_lossy().to_string())
}

#[tauri::command]
fn cancel_model_download(state: State<'_, AppState>) {
    if let Ok(mut g) = state.download_cancel.lock() {
        if let Some(flag) = g.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
fn get_autostart_enabled(app: tauri::AppHandle) -> bool {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        return app.autolaunch().is_enabled().unwrap_or(false);
    }
    #[cfg(not(desktop))]
    false
}

#[tauri::command]
fn set_autostart_enabled(app: tauri::AppHandle, enable: bool) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let mgr = app.autolaunch();
        if enable {
            mgr.enable()
                .map_err(|e| format!("خطا در فعال‌سازی اجرای خودکار: {e}"))?;
        } else {
            let _ = mgr.disable();
        }
        return Ok(mgr.is_enabled().unwrap_or(enable));
    }
    #[cfg(not(desktop))]
    Ok(false)
}

#[tauri::command]
fn list_available_models(app: tauri::AppHandle) -> Vec<String> {
    let mut found = BTreeSet::new();
    for dir in model_search_dirs(&app) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ext = path.extension().and_then(|e| e.to_str()); if ext == Some("bin") || ext == Some("onnx") {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        found.insert(name.to_string());
                    }
                }
            }
        }
    }
    found.into_iter().collect()
}

#[tauri::command]
fn list_microphones() -> Vec<String> {
    list_input_devices()
}

#[tauri::command]
fn open_models_folder(app: tauri::AppHandle) -> Result<(), String> {
    let target = writable_models_dir(&app);
    let _ = std::fs::create_dir_all(&target);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("آدرس نامعتبر است".to_string());
    }
    #[cfg(windows)]
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn persist_window_state_now(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let cfg_opt = state.config.lock().ok().map(|g| g.clone());
    if let Some(cfg) = cfg_opt {
        let _ = save_config_to_disk(app, &cfg);
    }
}

#[tauri::command]
fn restart_app(app: tauri::AppHandle) {
    app.state::<AppState>().llama.stop();
    persist_window_state_now(&app);
    app.restart();
}

#[tauri::command]
fn win_minimize(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.minimize();
    }
}

#[tauri::command]
fn win_toggle_maximize(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        } else {
            let _ = w.maximize();
        }
    }
}

#[tauri::command]
fn win_hide(app: tauri::AppHandle) {
    persist_window_state_now(&app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.state::<AppState>().llama.stop();
    persist_window_state_now(&app);
    app.exit(0);
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(updater::fetch_latest_release)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_and_install_update(app: tauri::AppHandle, download_url: String) -> Result<(), String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        updater::download_and_launch_installer(&app_clone, &download_url)
    })
    .await
    .map_err(|e| e.to_string())??;

    app.state::<AppState>().llama.stop();
    persist_window_state_now(&app);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn check_model_ready(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let model_name = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .model_name
        .clone();
    match find_model_path(&app, &model_name) {
        Some(p) => Ok(p.to_string_lossy().to_string()),
        None => Err(format!("فایل مدل {model_name} در پوشه models پیدا نشد")),
    }
}

#[tauri::command]
fn analyze_pure_persian_text(text: String) -> Vec<EquivalenceSpan> {
    analyze_pure_persian(&text)
}

#[tauri::command]
fn preview_persian_processing(state: State<'_, AppState>, text: String) -> Result<String, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    Ok(process_persian_with_options(&text, &cfg.persian_options()))
}

#[tauri::command]
async fn preview_layer4(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<String, String> {
    let cfg_chk = state.config.lock().map_err(|_| "خطا".to_string())?.clone();
    if cfg_chk.layer4_provider == "builtin_llama" {
        let proc_l = Arc::clone(&state.llama);
        let app_l = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            llama_runner::ensure_server_running(&app_l, &proc_l)
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    let base = process_persian_with_options(&text, &cfg.persian_options());
    tauri::async_runtime::spawn_blocking(move || layer4::rewrite_with_layer4(&cfg, &base))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn detect_ollama_models() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(layer4::list_local_ollama_models)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn test_layer4_connection(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<layer4::ConnectionTestResult, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    let proc_l = Arc::clone(&state.llama);
    tauri::async_runtime::spawn_blocking(move || {
        if cfg.layer4_provider == "builtin_llama" {
            if let Err(e) = llama_runner::ensure_server_running(&app, &proc_l) {
                return layer4::ConnectionTestResult {
                    ok: false,
                    latency_ms: 0,
                    message: e,
                };
            }
        }
        layer4::test_connection(&cfg)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_builtin_llama_status(app: tauri::AppHandle, state: State<'_, AppState>) -> llama_runner::LlamaStatus {
    llama_runner::get_status(&app, &state.llama)
}

#[tauri::command]
async fn setup_builtin_llama(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || llama_runner::setup_builtin_llama(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_overlay_state(app: tauri::AppHandle, state: DictationState) -> Result<(), String> {
    emit_state(&app, state)
}

#[tauri::command]
async fn start_recording(app: tauri::AppHandle) -> Result<(), String> {
    start_streaming_session(&app).await
}

#[tauri::command]
async fn cancel_recording(app: tauri::AppHandle) -> Result<(), String> {
    handle_hook_action(app, HookAction::Cancel);
    Ok(())
}

#[tauri::command]
async fn stop_and_transcribe(app: tauri::AppHandle) -> Result<TranscriptionResult, String> {
    run_stop_and_transcribe(&app, false).await
}

pub(crate) fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    hardware::isolate_amd_vulkan_if_nvidia_present();
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {info}\n");
        eprintln!("{msg}");
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let log_dir = std::path::PathBuf::from(local).join("org.goftar.app");
            let _ = std::fs::create_dir_all(&log_dir);
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_dir.join("crash.log"))
                .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
        }
    }));
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::MacosLauncher;
        builder = builder.plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ));
    }

    builder
        .manage(AppState {
            session: Mutex::new(None),
            transcriber: Mutex::new(None),
            config: Mutex::new(GoftarConfig::default()),
            history: Mutex::new(Vec::new()),
            is_busy: AtomicBool::new(false),
            meter_active: Arc::new(AtomicBool::new(false)),
            meter_level: Arc::new(AtomicU32::new(0)),
            download_cancel: Mutex::new(None),
            llama: Arc::new(llama_runner::LlamaProcess::new()),
            audio_restore: Mutex::new(None),
            tts_state: Arc::new(tts::TtsPlaybackState::new()),
            media_cancel: Mutex::new(None),
            meetings: meetings::MeetingsState::new(),
            dismissed_call_app: Mutex::new(None),
            pending_call_app: Mutex::new(None),
        })
        .setup(|app| {
            let loaded_cfg = load_config_from_disk(app.handle());
            if let Ok(mut mg) = app.state::<AppState>().meetings.list.lock() { *mg = meetings::load_meetings(app.handle()); }
            let mut loaded_hist = load_history_from_disk(app.handle());
            if prune_history_vec(&mut loaded_hist, &loaded_cfg.history_retention) {
                let _ = save_history_to_disk(app.handle(), &loaded_hist);
            }
            hotkey_hook::set_system_enabled(loaded_cfg.system_enabled);
            {
                let state = app.state::<AppState>();
                if let Ok(mut guard) = state.config.lock() {
                    *guard = loaded_cfg.clone();
                }
                if let Ok(mut h_guard) = state.history.lock() {
                    *h_guard = loaded_hist;
                }
            }

            if let Some(main_win) = app.get_webview_window("main") {
                let w = loaded_cfg.window_width.max(620);
                let h = loaded_cfg.window_height.max(560);
                let _ = main_win.set_size(tauri::LogicalSize::new(w as f64, h as f64));
                let _ = main_win.center();
                if loaded_cfg.window_maximized {
                    let _ = main_win.maximize();
                }
                #[cfg(windows)]
                style_main_window_titlebar(&loaded_cfg.ui_theme);
            }

            if let Some(overlay) = app.get_webview_window("overlay") {
                #[cfg(windows)]
                make_overlay_circular_glass(&overlay);
            }

            let show_i = MenuItem::with_id(app, "show", "نمایش گفتار", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "خروج کامل", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip(format!("گفتار | Goftar ({})", loaded_cfg.hotkey))
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => {
                        persist_window_state_now(app);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            bridge::start_local_bridge(app.handle().clone());
            let hook_app = app.handle().clone();
            if let Err(e) = hotkey_hook::init_hook(
                &loaded_cfg.hotkey,
                loaded_cfg.hotkey_mode.clone(),
                move |action| handle_hook_action(hook_app.clone(), action),
            ) {
                eprintln!("Keyboard hook warning: {e}");
            }

            let app_preload = app.handle().clone();
            let auto_upd = loaded_cfg.auto_check_updates;
            tauri::async_runtime::spawn(async move {
                let _ = get_or_load_transcriber(
                    &app_preload,
                    &loaded_cfg.model_name,
                    loaded_cfg.use_gpu,
                    loaded_cfg.gpu_device,
                )
                .await;

                if auto_upd {
                    if let Ok(Ok(info)) = tauri::async_runtime::spawn_blocking(updater::fetch_latest_release).await {
                        if info.has_update {
                            let _ = app_preload.emit("update-available", info);
                        }
                    }
                }
            });

            // پایش پس‌زمینه برای تشخیص باز شدن میکروفون در Chrome / Discord / Telegram
            let watch_app = app.handle().clone();
            std::thread::spawn(move || {
                let mut currently_prompted: Option<String> = None;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(2400));
                    let st = watch_app.state::<AppState>();
                    let auto_detect = st.config.lock().map(|c| c.meeting_auto_detect).unwrap_or(true);
                    let dictating = st.session.lock().map(|s| s.is_some()).unwrap_or(false);
                    let in_meeting = st.meetings.active.lock().map(|m| m.is_some()).unwrap_or(false);

                    if !auto_detect || dictating || in_meeting {
                        if currently_prompted.is_some() {
                            currently_prompted = None;
                            if let Some(w) = watch_app.get_webview_window("meeting_hud") {
                                let _ = w.hide();
                            }
                        }
                        continue;
                    }

                    match mic_watch::detect_external_mic_app() {
                        Some(app_name) => {
                            let is_dismissed = st
                                .dismissed_call_app
                                .lock()
                                .ok()
                                .and_then(|g| g.clone())
                                .is_some_and(|d| d == app_name);
                            if !is_dismissed && currently_prompted.as_deref() != Some(&app_name) {
                                if let Ok(mut p) = st.pending_call_app.lock() { *p = Some(app_name.clone()); }
                                currently_prompted = Some(app_name.clone());
                                if let Some(w) = watch_app.get_webview_window("meeting_hud") {
                                    #[cfg(windows)]
                                    strip_meeting_hud_border();
                                    position_meeting_hud_top(&w);
                                    let _ = w.show();
                                    let _ = watch_app.emit("meeting-prompt", app_name);
                                }
                            }
                        }
                        None => {
                            if let Ok(mut g) = st.dismissed_call_app.lock() {
                                *g = None;
                            }
                            if currently_prompted.is_some() {
                                currently_prompted = None;
                                if let Some(w) = watch_app.get_webview_window("meeting_hud") {
                                    let _ = w.hide();
                                }
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Resized(_) => {
                        let app = window.app_handle();
                        let state = app.state::<AppState>();
                        let is_max = window.is_maximized().unwrap_or(false);
                        if let Ok(mut cfg) = state.config.lock() {
                            cfg.window_maximized = is_max;
                            if !is_max {
                                if let Ok(phys) = window.inner_size() {
                                    let scale = window.scale_factor().unwrap_or(1.0);
                                    let lw = (phys.width as f64 / scale).round() as u32;
                                    let lh = (phys.height as f64 / scale).round() as u32;
                                    if lw >= 620 && lh >= 560 {
                                        cfg.window_width = lw;
                                        cfg.window_height = lh;
                                    }
                                }
                            }
                        }
                    }
                    WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) => {
                        if let Some(first) = paths.first() {
                            let _ = window
                                .app_handle()
                                .emit("native-file-drop", first.to_string_lossy().to_string());
                        }
                    }
                    WindowEvent::Focused(true) => {
                        #[cfg(windows)]
                        {
                            let theme = window
                                .app_handle()
                                .state::<AppState>()
                                .config
                                .lock()
                                .map(|c| c.ui_theme.clone())
                                .unwrap_or_else(|_| "dark".to_string());
                            style_main_window_titlebar(&theme);
                        }
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        persist_window_state_now(window.app_handle());
                        let _ = window.hide();
                        api.prevent_close();
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_history,
            get_system_locale,
            preview_sound,
            get_tts_status,
            install_piper_voice,
            speak_text,
            stop_tts,
            save_tts_wav,
            get_media_tools_status,
            install_media_tools,
            pick_media_file,
            transcribe_media_source,
            cancel_media_transcription,
            save_media_output,
            get_meetings,
            start_meeting,
            stop_meeting,
            rename_meeting,
            delete_meeting,
            summarize_meeting,
            export_meeting_md,
            get_pending_meeting_prompt,
            dismiss_meeting_prompt,
            accept_meeting_prompt,
            delete_history_item,
            clear_history,
            copy_to_clipboard,
            pause_hotkey,
            resume_hotkey,
            get_system_hardware,
            get_model_catalog,
            download_model,
            cancel_model_download,
            get_autostart_enabled,
            set_autostart_enabled,
            list_available_models,
            list_microphones,
            open_models_folder,
            open_external_url,
            restart_app,
            win_minimize,
            win_toggle_maximize,
            win_hide,
            quit_app,
            check_for_updates,
            download_and_install_update,
            check_model_ready,
            preview_persian_processing,
            analyze_pure_persian_text,
            preview_layer4,
            detect_ollama_models,
            test_layer4_connection,
            get_builtin_llama_status,
            setup_builtin_llama,
            set_overlay_state,
            start_recording,
            cancel_recording,
            stop_and_transcribe
        ])
        .run(tauri::generate_context!())
        .expect("error while running Goftar");
}