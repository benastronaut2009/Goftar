pub mod audio;
pub mod onnx_stt;
pub mod persian;
pub mod streaming;
pub mod stt;

use persian::{CustomTerm, PersianOptions};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DictationState {
    Idle,
    Listening,
    Processing,
    Cancelled,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyMode {
    Toggle,
    Hold,
}

pub fn default_recent_models() -> Vec<String> {
    vec![
        "ggml-taraneh-wbase-q8_0.bin".to_string(),
        "ggml-taraneh-wmedium-q5_0.bin".to_string(),
        "ggml-taraneh-wlarge-q5_0.bin".to_string(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GoftarConfig {
    pub system_enabled: bool,
    pub hotkey: String,
    pub hotkey_mode: HotkeyMode,
    pub model_name: String,
    pub recent_models: Vec<String>,
    pub input_device: Option<String>,
    pub mic_enabled: bool,
    pub dictation_audio_action: String,
    pub sound_preset: String,
    pub sound_volume: u8,
    pub history_retention: String,
    pub use_gpu: bool,
    pub gpu_device: i32,
    pub english_tech_terms: bool,
    pub convert_numbers: bool,
    pub normalize_half_space: bool,
    pub spoken_punctuation: bool,
    pub auto_punctuate: bool,
    pub spell_check: bool,
    pub self_correction: bool,
    pub auto_paste: bool,
    pub auto_check_updates: bool,
    pub meeting_auto_detect: bool,
    pub ui_language: String,
    pub ui_theme: String,
    pub hud_position: String,
    pub window_maximized: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub layer4_enabled: bool,
    pub layer4_provider: String,
    pub layer4_endpoint: String,
    pub layer4_api_key: String,
    pub layer4_model: String,
    pub layer4_mode: String,
    pub layer4_custom_prompt: String,
    pub tts_engine: String,
    pub tts_piper_voice: String,
    pub tts_gemini_model: String,
    pub tts_gemini_voice: String,
    pub tts_speed: f32,
    pub custom_terms: Vec<CustomTerm>,
}

impl Default for GoftarConfig {
    fn default() -> Self {
        Self {
            system_enabled: true,
            hotkey: "AltRight".to_string(),
            hotkey_mode: HotkeyMode::Hold,
            model_name: "ggml-taraneh-wbase-q8_0.bin".to_string(),
            recent_models: default_recent_models(),
            input_device: None,
            mic_enabled: true,
            dictation_audio_action: "none".to_string(),
            sound_preset: "soft_pop".to_string(),
            sound_volume: 50,
            history_retention: "30d".to_string(),
            use_gpu: true,
            gpu_device: 0,
            english_tech_terms: true,
            convert_numbers: true,
            normalize_half_space: true,
            spoken_punctuation: true,
            auto_punctuate: true,
            spell_check: true,
            self_correction: true,
            auto_paste: true,
            auto_check_updates: true,
            meeting_auto_detect: true,
            ui_language: "system".to_string(),
            ui_theme: "dark".to_string(),
            hud_position: "bottom".to_string(),
            window_maximized: false,
            window_width: 780,
            window_height: 740,
            layer4_enabled: false,
            layer4_provider: "ollama".to_string(),
            layer4_endpoint: "http://127.0.0.1:11434/v1/chat/completions".to_string(),
            layer4_api_key: String::new(),
            layer4_model: "qwen2.5:1.5b".to_string(),
            layer4_mode: "cleanup".to_string(),
            layer4_custom_prompt: String::new(),
            tts_engine: "piper".to_string(),
            tts_piper_voice: "fa_IR-amir-medium".to_string(),
            tts_gemini_model: "gemini-2.5-flash-preview-tts".to_string(),
            tts_gemini_voice: "Kore".to_string(),
            tts_speed: 1.0,
            custom_terms: vec![CustomTerm {
                from: "ریحسار".to_string(),
                to: "restart".to_string(),
            }],
        }
    }
}

impl GoftarConfig {
    pub fn persian_options(&self) -> PersianOptions {
        PersianOptions {
            english_tech_terms: self.english_tech_terms,
            convert_numbers: self.convert_numbers,
            normalize_half_space: self.normalize_half_space,
            spoken_punctuation: self.spoken_punctuation,
            auto_punctuate: self.auto_punctuate,
            spell_check: self.spell_check,
            self_correction: self.self_correction,
            custom_terms: self.custom_terms.clone(),
        }
    }
}