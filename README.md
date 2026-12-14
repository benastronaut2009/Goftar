[فارسی](./README.fa.md) | **English**

# Goftar (گفتار)

**100% Local, Offline Persian Voice Dictation for Windows — Open-Source & MIT Licensed**

Goftar is a lightweight, privacy-first desktop voice dictation application written in **Rust** and **Tauri v2**. Inspired by local dictation tools like [Hex](https://github.com/anomalyco/hex) and [Handy](https://github.com/cjpais/Handy), Goftar is engineered specifically for the **Persian language**, solving the unique acoustic, orthographic, and bilingual code-switching challenges that generic multilingual speech-to-text tools handle poorly.

---

## Why Goftar Exists

Fast English dictation tools rely on native streaming RNN-T models (such as NVIDIA Parakeet or Nemotron), which currently do not support Persian (`fa`). Meanwhile, out-of-the-box multilingual Whisper models exhibit high error rates on conversational Persian (~30% WER on FLEURS) and fail on three critical Persian typing conventions:
1. **ZWNJ (`نیم‌فاصله` / Half-space) omission:** Writing `می خواهم` or `کتاب ها` instead of `می‌خواهم` and `کتاب‌ها`.
2. **Persian-English Code-Switching:** Technical speakers mix English terms with Persian grammatical suffixes (e.g., speaking *"داکرش رو ریستارت کن"* instead of typing `Docker‌ش رو restart کن`).
3. **Spoken Numbers vs. Digits:** Correctly distinguishing standalone indefinite articles (`این یک متن است`) from spoken digit sequences (`یک دو سه` → `۱ ۲ ۳`), hierarchical compound numbers (`دو هزار و پانصد` → `۲۵۰۰`), and separated tens (`ده بیست سی` → `۱۰ ۲۰ ۳۰`).

Goftar addresses these end-to-end in a native ~7.2 MB Windows installer with zero Python, PyTorch, or cloud dependencies.

---

## System Architecture

~~~text
+-----------------------------------------------------------------------------+
|  Windows Audio (WASAPI via cpal, 48 kHz)                                    |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  Streaming Coordinator (goftar-core::streaming)                             |
|   - DC offset removal & gentle peak normalization                           |
|   - Boxcar anti-aliased downsampling (48 kHz -> 16 kHz mono PCM)            |
|   - Pause-gated background chunking (6-12s windows on natural silences)     |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  Inference Engine (whisper.cpp via whisper-rs)                              |
|   - Preloaded quantized GGML Taraneh models (Q8_0 / Q5_0)                   |
|   - Vulkan GPU acceleration (NVIDIA / AMD / Intel) + automatic CPU fallback |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  Deterministic Persian NLP Pipeline (goftar-core::persian)                  |
|   1. Arabic-to-Persian character normalization (ي/ك -> ی/ک)                 |
|   2. Hierarchical spoken number parser & ASCII-to-Persian digit converter   |
|   3. User custom dictionary + bilingual tech-term mapper with suffix rules  |
|   4. Deterministic ZWNJ (half-space) insertion                              |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  Windows Input Injection (goftar-desktop::paste)                            |
|   - Clipboard preserve -> layout-independent Win32 SendInput (Ctrl+V)       |
|   - Automatic clipboard restoration + non-focus-stealing Overlay HUD        |
+-----------------------------------------------------------------------------+
~~~

### Key Engineering Decisions

* **Incremental Background Pause-Chunking:** Because Whisper is an encoder-decoder Transformer (not a native streaming RNN-T model), transcribing a 30-second utterance after stopping normally incurs several seconds of latency. Goftar monitors RMS energy while you speak and dispatches completed 6–12 second segments at natural pauses to the GPU in the background, reducing perceived post-speech latency on `Taraneh-WMedium` to **~0.7–2 seconds**.
* **Decoupled Core (`goftar-core`):** All audio capture, streaming, Whisper inference, and Persian NLP rules live in a standalone Rust crate (`crates/goftar-core`) separate from the Tauri desktop shell, enabling future mobile ports (Android `InputMethodService` and iOS app/keyboard extension) without rewriting core logic.
* **Keyboard-Layout-Independent Auto-Paste:** On Windows with a Persian keyboard layout active, simulating key character `'v'` fails (`'v'` maps to `'ر'`). Goftar explicitly clears lingering shortcut modifiers (`Shift`/`Alt`/`Ctrl`) and injects raw Win32 virtual key codes (`VK_CONTROL` + `VK_V`) via `SendInput`.

---

## Model Quantization: Why & How Taraneh Models Are Converted to GGML

Goftar uses the MIT-licensed **Taraneh** Persian Whisper models created by Aref Farhadipour ([areffarhadi/persian-asr](https://huggingface.co/areffarhadi)), fine-tuned on ~1,560 hours of Persian speech.

### Why We Quantize to GGML (`Q8_0` and `Q5_0`)
* **Eliminating Runtime Bloat:** Original Hugging Face PyTorch/Safetensors checkpoints range from ~290 MB (`WBase`) to ~6.2 GB (`WLarge`) in FP32 and require Python, PyTorch, and CUDA (~5–10 GB). Converting weights to `whisper.cpp` GGML format creates a single memory-mapped binary executed directly in C++/Rust.
* **Fitting Consumer GPUs & Storage:** Block quantization compresses 32-bit/16-bit floating-point weights into **8-bit (`Q8_0`)** or **5-bit (`Q5_0`)** integers with scale factors per block. This reduces model size and VRAM bandwidth by **3x–5x** with negligible impact on Word Error Rate (WER), allowing `Taraneh-WMedium` to run in **~530 MB** and `Taraneh-WLarge` in **~1.08 GB** on mainstream laptops via Vulkan.

### Reproducible Quantization Pipeline
1. **Export Hugging Face Safetensors to GGML:** Using `whisper.cpp/models/convert-h5-to-ggml.py` alongside `openai/whisper` assets (`multilingual.tiktoken` and `mel_filters.npz`, preserving **80 mel bins** for `WBase`/`WMedium` and **128 mel bins** for `WLarge` based on `whisper-large-v3`).
2. **Block Quantization:** Running `whisper-quantize` from `ggml-org/whisper.cpp`:
   * `Q8_0` for `Taraneh-WBase` (retains near-FP16 precision at just ~77 MB).
   * `Q5_0` for `Taraneh-WMedium` and `Taraneh-WLarge` (optimal balance of accuracy, VRAM footprint, and inference throughput).

---

## Model Comparison

Benchmark WER/CER metrics below are reported from the upstream `areffarhadi` evaluations on Persian **FLEURS** and **Common Voice** test sets:

| Model | Base Architecture | Parameters | Mel Bins | Quantization | GGML Size | FLEURS WER | Common Voice WER | License | Recommended Hardware |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Taraneh-WBase** | `whisper-base` | 72.6M | 80 | `Q8_0` | **~77 MB** | 7.88% | 10.76% | MIT | Any CPU / 4 GB+ RAM / Mobile |
| **Taraneh-WMedium** | `whisper-medium` | 769M | 80 | `Q5_0` | **~530 MB** | 5.21% | 4.54% | MIT | 8–16 GB RAM, Vulkan GPU (4 GB+ VRAM) |
| **Taraneh-WLarge** | `whisper-large-v3` | 1.55B | 128 | `Q5_0` | **~1.08 GB** | **3.86%** | **3.34%** | MIT | 16 GB+ RAM, Dedicated Vulkan GPU (6 GB+ VRAM) |

---

## Release Editions

* **Goftar Lite (~7.2 MB NSIS / ~19.3 MB MSI):** Installer without bundled weights; place any `.bin` GGML model in the `models` folder.
* **Goftar Base (~90 MB Portable):** Pre-bundled with `ggml-taraneh-wbase-q8_0.bin` for instant offline use on any Windows PC.
* **Goftar Medium / Large:** Use the Lite installer together with `ggml-taraneh-wmedium-q5_0.bin` or `ggml-taraneh-wlarge-q5_0.bin`.

---

## Build from Source (Windows)

### Prerequisites
* Rust (`x86_64-pc-windows-msvc`) + `cargo install tauri-cli --version "^2.0.0" --locked`
* Visual Studio C++ Build Tools, CMake, and LLVM (`clang`)
* Optional for GPU acceleration: [Vulkan SDK](https://vulkan.lunarg.com/) (`KhronosGroup.VulkanSDK`)

### Run & Build
~~~powershell
# Run core Persian NLP unit tests
cargo test -p goftar-core

# Run desktop app in dev mode (CPU)
cd apps/desktop
cargo tauri dev

# Run desktop app with Vulkan GPU acceleration
cargo tauri dev --features vulkan

# Build release installers (.exe NSIS & .msi)
cargo tauri build --features vulkan
~~~

---

## Roadmap

* [x] Modular Rust core (`goftar-core`) & Tauri v2 desktop shell (`v0.1.0`)
* [x] Background pause-chunked streaming, Vulkan GPU support with CPU fallback, custom hotkey, custom dictionary, ZWNJ & number parser
* [ ] **v0.1.5:** Hold-to-Talk single-key support (e.g., `Alt` via Win32 keyboard hook), borderless HUD fix, launch at Windows startup, spoken punctuation commands, hardware auto-detection & in-app Hugging Face model downloader
* [ ] **v0.2.0:** Redesigned UI/UX (Hex-inspired + Persian aesthetic)
* [ ] **v0.3.0+:** Layer 4 local rewrite (colloquial-to-formal & Pure Persian / پارسی سره mode) and mobile ports (Android & iOS)

---

## License & Attribution

* **Goftar** source code is licensed under the **MIT License** ([LICENSE](./LICENSE)).
* **Taraneh** Persian ASR models (`Taraneh-WBase`, `Taraneh-WMedium`, `Taraneh-WLarge`) are created by Aref Farhadipour ([areffarhadi](https://huggingface.co/areffarhadi)) under the **MIT License**.
* Powered by [whisper.cpp](https://github.com/ggml-org/whisper.cpp), [whisper-rs](https://github.com/tazz4843/whisper-rs), [cpal](https://github.com/RustAudio/cpal), and [Tauri](https://tauri.app/).