use crate::audio::{build_mono_stream_with_meter, open_input_device, prepare_for_whisper};
use crate::persian::auto_punct::{LONG_PAUSE_MARK, SHORT_PAUSE_MARK};
use crate::stt::Transcriber;
use cpal::traits::StreamTrait;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};

pub struct StreamingSession {
    stop_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<Result<(String, u128, u64), String>>>,
}

fn has_speech_energy(pcm_16khz: &[f32]) -> bool {
    if pcm_16khz.len() < 4_000 {
        return false;
    }
    let energy: f32 = pcm_16khz.iter().map(|s| s * s).sum();
    let rms = (energy / pcm_16khz.len() as f32).sqrt();
    rms > 0.008
}

fn measure_silence_ms_around(buf: &[f32], pos: usize, sample_rate: u32) -> u32 {
    let win = ((sample_rate as usize) / 50).max(160);
    let thresh = 0.016_f32;
    let mut silent_frames = 0usize;

    let mut p = pos;
    while p >= win && silent_frames < 60 {
        let energy: f32 = buf[p - win..p].iter().map(|s| s * s).sum();
        if (energy / win as f32).sqrt() < thresh {
            silent_frames += 1;
            p -= win;
        } else {
            break;
        }
    }

    let mut q = pos;
    while q + win <= buf.len() && silent_frames < 60 {
        let energy: f32 = buf[q..q + win].iter().map(|s| s * s).sum();
        if (energy / win as f32).sqrt() < thresh {
            silent_frames += 1;
            q += win;
        } else {
            break;
        }
    }

    (silent_frames * 20) as u32
}

impl StreamingSession {
    pub fn start(
        device_name: Option<String>,
        engine: Arc<dyn Transcriber>,
        prompt_hint: Option<String>,
    ) -> Result<Self, String> {
        Self::start_with_meter(device_name, engine, prompt_hint, None)
    }

    pub fn start_with_meter(
        device_name: Option<String>,
        engine: Arc<dyn Transcriber>,
        prompt_hint: Option<String>,
        level_bits: Option<Arc<AtomicU32>>,
    ) -> Result<Self, String> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::new(AtomicBool::new(false));

