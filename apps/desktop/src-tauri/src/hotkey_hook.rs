use goftar_core::HotkeyMode;
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
use std::time::Instant;

#[derive(Clone, Debug)]
struct ParsedBinding {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    main_vk: Option<u32>,
    exact_side_vk: Option<u32>,
}

#[derive(Clone, Debug)]
pub enum HookAction {
    Start,
    Stop,
    Cancel,
}

struct HookRuntime {
    binding: ParsedBinding,
    mode: HotkeyMode,
    system_enabled: bool,
    paused: bool,
    down_vks: BTreeSet<u32>,
    recording_active: bool,
    key_is_held: bool,
    hold_started_at: Option<Instant>,
    handler: Option<Box<dyn Fn(HookAction) + Send + Sync>>,
}

static RUNTIME: OnceLock<Mutex<HookRuntime>> = OnceLock::new();
static HOOK_STARTED: AtomicBool = AtomicBool::new(false);

fn rt() -> &'static Mutex<HookRuntime> {
    RUNTIME.get_or_init(|| {
        Mutex::new(HookRuntime {
            binding: parse_shortcut("AltRight").unwrap(),
            mode: HotkeyMode::Hold,
            system_enabled: true,
            paused: false,
            down_vks: BTreeSet::new(),
            recording_active: false,
            key_is_held: false,
            hold_started_at: None,
            handler: None,
        })
    })
}

fn code_to_vk(code: &str) -> Option<u32> {
    match code {
        "Space" => Some(0x20),
        "Enter" => Some(0x0D),
        "Tab" => Some(0x09),
        "Escape" => Some(0x1B),
        "Backspace" => Some(0x08),
        "Delete" => Some(0x2E),
        "Home" => Some(0x24),
        "End" => Some(0x23),
        "PageUp" => Some(0x21),
        "PageDown" => Some(0x22),
        "Backquote" => Some(0xC0),
        "Slash" => Some(0xBF),
        "Period" => Some(0xBE),
        "Comma" => Some(0xBC),
        "Semicolon" => Some(0xBA),
        "Quote" => Some(0xDE),
        "BracketLeft" => Some(0xDB),
        "BracketRight" => Some(0xDD),
        "Backslash" => Some(0xDC),
        "Minus" => Some(0xBD),
        "Equal" => Some(0xBB),
        "CapsLock" => Some(0x14),
        "Insert" => Some(0x2D),
        "Pause" => Some(0x13),
        "ScrollLock" => Some(0x91),
        "AltLeft" => Some(0xA4),
        "AltRight" => Some(0xA5),
        "ControlLeft" | "CtrlLeft" => Some(0xA2),
        "ControlRight" | "CtrlRight" => Some(0xA3),
        "ShiftLeft" => Some(0xA0),
        "ShiftRight" => Some(0xA1),
        "MetaLeft" | "SuperLeft" => Some(0x5B),
        "MetaRight" | "SuperRight" => Some(0x5C),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        _ if code.starts_with("Numpad") && code.len() == 7 => {
            let b = code.as_bytes()[6];
            if b.is_ascii_digit() { Some(0x60 + (b - b'0') as u32) } else { None }
        }
        _ if code.starts_with("Key") && code.len() == 4 => {
            let b = code.as_bytes()[3];
            if b.is_ascii_uppercase() { Some(b as u32) } else { None }
        }
        _ if code.starts_with("Digit") && code.len() == 6 => {
            let b = code.as_bytes()[5];
            if b.is_ascii_digit() { Some(b as u32) } else { None }
        }
        _ => None,
    }
}

fn is_mod_vk(vk: u32) -> bool {
    matches!(vk, 0xA0..=0xA5 | 0x10..=0x12 | 0x5B | 0x5C)
}

