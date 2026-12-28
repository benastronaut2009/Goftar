use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};

pub struct MicRecorder {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<Result<Vec<f32>, String>>>,
}

pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names = Vec::new();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(desc) = dev.description() {
                let name = desc.name().to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

pub(crate) fn open_input_device(device_name: Option<&str>) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    let selected_name = device_name.map(str::trim).filter(|s| !s.is_empty());

    if let Some(target) = selected_name {
        host.input_devices()
            .ok()
            .and_then(|mut devs| {
                devs.find(|d| {
                    d.description()
                        .ok()
                        .is_some_and(|desc| desc.name() == target)
                })
            })
            .or_else(|| host.default_input_device())
    } else {
        host.default_input_device()
    }
    .ok_or_else(|| "هیچ میکروفونی روی سیستم پیدا نشد".to_string())
}

pub(crate) fn build_mono_stream_with_meter(
    device: &cpal::Device,
    samples_writer: Arc<Mutex<Vec<f32>>>,
    level_bits: Option<Arc<AtomicU32>>,
) -> Result<(cpal::Stream, u32), String> {
    let supported = device
        .default_input_config()
        .map_err(|e| format!("خطا در خواندن تنظیمات میکروفون: {e}"))?;

    let sample_rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let err_fn = |err| eprintln!("cpal input stream error: {err}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| push_mono_f32(data, channels, &samples_writer, level_bits.as_ref()),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                let converted: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                push_mono_f32(&converted, channels, &samples_writer, level_bits.as_ref());
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                let converted: Vec<f32> =
                    data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect();
                push_mono_f32(&converted, channels, &samples_writer, level_bits.as_ref());
            },
            err_fn,
            None,
        ),
        other => return Err(format!("فرمت صدای پشتیبانی‌نشده: {other:?}")),
    }
    .map_err(|e| format!("خطا در باز کردن میکروفون: {e}"))?;

    Ok((stream, sample_rate))
}

pub(crate) fn open_loopback_device() -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    host.default_output_device()
        .ok_or_else(|| "هیچ خروجی صوتی (اسپیکر/هدفون) برای ضبط صدای سیستم پیدا نشد".to_string())
}

pub(crate) fn build_loopback_stream(
    device: &cpal::Device,
    samples_writer: Arc<Mutex<Vec<f32>>>,
) -> Result<(cpal::Stream, u32), String> {
    let supported = device
        .default_output_config()
        .map_err(|e| format!("خطا در خواندن تنظیمات خروجی سیستم: {e}"))?;

    let sample_rate = supported.sample_rate();
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let err_fn = |err| eprintln!("cpal loopback stream error: {err}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| push_mono_f32(data, channels, &samples_writer, None),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                let converted: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                push_mono_f32(&converted, channels, &samples_writer, None);
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                let converted: Vec<f32> =
                    data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect();
                push_mono_f32(&converted, channels, &samples_writer, None);
            },
            err_fn,
            None,
        ),
        other => return Err(format!("فرمت صدای پشتیبانی‌نشده: {other:?}")),
    }
    .map_err(|e| format!("خطا در باز کردن ضبط صدای سیستم (Loopback): {e}"))?;

    Ok((stream, sample_rate))
}

impl MicRecorder {
    pub fn start() -> Result<Self, String> {
        Self::start_with_device(None)
    }

