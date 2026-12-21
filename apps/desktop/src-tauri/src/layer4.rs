use goftar_core::GoftarConfig;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize)]
struct OllamaTagsResp {
    models: Vec<OllamaModelItem>,
}

#[derive(Deserialize)]
struct OllamaModelItem {
    name: String,
}

#[derive(Clone, Serialize)]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub latency_ms: u128,
    pub message: String,
}

pub fn list_local_ollama_models() -> Result<Vec<String>, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("http://127.0.0.1:11434/api/tags")
        .send()
        .map_err(|_| "سرویس محلی Ollama روی پورت 11434 در حال اجرا نیست".to_string())?;

    if !resp.status().is_success() {
        return Err(format!("خطای Ollama: HTTP {}", resp.status()));
    }

    let parsed: OllamaTagsResp = resp
        .json()
        .map_err(|e| format!("خطا در خواندن مدل‌های Ollama: {e}"))?;
    Ok(parsed.models.into_iter().map(|m| m.name).collect())
}

fn system_prompt_for(cfg: &GoftarConfig) -> String {
    let base = "You are Goftar Layer-4 Persian dictation post-processor. Output ONLY the final polished text with zero explanations, no markdown, and no extra commentary.";
    let rule = match cfg.layer4_mode.as_str() {
        "formal" => "Convert the colloquial Persian dictation into clean, polite, formal Persian (کتابی و رسمی) while keeping exact meaning, ZWNJ half-spaces, and accurate English tech terms.",
        "pure_persian" => "Rewrite the Persian text using Pure Persian (پارسی سره) equivalents where natural (e.g., سلام -> درود، وقت/تایم -> زمان، شروع -> آغاز، استفاده -> کاربرد) while keeping technical accuracy.",
        "developer" => "Clean up the Persian dictation for a software engineer: fix context-broken English tech terms (e.g. '۹۰ دات جی اس' -> 'Node.js', 'زابطه' -> 'ضابطه'), keep Persian colloquial/natural, and preserve ZWNJ.",
        "custom" if !cfg.layer4_custom_prompt.trim().is_empty() => cfg.layer4_custom_prompt.trim(),
        _ => "Fix speech-to-text errors using sentence context (e.g. homophones or mangled English tech names like '۹۰ دات جی اس' -> 'Node.js'), remove hesitation fillers (امم، آآ) and cancelled self-corrections ('اصلاً فراموشش کن'), fix ZWNJ half-spaces and punctuation, and preserve the speaker's natural Persian tone.",
    };
    format!("{base}\nInstruction: {rule}")
}

fn send_chat_request(cfg: &GoftarConfig, sys_prompt: &str, user_text: &str, max_tokens: u32) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("خطا در ساخت کلاینت لایه ۴: {e}"))?;

    if cfg.layer4_provider == "gemini" {
        let key = cfg.layer4_api_key.trim();
        if key.is_empty() {
            return Err("کلید API برای Gemini وارد نشده است".to_string());
        }
        let model = if cfg.layer4_model.trim().is_empty() {
            "gemini-2.5-flash"
        } else {
            cfg.layer4_model.trim()
        };
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}"
        );
        let body = json!({
            "systemInstruction": { "parts": [{ "text": sys_prompt }] },
            "contents": [{ "role": "user", "parts": [{ "text": user_text }] }],
            "generationConfig": { "temperature": 0.2, "maxOutputTokens": max_tokens }
        });
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .map_err(|e| format!("خطا در اتصال به Gemini: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().unwrap_or_default();
            return Err(format!("خطای Gemini (HTTP {status}): {}", err_body.chars().take(180).collect::<String>()));
        }
        let val: Value = resp.json().map_err(|e| e.to_string())?;
        let out = val["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .map(|s| s.trim().to_string())
            .ok_or_else(|| "پاسخ متنی معتبری از Gemini دریافت نشد".to_string())?;
        return Ok(out);
    }

    let endpoint = if cfg.layer4_provider == "builtin_llama" {
        "http://127.0.0.1:18432/v1/chat/completions"
    } else if cfg.layer4_endpoint.trim().is_empty() {
        "http://127.0.0.1:11434/v1/chat/completions"
    } else {
        cfg.layer4_endpoint.trim()
    };
    let model = if cfg.layer4_model.trim().is_empty() {
        "qwen2.5:1.5b"
    } else {
        cfg.layer4_model.trim()
    };

    let body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": sys_prompt },
            { "role": "user", "content": user_text }
        ],
        "temperature": 0.2,
        "max_tokens": max_tokens
    });

    let mut req = client.post(endpoint).json(&body);
    let key = cfg.layer4_api_key.trim();
    if !key.is_empty() {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .map_err(|e| format!("خطا در اتصال به سرویس هوش مصنوعی ({endpoint}): {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let err_body = resp.text().unwrap_or_default();
        return Err(format!("خطای سرویس (HTTP {status}): {}", err_body.chars().take(180).collect::<String>()));
    }

    let val: Value = resp.json().map_err(|e| e.to_string())?;
    let out = val["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.trim().to_string())
        .ok_or_else(|| "پاسخ متنی معتبری از مدل دریافت نشد".to_string())?;
    Ok(out)
}

pub fn rewrite_with_layer4(cfg: &GoftarConfig, text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(text.to_string());
    }
    let sys_prompt = system_prompt_for(cfg);
    send_chat_request(cfg, &sys_prompt, text, 1024)
}

pub fn test_connection(cfg: &GoftarConfig) -> ConnectionTestResult {
    let t0 = std::time::Instant::now();
    match send_chat_request(cfg, "Reply with OK only.", "Ping", 10) {
        Ok(reply) => ConnectionTestResult {
            ok: true,
            latency_ms: t0.elapsed().as_millis(),
            message: format!("اتصال برقرار شد ✓ ({} ms) · پاسخ: {}", t0.elapsed().as_millis(), reply),
        },
        Err(err) => ConnectionTestResult {
            ok: false,
            latency_ms: t0.elapsed().as_millis(),
            message: err,
        },
    }
}