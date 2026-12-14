mod paste;

use goftar_core::{
    audio::list_input_devices,
    persian::process_persian_with_options,
    streaming::StreamingSession,
    stt::WhisperTranscriber,
    DictationState, GoftarConfig,
};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, State, WindowEvent,
};

struct AppState {
    session: Mutex<Option<StreamingSession>>,
    transcriber: Mutex<Option<(String, bool, i32, Arc<WhisperTranscriber>)>>,
    config: Mutex<GoftarConfig>,
    is_busy: AtomicBool,
}

#[derive(Clone, Serialize)]
struct TranscriptionResult {
    raw_text: String,
    processed_text: String,
    duration_ms: u128,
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

fn load_config_from_disk(app: &tauri::AppHandle) -> GoftarConfig {
    if let Ok(path) = config_file_path(app) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(cfg) = serde_json::from_str::<GoftarConfig>(&raw) {
                return cfg;
            }
        }
    }
    GoftarConfig::default()
}

fn save_config_to_disk(app: &tauri::AppHandle, cfg: &GoftarConfig) -> Result<(), String> {
    let path = config_file_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn set_escape_cancel_hotkey(app: &tauri::AppHandle, enable: bool) {
    #[cfg(desktop)]
    {
        use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};
        let esc = Shortcut::new(None, Code::Escape);
        let gs = app.global_shortcut();
        let _ = gs.unregister(esc);
        if enable {
            let _ = gs.on_shortcut(esc, |app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    cancel_dictation_from_hotkey(app.clone());
                }
            });
        }
    }
}

fn register_dictation_hotkey(app: &tauri::AppHandle, hotkey: &str) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
        let shortcut: Shortcut = hotkey
            .parse()
            .map_err(|e| format!("فرمت کلید میانبر معتبر نیست ({hotkey}): {e:?}"))?;
        let gs = app.global_shortcut();
        gs.unregister_all().map_err(|e| e.to_string())?;
        gs.on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_dictation_from_hotkey(app.clone());
            }
        })
        .map_err(|e| {
            format!("امکان ثبت میانبر {hotkey} وجود ندارد (احتمالاً برنامه دیگری اشغال کرده): {e}")
        })?;
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_tooltip(Some(format!("گفتار | Goftar ({hotkey})")));
    }
    Ok(())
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
            }
            DictationState::Error(_) => {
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
        .ok_or_else(|| format!("مدل {model_name} در پوشه models پیدا نشد."))?;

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
    let prompt = Some("سلام، این یک متن فارسی روان با نرم‌افزار گفتار است.".to_string());
    let session = StreamingSession::start(cfg.input_device, engine, prompt)?;

    {
        let mut guard = state.session.lock().map_err(|_| "قفل سشن".to_string())?;
        *guard = Some(session);
    }

    set_escape_cancel_hotkey(app, true);
    emit_state(app, DictationState::Listening)?;
    Ok(())
}

async fn run_stop_and_transcribe(
    app: &tauri::AppHandle,
    allow_auto_paste: bool,
) -> Result<TranscriptionResult, String> {
    set_escape_cancel_hotkey(app, false);
    let state = app.state::<AppState>();

    let cfg = state
        .config
        .lock()
        .map_err(|_| "خطا در خواندن تنظیمات".to_string())?
        .clone();

    let session = {
        let mut guard = state.session.lock().map_err(|_| "خطا در قفل سشن".to_string())?;
        guard
            .take()
            .ok_or_else(|| "هیچ ضبط فعالی وجود ندارد".to_string())?
    };

    emit_state(app, DictationState::Processing)?;

    let (raw_text, duration_ms) = tauri::async_runtime::spawn_blocking(move || session.stop())
        .await
        .map_err(|e| e.to_string())??;

    let processed_text = process_persian_with_options(&raw_text, &cfg.persian_options());

    emit_state(app, DictationState::Idle)?;

    if allow_auto_paste && cfg.auto_paste && !processed_text.trim().is_empty() {
        let to_paste = processed_text.clone();
        let _ =
            tauri::async_runtime::spawn_blocking(move || paste::paste_text_at_cursor(&to_paste))
                .await;
    }

    let res = TranscriptionResult {
        raw_text,
        processed_text,
        duration_ms,
    };
    let _ = app.emit("last-transcription", res.clone());
    Ok(res)
}

fn cancel_dictation_from_hotkey(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        set_escape_cancel_hotkey(&app, false);
        let state = app.state::<AppState>();
        let session = state.session.lock().ok().and_then(|mut g| g.take());
        if let Some(s) = session {
            s.cancel();
        }
        let _ = emit_state(&app, DictationState::Idle);
        let _ = app.emit("dictation-cancelled", ());
    });
}

fn toggle_dictation_from_hotkey(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if state.is_busy.swap(true, Ordering::SeqCst) {
            return;
        }

        let is_currently_recording = state.session.lock().map(|g| g.is_some()).unwrap_or(false);

        if !is_currently_recording {
            if let Err(e) = start_streaming_session(&app).await {
                let _ = emit_state(&app, DictationState::Error(e));
            }
        } else if let Err(e) = run_stop_and_transcribe(&app, true).await {
            let _ = emit_state(&app, DictationState::Error(e));
        }

        state.is_busy.store(false, Ordering::SeqCst);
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
fn pause_hotkey(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_global_shortcut::GlobalShortcutExt;
        app.global_shortcut()
            .unregister_all()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn resume_hotkey(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let hotkey = state
        .config
        .lock()
        .map_err(|_| "خطا در قفل تنظیمات".to_string())?
        .hotkey
        .clone();
    register_dictation_hotkey(&app, &hotkey)
}

#[tauri::command]
fn save_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    new_config: GoftarConfig,
) -> Result<GoftarConfig, String> {
    let old_hotkey = {
        let guard = state
            .config
            .lock()
            .map_err(|_| "خطا در قفل تنظیمات".to_string())?;
        guard.hotkey.clone()
    };

    if let Err(e) = register_dictation_hotkey(&app, &new_config.hotkey) {
        let _ = register_dictation_hotkey(&app, &old_hotkey);
        return Err(e);
    }

    save_config_to_disk(&app, &new_config)?;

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
    let dev_models = [PathBuf::from("models"), PathBuf::from("../../../models")]
        .into_iter()
        .find(|d| d.exists());
    let target = if let Some(d) = dev_models {
        d
    } else if let Ok(data_dir) = app.path().app_data_dir() {
        data_dir.join("models")
    } else {
        PathBuf::from("models")
    };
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
    cancel_dictation_from_hotkey(app);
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
    tauri::Builder::default()
        .manage(AppState {
            session: Mutex::new(None),
            transcriber: Mutex::new(None),
            config: Mutex::new(GoftarConfig::default()),
            is_busy: AtomicBool::new(false),
        })
        .setup(|app| {
            let loaded_cfg = load_config_from_disk(app.handle());
            {
                let state = app.state::<AppState>();
                if let Ok(mut guard) = state.config.lock() {
                    *guard = loaded_cfg.clone();
                }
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
                        #[cfg(desktop)]
                        {
                            use tauri_plugin_global_shortcut::GlobalShortcutExt;
                            let _ = app.global_shortcut().unregister_all();
                        }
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

            #[cfg(desktop)]
            {
                app.handle()
                    .plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
                if let Err(e) = register_dictation_hotkey(app.handle(), &loaded_cfg.hotkey) {
                    eprintln!("Hotkey registration warning: {e}");
                }
            }

            // پیش‌بارگذاری مدل در پس‌زمینه تا اولین ضبط هم سریع باشد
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
            pause_hotkey,
            resume_hotkey,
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