        let t_stop = Arc::clone(&stop_flag);
        let t_cancel = Arc::clone(&cancel_flag);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::Builder::new()
            .name("goftar-stream".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || -> Result<(String, u128, u64), String> {
                let device = match open_input_device(device_name.as_deref()) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.clone()));
                        return Err(e);
                    }
                };

                let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 30)));
                let (stream, sample_rate) =
                    match build_mono_stream_with_meter(&device, Arc::clone(&samples), level_bits) {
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

                let min_split = (sample_rate as usize) * 6;
                let max_chunk = (sample_rate as usize) * 12;
                let win = ((sample_rate as usize) / 6).max(1600);
                let mut cursor: usize = 0;
                let mut combined = String::new();
                let mut pending_sep: Option<char> = None;

                while !t_stop.load(Ordering::Relaxed) {
                    thread::sleep(std::time::Duration::from_millis(180));
                    if t_stop.load(Ordering::Relaxed) {
                        break;
                    }

                    let chunk_opt = {
                        let buf = samples.lock().map_err(|_| "قفل بافر صوتی خراب شد".to_string())?;
                        let avail = buf.len().saturating_sub(cursor);
                        if avail >= min_split {
                            let search_from = cursor + (sample_rate as usize) * 5;
                            let search_to = (cursor + max_chunk).min(buf.len());
                            let mut best_pos = search_to;
                            let mut lowest_rms = f32::MAX;

                            let mut pos = search_from;
                            while pos + win <= search_to {
                                let energy: f32 = buf[pos..pos + win].iter().map(|s| s * s).sum();
                                let rms = (energy / win as f32).sqrt();
                                if rms < lowest_rms {
                                    lowest_rms = rms;
                                    best_pos = pos + win / 2;
                                }
                                pos += win / 2;
                            }

                            if lowest_rms < 0.016 || avail >= max_chunk {
                                let silence_ms = measure_silence_ms_around(&buf, best_pos, sample_rate);
                                let sep = if silence_ms >= 750 {
                                    LONG_PAUSE_MARK
                                } else if silence_ms >= 420 {
                                    SHORT_PAUSE_MARK
                                } else {
                                    ' '
                                };
                                let slice = buf[cursor..best_pos].to_vec();
                                cursor = best_pos;
                                Some((slice, sep))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };

                    if let Some((chunk_raw, sep_after)) = chunk_opt {
                        let pcm = prepare_for_whisper(&chunk_raw, sample_rate);
                        if has_speech_energy(&pcm) {
                            let text = engine.transcribe_chunk(&pcm, prompt_hint.as_deref())?;
                            if !text.is_empty() {
                                if !combined.is_empty() {
                                    combined.push(pending_sep.unwrap_or(' '));
                                }
                                combined.push_str(&text);
                                pending_sep = Some(sep_after);
                            }
                        }
                    }
                }

                drop(stream);

                if t_cancel.load(Ordering::Relaxed) {
                    return Ok((String::new(), 0, 0));
                }

                let tail_start = std::time::Instant::now();
                let (tail_raw, total_samples) = {
                    let buf = samples.lock().map_err(|_| "قفل بافر صوتی خراب شد".to_string())?;
                    (buf[cursor..].to_vec(), buf.len())
                };
                let audio_duration_ms = ((total_samples as f64 / sample_rate as f64) * 1000.0).round() as u64;

                if !tail_raw.is_empty() {
                    let pcm = prepare_for_whisper(&tail_raw, sample_rate);
                    if has_speech_energy(&pcm) {
                        let tail_text = engine.transcribe(&pcm, prompt_hint.as_deref())?;
                        if !tail_text.is_empty() {
                            if !combined.is_empty() {
                                combined.push(pending_sep.unwrap_or(' '));
                            }
                            combined.push_str(&tail_text);
                        }
                    }
                }

                let tail_ms = tail_start.elapsed().as_millis();
                Ok((combined, tail_ms, audio_duration_ms))
            })
            .map_err(|e| format!("خطا در ساخت ترد استریم: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_flag,
                cancel_flag,
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("ترد استریم به شکل غیرمنتظره بسته شد".to_string()),
        }
    }

    pub fn stop(mut self) -> Result<(String, u128, u64), String> {
        self.stop_flag.store(true, Ordering::Relaxed);
        let handle = self
            .handle
            .take()
            .ok_or_else(|| "جلسه ضبط قبلاً متوقف شده است".to_string())?;
        handle
            .join()
            .map_err(|_| "خطا در پایان ترد استریم".to_string())?
    }

    pub fn cancel(mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            thread::spawn(move || {
                let _ = h.join();
            });
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingAudioSource {
    Mic,
    System,
    Both,
}

pub struct MeetingStream {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<Result<u64, String>>>,
}

fn pop_pause_chunk(
    buf_arc: &Arc<Mutex<Vec<f32>>>,
    cursor: &mut usize,
    sample_rate: u32,
) -> Result<Option<(u64, Vec<f32>)>, String> {
    let min_split = (sample_rate as usize) * 6;
    let max_chunk = (sample_rate as usize) * 12;
    let win = ((sample_rate as usize) / 6).max(1600);

    let buf = buf_arc.lock().map_err(|_| "قفل بافر صوتی".to_string())?;
    let avail = buf.len().saturating_sub(*cursor);
    if avail < min_split {
        return Ok(None);
    }
    let search_from = *cursor + (sample_rate as usize) * 5;
    let search_to = (*cursor + max_chunk).min(buf.len());
    let mut best_pos = search_to;
    let mut lowest_rms = f32::MAX;
    let mut pos = search_from;
    while pos + win <= search_to {
        let energy: f32 = buf[pos..pos + win].iter().map(|s| s * s).sum();
        let rms = (energy / win as f32).sqrt();
        if rms < lowest_rms {
            lowest_rms = rms;
            best_pos = pos + win / 2;
        }
        pos += win / 2;
    }
    if lowest_rms < 0.016 || avail >= max_chunk {
        let start_ms = ((*cursor as f64 / sample_rate as f64) * 1000.0).round() as u64;
        let slice = buf[*cursor..best_pos].to_vec();
        *cursor = best_pos;
        Ok(Some((start_ms, slice)))
    } else {
        Ok(None)
    }
}

impl MeetingStream {
    pub fn start_with_source<F>(
        device_name: Option<String>,
        source: MeetingAudioSource,
        engine: Arc<dyn Transcriber>,
        on_segment: F,
    ) -> Result<Self, String>
    where
        F: Fn(u64, String, String) + Send + Sync + 'static,
    {
        use crate::audio::{build_loopback_stream, open_loopback_device};

        let stop_flag = Arc::new(AtomicBool::new(false));
        let t_stop = Arc::clone(&stop_flag);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::Builder::new()
            .name("goftar-meeting".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || -> Result<u64, String> {
                let want_mic = matches!(source, MeetingAudioSource::Mic | MeetingAudioSource::Both);
                let want_sys = matches!(source, MeetingAudioSource::System | MeetingAudioSource::Both);

                let mic_samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 30)));
                let sys_samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 30)));

                let mut mic_stream_opt: Option<(cpal::Stream, u32)> = None;
                let mut sys_stream_opt: Option<(cpal::Stream, u32)> = None;

                if want_mic {
                    let dev = match open_input_device(device_name.as_deref()) {
                        Ok(d) => d,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.clone()));
                            return Err(e);
                        }
                    };
                    let (st, sr) = match build_mono_stream_with_meter(&dev, Arc::clone(&mic_samples), None) {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.clone()));
                            return Err(e);
                        }
                    };
                    if let Err(e) = st.play() {
                        let msg = format!("خطا در شروع میکروفون: {e}");
                        let _ = ready_tx.send(Err(msg.clone()));
                        return Err(msg);
                    }
                    mic_stream_opt = Some((st, sr));
                }

                if want_sys {
                    let dev = match open_loopback_device() {
                        Ok(d) => d,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.clone()));
                            return Err(e);
                        }
                    };
                    let (st, sr) = match build_loopback_stream(&dev, Arc::clone(&sys_samples)) {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.clone()));
                            return Err(e);
                        }
                    };
                    if let Err(e) = st.play() {
                        let msg = format!("خطا در شروع ضبط صدای سیستم: {e}");
                        let _ = ready_tx.send(Err(msg.clone()));
                        return Err(msg);
                    }
                    sys_stream_opt = Some((st, sr));
                }

                let _ = ready_tx.send(Ok(()));

                let mut mic_cursor: usize = 0;
                let mut sys_cursor: usize = 0;
                let mic_label = if source == MeetingAudioSource::Both { "شما" } else { "" };
                let sys_label = if source == MeetingAudioSource::Both { "مهمان" } else { "سیستم" };

                while !t_stop.load(Ordering::Relaxed) {
                    thread::sleep(std::time::Duration::from_millis(220));
                    if t_stop.load(Ordering::Relaxed) {
                        break;
                    }

                    if let Some((_, sr)) = mic_stream_opt.as_ref() {
                        if let Some((ts_ms, raw)) = pop_pause_chunk(&mic_samples, &mut mic_cursor, *sr)? {
                            let pcm = prepare_for_whisper(&raw, *sr);
                            if has_speech_energy(&pcm) {
                                if let Ok(text) = engine.transcribe_chunk(&pcm, None) {
                                    if !text.trim().is_empty() {
                                        on_segment(ts_ms, mic_label.to_string(), text);
                                    }
                                }
                            }
                        }
                    }

                    if let Some((_, sr)) = sys_stream_opt.as_ref() {
                        if let Some((ts_ms, raw)) = pop_pause_chunk(&sys_samples, &mut sys_cursor, *sr)? {
                            let pcm = prepare_for_whisper(&raw, *sr);
                            if has_speech_energy(&pcm) {
                                if let Ok(text) = engine.transcribe_chunk(&pcm, None) {
                                    if !text.trim().is_empty() {
                                        on_segment(ts_ms, sys_label.to_string(), text);
                                    }
                                }
                            }
                        }
                    }
                }

                let mut max_dur_ms = 0u64;

                if let Some((st, sr)) = mic_stream_opt.take() {
                    drop(st);
                    let (tail_raw, total_len) = {
                        let buf = mic_samples.lock().map_err(|_| "قفل بافر صوتی".to_string())?;
                        (buf[mic_cursor..].to_vec(), buf.len())
                    };
                    max_dur_ms = max_dur_ms.max(((total_len as f64 / sr as f64) * 1000.0).round() as u64);
                    if !tail_raw.is_empty() {
                        let ts_ms = ((mic_cursor as f64 / sr as f64) * 1000.0).round() as u64;
                        let pcm = prepare_for_whisper(&tail_raw, sr);
                        if has_speech_energy(&pcm) {
                            if let Ok(text) = engine.transcribe(&pcm, None) {
                                if !text.trim().is_empty() {
                                    on_segment(ts_ms, mic_label.to_string(), text);
                                }
                            }
                        }
                    }
                }

                if let Some((st, sr)) = sys_stream_opt.take() {
                    drop(st);
                    let (tail_raw, total_len) = {
                        let buf = sys_samples.lock().map_err(|_| "قفل بافر صوتی".to_string())?;
                        (buf[sys_cursor..].to_vec(), buf.len())
                    };
                    max_dur_ms = max_dur_ms.max(((total_len as f64 / sr as f64) * 1000.0).round() as u64);
                    if !tail_raw.is_empty() {
                        let ts_ms = ((sys_cursor as f64 / sr as f64) * 1000.0).round() as u64;
                        let pcm = prepare_for_whisper(&tail_raw, sr);
                        if has_speech_energy(&pcm) {
                            if let Ok(text) = engine.transcribe(&pcm, None) {
                                if !text.trim().is_empty() {
                                    on_segment(ts_ms, sys_label.to_string(), text);
                                }
                            }
                        }
                    }
                }

                Ok(max_dur_ms)
            })
            .map_err(|e| format!("خطا در ساخت ترد جلسه: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_flag,
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("ترد جلسه غیرمنتظره بسته شد".to_string()),
        }
    }

    pub fn stop(mut self) -> Result<u64, String> {
        self.stop_flag.store(true, Ordering::Relaxed);
        let handle = self
            .handle
            .take()
            .ok_or_else(|| "جلسه قبلاً متوقف شده است".to_string())?;
        handle
            .join()
            .map_err(|_| "خطا در پایان ترد جلسه".to_string())?
    }
}