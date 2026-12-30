# Third-Party Models, Libraries & License Notice — DAU Voice

DAU Voice (developed for Da Nang University of Architecture — DAU) integrates the following open-source libraries and pre-trained AI model weights. Please review each model's license before commercial redistribution.

## 1. Vietnamese ASR — BKAI-GipFormer 70M (Optional Priority Pass-2 Model)
- **Authors / Origin:** BKAI Research, Hanoi University of Science and Technology (HUST) — [bkai-research/bkai-gipformer-rs](https://github.com/bkai-research/bkai-gipformer-rs) · Weights: [bkai-foundation-models/bkai-gipformer-rs](https://huggingface.co/bkai-foundation-models/bkai-gipformer-rs)
- **Base model:** GipFormer 1.5 (`g-group-ai-lab/gipformer1.5-68M-rnnt`)
- **License:** **CC BY-NC 4.0 (Attribution-NonCommercial 4.0 International)** — Permitted for non-commercial academic, educational, research, and university conference use at Da Nang University of Architecture (DAU). **Do NOT bundle or enable for commercial paid products**; switch to `zipformer-vi-70k-2pass` (Apache-2.0) for commercial deployments.
- **Citation:** Nguyen Quang Duc, Le Hai Son, Nguyen Duc Nhan, Nguyen Dich Nhat Minh, Nguyen Binh An, Le Thanh Huong, Dinh Viet Sang, *"Towards Comprehensive Vietnamese Retrieval-Augmented Generation and Large Language Models"*, arXiv:2403.01616 (2024).

## 2. Offline ASR Models (sherpa-onnx / k2-fsa)
- **Runtime:** [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0)
- **Models:** Zipformer-VI 30M / 68M 70,000h, Moonshine v2 (EN/JA/ZH/KO), Zipformer-FR (Kroko), Silero VAD v5 — distributed under their respective upstream open licenses (Apache-2.0 / MIT).

## 3. Offline Neural Machine Translation
- **Runtime:** [ggerganov/llama.cpp](https://github.com/ggerganov/llama.cpp) & `llama-cpp-2` (MIT)
- **Models:** Tencent Hy-MT3-1.8B / GemmaX2-28-2B (distributed separately by users under their respective upstream model licenses).

## 4. Desktop & Web Frameworks
- **Rust Core:** Tokio, Axum, CPAL, Rustls (MIT / Apache-2.0)
- **Desktop Wrapper:** Tauri v2 (MIT / Apache-2.0)
