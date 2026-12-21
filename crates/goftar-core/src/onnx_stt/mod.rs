pub mod mel;

use crate::persian::auto_punct::SHORT_PAUSE_MARK;
use crate::stt::{split_on_pauses, split_pcm_by_real_pauses, Transcriber};
use mel::NemoMelExtractor;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use serde::Deserialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Deserialize)]
struct FastConformerMeta {
    n_fft: usize,
    win_length: usize,
    hop_length: usize,
    preemph: f32,
    log_zero_guard: f32,
    fb: Vec<Vec<f32>>,
    vocab: Vec<String>,
}

pub struct OnnxFastConformerTranscriber {
    session: Mutex<Session>,
    mel: NemoMelExtractor,
    vocab: Vec<String>,
}

impl OnnxFastConformerTranscriber {
    pub fn from_files(model_path: &Path, meta_path: &Path) -> Result<Self, String> {
        let meta_raw = std::fs::read_to_string(meta_path)
            .map_err(|e| format!("فایل متادیتای FastConformer ({}) خوانده نشد: {e}", meta_path.display()))?;
        let meta: FastConformerMeta = serde_json::from_str(&meta_raw)
            .map_err(|e| format!("خطا در پارس متادیتای FastConformer: {e}"))?;

        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(2, 6))
            .unwrap_or(4);

        let env = ort::init()
            .with_name("goftar")
            .build()
            .map_err(|e| format!("خطا در ساخت محیط ONNX: {e}"))?;

        let session = Session::builder(&env)
            .map_err(|e| format!("خطا در ساخت ONNX SessionBuilder: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("خطا در بهینه‌سازی گراف ONNX: {e}"))?
            .with_intra_threads(threads)
            .map_err(|e| format!("خطا در تنظیم تردهای ONNX: {e}"))?
            .commit_from_file(model_path)
            .map_err(|e| format!("خطا در لود مدل ONNX: {e}"))?;

        let mel = NemoMelExtractor::new(
            meta.n_fft,
            meta.win_length,
            meta.hop_length,
            meta.preemph,
            meta.log_zero_guard,
            meta.fb,
        );

        Ok(Self {
            session: Mutex::new(session),
            mel,
            vocab: meta.vocab,
        })
    }

    fn run_single_ctc(&self, chunk: &[f32]) -> Result<String, String> {
        if chunk.len() < 1600 {
            return Ok(String::new());
        }

        let (mel_flat, valid_frames, padded_frames) = self.mel.extract(chunk);
        if valid_frames == 0 {
            return Ok(String::new());
        }

        let sig_tensor = Tensor::from_array(([1usize, self.mel.n_mels, padded_frames], mel_flat))
            .map_err(|e| format!("خطا در ساخت تنسور صوت: {e}"))?;
        let len_tensor = Tensor::from_array(([1usize], vec![valid_frames as i64]))
            .map_err(|e| format!("خطا در ساخت تنسور طول: {e}"))?;

        let mut sess = self
            .session
            .lock()
            .map_err(|_| "خطا در قفل سشن ONNX".to_string())?;

        let outputs = sess
            .run(ort::inputs![
                "audio_signal" => sig_tensor,
                "length" => len_tensor,
            ])
            .map_err(|e| format!("خطا در اجرای ONNX: {e}"))?;

        let (shape, logprobs) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("خطا در خواندن خروجی ONNX: {e}"))?;

        if shape.len() != 3 {
            return Err(format!("شکل خروجی ONNX غیرمنتظره است: {:?}", shape));
        }
        let t_out = shape[1] as usize;
        let v_size = shape[2] as usize;
        let blank_id = self.vocab.len();

        // کدگشایی حریصانه CTC (Collapse repeats + drop blank)
        let mut token_ids = Vec::new();
        let mut prev_id: Option<usize> = None;

        for t in 0..t_out {
            let row = &logprobs[t * v_size..(t + 1) * v_size];
            let mut best_id = 0usize;
            let mut best_val = f32::NEG_INFINITY;
            for (idx, &val) in row.iter().enumerate() {
                if val > best_val {
                    best_val = val;
                    best_id = idx;
                }
            }
            if Some(best_id) != prev_id {
                if best_id < blank_id {
                    token_ids.push(best_id);
                }
                prev_id = Some(best_id);
            }
        }

        let mut text = String::new();
        for id in token_ids {
            if let Some(tok) = self.vocab.get(id) {
                text.push_str(tok);
            }
        }
        Ok(text.replace('\u{2581}', " ").trim().to_string())
    }
}

impl Transcriber for OnnxFastConformerTranscriber {
    fn transcribe_chunk(
        &self,
        chunk: &[f32],
        _prompt_hint: Option<&str>,
    ) -> Result<String, String> {
        let sub_chunks = split_pcm_by_real_pauses(chunk);
        let mut out = String::new();
        let mut pending_sep = ' ';

        for (sub, sep_after) in sub_chunks {
            let text = self.run_single_ctc(sub)?;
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