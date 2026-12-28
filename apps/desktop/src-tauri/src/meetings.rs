use crate::layer4;
use goftar_core::{streaming::MeetingStream, GoftarConfig};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MeetingSegment {
    pub offset_ms: u64,
    pub speaker: String,
    pub text: String,
}

impl Default for MeetingSegment {
    fn default() -> Self {
        Self {
            offset_ms: 0,
            speaker: String::new(),
            text: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MeetingRecord {
    pub id: u64,
    pub title: String,
    pub created_at_ms: u64,
    pub duration_ms: u64,
    pub segments: Vec<MeetingSegment>,
    pub summary: String,
}

impl Default for MeetingRecord {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            created_at_ms: 0,
            duration_ms: 0,
            segments: Vec::new(),
            summary: String::new(),
        }
    }
}

pub struct ActiveMeeting {
    pub record: MeetingRecord,
    pub stream: Option<MeetingStream>,
}

pub struct MeetingsState {
    pub list: Mutex<Vec<MeetingRecord>>,
    pub active: Mutex<Option<ActiveMeeting>>,
}

impl MeetingsState {
    pub fn new() -> Self {
        Self {
            list: Mutex::new(Vec::new()),
            active: Mutex::new(None),
        }
    }
}

fn meetings_file_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("meetings.json"))
}

pub fn load_meetings(app: &tauri::AppHandle) -> Vec<MeetingRecord> {
    if let Ok(path) = meetings_file_path(app) {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Ok(items) = serde_json::from_str::<Vec<MeetingRecord>>(&raw) {
                return items;
            }
        }
    }
    Vec::new()
}

pub fn save_meetings(app: &tauri::AppHandle, items: &[MeetingRecord]) -> Result<(), String> {
    let path = meetings_file_path(app)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn summarize_meeting_with_ai(cfg: &GoftarConfig, rec: &MeetingRecord) -> Result<String, String> {
    let transcript: String = rec
        .segments
        .iter()
        .map(|s| {
            let sec = s.offset_ms / 1000;
            let spk = if s.speaker.is_empty() {
                String::new()
            } else {
                format!("{}: ", s.speaker)
            };
            format!("[{:02}:{:02}] {}{}", sec / 60, sec % 60, spk, s.text)
        })
        .collect::<Vec<_>>()
        .join("\n");

    if transcript.trim().is_empty() {
        return Err("متنی در این جلسه ثبت نشده است".to_string());
    }

    let mut summary_cfg = cfg.clone();
    summary_cfg.layer4_mode = "custom".to_string();
    summary_cfg.layer4_custom_prompt = "Summarize this Persian meeting transcript cleanly in Persian with three short sections: 1) خلاصه کلی, 2) نکات کلیدی, 3) کارهای بعدی (Action Items). Be concise and accurate.".to_string();

    layer4::rewrite_with_layer4(&summary_cfg, &transcript)
}

pub fn format_meeting_markdown(rec: &MeetingRecord) -> String {
    let mut md = format!("# {}\n\n", rec.title);
    if !rec.summary.trim().is_empty() {
        md.push_str("## خلاصه جلسه\n\n");
        md.push_str(&rec.summary);
        md.push_str("\n\n---\n\n");
    }
    md.push_str("## متن کامل جلسه\n\n");
    for s in &rec.segments {
        let sec = s.offset_ms / 1000;
        let spk = if s.speaker.is_empty() {
            String::new()
        } else {
            format!("**{}:** ", s.speaker)
        };
        md.push_str(&format!("- **[{:02}:{:02}]** {}{}\n", sec / 60, sec % 60, spk, s.text));
    }
    md
}