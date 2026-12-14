use arboard::Clipboard;
use std::thread;
use std::time::Duration;

pub fn paste_text_at_cursor(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }

    let mut clipboard =
        Clipboard::new().map_err(|e| format!("خطا در دسترسی به کلیپ‌بورد: {e}"))?;
    let previous_text = clipboard.get_text().ok();

    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("خطا در نوشتن کلیپ‌بورد: {e}"))?;

    // مکث کافی برای بازگشت فوکوس پنجره پس از بسته شدن HUD
    thread::sleep(Duration::from_millis(85));
    send_ctrl_v()?;
    thread::sleep(Duration::from_millis(500));

    if let Some(prev) = previous_text {
        let _ = clipboard.set_text(prev);
    }
    Ok(())
}

#[cfg(windows)]
fn send_ctrl_v() -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
        VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT,
        VK_V,
    };

    fn send_one(vk: u16, flags: u32) {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
    }

    for vk in [
        VK_SHIFT,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
    ] {
        send_one(vk, KEYEVENTF_KEYUP);
    }
    thread::sleep(Duration::from_millis(25));

    send_one(VK_CONTROL, 0);
    thread::sleep(Duration::from_millis(20));
    send_one(VK_V, 0);
    thread::sleep(Duration::from_millis(20));
    send_one(VK_V, KEYEVENTF_KEYUP);
    thread::sleep(Duration::from_millis(20));
    send_one(VK_CONTROL, KEYEVENTF_KEYUP);

    Ok(())
}

#[cfg(not(windows))]
fn send_ctrl_v() -> Result<(), String> {
    Err("Auto-Paste فعلاً فقط روی ویندوز پیاده‌سازی شده است".to_string())
}