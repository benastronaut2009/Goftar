use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::f32::consts::PI;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::thread;
use std::time::Duration;

#[derive(Clone, Default)]
pub struct AudioRestoreState {
    pub was_muted: Option<bool>,
    pub prev_volume: Option<f32>,
    pub did_pause_media: bool,
}

#[cfg(windows)]
pub fn detect_system_ui_language() -> String {
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if len > 0 {
        let s = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
        if s.to_lowercase().starts_with("fa") {
            return "fa".to_string();
        }
    }
    "en".to_string()
}

#[cfg(not(windows))]
pub fn detect_system_ui_language() -> String {
    "en".to_string()
}

#[cfg(windows)]
fn send_media_play_pause() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MEDIA_PLAY_PAUSE,
    };
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_MEDIA_PLAY_PAUSE,
                    wScan: 0,
                    dwFlags: 0,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_MEDIA_PLAY_PAUSE,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];
    unsafe {
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
pub fn begin_dictation_audio_action(action: &str) -> AudioRestoreState {
    if action == "none" {
        return AudioRestoreState::default();
    }
    let act = action.to_string();
    thread::spawn(move || begin_dictation_audio_action_inner(&act))
        .join()
        .unwrap_or_default()
}

#[cfg(windows)]
fn begin_dictation_audio_action_inner(action: &str) -> AudioRestoreState {
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    let mut state = AudioRestoreState::default();
    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let need_uninit = hr.is_ok();

        if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                match action {
                    "mute" => {
                        if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                            if let Ok(muted) = vol.GetMute() {
                                let was_muted = muted.as_bool();
                                state.was_muted = Some(was_muted);
                                if !was_muted {
                                    let _ = vol.SetMute(true, std::ptr::null());
                                }
                            }
                        }
                    }
                    "duck" => {
                        if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                            if let Ok(cur) = vol.GetMasterVolumeLevelScalar() {
                                if cur > 0.22 {
                                    state.prev_volume = Some(cur);
                                    let _ = vol.SetMasterVolumeLevelScalar(0.20, std::ptr::null());
                                }
                            }
                        }
                    }
                    "pause" => {
                        if let Ok(meter) = device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None) {
                            if let Ok(peak) = meter.GetPeakValue() {
                                if peak > 0.001 {
                                    send_media_play_pause();
                                    state.did_pause_media = true;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        if need_uninit {
            CoUninitialize();
        }
    }
    state
}

#[cfg(windows)]
pub fn restore_dictation_audio_action(state: AudioRestoreState) {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    if state.was_muted.is_none() && state.prev_volume.is_none() && !state.did_pause_media {
        return;
    }

    unsafe {
        let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
        let need_uninit = hr.is_ok();

        if let Ok(enumerator) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
            if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                if let Some(was_muted) = state.was_muted {
                    if !was_muted {
                        if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                            let _ = vol.SetMute(false, std::ptr::null());
                        }
                    }
                }
                if let Some(prev) = state.prev_volume {
                    if let Ok(vol) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                        let _ = vol.SetMasterVolumeLevelScalar(prev, std::ptr::null());
                    }
                }
            }
        }

        if need_uninit {
            CoUninitialize();
        }
    }
    if state.did_pause_media {
        send_media_play_pause();
    }
}

#[cfg(not(windows))]
pub fn begin_dictation_audio_action(_action: &str) -> AudioRestoreState {
    AudioRestoreState::default()
}
#[cfg(not(windows))]
pub fn restore_dictation_audio_action(_state: AudioRestoreState) {}

fn synthesize_cue(preset: &str, is_start: bool, sample_rate: u32, volume_pct: u8) -> Vec<f32> {
    let gain = match volume_pct {
        0 => return Vec::new(),
        1..=60 => 0.13_f32,
        _ => 0.26_f32,
    };

    let dur_ms = match preset {
        "click" => 24,
        "crystal" => 120,
        "warm_synth" => 115,
        _ => 75,
    };
    let n = ((sample_rate as usize) * dur_ms) / 1000;
    let mut samples = Vec::with_capacity(n);

    for i in 0..n {
        let t = i as f32 / sample_rate as f32;
        let prog = i as f32 / n.max(1) as f32;
        let env = (1.0 - prog).powf(1.6) * (prog * 14.0).min(1.0);

        let val = match preset {
            "crystal" => {
                let (f1, f2) = if is_start { (784.0, 1174.6) } else { (987.7, 659.2) };
                let freq = if prog < 0.45 { f1 } else { f2 };
                (2.0 * PI * freq * t).sin() * 0.7 + (2.0 * PI * freq * 2.0 * t).sin() * 0.2
            }
            "click" => {
                let f = if is_start { 1450.0 } else { 980.0 };
                (2.0 * PI * f * t).sin() * (1.0 - prog).powf(2.5)
            }
            "warm_synth" => {
                let (f1, f2) = if is_start { (440.0, 554.37) } else { (523.25, 392.0) };
                let s1 = (2.0 * PI * f1 * t).sin();
                let s2 = (2.0 * PI * f2 * t).sin();
                (s1 + s2) * 0.5
            }
            _ => {
                let (f_start, f_end) = if is_start { (480.0, 720.0) } else { (640.0, 420.0) };
                let freq = f_start + (f_end - f_start) * prog;
                (2.0 * PI * freq * t).sin()
            }
        };

        samples.push((val * env * gain).clamp(-0.95, 0.95));
    }

    samples
}

pub fn play_cue(is_start: bool, preset: String, volume_pct: u8) {
    if volume_pct == 0 {
        return;
    }
    let _ = thread::Builder::new()
        .name("goftar-cue".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            let host = cpal::default_host();
            let Some(device) = host.default_output_device() else { return };
            let Ok(supported) = device.default_output_config() else { return };
            let sr = supported.sample_rate();
            let channels = supported.channels() as usize;
            let fmt = supported.sample_format();
            let config: cpal::StreamConfig = supported.into();

            let tone = Arc::new(synthesize_cue(&preset, is_start, sr, volume_pct));
            if tone.is_empty() {
                return;
            }
            let cursor = Arc::new(AtomicUsize::new(0));
            let len = tone.len();

            let t1 = Arc::clone(&tone);
            let c1 = Arc::clone(&cursor);
            let err_fn = |_| {};

            let stream_res = match fmt {
                cpal::SampleFormat::F32 => device.build_output_stream(
                    &config,
                    move |out: &mut [f32], _| {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let mut pos = c1.load(Ordering::Relaxed);
                            for frame in out.chunks_mut(channels) {
                                let s = if pos < t1.len() { t1[pos] } else { 0.0 };
                                pos += 1;
                                for ch in frame.iter_mut() {
                                    *ch = s;
                                }
                            }
                            c1.store(pos, Ordering::Relaxed);
                        }));
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_output_stream(
                    &config,
                    move |out: &mut [i16], _| {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let mut pos = c1.load(Ordering::Relaxed);
                            for frame in out.chunks_mut(channels) {
                                let s = if pos < t1.len() { (t1[pos] * 32767.0) as i16 } else { 0 };
                                pos += 1;
                                for ch in frame.iter_mut() {
                                    *ch = s;
                                }
                            }
                            c1.store(pos, Ordering::Relaxed);
                        }));
                    },
                    err_fn,
                    None,
                ),
                _ => return,
            };

            if let Ok(stream) = stream_res {
                if stream.play().is_ok() {
                    let wait_ms = ((len as f32 / sr as f32) * 1000.0) as u64 + 60;
                    thread::sleep(Duration::from_millis(wait_ms));
                }
                drop(stream);
            }
        });
}