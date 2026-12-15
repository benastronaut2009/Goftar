use crate::persian::auto_punct::{LONG_PAUSE_MARK, SHORT_PAUSE_MARK};
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub trait Transcriber: Send + Sync {
    fn transcribe(&self, audio_pcm_16khz: &[f32], prompt_hint: Option<&str>) -> Result<String, String>;
}

pub struct WhisperTranscriber {
    ctx: WhisperContext,
}

impl WhisperTranscriber {
    pub fn from_file(model_path: &Path) -> Result<Self, String> {
        Self::from_file_with_options(model_path, true, 0)
    }

    pub fn from_file_with_gpu(model_path: &Path, use_gpu: bool) -> Result<Self, String> {
        Self::from_file_with_options(model_path, use_gpu, 0)
    }

    pub fn from_file_with_options(
        model_path: &Path,
        use_gpu: bool,
        gpu_device: i32,
    ) -> Result<Self, String> {
        let path_str = model_path
            .to_str()
            .ok_or_else(|| "مسیر فایل مدل معتبر نیست".to_string())?;
        let mut ctx_params = WhisperContextParameters::default();
        ctx_params.use_gpu(use_gpu);
        ctx_params.gpu_device(gpu_device);

        let ctx = WhisperContext::new_with_params(path_str, ctx_params)
            .map_err(|e| format!("خطا در لود مدل Whisper: {e}"))?;
        Ok(Self { ctx })
    }

    fn run_single_whisper(
        &self,
        chunk: &[f32],
        prompt_hint: Option<&str>,
    ) -> Result<String, String> {
        if chunk.len() < 1600 {
            return Ok(String::new());
        }

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("fa"));
        params.set_translate(false);
        params.set_no_timestamps(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(2, 6) as i32)
            .unwrap_or(4);
        params.set_n_threads(threads);

        if let Some(hint) = prompt_hint {
            if !hint.trim().is_empty() {
                params.set_initial_prompt(hint);
            }
        }

        let mut state = self
            .ctx
            .create_state()
            .map_err(|e| format!("خطا در ساخت Whisper state: {e}"))?;

        state
            .full(params, chunk)
            .map_err(|e| format!("خطا در پردازش صوت: {e}"))?;

        let mut result = String::new();
        for segment in state.as_iter() {
            result.push_str(&segment.to_string());
        }
        Ok(result.trim().to_string())
    }

    pub fn transcribe_chunk(
        &self,
        chunk: &[f32],
        prompt_hint: Option<&str>,
    ) -> Result<String, String> {
        let sub_chunks = split_pcm_by_real_pauses(chunk);
        let mut out = String::new();
        let mut pending_sep = ' ';

        for (sub, sep_after) in sub_chunks {
            let text = self.run_single_whisper(sub, prompt_hint)?;
            if !text.is_empty() {
                if !out.is_empty() {
                    out.push(pending_sep);
                }
                out.push_str(&text);
                pending_sep = sep_after;
            }
        }
        Ok(out)
    }
}

/// تشخیص مکث‌های واقعی داخل موج صدا (۱۸۰ms ویرگول، ۶۵۰ms نقطه) بدون نیاز به تایم‌استمپ Whisper
fn split_pcm_by_real_pauses(samples: &[f32]) -> Vec<(&[f32], char)> {
    const WIN: usize = 320; // 20ms at 16kHz
    const SILENCE_RMS: f32 = 0.012;
    const MIN_SPEECH_FRAMES: usize = 35; // حداقل 0.7s صحبت قبل از برش
    const MIN_SHORT_PAUSE_FRAMES: usize = 9; // 180ms -> ویرگول
    const LONG_PAUSE_FRAMES: usize = 33; // 660ms -> نقطه

    if samples.len() < WIN * (MIN_SPEECH_FRAMES * 2 + MIN_SHORT_PAUSE_FRAMES) {
        return vec![(samples, ' ')];
    }

    let total_frames = samples.len() / WIN;
    let is_silent: Vec<bool> = (0..total_frames)
        .map(|f| {
            let slice = &samples[f * WIN..(f + 1) * WIN];
            let energy: f32 = slice.iter().map(|s| s * s).sum();
            (energy / WIN as f32).sqrt() < SILENCE_RMS
        })
        .collect();

    let mut result = Vec::new();
    let mut start_frame = 0usize;
    let mut f = 0usize;

    while f < total_frames {
        if is_silent[f] {
            let gap_start = f;
            while f < total_frames && is_silent[f] {
                f += 1;
            }
            let gap_len = f - gap_start;
            let speech_before = gap_start.saturating_sub(start_frame);
            let speech_after = total_frames.saturating_sub(f);

            if gap_len >= MIN_SHORT_PAUSE_FRAMES
                && speech_before >= MIN_SPEECH_FRAMES
                && speech_after >= MIN_SPEECH_FRAMES
            {
                let cut_frame = gap_start + gap_len / 2;
                let sep = if gap_len >= LONG_PAUSE_FRAMES {
                    LONG_PAUSE_MARK
                } else {
                    SHORT_PAUSE_MARK
                };
                result.push((&samples[start_frame * WIN..cut_frame * WIN], sep));
                start_frame = cut_frame;
            }
        } else {
            f += 1;
        }
    }

    if start_frame * WIN < samples.len() {
        result.push((&samples[start_frame * WIN..], ' '));
    }

    if result.is_empty() {
        vec![(samples, ' ')]
    } else {
        result
    }
}

fn split_on_pauses(samples: &[f32]) -> Vec<&[f32]> {
    const SR: usize = 16_000;
    const MAX_CHUNK: usize = 12 * SR;
    const MIN_SPLIT: usize = 5 * SR;
    const WIN: usize = 320;

    if samples.len() <= MAX_CHUNK {
        return vec![samples];
    }

    let mut chunks = Vec::new();
    let mut start = 0;

    while start < samples.len() {
        if samples.len() - start <= MAX_CHUNK {
            chunks.push(&samples[start..]);
            break;
        }

        let search_from = start + MIN_SPLIT;
        let search_to = (start + MAX_CHUNK).min(samples.len());
        let mut best_pos = search_to;
        let mut lowest_energy = f32::MAX;

        let mut pos = search_from;
        while pos + WIN <= search_to {
            let energy: f32 = samples[pos..pos + WIN].iter().map(|s| s * s).sum();
            if energy < lowest_energy {
                lowest_energy = energy;
                best_pos = pos + WIN / 2;
            }
            pos += WIN;
        }

        chunks.push(&samples[start..best_pos]);
        start = best_pos;
    }

    chunks
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&self, audio_pcm_16khz: &[f32], prompt_hint: Option<&str>) -> Result<String, String> {
        let chunks = split_on_pauses(audio_pcm_16khz);
        let mut out = String::new();

        for chunk in chunks {
            let text = self.transcribe_chunk(chunk, prompt_hint)?;
            if !text.is_empty() {
                if !out.is_empty() {
                    out.push(SHORT_PAUSE_MARK);
                }
                out.push_str(&text);
            }
        }

        Ok(out)
    }
}