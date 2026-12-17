pub mod audio;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GoftarConfig {
    pub hotkey: String,
    pub hotkey_mode: HotkeyMode,
    pub model_name: String,
    pub input_device: Option<String>,
    pub use_gpu: bool,
    pub gpu_device: i32,
    pub english_tech_terms: bool,
    pub convert_numbers: bool,
    pub normalize_half_space: bool,
    pub spoken_punctuation: bool,
    pub auto_punctuate: bool,
    pub auto_paste: bool,
    pub auto_check_updates: bool,
    pub ui_language: String,
    pub ui_theme: String,
    pub hud_position: String,
    pub window_maximized: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub custom_terms: Vec<CustomTerm>,
}

impl Default for GoftarConfig {
    fn default() -> Self {
        Self {
            hotkey: "AltRight".to_string(),
            hotkey_mode: HotkeyMode::Hold,
            model_name: "ggml-taraneh-wbase-q8_0.bin".to_string(),
            input_device: None,
            use_gpu: true,
            gpu_device: 0,
            english_tech_terms: true,
            convert_numbers: true,
            normalize_half_space: true,
            spoken_punctuation: true,
            auto_punctuate: true,
            auto_paste: true,
            auto_check_updates: true,
            ui_language: "fa".to_string(),
            ui_theme: "dark".to_string(),
            hud_position: "bottom".to_string(),
            window_maximized: false,
            window_width: 780,
            window_height: 740,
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
            custom_terms: self.custom_terms.clone(),
        }
    }
}