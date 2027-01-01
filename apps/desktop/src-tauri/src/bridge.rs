use crate::{media, show_main_window, tts, AppState};
use goftar_core::persian::{process_persian_with_options, pure_persian::analyze_pure_persian};
use serde::Deserialize;
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use tauri::{Emitter, Manager};

pub const BRIDGE_ADDR: &str = "127.0.0.1:18433";

#[derive(Deserialize)]
struct TextReq {
    text: String,
}

#[derive(Deserialize)]
struct UrlReq {
    url: String,
    cookies_txt: Option<String>,
}

fn send_http(stream: &mut TcpStream, status: &str, body: &str) {
    let bytes = body.as_bytes();
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.write_all(bytes);
    let _ = stream.flush();
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 1024];
    let mut header_end = None;

    while header_end.is_none() && buf.len() < 65536 {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = Some(pos + 4);
        }
    }

    let h_end = header_end?;
    let header_str = String::from_utf8_lossy(&buf[..h_end]);
    let mut lines = header_str.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut content_len: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }

    let mut body_bytes = buf[h_end..].to_vec();
    while body_bytes.len() < content_len && body_bytes.len() < 2 * 1024 * 1024 {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            break;
        }
        body_bytes.extend_from_slice(&tmp[..n]);
    }
    body_bytes.truncate(content_len);
    let body = String::from_utf8_lossy(&body_bytes).to_string();
    Some((method, path, body))
}

fn handle_client(app: &tauri::AppHandle, mut stream: TcpStream) {
    let Some((method, path, body)) = read_http_request(&mut stream) else {
        return;
    };

    if method == "OPTIONS" {
        send_http(&mut stream, "204 No Content", "");
        return;
    }

    if method == "GET" && path == "/health" {
        send_http(
            &mut stream,
            "200 OK",
            &json!({ "ok": true, "app": "goftar", "version": "0.5.1" }).to_string(),
        );
        return;
    }

    if method == "POST" && path == "/api/persian/analyze" {
        match serde_json::from_str::<TextReq>(&body) {
            Ok(req) => {
                let spans = analyze_pure_persian(&req.text);
                send_http(&mut stream, "200 OK", &json!({ "spans": spans }).to_string());
            }
            Err(e) => send_http(&mut stream, "400 Bad Request", &json!({ "error": e.to_string() }).to_string()),
        }
        return;
    }

    if method == "POST" && path == "/api/persian/process" {
        match serde_json::from_str::<TextReq>(&body) {
            Ok(req) => {
                let st = app.state::<AppState>();
                let opts = st
                    .config
                    .lock()
                    .map(|c| c.persian_options())
                    .unwrap_or_default();
                let out = process_persian_with_options(&req.text, &opts);
                send_http(&mut stream, "200 OK", &json!({ "processed": out }).to_string());
            }
            Err(e) => send_http(&mut stream, "400 Bad Request", &json!({ "error": e.to_string() }).to_string()),
        }
        return;
    }

    if method == "POST" && path == "/api/tts/speak" {
        match serde_json::from_str::<TextReq>(&body) {
            Ok(req) => {
                let st = app.state::<AppState>();
                let cfg = st.config.lock().map(|c| c.clone()).unwrap_or_default();
                let tts_st = Arc::clone(&st.tts_state);
                match tts::synthesize_and_play(app, &tts_st, &cfg, &req.text) {
                    Ok(()) => send_http(&mut stream, "200 OK", &json!({ "ok": true }).to_string()),
                    Err(e) => send_http(&mut stream, "500 Internal Server Error", &json!({ "error": e }).to_string()),
                }
            }
            Err(e) => send_http(&mut stream, "400 Bad Request", &json!({ "error": e.to_string() }).to_string()),
        }
        return;
    }

    if method == "POST" && path == "/api/media/transcribe-url" {
        match serde_json::from_str::<UrlReq>(&body) {
            Ok(req) => {
                if let Some(ref c_txt) = req.cookies_txt {
                    if !c_txt.trim().is_empty() {
                        let m_dir = media::media_tools_dir(app);
                        let _ = std::fs::create_dir_all(&m_dir);
                        let _ = std::fs::write(m_dir.join("yt_cookies.txt"), c_txt);
                    }
                }
                show_main_window(app);
                let _ = app.emit("extension-transcribe-url", req.url);
                send_http(&mut stream, "200 OK", &json!({ "ok": true }).to_string());
            }
            Err(e) => send_http(&mut stream, "400 Bad Request", &json!({ "error": e.to_string() }).to_string()),
        }
        return;
    }

    send_http(&mut stream, "404 Not Found", &json!({ "error": "Not found" }).to_string());
}

pub fn start_local_bridge(app: tauri::AppHandle) {
    std::thread::Builder::new()
        .name("goftar-chrome-bridge".into())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(BRIDGE_ADDR) else {
                eprintln!("Could not bind Goftar Chrome Bridge on {BRIDGE_ADDR}");
                return;
            };
            for stream in listener.incoming().flatten() {
                let app_c = app.clone();
                std::thread::spawn(move || handle_client(&app_c, stream));
            }
        })
        .ok();
}