fn parse_shortcut(s: &str) -> Result<ParsedBinding, String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err("کلید میانبر خالی است".to_string());
    }

    match trimmed {
        "Alt" => return Ok(ParsedBinding { ctrl: false, alt: true, shift: false, win: false, main_vk: None, exact_side_vk: None }),
        "Ctrl" | "Control" => return Ok(ParsedBinding { ctrl: true, alt: false, shift: false, win: false, main_vk: None, exact_side_vk: None }),
        "Shift" => return Ok(ParsedBinding { ctrl: false, alt: false, shift: true, win: false, main_vk: None, exact_side_vk: None }),
        "AltLeft" | "AltRight" => return Ok(ParsedBinding { ctrl: false, alt: true, shift: false, win: false, main_vk: None, exact_side_vk: code_to_vk(trimmed) }),
        "ControlLeft" | "ControlRight" | "CtrlLeft" | "CtrlRight" => return Ok(ParsedBinding { ctrl: true, alt: false, shift: false, win: false, main_vk: None, exact_side_vk: code_to_vk(trimmed) }),
        "ShiftLeft" | "ShiftRight" => return Ok(ParsedBinding { ctrl: false, alt: false, shift: true, win: false, main_vk: None, exact_side_vk: code_to_vk(trimmed) }),
        _ => {}
    }

    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut win = false;
    let mut main_vk = None;

    for part in trimmed.split('+').map(str::trim) {
        match part {
            "Ctrl" | "Control" => ctrl = true,
            "Alt" => alt = true,
            "Shift" => shift = true,
            "Super" | "Meta" | "Win" => win = true,
            other => {
                main_vk = Some(code_to_vk(other).ok_or_else(|| format!("کلید پشتیبانی‌نشده: {other}"))?);
            }
        }
    }

    if main_vk.is_none() && !ctrl && !alt && !shift && !win {
        return Err(format!("فرمت کلید میانبر نامعتبر است: {trimmed}"));
    }

    Ok(ParsedBinding { ctrl, alt, shift, win, main_vk, exact_side_vk: None })
}

pub fn init_hook<F>(shortcut: &str, mode: HotkeyMode, handler: F) -> Result<(), String>
where
    F: Fn(HookAction) + Send + Sync + 'static,
{
    let binding = parse_shortcut(shortcut)?;
    {
        let mut guard = rt().lock().map_err(|_| "قفل هوک".to_string())?;
        guard.binding = binding;
        guard.mode = mode;
        guard.handler = Some(Box::new(handler));
    }

    #[cfg(windows)]
    if !HOOK_STARTED.swap(true, Ordering::SeqCst) {
        std::thread::Builder::new()
            .name("goftar-kb-hook".into())
            .spawn(run_windows_hook_loop)
            .map_err(|e| format!("خطا در راه‌اندازی هوک کیبورد: {e}"))?;
    }

    Ok(())
}

pub fn update_binding(shortcut: &str, mode: HotkeyMode) -> Result<(), String> {
    let binding = parse_shortcut(shortcut)?;
    let mut guard = rt().lock().map_err(|_| "قفل هوک".to_string())?;
    guard.binding = binding;
    guard.mode = mode;
    guard.key_is_held = false;
    guard.down_vks.clear();
    Ok(())
}

pub fn set_system_enabled(enabled: bool) {
    if let Ok(mut guard) = rt().lock() {
        guard.system_enabled = enabled;
        if !enabled {
            guard.key_is_held = false;
        }
    }
}

pub fn start_capture() {
    if let Ok(mut guard) = rt().lock() {
        guard.paused = true;
        guard.key_is_held = false;
    }
}

pub fn stop_capture() {
    if let Ok(mut guard) = rt().lock() {
        guard.paused = false;
        guard.key_is_held = false;
        guard.down_vks.clear();
    }
}

pub fn set_recording_active(active: bool) {
    if let Ok(mut guard) = rt().lock() {
        guard.recording_active = active;
        if !active {
            guard.key_is_held = false;
            guard.hold_started_at = None;
        }
    }
}

#[cfg(windows)]
fn is_vk_currently_down(vk: u32) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

#[cfg(windows)]
fn prune_stale_modifiers(down: &mut BTreeSet<u32>, current_vk: u32) {
    down.retain(|&vk| {
        if vk == current_vk {
            return true;
        }
        if is_mod_vk(vk) {
            return is_vk_currently_down(vk);
        }
        true
    });
}