    pub fn start_with_device(device_name: Option<&str>) -> Result<Self, String> {
        let selected_name = device_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let stop_flag = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop_flag);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::spawn(move || -> Result<Vec<f32>, String> {
            let device = match open_input_device(selected_name.as_deref()) {
                Ok(d) => d,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.clone()));
                    return Err(e);
                }
            };

            let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 15)));
            let (stream, sample_rate) =
                match build_mono_stream_with_meter(&device, Arc::clone(&samples), None) {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.clone()));
                        return Err(e);
                    }
                };

            if let Err(e) = stream.play() {
                let msg = format!("خطا در شروع ضبط: {e}");
                let _ = ready_tx.send(Err(msg.clone()));
                return Err(msg);
            }

            let _ = ready_tx.send(Ok(()));

            while !thread_stop.load(Ordering::Relaxed) {
                thread::sleep(std::time::Duration::from_millis(20));
            }

            drop(stream);
            let raw = samples.lock().map_err(|_| "قفل بافر صوتی خراب شد".to_string())?;
            Ok(prepare_for_whisper(&raw, sample_rate))
        });

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_flag,
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("ترد ضبط صدا به شکل غیرمنتظره بسته شد".to_string()),
        }
    }

    pub fn stop(mut self) -> Result<Vec<f32>, String> {
        self.stop_flag.store(true, Ordering::Relaxed);
        let handle = self
            .handle
            .take()
            .ok_or_else(|| "ضبط قبلاً متوقف شده است".to_string())?;
        handle
            .join()
            .map_err(|_| "خطا در پایان ترد ضبط صدا".to_string())?
    }
}

fn push_mono_f32(
    interleaved: &[f32],
    channels: usize,
    out: &Arc<Mutex<Vec<f32>>>,
    level_bits: Option<&Arc<AtomicU32>>,
) {
    if channels == 0 || interleaved.is_empty() {
        return;
    }

    let mut energy = 0.0_f32;
    let mut count = 0usize;

    if let Ok(mut buf) = out.lock() {
        if channels == 1 {
            buf.extend_from_slice(interleaved);
            for &s in interleaved {
                energy += s * s;
            }
            count = interleaved.len();
        } else {
            for frame in interleaved.chunks_exact(channels) {
                let sum: f32 = frame.iter().sum();
                let m = sum / channels as f32;
                buf.push(m);
                energy += m * m;
                count += 1;
            }
        }
    }

    if let Some(atom) = level_bits {
        if count > 0 {
            let rms = (energy / count as f32).sqrt();
            // منحنی نرم برای نمایش زیبا در سکوت، صدای آرام و صدای بلند
            let normalized = ((rms * 14.0).sqrt()).clamp(0.0, 1.0);
            atom.store(normalized.to_bits(), Ordering::Relaxed);
        }
    }
}

pub(crate) fn prepare_for_whisper(input: &[f32], src_rate: u32) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }

    let mean = input.iter().sum::<f32>() / input.len() as f32;
    let mut clean: Vec<f32> = input.iter().map(|&s| s - mean).collect();

    let peak = clean.iter().fold(0.0_f32, |acc, &x| acc.max(x.abs()));
    if peak > 0.005 && peak < 0.7 {
        let gain = (0.75 / peak).min(8.0);
        for s in &mut clean {
            *s = (*s * gain).clamp(-1.0, 1.0);
        }
    }

    let resampled = if src_rate == 16_000 {
        clean
    } else {
        let ratio = src_rate as f64 / 16_000.0;
        let out_len = ((clean.len() as f64) / ratio).floor() as usize;
        let half_win = ((ratio / 2.0).ceil() as isize).max(1);
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let center = (i as f64 * ratio).round() as isize;
            let start = (center - half_win).max(0) as usize;
            let end = ((center + half_win) as usize).min(clean.len() - 1);
            let sum: f32 = clean[start..=end].iter().sum();
            out.push(sum / (end - start + 1) as f32);
        }
        out
    };

    let threshold = 0.006_f32;
    let first = resampled.iter().position(|&s| s.abs() > threshold).unwrap_or(0);
    let last = resampled
        .iter()
        .rposition(|&s| s.abs() > threshold)
        .unwrap_or(resampled.len().saturating_sub(1));
    let pad = 3200;
    let start = first.saturating_sub(pad);
    let end = (last + pad).min(resampled.len());
    if start >= end {
        return Vec::new();
    }
    resampled[start..end].to_vec()
}