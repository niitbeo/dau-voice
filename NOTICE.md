# Third-Party Models, Libraries & License Notice — DAU Voice v2.0

DAU Voice (developed for Da Nang University of Architecture — DAU) integrates the following open-source libraries and pre-trained AI model weights, all under permissive open-source licenses suitable for institutional and commercial use.

## 1. Offline Speech Recognition & Auto Language Identification — Telegram TinyASR
- **Authors / Origin:** Telegram / [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr) · Model Weights: [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR)
- **Components:** Pure Rust INT4 Zipformer ASR engine (`crates/tinyasr`), `tinylid` 78-language spoken language identification, `tinypar` paragraphing, and Silero VAD (`silero_vad.onnx`).
- **License:** **Apache-2.0** (see `crates/tinyasr/LICENSE`).

## 2. Offline Neural Machine Translation
- **Runtime:** [ggerganov/llama.cpp](https://github.com/ggerganov/llama.cpp) & `llama-cpp-2` (MIT)
- **Models:** Tencent [Hy-MT3-1.8B-GGUF](https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF) (`Q4_K_M` / `Q8_0`, Apache-2.0) and optional GemmaX2-28-2B (distributed separately via 1-click download or USB pack under their respective upstream model licenses).

## 3. Desktop & Web Frameworks
- **Rust Core:** Tokio, Axum, CPAL, Reqwest, Rustls, Flate2 (MIT / Apache-2.0)
- **Desktop Wrapper:** Tauri v2 (MIT / Apache-2.0)
