[فارسی](./README.fa.md) | **English**

<div align="center">
  <img src="./assets/logo.png" alt="Goftar Logo" width="120" />
  <h1>Goftar (گفتار)</h1>
  <p><strong>Privacy-First, 100% Local Persian Voice Dictation for Windows — Open-Source & MIT Licensed</strong></p>
</div>

---

## Overview

**Goftar (گفتار)** is a native desktop voice dictation application built in **Rust** and **Tauri v2**, designed from the ground up for the **Persian language**. Inspired by local dictation tools like [Hex](https://github.com/anomalyco/hex) and [Handy](https://github.com/cjpais/Handy), Goftar bridges the gap left by multilingual speech tools—combining hardware-accelerated local inference with a dedicated multi-layer Persian NLP pipeline, an audio-reactive dot-matrix HUD, and a Liquid Glass interface with Iranian architectural iconography.

---

## Privacy, Security & Local Data Architecture

Privacy is a foundational design principle in Goftar, not an afterthought:

1. **Zero Cloud Telemetry & Zero Audio Recording on Disk:**
   * All microphone audio is captured exclusively into volatile RAM (`Vec<f32>`), resampled and transcribed in memory, and immediately freed when transcription completes.
   * **Goftar never creates or stores `.wav` or `.mp3` audio files on your drive.**
2. **100% Offline Speech & Local AI Execution:**
   * Speech recognition (Whisper GGML via Vulkan/CPU and NVIDIA FastConformer ONNX) runs entirely on your local hardware.
   * Layer 3 Persian spell-checking and orthography run deterministically offline in sub-millisecond Rust.
   * Layer 4 AI rewriting includes a **Built-in Local `llama.cpp` Engine** (`llama-server` + `Qwen2.5-1.5B-Instruct` GGUF) and **Local Ollama** support—so even AI context cleanup can stay 100% offline.
3. **Your API Keys Stay Strictly on Your Machine:**
   * If you optionally enable an external Layer 4 AI provider (**Google Gemini**, **xAI Grok**, or a custom OpenAI-compatible endpoint), your API keys and settings are stored **solely in your local Windows user directory** (`%APPDATA%\org.goftar.app\config.json`).
   * **Goftar developers have zero servers, zero analytics, and zero access to your API keys, transcripts, or history.** Network requests are made strictly and directly over HTTPS from your device to the official endpoint you configure (and only when you enable it or check for GitHub updates).
4. **Local-Only History & Clipboard Safety:**
   * Your dictation history (`history.json`) never leaves `%APPDATA%\org.goftar.app\` and can be cleared in one click.
   * System-wide Auto-Paste backs up your previous clipboard content, injects the dictated text via layout-independent Win32 `SendInput`, and restores your clipboard automatically.
5. **Fully Auditable MIT Source Code:**
   * Every line of `goftar-core` and `goftar-desktop` is open-source under the **MIT License**.

---

## 4-Layer System Architecture

~~~text
+-----------------------------------------------------------------------------+
|  1. Windows Audio Capture (WASAPI via cpal, 48 kHz -> 16 kHz anti-aliased)  |
|     + Live RMS Audio Meter -> Circular Dot-Matrix HUD (60fps Canvas)        |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  2. Incremental Pause-Chunked Streaming (goftar-core::streaming)            |
|     - Splits long speech on natural silences (6-12s windows) while speaking |
|     - Dual Engine: whisper.cpp (Vulkan/CPU) OR NVIDIA FastConformer (ONNX)  |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  3. Deterministic Persian NLP Pipeline (Layers 2 & 3 in goftar-core)        |
|     - Mid-sentence self-correction ("اصلاً فراموشش کن" / "ولش کن")        |
|     - Spoken punctuation commands & waveform-pause auto-punctuation         |
|     - Bilingual tech-term mapper with Persian suffixes (داکرش -> Docker‌ش)  |
|     - Hierarchical spoken numbers, decimals & math (۰.۳.۲, ۲ + ۳ = ۵)       |
|     - ZWNJ (نیم‌فاصله) normalizer + 35k-word MIT phonetic spell-checker     |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  4. Optional Layer 4 AI Rewriter (Local llama.cpp / Ollama / Gemini / Grok) |
|     - Modes: Smart Cleanup, Formal Persian, Pure Persian, Developer, Custom |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  5. System-Wide Win32 SendInput Auto-Paste + Persistent History Inspector   |
+-----------------------------------------------------------------------------+
~~~

---

## Speech & LLM Models Supported

| Model | Engine | Size | Accuracy / Speed | License |
| :--- | :---: | :---: | :--- | :---: |
| **NVIDIA FastConformer Persian** | ONNX (`ort`) | ~132 MB | Ultra-fast CPU (<0.1s) · Common Voice 2.65% | CC BY 4.0 |
| **Taraneh-WBase (`Q8_0`)** | Whisper GGML | ~77 MB | Ultra-lightweight · FLEURS 7.88% WER | MIT |
| **Givia Whisper V3-Turbo (`Q5_0`)** | Whisper GGML | ~560 MB | 4x faster conversational Persian | CC BY 4.0 |
| **Taraneh-WMedium (`Q5_0`)** | Whisper GGML | ~530 MB | Balanced accuracy & speed · FLEURS 5.21% | MIT |
| **Taraneh-WLarge (`Q5_0`)** | Whisper GGML | ~1.08 GB | Highest accuracy · FLEURS 3.86% WER | MIT |
| **Qwen2.5-1.5B-Instruct (`Q4_K_M`)** | Built-in `llama.cpp` | ~1.12 GB | Optional Layer 4 offline AI context rewriter | Apache-2.0 |

### Model Quantization Pipeline
Hugging Face PyTorch checkpoints (`300 MB` – `6.2 GB`) are converted to memory-mapped GGML (`80` mel bins for `WBase`/`WMedium`; `128` mel bins for `WLarge`/`V3-Turbo`) and quantized via `whisper-quantize` (`Q8_0` / `Q5_0`), or exported via NVIDIA NeMo CTC + dynamic `QUInt8` ONNX quantization—cutting VRAM and storage requirements by **3x–5x** without Python runtime overhead.

---

## Key Features

* **Single-Key Hold-to-Talk & Custom Shortcut Builder:** Hold `AltRight` / `AltLeft` (like Hex) or bind any combination (`Ctrl+/`, `Shift+Alt+Space`, `F9`) via native Win32 `WH_KEYBOARD_LL` hook with `Esc` to cancel.
* **Circular Dot-Matrix HUD:** Tiny 46px pure-black circular HUD with a real-time horizontal audio waveform, subtle turquoise processing implosion, and warm amber cancel burst.
* **Liquid Glass UI (Dark & Light Modes):** Minimalist sidebar with custom Iranian architectural icons (Yazd Windcatcher, Persian Reed Pen, Archway, Shamseh Star, Esfahan Girih Tile), subtle Achaemenid frieze, full **Persian (RTL) / English (LTR)** support, and native titlebar color matching.
* **Two-Way Persian Voice (Text-to-Speech):** Built-in **Voice (TTS)** tab & History read-aloud buttons powered by offline **Piper Persian (a_IR-amir/ganji/gyro MIT)** and **Google Gemini TTS** with speed control and .wav export.
* **Vulkan Hardware Detection & Auto-Updater:** Enumerates true Vulkan devices directly via `ash` (auto-selecting discrete NVIDIA/AMD GPUs over iGPUs with CPU fallback) and checks GitHub Releases for updates when enabled.

---

## Build from Source (Windows x64)

### Prerequisites
* Rust (`x86_64-pc-windows-msvc`) + `cargo install tauri-cli --version "^2.0.0" --locked`
* Visual Studio C++ Build Tools, CMake, and LLVM (`clang`)
* Optional for GPU acceleration: [Vulkan SDK](https://vulkan.lunarg.com/) (`KhronosGroup.VulkanSDK`)

~~~powershell
# Run core Persian NLP unit tests
cargo test -p goftar-core

# Run in development mode (with Vulkan GPU acceleration)
cd apps/desktop
cargo tauri dev --features vulkan

# Build Windows Release installers (.exe NSIS & .msi)
cargo tauri build --features vulkan
~~~

---

## License & Attribution

* **Goftar** source code is licensed under the **MIT License** ([LICENSE](./LICENSE)) — built by [Astronaut2364](https://github.com/benastronaut2009) with Gemini.
* **Taraneh** Persian models by Aref Farhadipour ([areffarhadi](https://huggingface.co/areffarhadi), MIT).
* **Whisper Large-v3-Turbo Persian** by [givia](https://huggingface.co/givia/whisper-large-v3-turbo-persian) (CC BY 4.0) & **FastConformer Persian** by [NVIDIA NeMo](https://huggingface.co/nvidia/stt_fa_fastconformer_hybrid_large) (CC BY 4.0).
* Persian frequency lexicon from [hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords) (MIT).
* Powered by [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [ort](https://github.com/pykeio/ort), [llama.cpp](https://github.com/ggml-org/llama.cpp), [cpal](https://github.com/RustAudio/cpal), and [Tauri](https://tauri.app/).