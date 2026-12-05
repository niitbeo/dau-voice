# AuraVoice-RS — 100% Pure Rust Live Conference Interpretation

**AuraVoice-RS** là hệ thống phiên dịch & phụ đề hội nghị đa ngôn ngữ thời gian thực viết **100% Pure Rust** (`sherpa-onnx` + `llama-cpp-2` + `cpal` + `axum`), chạy **hoàn toàn ngoại tuyến (`0đ` API)** trên **macOS (Apple Silicon Metal GPU)** và **Windows (WASAPI Loopback + CPU AVX2 / Vulkan / CUDA)**.

---

## Điểm Nổi Bật

- **1 file thực thi duy nhất (~32 MB), khởi động lạnh ~0.5 ms, RAM rảnh ~11 MB**.
- **Nhận diện tiếng Việt Hybrid 2-Pass (`0đ`)**:
  - Luồng chữ tạm tức thì bằng `Zipformer-30M Streaming` (`~30 ms`) + tự động chốt câu chuẩn xác bằng `Zipformer-68M (70,000h)` (`~96 ms`, `WER ~2.50%`).
  - Hỗ trợ `Whisper-Turbo Auto-LID` tự nhận diện đa ngôn ngữ (Việt, Anh, Nhật, Hàn, Thái, Trung...), `Zipformer-Multi` và `Moonshine EN/JA/KO`.
- **Dịch thuật Thông minh Ngoại tuyến (Method B — `0đ`)**:
  - **Chủ lực (`Việt ⇄ Anh / Hàn / Nhật / Trung / Thái`)**: `Tencent Hy-MT2-1.8B` (`Q4_K_M`, giữ chuẩn tên riêng, kính ngữ hội nghị và thuật ngữ).
  - **Riêng tiếng Lào 2 chiều (`Việt ⇄ Lào`) & Khmer**: tự động định tuyến sang `Xiaomi GemmaX2-28-2B-v0.1` (`Q4_K_M`, 100% chữ Lào chuẩn).
  - **Tùy chọn nâng cao (máy GPU rời / Mac 16 GB+)**: tự nhận `Tencent HY-MT1.5-7B` nếu đặt trong thư mục models.
- **Thu âm thanh hệ thống đa nền tảng**:
  - **macOS**: CoreAudio / ScreenCaptureKit helper (`voicerecore-macos-helper`).
  - **Windows**: **WASAPI Loopback** tích hợp sẵn trong `cpal` (thu thẳng tiếng loa YouTube / Zoom không cần cài Virtual Audio Cable).
- **3 màn hình đồng bộ thời gian thực**:
  - Studio Điều hành: `http://127.0.0.1:18888`
  - Màn hình LED Hội trường: `http://127.0.0.1:18888/overlay`
  - Khách mời quét mã QR (1-to-N WebSocket đa ngôn ngữ): `http://<LAN-IP>:18888/audience`

---

## Cài Đặt Model (`~/.cache/voicerecore/models/` hoặc `%USERPROFILE%\.cache\voicerecore\models\`)

Đặt các thư mục model đã giải nén vào `~/.cache/voicerecore/models/`:

1. **Nhận diện tiếng Việt (`Zipformer 30M` + `Zipformer 68M 70,000h`)**:
   - `zipformer-30m-streaming-vi/`
   - `sherpa-onnx-zipformer-vi-int8-2025-04-20/` (`https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models`)
2. **Tùy chọn Đa ngôn ngữ / Auto-LID**:
   - `sherpa-onnx-whisper-turbo/` (bao gồm `silero_vad_v5.onnx`)
   - `sherpa-onnx-streaming-zipformer-ar_en_id_ja_ru_th_vi_zh-2025-02-10/`
   - `sherpa-onnx-moonshine-{base-en,base-ja,tiny-ko}-quantized-2026-02-27/`
3. **Dịch thuật GGUF (`Q4_K_M`)**:
   - `hy-mt2-1.8b-gguf/Hy-MT2-1.8B-Q4_K_M.gguf`
   - `gemmax2-28-2b-gguf/GemmaX2-28-2B-v0.1.Q4_K_M.gguf` (`https://huggingface.co/mradermacher/GemmaX2-28-2B-v0.1-GGUF`)
   - *(Tùy chọn cho GPU rời)* `hy-mt1.5-7b-gguf/HY-MT1.5-7B-Q4_K_M.gguf`

---

## Biên Dịch & Chạy

### macOS (Apple Silicon Metal GPU)
```bash
cargo build --release
./target/release/auravoice-rs --port 18888
```

### Windows x64 (CPU AVX2 phổ thông — không cần card rời)
```powershell
$env:LLAMA_STATIC_CRT = "1"
cargo build --release
.\target\release\auravoice-rs.exe --port 18888
```

### Windows x64 có GPU tăng tốc (Vulkan hoặc CUDA)
```powershell
$env:LLAMA_STATIC_CRT = "1"

# NVIDIA / AMD / Intel GPU (Vulkan SDK):
cargo build --release --features windows-vulkan

# NVIDIA GPU (CUDA Toolkit):
cargo build --release --features windows-cuda
```

Hoặc tải bản build sẵn (`auravoice-rs-macos-arm64.tar.gz`, `auravoice-rs-windows-x64-cpu.zip`, `auravoice-rs-windows-x64-vulkan.zip`) từ tab **GitHub Actions** của repository.
