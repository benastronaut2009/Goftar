use rustfft::{num_complex::Complex, FftPlanner};
use std::f32::consts::PI;

pub struct NemoMelExtractor {
    pub n_fft: usize,
    pub win_length: usize,
    pub hop_length: usize,
    pub preemph: f32,
    pub log_zero_guard: f32,
    pub n_mels: usize,
    pub fb: Vec<Vec<f32>>,
    window: Vec<f32>,
}

impl NemoMelExtractor {
    pub fn new(
        n_fft: usize,
        win_length: usize,
        hop_length: usize,
        preemph: f32,
        log_zero_guard: f32,
        fb: Vec<Vec<f32>>,
    ) -> Self {
        let n_mels = fb.len();
        // پنجره Hann متقارن (periodic=False در PyTorch) و قرارگرفته در مرکز بافر n_fft
        let mut window = vec![0.0_f32; n_fft];
        let pad_left = (n_fft.saturating_sub(win_length)) / 2;
        let denom = (win_length.saturating_sub(1)).max(1) as f32;
        for i in 0..win_length {
            let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / denom).cos());
            if pad_left + i < n_fft {
                window[pad_left + i] = w;
            }
        }
        Self {
            n_fft,
            win_length,
            hop_length,
            preemph,
            log_zero_guard,
            n_mels,
            fb,
            window,
        }
    }

    /// خروجی: (flat_tensor [1, n_mels, padded_frames], valid_frames, padded_frames)
    pub fn extract(&self, pcm_16khz: &[f32]) -> (Vec<f32>, usize, usize) {
        if pcm_16khz.is_empty() {
            return (vec![0.0; self.n_mels * 16], 0, 16);
        }

        // ۱) پیش‌تاکید (Preemphasis)
        let mut pre = Vec::with_capacity(pcm_16khz.len());
        pre.push(pcm_16khz[0]);
        for i in 1..pcm_16khz.len() {
            pre.push(pcm_16khz[i] - self.preemph * pcm_16khz[i - 1]);
        }

        // ۲) پدینگ مرکزی (center=True -> n_fft/2 صفر در دو طرف)
        let half_fft = self.n_fft / 2;
        let mut padded = Vec::with_capacity(pre.len() + self.n_fft);
        padded.resize(half_fft, 0.0_f32);
        padded.extend_from_slice(&pre);
        padded.resize(padded.len() + half_fft, 0.0_f32);

        let total_frames = ((padded.len() - self.n_fft) / self.hop_length) + 1;
        let valid_frames = total_frames.min((pcm_16khz.len() / self.hop_length) + 1);
        let padded_frames = ((total_frames + 15) / 16) * 16;

        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(self.n_fft);
        let n_bins = self.n_fft / 2 + 1;

        let mut mel = vec![vec![0.0_f32; valid_frames]; self.n_mels];
        let mut fft_buf = vec![Complex::new(0.0_f32, 0.0_f32); self.n_fft];
        let mut power = vec![0.0_f32; n_bins];

        for t in 0..valid_frames {
            let start = t * self.hop_length;
            for i in 0..self.n_fft {
                fft_buf[i] = Complex::new(padded[start + i] * self.window[i], 0.0);
            }
            fft.process(&mut fft_buf);

            for k in 0..n_bins {
                let c = fft_buf[k];
                power[k] = c.re * c.re + c.im * c.im;
            }

            for m in 0..self.n_mels {
                let row = &self.fb[m];
                let mut sum = 0.0_f32;
                for k in 0..n_bins.min(row.len()) {
                    sum += row[k] * power[k];
                }
                mel[m][t] = (sum + self.log_zero_guard).ln();
            }
        }

        // ۳) نرمال‌سازی per-feature مطابق NeMo
        let mut flat = vec![0.0_f32; self.n_mels * padded_frames];
        for m in 0..self.n_mels {
            let row = &mel[m];
            let n = valid_frames.max(1) as f32;
            let mean = row.iter().sum::<f32>() / n;
            let var = if valid_frames > 1 {
                row.iter().map(|&v| (v - mean) * (v - mean)).sum::<f32>() / (valid_frames - 1) as f32
            } else {
                0.0
            };
            let std = var.sqrt() + 1e-5;
            let offset = m * padded_frames;
            for t in 0..valid_frames {
                flat[offset + t] = (row[t] - mean) / std;
            }
        }

        (flat, valid_frames, padded_frames)
    }
}