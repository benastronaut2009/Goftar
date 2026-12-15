mod downloader;
mod hardware;
mod hotkey_hook;
mod paste;

use arboard::Clipboard;
use downloader::{catalog, download_model_sync, ModelCatalogItem};
use goftar_core::{
    audio::list_input_devices,
    persian::{auto_punct::strip_pause_markers, process_persian_with_options},
    streaming::StreamingSession,
    stt::WhisperTranscriber,
    DictationState, GoftarConfig, HotkeyMode,
};
use hardware::{detect_hardware, SystemHardware};
use hotkey_hook::HookAction;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, State, WindowEvent,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryItem {
    id: u64,
    timestamp_ms: u64,
    text: String,
    raw_text: String,
    duration_ms: u128,
}

struct AppState {
    session: Mutex<Option<StreamingSession>>,
    transcriber: Mutex<Option<(String, bool, i32, Arc<WhisperTranscriber>)>>,
    config: Mutex<GoftarConfig>,
    history: Mutex<Vec<HistoryItem>>,
    is_busy: AtomicBool,
    download_cancel: Mutex<Option<Arc<AtomicBool>>>,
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
    if let Ok(path) = config_file_path(app) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<GoftarConfig>(&raw) {
                return cfg;
            }
        }
    }
    let hw = detect_hardware();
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

fn append_history_item(app: &tauri::AppHandle, item: HistoryItem) {
    let state = app.state::<AppState>();
    let updated = {
        let mut guard = match state.history.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.insert(0, item);
        if guard.len() > 50 {
            guard.truncate(50);
        }
        guard.clone()
    };
    let _ = save_history_to_disk(app, &updated);
    let _ = app.emit("history-updated", updated);
}

#[cfg(windows)]
fn strip_overlay_win11_border() {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "Goftar HUD\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            let no_round: u32 = 1;
            let no_border: u32 = 0xFFFFFFFE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                33,
                &no_round as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                34,
                &no_border as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

fn position_overlay_bottom_center(overlay: &tauri::WebviewWindow) {
    if let Ok(Some(monitor)) = overlay.current_monitor() {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        if let Ok(win_size) = overlay.outer_size() {
            let x = mon_pos.x + (mon_size.width as i32 - win_size.width as i32) / 2;
            let y = mon_pos.y + mon_size.height as i32 - win_size.height as i32 - 72;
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
            DictationState::Error(_) => {
                hotkey_hook::set_recording_active(false);
                #[cfg(windows)]
                strip_overlay_win11_border();
                position_overlay_bottom_center(&overlay);
                let _ = overlay.show();
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(2500));
                    if let Some(ov) = app_clone.get_webview_window("overlay") {
                        let _ = ov.hide();
                    }
                });
            }
            _ => {
                #[cfg(windows)]
                strip_overlay_win11_border();
                position_overlay_bottom_center(&overlay);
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
) -> Result<Arc<WhisperTranscriber>, String> {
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

    let loaded_res = tauri::async_runtime::spawn_blocking(move || {
        run_with_large_stack(move || {
            match WhisperTranscriber::from_file_with_options(&model_path, use_gpu, gpu_device) {
                Ok(t) => Ok(t),
                Err(gpu_err) if use_gpu => {
                    eprintln!("GPU init failed ({gpu_err}), falling back to CPU...");
                    WhisperTranscriber::from_file_with_options(&model_path, false, 0)
                }
                Err(e) => Err(e),
            }
        })
    })
    .await
    .map_err(|e| e.to_string())??;

    let loaded = Arc::new(loaded_res);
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

    if state.session.lock().map_err(|_| "قفل سشن".to_string())?.is_some() {
        return Err("ضبط در حال انجام است".to_string());
    }

    let engine = get_or_load_transcriber(app, &cfg.model_name, cfg.use_gpu, cfg.gpu_device).await?;
    let session = StreamingSession::start(cfg.input_device, engine, None)?;

    {
        let mut guard = state.session.lock().map_err(|_| "قفل سشن".to_string())?;
        *guard = Some(session);
    }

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

    emit_state(app, DictationState::Processing)?;

    let (raw_text, duration_ms) = tauri::async_runtime::spawn_blocking(move || session.stop())
        .await
        .map_err(|e| e.to_string())??;

    let processed_text = process_persian_with_options(&raw_text, &cfg.persian_options());
    let clean_raw = strip_pause_markers(&raw_text);

    emit_state(app, DictationState::Idle)?;

    if !processed_text.trim().is_empty() {
        let ts = now_millis();
        append_history_item(
            app,
            HistoryItem {
                id: ts,
                timestamp_ms: ts,
                text: processed_text.clone(),
                raw_text: clean_raw.clone(),
                duration_ms,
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
                let session = state.session.lock().ok().and_then(|mut g| g.take());
                if let Some(s) = session {
                    s.cancel();
                }
                let _ = emit_state(&app, DictationState::Idle);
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
fn get_history(state: State<'_, AppState>) -> Result<Vec<HistoryItem>, String> {
    state
        .history
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "خطا در خواندن تاریخچه".to_string())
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
    new_config: GoftarConfig,
) -> Result<GoftarConfig, String> {
    hotkey_hook::update_binding(&new_config.hotkey, new_config.hotkey_mode.clone())?;
    hotkey_hook::stop_capture();
    save_config_to_disk(&app, &new_config)?;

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
                if path.extension().and_then(|e| e.to_str()) == Some("bin") {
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
fn preview_persian_processing(state: State<'_, AppState>, text: String) -> Result<String, String> {
    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .clone();
    Ok(process_persian_with_options(&text, &cfg.persian_options()))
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

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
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
            download_cancel: Mutex::new(None),
        })
        .setup(|app| {
            let loaded_cfg = load_config_from_disk(app.handle());
            let loaded_hist = load_history_from_disk(app.handle());
            {
                let state = app.state::<AppState>();
                if let Ok(mut guard) = state.config.lock() {
                    *guard = loaded_cfg.clone();
                }
                if let Ok(mut h_guard) = state.history.lock() {
                    *h_guard = loaded_hist;
                }
            }

            #[cfg(windows)]
            strip_overlay_win11_border();

            let show_i = MenuItem::with_id(app, "show", "نمایش گفتار", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "خروج کامل", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip(format!("گفتار | Goftar ({})", loaded_cfg.hotkey))
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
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

            let hook_app = app.handle().clone();
            if let Err(e) = hotkey_hook::init_hook(
                &loaded_cfg.hotkey,
                loaded_cfg.hotkey_mode.clone(),
                move |action| handle_hook_action(hook_app.clone(), action),
            ) {
                eprintln!("Keyboard hook warning: {e}");
            }

            let app_preload = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let _ = get_or_load_transcriber(
                    &app_preload,
                    &loaded_cfg.model_name,
                    loaded_cfg.use_gpu,
                    loaded_cfg.gpu_device,
                )
                .await;
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_history,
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
            check_model_ready,
            preview_persian_processing,
            set_overlay_state,
            start_recording,
            cancel_recording,
            stop_and_transcribe
        ])
        .run(tauri::generate_context!())
        .expect("error while running Goftar");
}