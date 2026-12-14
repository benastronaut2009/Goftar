use crate::audio::{build_mono_stream, open_input_device, prepare_for_whisper};
use crate::stt::{Transcriber, WhisperTranscriber};
use cpal::traits::StreamTrait;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};

pub struct StreamingSession {
    stop_flag: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<Result<(String, u128), String>>>,
}

impl StreamingSession {
    pub fn start(
        device_name: Option<String>,
        engine: Arc<WhisperTranscriber>,
        prompt_hint: Option<String>,
    ) -> Result<Self, String> {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag = Arc::new(AtomicBool::new(false));

        let t_stop = Arc::clone(&stop_flag);
        let t_cancel = Arc::clone(&cancel_flag);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::Builder::new()
            .name("goftar-stream".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || -> Result<(String, u128), String> {
                let device = match open_input_device(device_name.as_deref()) {
                    Ok(d) => d,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.clone()));
                        return Err(e);
                    }
                };

                let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 30)));
                let (stream, sample_rate) = match build_mono_stream(&device, Arc::clone(&samples)) {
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
                let win = ((sample_rate as usize) / 6).max(1600); // ~166ms real pause
                let mut cursor: usize = 0;
                let mut parts: Vec<String> = Vec::new();

                // پردازش تکه‌های تمام‌شده در پس‌زمینه همزمان با صحبت کاربر
                while !t_stop.load(Ordering::Relaxed) {
                    thread::sleep(std::time::Duration::from_millis(180));
                    if t_stop.load(Ordering::Relaxed) {
                        break;
                    }

                    let chunk_raw_opt = {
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

                            // فقط وقتی مکث واقعی پیدا شد یا به سقف ۱۲ ثانیه رسید برش بزن
                            if lowest_rms < 0.016 || avail >= max_chunk {
                                let slice = buf[cursor..best_pos].to_vec();
                                cursor = best_pos;
                                Some(slice)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };

                    if let Some(chunk_raw) = chunk_raw_opt {
                        let pcm = prepare_for_whisper(&chunk_raw, sample_rate);
                        let text = engine.transcribe_chunk(&pcm, prompt_hint.as_deref())?;
                        if !text.is_empty() {
                            parts.push(text);
                        }
                    }
                }

                drop(stream);

                if t_cancel.load(Ordering::Relaxed) {
                    return Ok((String::new(), 0));
                }

                // زمان‌سنج از لحظه توقف ضبط توسط کاربر (درک سرعت واقعی برای کاربر)
                let tail_start = std::time::Instant::now();
                let tail_raw = {
                    let buf = samples.lock().map_err(|_| "قفل بافر صوتی خراب شد".to_string())?;
                    buf[cursor..].to_vec()
                };

                if !tail_raw.is_empty() {
                    let pcm = prepare_for_whisper(&tail_raw, sample_rate);
                    let tail_text = engine.transcribe(&pcm, prompt_hint.as_deref())?;
                    if !tail_text.is_empty() {
                        parts.push(tail_text);
                    }
                }

                let tail_ms = tail_start.elapsed().as_millis();
                Ok((parts.join(" "), tail_ms))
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

    pub fn stop(mut self) -> Result<(String, u128), String> {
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