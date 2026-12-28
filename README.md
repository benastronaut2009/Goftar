[فارسی](./README.fa.md) | **English**

<div align="center">
  <img src="./assets/logo.png" alt="Goftar Logo" width="128" />
  <h1>Goftar (گفتار)</h1>
  <p><strong>Privacy-First, 100% Local Two-Way Persian Voice Suite for Windows — Open-Source & MIT Licensed</strong></p>
</div>

---

## Overview

**Goftar (گفتار)** is a native desktop voice dictation, transcription, and text-to-speech suite built in **Rust** and **Tauri v2**, engineered specifically for the **Persian language**. Inspired by local tools like [Hex](https://github.com/anomalyco/hex) and [Handy](https://github.com/cjpais/Handy), Goftar solves the acoustic, orthographic, and bilingual code-switching gaps of generic speech tools—offering real-time system-wide dictation, live meeting capture with WASAPI loopback, audio/video/YouTube `.SRT` subtitle generation, offline & studio Persian Text-to-Speech, and a customizable Liquid Glass UI with Iranian architectural motifs.

---

## Privacy, Security & Local Data Architecture

Privacy is a core architectural guarantee in Goftar:

1. **Zero Disk Audio Recording:**
   * All microphone and loopback audio is captured strictly in volatile RAM (`Vec<f32>`), processed in memory, and freed immediately after transcription.
   * **Goftar never writes `.wav` or `.mp3` dictation recordings to your drive** (unless you explicitly click *Save WAV* in the Voice TTS tab).
2. **100% Offline Core & Local AI:**
   * Speech-to-Text (`whisper.cpp` GGML via Vulkan/CPU and NVIDIA FastConformer INT8 ONNX), Layer 3 Persian spell-checking (35k-word MIT lexicon), Piper Persian TTS, and the **Built-in Local `llama.cpp` LLM Engine** (`Qwen2.5-1.5B`) run entirely on your machine with zero internet required.
3. **Your API Keys Stay Strictly on Your Device:**
   * If you optionally configure external Layer 4 AI or TTS providers (**Google Gemini**, **xAI Grok**, or custom OpenAI-compatible APIs), your keys and settings are stored **solely in your local Windows user storage** (`%APPDATA%\org.goftar.app\config.json`).
   * **Goftar maintainers have zero servers, zero telemetry, and zero access to your API keys, transcripts, meetings, or history.** Outbound HTTPS requests occur strictly from your PC directly to the official provider endpoint you choose (or GitHub Releases when checking for updates).
4. **Local History & Safe Auto-Paste:**
   * History (`history.json`) and meetings (`meetings.json`) remain strictly local under `%APPDATA%\org.goftar.app\` with configurable auto-retention (`Off`, `24h`, `7d`, `30d`, `Forever`).
   * Auto-Paste preserves your existing clipboard content, injects text via keyboard-layout-independent Win32 `SendInput`, and restores your previous clipboard automatically.
5. **Auditable MIT Source Code:**
   * Every line of `goftar-core` and `goftar-desktop` is open-source under the **MIT License**.

---

## System Architecture

~~~text
+-----------------------------------------------------------------------------+
|  1. Audio Input & Control                                                   |
|     - WASAPI Mic (48kHz -> 16kHz anti-aliased) + System Loopback (Meetings) |
|     - Media Mute / Smart Pause / Ducking + Synthesized Start/Stop Cues      |
|     - Live RMS Meter -> Circular Dot-Matrix HUD (60fps Canvas)              |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  2. Speech Engines (goftar-core)                                            |
|     - Pause-chunked streaming (whisper.cpp Vulkan/CPU)                      |
|     - NVIDIA FastConformer INT8 CTC (ONNX Runtime / rustfft NeMo Mel)       |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  3. Deterministic Persian NLP (Layers 2 & 3)                                |
|     - Mid-sentence self-correction, spoken & pause-based punctuation        |
|     - Bilingual tech-terms with suffixes (داکرش -> Docker‌ش)               |
|     - Hierarchical numbers, decimals & math (۰.۵.۰, ۲ + ۳ = ۵)              |
|     - ZWNJ normalizer + 35k-word MIT phonetic homophone spell-checker       |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  4. Optional Layer 4 AI Rewriter & 5. Two-Way Voice / Media / Meetings      |
|     - Built-in llama.cpp (Qwen2.5-1.5B) / Ollama / Gemini / Grok            |
|     - Voice (Offline Piper + Gemini TTS), Media/YouTube (.SRT), Meetings    |
+-----------------------------------------------------------------------------+
~~~

---

## Supported Models

| Model | Role & Engine | Size | Accuracy / Highlights | License |
| :--- | :---: | :---: | :--- | :---: |
| **NVIDIA FastConformer Persian** | STT · ONNX (`ort`) | ~132 MB | Ultra-fast CPU (<0.1s) · Common Voice 2.65% | CC BY 4.0 |
| **Taraneh-WBase (`Q8_0`)** | STT · Whisper GGML | ~77 MB | Ultra-lightweight · FLEURS 7.88% WER | MIT |
| **Givia Whisper V3-Turbo (`Q5_0`)** | STT · Whisper GGML | ~560 MB | 4x faster conversational Persian | CC BY 4.0 |
| **Taraneh-WMedium (`Q5_0`)** | STT · Whisper GGML | ~530 MB | Balanced accuracy & speed · FLEURS 5.21% | MIT |
| **Taraneh-WLarge (`Q5_0`)** | STT · Whisper GGML | ~1.08 GB | Highest accuracy · FLEURS 3.86% WER | MIT |
| **Piper Persian (`Amir/Ganji/Gyro`)** | TTS · ONNX | ~60 MB | 100% offline Persian text-to-speech | MIT |
| **Qwen2.5-1.5B-Instruct (`Q4_K_M`)** | Layer 4 · `llama.cpp` | ~1.12 GB | Offline AI cleanup, formal & meeting summaries | Apache-2.0 |

### Model Quantization Pipeline
Hugging Face PyTorch checkpoints (`300 MB` – `6.2 GB`) are converted to memory-mapped GGML (`80` mel bins for `WBase`/`WMedium`; `128` mel bins for `WLarge`/`V3-Turbo`) and quantized via `whisper-quantize` (`Q8_0` / `Q5_0`), or exported via NVIDIA NeMo CTC + dynamic `QUInt8` ONNX quantization—reducing VRAM and disk usage by **3x–5x** with zero Python runtime overhead.

---

## Key Features

* **System-Wide Dictation & Media Control:** Single-key Hold-to-Talk (`Alt`) or custom shortcuts via native `WH_KEYBOARD_LL` hook, circular dot-matrix HUD, start/stop cue sounds, and automatic system audio Mute/Pause/Duck while speaking.
* **Two-Way Voice (TTS):** Offline **Piper Persian** and **Google Gemini TTS** with speed control, `.wav` export, and read-aloud buttons in History & Output.
* **Audio, Video & YouTube Transcription (`Media & Subtitles`):** Extract and transcribe local `MP3/WAV/MP4/MKV` files or YouTube links via `FFmpeg` + `yt-dlp`, exporting clean `.TXT` or timestamped **`.SRT` Persian subtitles**.
* **Meetings (`جلسات`):** Live timestamped meeting capture from Microphone, Windows System Audio (WASAPI Loopback for Meet/Discord), or both simultaneously with automatic `You / Remote` labels, `.MD` export, AI summaries, and smart call detection.
* **Liquid Glass UI (Dark & Light):** Collapsible sidebar, global settings search with turquoise rim highlight, horizontal scrollable model cards, Iranian architectural icons, and full **Persian / English** localization.

---

## Build from Source (Windows x64)

~~~powershell
# Run core Persian NLP unit tests
cargo test -p goftar-core

# Run desktop app in development mode (with Vulkan GPU acceleration)
cd apps/desktop
cargo tauri dev --features vulkan

# Build release installers (.exe NSIS & .msi)
cargo tauri build --features vulkan
~~~

---

## License & Attribution

* **Goftar** source code is licensed under the **MIT License** ([LICENSE](./LICENSE)) — built by [Astronaut2364](https://github.com/benastronaut2009) with Gemini.
* **Taraneh** Persian models by Aref Farhadipour ([areffarhadi](https://huggingface.co/areffarhadi), MIT).
* **Whisper Large-v3-Turbo Persian** by [givia](https://huggingface.co/givia/whisper-large-v3-turbo-persian) (CC BY 4.0) & **FastConformer Persian** by [NVIDIA NeMo](https://huggingface.co/nvidia/stt_fa_fastconformer_hybrid_large) (CC BY 4.0).
* Persian frequency lexicon from [hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords) (MIT) & offline TTS voices from [rhasspy/piper-voices](https://huggingface.co/rhasspy/piper-voices) (MIT).
* Powered by [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [ort](https://github.com/pykeio/ort), [llama.cpp](https://github.com/ggml-org/llama.cpp), [cpal](https://github.com/RustAudio/cpal), and [Tauri](https://tauri.app/).