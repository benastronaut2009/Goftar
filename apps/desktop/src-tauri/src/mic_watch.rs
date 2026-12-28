#[cfg(windows)]
fn active_process_names() -> std::collections::HashSet<String> {
    use std::collections::HashSet;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };

    let mut set = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return set;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                if !exe.is_empty() {
                    set.insert(exe);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    set
}

#[cfg(windows)]
fn match_meeting_app(raw_name: &str, running: &std::collections::HashSet<String>) -> Option<&'static str> {
    let low = raw_name.to_lowercase();
    if low.contains("goftar") {
        return None;
    }
    let candidates: &[(&str, &str, &str)] = &[
        ("chrome.exe", "chrome.exe", "Google Chrome"),
        ("discord.exe", "discord.exe", "Discord"),
        ("telegram.exe", "telegram.exe", "Telegram"),
        ("msedge.exe", "msedge.exe", "Microsoft Edge"),
        ("firefox.exe", "firefox.exe", "Firefox"),
        ("zoom.exe", "zoom.exe", "Zoom"),
        ("ms-teams.exe", "ms-teams.exe", "Teams"),
        ("teams.exe", "teams.exe", "Teams"),
        ("whatsapp", "whatsapp.exe", "WhatsApp"),
        ("slack.exe", "slack.exe", "Slack"),
    ];
    for &(needle, exe_name, friendly) in candidates {
        if low.contains(needle) && running.contains(exe_name) {
            return Some(friendly);
        }
    }
    None
}

#[cfg(windows)]
pub fn detect_external_mic_app() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let running = active_process_names();
    if running.is_empty() {
        return None;
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let base_path = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone";
    let Ok(mic_key) = hkcu.open_subkey(base_path) else {
        return None;
    };

    if let Ok(non_pkg) = mic_key.open_subkey("NonPackaged") {
        for name in non_pkg.enum_keys().flatten() {
            if let Ok(sub) = non_pkg.open_subkey(&name) {
                let start: u64 = sub.get_value("LastUsedTimeStart").unwrap_or(0);
                let stop: u64 = sub.get_value("LastUsedTimeStop").unwrap_or(1);
                if start > 0 && stop == 0 {
                    if let Some(friendly) = match_meeting_app(&name, &running) {
                        return Some(friendly.to_string());
                    }
                }
            }
        }
    }

    for name in mic_key.enum_keys().flatten() {
        if name == "NonPackaged" {
            continue;
        }
        if let Ok(sub) = mic_key.open_subkey(&name) {
            let start: u64 = sub.get_value("LastUsedTimeStart").unwrap_or(0);
            let stop: u64 = sub.get_value("LastUsedTimeStop").unwrap_or(1);
            if start > 0 && stop == 0 {
                if let Some(friendly) = match_meeting_app(&name, &running) {
                    return Some(friendly.to_string());
                }
            }
        }
    }

    None
}

#[cfg(not(windows))]
pub fn detect_external_mic_app() -> Option<String> {
    None
}