#[cfg(windows)]
fn send_alt_menu_mask() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    };
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: 0xE8, wScan: 0, dwFlags: 0, time: 0, dwExtraInfo: 0 },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: 0xE8, wScan: 0, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 },
            },
        },
    ];
    unsafe {
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

fn mod_flags(down: &BTreeSet<u32>) -> (bool, bool, bool, bool) {
    let c = down.contains(&0xA2) || down.contains(&0xA3) || down.contains(&0x11);
    let a = down.contains(&0xA4) || down.contains(&0xA5) || down.contains(&0x12);
    let s = down.contains(&0xA0) || down.contains(&0xA1) || down.contains(&0x10);
    let w = down.contains(&0x5B) || down.contains(&0x5C);
    (c, a, s, w)
}

fn matches_down(b: &ParsedBinding, down: &BTreeSet<u32>, vk: u32) -> bool {
    let (c, a, s, w) = mod_flags(down);

    if let Some(side_vk) = b.exact_side_vk {
        if vk != side_vk {
            return false;
        }
        return match side_vk {
            0xA5 => !s && !w,
            0xA4 => !c && !s && !w,
            0xA2 | 0xA3 => !a && !s && !w,
            0xA0 | 0xA1 => !c && !a && !w,
            _ => true,
        };
    }

    if let Some(main) = b.main_vk {
        return vk == main && c == b.ctrl && a == b.alt && s == b.shift && w == b.win;
    }

    c == b.ctrl && a == b.alt && s == b.shift && w == b.win && is_mod_vk(vk)
}

fn is_part_of_binding_release(b: &ParsedBinding, vk: u32) -> bool {
    if let Some(side_vk) = b.exact_side_vk {
        return vk == side_vk;
    }
    if let Some(main) = b.main_vk {
        if vk == main {
            return true;
        }
    }
    (b.alt && (vk == 0xA4 || vk == 0xA5 || vk == 0x12))
        || (b.ctrl && (vk == 0xA2 || vk == 0xA3 || vk == 0x11))
        || (b.shift && (vk == 0xA0 || vk == 0xA1 || vk == 0x10))
}

#[cfg(windows)]
unsafe extern "system" fn ll_keyboard_proc(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    let suppress_res = std::panic::catch_unwind(|| -> bool {
        if code < 0 {
            return false;
        }
        let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let injected = (kb.flags & 0x10) != 0;
        if !injected {
            let msg = wparam as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let vk = kb.vkCode;

            let (action_to_run, suppress_key): (Option<HookAction>, bool) = {
                if let Ok(mut guard) = rt().lock() {
                    if is_down {
                        guard.down_vks.insert(vk);
                        prune_stale_modifiers(&mut guard.down_vks, vk);
                    } else if is_up {
                        guard.down_vks.remove(&vk);
                    }

                    if guard.paused || !guard.system_enabled {
                        (None, false)
                    } else if is_down && vk == 0x1B && guard.recording_active {
                        guard.recording_active = false;
                        guard.key_is_held = false;
                        (Some(HookAction::Cancel), false)
                    } else if is_down {
                        let down_snapshot = guard.down_vks.clone();
                        if matches_down(&guard.binding, &down_snapshot, vk) && !guard.key_is_held {
                            guard.key_is_held = true;
                            let mask_alt = guard.binding.alt
                                && guard.binding.main_vk.is_none()
                                && !guard.binding.ctrl
                                && !guard.binding.shift;
                            if mask_alt {
                                send_alt_menu_mask();
                            }
                            let act = match guard.mode {
                                HotkeyMode::Hold => {
                                    if !guard.recording_active {
                                        guard.recording_active = true;
                                        guard.hold_started_at = Some(Instant::now());
                                        Some(HookAction::Start)
                                    } else {
                                        None
                                    }
                                }
                                HotkeyMode::Toggle => {
                                    if !guard.recording_active {
                                        guard.recording_active = true;
                                        Some(HookAction::Start)
                                    } else {
                                        guard.recording_active = false;
                                        Some(HookAction::Stop)
                                    }
                                }
                            };
                            let suppress = mask_alt || guard.binding.main_vk.is_some();
                            (act, suppress)
                        } else {
                            (None, false)
                        }
                    } else if is_up && guard.key_is_held && is_part_of_binding_release(&guard.binding, vk) {
                        guard.key_is_held = false;
                        let mask_alt = guard.binding.alt
                            && guard.binding.main_vk.is_none()
                            && !guard.binding.ctrl
                            && !guard.binding.shift;
                        if mask_alt {
                            send_alt_menu_mask();
                        }
                        let act = if guard.mode == HotkeyMode::Hold && guard.recording_active {
                            guard.recording_active = false;
                            let held_ms = guard
                                .hold_started_at
                                .take()
                                .map(|t| t.elapsed().as_millis())
                                .unwrap_or(0);
                            if held_ms < 180 {
                                Some(HookAction::Cancel)
                            } else {
                                Some(HookAction::Stop)
                            }
                        } else {
                            None
                        };
                        (act, mask_alt)
                    } else {
                        (None, false)
                    }
                } else {
                    (None, false)
                }
            };

            if let Some(act) = action_to_run {
                if let Ok(guard) = rt().lock() {
                    if let Some(ref cb) = guard.handler {
                        cb(act);
                    }
                }
            }

            return suppress_key;
        }
        false
    });

    if matches!(suppress_res, Ok(true)) {
        return 1;
    }

    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

#[cfg(windows)]
fn run_windows_hook_loop() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        MSG, WH_KEYBOARD_LL,
    };

    unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), std::ptr::null_mut(), 0);
        if hook.is_null() {
            eprintln!("Failed to install WH_KEYBOARD_LL hook");
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}