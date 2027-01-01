[فارسی](./README.fa.md) | **English**

<div align="center">
  <img src="./assets/logo.png" alt="Goftar Logo" width="128" />
  <h1>Goftar (گفتار)</h1>
  <p><strong>Privacy-First, 100% Local Two-Way Persian Voice Suite for Windows — Open-Source & MIT Licensed</strong></p>
</div>

---

## Overview

**Goftar (گفتار)** is a native desktop voice dictation, transcription, meeting capture, and text-to-speech suite built in **Rust** and **Tauri v2**, engineered specifically for the **Persian language**. Combining local GPU-accelerated speech models, a multi-layer deterministic Persian NLP pipeline, an optional built-in LLM rewriter, and a Chrome Companion Extension, Goftar delivers a private, responsive, Iranian-inspired desktop experience.

---

## Privacy, Security & Local Data Architecture

1. **Zero Disk Audio Recording:** Microphone and loopback audio is captured strictly in volatile RAM (`Vec<f32>`), processed in memory, and freed immediately after transcription. Goftar never writes `.wav` dictation files to your drive (unless you explicitly export audio in the Voice tab).
2. **100% Offline Core & Local AI:** Speech-to-Text (`whisper.cpp` GGML via Vulkan/CPU and NVIDIA FastConformer INT8 ONNX), Layer 3 Persian spell-checking (35k-word MIT lexicon), Piper Persian TTS (including **Mana** female voice), and the **Built-in Local `llama.cpp` Engine** (`Qwen2.5-1.5B`) run entirely on your machine.
3. **Your API Keys Stay Strictly on Your Device:** Optional external providers (**Google Gemini**, **xAI Grok**, or custom OpenAI-compatible APIs) store keys solely in your local Windows directory (`%APPDATA%\org.goftar.app\config.json`). Goftar has zero servers, zero telemetry, and zero access to your data.
4. **Local Bridge Security:** The Chrome Companion Extension communicates exclusively over loopback `127.0.0.1:18433` on your machine.
5. **Auditable MIT Source Code:** Open-source under the **MIT License** ([LICENSE](./LICENSE)).

---

## Key Features (`v0.6.1-beta`)

* **Calm Hero Dictation & Circular Dot-Matrix HUD:** Borderless slate-and-turquoise Liquid Glass interface (`#12161A` / `#1B2228` Dark & `#D1D9E0` / `#3D7A80` Light) with custom Persian architectural iconography, live morphing aurora glow, 4 quick-toggle chips, recent-history drawer, and a tiny 46px circular audio-reactive HUD.
* **System-Wide Dictation & Media Control:** Native Win32 `WH_KEYBOARD_LL` Hold-to-Talk (`Alt`) or custom shortcuts, layout-independent `SendInput` auto-paste with clipboard preservation, synthesized start/stop cue sounds, and automatic system audio **Mute / Smart Pause / Ducking** while dictating.
* **Two-Way Voice (TTS):** Dedicated **Voice** workspace with offline **Piper Persian** (`Mana`, `Amir`, `Ganji`, `Gyro`) and **Google Gemini TTS**, speed cycling (`0.85x`–`1.3x`), `.WAV` export, and read-aloud buttons across History & Media.
* **Media, Video & YouTube (`Media`):** Two-column workspace with native Windows **Drag & Drop** for `MP3/WAV/MP4/MKV` files plus URL extraction (`FFmpeg` LGPL + `yt-dlp` + `Deno`), exporting clean `.TXT` or timestamped **`.SRT` Persian subtitles**.
* **Meetings (`Meetings`):** Live timestamped meeting capture via Microphone, Windows System Audio (WASAPI Loopback for Meet/Discord), or both simultaneously with automatic `You / Remote` labels, inline title renaming, AI summaries, `.MD` export, and smart active-call detection.
* **Chrome Companion Extension (`apps/chrome-extension`):** One-click **YouTube** inline button (`گفتار · متن و SRT`), right-click context menus to read any webpage text aloud, and quick Persian/Pure-Persian fixer popup.
* **Hybrid GPU Safety:** Automatically isolates buggy hybrid `amdvlk64.dll` drivers when an NVIDIA discrete GPU is detected (`VK_LOADER_DRIVERS_DISABLE`), defaulting to the highest-VRAM Vulkan GPU.

---

## Supported Models

| Model | Role & Engine | Size | Accuracy / Highlights | License |
| :--- | :---: | :---: | :--- | :---: |
| **NVIDIA FastConformer Persian** | STT · ONNX (`ort`) | ~132 MB | Ultra-fast CPU (<0.1s) · Common Voice 2.65% | CC BY 4.0 |
| **Taraneh-WBase (`Q8_0`)** | STT · Whisper GGML | ~77 MB | Ultra-lightweight · FLEURS 7.88% WER | MIT |
| **Givia Whisper V3-Turbo (`Q5_0`)** | STT · Whisper GGML | ~560 MB | 4x faster conversational Persian | CC BY 4.0 |
| **Taraneh-WMedium (`Q5_0`)** | STT · Whisper GGML | ~530 MB | Balanced accuracy & speed · FLEURS 5.21% | MIT |
| **Taraneh-WLarge (`Q5_0`)** | STT · Whisper GGML | ~1.08 GB | Highest accuracy · FLEURS 3.86% WER | MIT |
| **Piper Persian (`Mana/Amir/Ganji/Gyro`)** | TTS · ONNX | ~60 MB | 100% offline Persian text-to-speech | MIT |
| **Qwen2.5-1.5B-Instruct (`Q4_K_M`)** | Layer 4 · `llama.cpp` | ~1.12 GB | Offline AI cleanup, formal & meeting summaries | Apache-2.0 |

---

## Build from Source (Windows x64)

~~~powershell
cargo test -p goftar-core
cd apps/desktop
cargo tauri dev --features vulkan
cargo tauri build --features vulkan
~~~

---

## License & Attribution

* **Goftar** is licensed under the **MIT License** — built by [Astronaut2364](https://github.com/benastronaut2009) with Gemini.
* **Taraneh** models by [areffarhadi](https://huggingface.co/areffarhadi) (MIT); **Whisper V3-Turbo Persian** by [givia](https://huggingface.co/givia/whisper-large-v3-turbo-persian) (CC BY 4.0); **FastConformer Persian** by NVIDIA NeMo (CC BY 4.0); **Mana Persian Piper** by [MahtaFetrat](https://huggingface.co/MahtaFetrat/Mana-Persian-Piper) (MIT); **Piper Voices** by [rhasspy](https://huggingface.co/rhasspy/piper-voices) (MIT); Persian lexicon from [hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords) (MIT).