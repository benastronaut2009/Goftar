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
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GoftarConfig {
    pub hotkey: String,
    pub model_name: String,
    pub input_device: Option<String>,
    pub use_gpu: bool,
    pub gpu_device: i32,
    pub english_tech_terms: bool,
    pub convert_numbers: bool,
    pub normalize_half_space: bool,
    pub auto_paste: bool,
    pub custom_terms: Vec<CustomTerm>,
}

impl Default for GoftarConfig {
    fn default() -> Self {
        Self {
            hotkey: "Ctrl+Alt+Space".to_string(),
            model_name: "ggml-taraneh-wbase-q8_0.bin".to_string(),
            input_device: None,
            use_gpu: true,
            gpu_device: 0,
            english_tech_terms: true,
            convert_numbers: true,
            normalize_half_space: true,
            auto_paste: true,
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
            custom_terms: self.custom_terms.clone(),
        }
    }
}