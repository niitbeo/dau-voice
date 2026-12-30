<div align="center">

<img src="desktop-tauri/src-tauri/icons/128x128.png" alt="DAU Voice Logo" width="88" height="88" />

# DAU Voice

**Hệ thống Phiên dịch & Phụ đề Hội nghị Đa phòng Thời gian thực (100% Pure Rust + Tauri v2)**  
*Phát triển cho Đại học Kiến trúc Đà Nẵng (DAU) — Chạy 100% Ngoại tuyến `0đ` hoặc Hybrid Google Cloud*

[![Rust](https://img.shields.io/badge/Core-100%25%20Pure%20Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Desktop-Tauri%20v2%20(.exe)-24C8DB?logo=tauri)](https://tauri.app/)
[![Vulkan GPU](https://img.shields.io/badge/Inference-Vulkan%20%7C%20Metal%20%7C%20CPU-7C3AED)](#tối-ưu-phần-cứng--hiệu-năng)
[![Multi-Room](https://img.shields.io/badge/Architecture-Multi--Room%20(24%20phòng)-10B981)](#kiến-trúc-đa-phòng-multi-room)
[![Downloads](https://img.shields.io/badge/Windows%20Installer-v1.1.8%20(GPU%20%2B%20CPU)-4F46E5)](https://github.com/niitbeo/dau-voice/releases/latest)

[Tải bản cài đặt Windows (.exe)](https://github.com/niitbeo/dau-voice/releases/latest) · [Tính năng nổi bật](#-tính-năng-nổi-bật) · [Giao diện thực tế](#-giao-diện-thực-tế) · [So sánh Model](#-so-sánh-model-tốc-độ--chất-lượng-dịch-đo-thực-tế) · [Bộ Model AI](#-bộ-model-ai-offline-6-ngôn-ngữ-chính-2026) · [Cài đặt & Biên dịch](#-hướng-dẫn-cài-đặt--triển-khai)

</div>

---

## Tổng quan

**DAU Voice** là hệ thống phiên dịch & phụ đề trực tiếp cho hội thảo quốc tế, giảng đường và sự kiện đa ngôn ngữ — được viết hoàn toàn bằng **Rust** (`sherpa-onnx` + `llama-cpp-2` + `cpal` + `axum`) và đóng gói thành ứng dụng Desktop **Tauri v2** gọn nhẹ cho Windows.

Hệ thống hỗ trợ tối ưu **6 ngôn ngữ đối tác trọng điểm** (**Việt · Anh · Nhật · Hàn · Trung · Pháp**) cùng hơn **100 ngôn ngữ mở rộng**, hoạt động theo **2 chế độ linh hoạt**:

1. **100% Ngoại tuyến (`0đ` chi phí API):** Chạy trực tiếp trên GPU cục bộ (Vulkan / Apple Metal) hoặc CPU, bảo mật dữ liệu nội bộ tuyệt đối, không phụ thuộc Internet hội trường.
2. **Hybrid / Google Cloud API:** Kết hợp nhận diện giọng nói nội bộ (`0đ`) hoặc Google Cloud STT với Google Cloud Translate v2 cho những máy chủ không có GPU rời hoặc cần mở đồng thời 10–20 phòng họp.

---

## ✨ Tính năng nổi bật

- **🏢 Kiến trúc Đa phòng (Multi-Room — lên tới 24 phòng song song):**
  - Một máy chủ trung tâm duy nhất phục vụ đồng thời nhiều hội trường (VD: *Phòng A dịch Việt → Anh*, *Phòng B dịch Việt → Nhật*).
  - **Dùng chung 1 lõi GPU VRAM (`SharedCore`)**, không nhân đôi bộ nhớ khi mở thêm phòng; trong khi **cô lập 100%** âm thanh, bộ ASR, lịch sử, mã QR, màn hình chiếu và danh sách khán giả của từng phòng.
  - Hỗ trợ **mã PIN chủ tọa** cho từng phòng để ngăn người khác bấm nhầm nút dừng / đổi cấu hình.
- **📱 Tối ưu 100+ điện thoại khán giả quét QR cùng lúc:**
  - Khán giả quét mã QR xem phụ đề ngay trên trình duyệt di động (`0 MB` cài đặt), tự chọn ngôn ngữ riêng (Song ngữ / Chỉ bản dịch / Nghe đọc TTS qua tai nghe).
  - Cơ chế **khử trùng lặp theo ngôn ngữ (1-to-N Fanout Dedup)**: 100 điện thoại chọn 3 ngôn ngữ chỉ kích hoạt đúng **3 lượt dịch/câu**; người chọn đúng ngôn ngữ diễn giả được gửi thẳng trong `0 ms / 0đ`.
  - Tự động dọn kết nối treo sau 75s và phân tán kết nối lại (jitter `1,2–3,7s`) tránh nghẽn mạng Wi-Fi hội trường.
- **🎯 Chất lượng dịch thuật học thuật chuẩn hội nghị:**
  - **Ngữ cảnh song ngữ trượt (Bilingual Context Window):** Đưa cặp câu gốc & bản dịch trước đó cùng văn phong thuyết trình hội nghị vào `Hy-MT3` để giữ nhất quán đại từ và tên riêng.
  - **Chặn cắt câu lơ lửng (Anti-Dangling Semantic Guard) & Lọc nói lắp (Disfluency Removal):** Tránh ngắt đôi cụm danh từ và lọc tự động các từ đệm khẩu ngữ (`ờ`, `à`, lặp từ) trước khi dịch.
  - **Ưu tiên thuật ngữ & tên riêng ngay từ bước nghe (Native BPE Hotwords):** Tích hợp từ điển chuyên ngành (Kiến trúc – Quy hoạch, Xây dựng, CNTT/AI, Y – Dược, Kinh tế – Luật) vào bộ giải mã `Zipformer-70k`.
  - **Nhịp nhả chữ êm mắt chuẩn Teleprompter (`20 CPS` / `16 CPS`):** Hiển thị mượt mà không giật mắt trên cả Studio, Màn hình LED và Điện thoại.
- **🎙️ Thu âm linh hoạt tại chỗ & từ xa (`AudioWorkletNode`):**
  - Thu trực tiếp âm thanh loa hệ thống (**WASAPI Loopback** trên Windows / **CoreAudio** trên macOS) hoặc Micro bàn hội trường.
  - Thu từ xa qua trình duyệt Chrome (**Âm thanh Tab / YouTube** hoặc **Micro laptop**) bằng `AudioWorkletNode` chạy luồng audio riêng, không bị bóp khi chuyển tab.
- **📦 Đóng gói gọn nhẹ, 0 DLL rời (2 phiên bản GPU & CPU-Universal):**
  - **Bản GPU Vulkan** [DAU-Voice-1.1.8-x64-setup.exe](https://github.com/niitbeo/dau-voice/releases/latest) (`~14,7 MB`) cho máy có card NVIDIA/AMD/Intel Iris Xe.
  - **Bản CPU-Universal** [DAU-Voice-1.1.8-x64-CPU-setup.exe](https://github.com/niitbeo/dau-voice/releases/latest) (`~10,1 MB`, **0 `vulkan-1.dll`**) chạy trên **mọi laptop Windows 10/11 không có card đồ họa rời**, không cần Python, Rust hay Visual C++ Redistributable.

---

## 🖼️ Giao diện thực tế

### 1. Bảng Điều khiển Studio Chính (`/`)
Giao diện điều hành trực quan với 3 cột: điều khiển nguồn âm thanh & mã QR bên trái, khung hiển thị câu mới nhất (nhịp 20 CPS) & lịch sử xuất Biên bản/Phụ đề/Excel ở giữa, và khung tóm tắt từ khóa chuyên ngành Offline `0đ` bên phải.

![Giao diện Studio chính DAU Voice](docs/screenshots/studio-main.png)

### 2. Sảnh Quản lý Phiên dịch Đa phòng (`/rooms`)
Tạo nhanh nhiều phòng hội thảo song song với tên tiếng Việt, chọn cặp ngôn ngữ, chế độ dịch (Offline GPU / Google Cloud), đặt mã PIN chủ tọa, và lấy link điều khiển / màn chiếu / mã QR riêng cho từng phòng.

![Sảnh quản lý Đa phòng DAU Voice](docs/screenshots/rooms-lobby.png)

### 3. Màn hình Chiếu LED / TV Hội trường (`/overlay`)
Hỗ trợ 4 chế độ trình chiếu chuyên nghiệp (**Phụ đề**, **Toàn văn**, **2 cột cân bằng**, **Dải dưới Lower-Third** cho OBS/Slide), tùy chỉnh cỡ chữ, màu chữ vàng/trắng/xanh, nền sáng/tối và thẻ mã QR nổi góc màn hình.

![Màn hình chiếu LED 2 cột DAU Voice](docs/screenshots/led-overlay.png)

### 4. Giao diện Khán giả trên Điện thoại (`/audience`)
Thiết kế chuẩn di động, chỉ cần quét QR để chọn ngôn ngữ phụ đề riêng, phóng to/thu nhỏ chữ (`A− / A+`), chế độ đọc êm mắt, chuyển Song ngữ và nghe đọc qua tai nghe (`TTS`).

<div align="center">
  <img src="docs/screenshots/mobile-audience.png" alt="Giao diện Khán giả di động DAU Voice" width="340" />
</div>

---

## 🏗️ Kiến trúc Hệ thống

```mermaid
flowchart LR
  subgraph Sources["Nguồn âm thanh hội trường"]
    A1["PC chủ (WASAPI Loopback / Mic)"]
    A2["Laptop phòng xa (Chrome AudioWorkletNode)"]
  end

  subgraph Server["DAU Voice Server (Pure Rust · Axum)"]
    RM["RoomManager (Tối đa 24 phòng + PIN chủ tọa)"]
    subgraph Room["Mỗi Phòng độc lập (AppState)"]
      ASR["ASR riêng (Zipformer / Moonshine v2 / Kroko / Google STT)"]
      STAB["Stabilizer & Disfluency Filter"]
      HIST["Lịch sử · Từ điển · Xuất MD/SRT/CSV"]
    end
    subgraph Core["SharedCore (Dùng chung toàn Server)"]
      GPU["Hy-MT3-1.8B Vulkan/Metal GPU (1 bản VRAM)"]
      CLOUD["Google Cloud Translate v2 (HTTP/2 Pool)"]
    end
  end

  subgraph Screens["3 Màn hình đồng bộ (WebSocket)"]
    S1["Studio Chủ tọa (/?room=...)"]
    S2["Màn hình LED TV (/overlay?room=...)"]
    S3["100+ Điện thoại QR (/audience?room=...)"]
  end

  A1 --> RM
  A2 --> RM
  RM --> ASR --> STAB
  STAB --> GPU
  STAB --> CLOUD
  GPU --> HIST
  CLOUD --> HIST
  HIST --> S1
  HIST --> S2
  HIST --> S3
```

---

## 🧠 Bộ Model AI Offline 6 Ngôn ngữ Chính (2026)

Toàn bộ bộ model Offline tinh gọn cho 6 ngôn ngữ chính chỉ chiếm **~2,50 GB** ổ đĩa (đặt tại `%USERPROFILE%\.cache\voicerecore\models\` trên Windows hoặc `~/.cache/voicerecore/models/` trên macOS/Linux):

| Vai trò | Model khuyến nghị (Bản mới nhất 2026) | Dung lượng | Nguồn tải |
|---|---|---:|---|
| **Dịch thuật 102 ngôn ngữ** *(Chính)* | `Hy-MT3-1.8B-Q8_0.gguf` *(hoặc `Q4_K_M` ~1,1 GB cho máy RAM 8 GB)* | 1.820 MB | [Tencent Hy-MT3-1.8B-GGUF (HuggingFace)](https://huggingface.co/tencent) |
| **Nghe Tiếng Việt (Pass-1 Live)** | `zipformer-30m-streaming-vi` | 48,7 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Chuẩn hóa Tiếng Việt (Pass-2 Ưu tiên + Hotwords)** | `bkai-gipformer-vi-int8` *(67M, 11.100h + RL WER, giỏi 3 miền & Việt-Anh · `CC BY-NC 4.0`)* | 75,4 MB | [BKAI Research (bkai-gipformer-rs)](https://huggingface.co/bkai-foundation-models/bkai-gipformer-rs) |
| **Chuẩn hóa Tiếng Việt (Pass-2 Dự phòng thương mại)** | `sherpa-onnx-zipformer-vi-int8-2025-04-20` *(68M, 70.000 giờ · `Apache-2.0`)* | 73,5 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Nghe Tiếng Anh** | `sherpa-onnx-moonshine-base-en-quantized-2026-02-27` | 134,9 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Nghe Tiếng Nhật** | `sherpa-onnx-moonshine-base-ja-quantized-2026-02-27` | 135,5 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Nghe Tiếng Trung** | `sherpa-onnx-moonshine-base-zh-quantized-2026-02-27` | 135,0 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Nghe Tiếng Hàn** | `sherpa-onnx-moonshine-tiny-ko-quantized-2026-02-27` | 69,1 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Nghe Tiếng Pháp** | `sherpa-onnx-streaming-zipformer-fr-kroko-2025-08-06` | 68,0 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |
| **Phát hiện giọng nói (VAD)** | `silero_vad_v5.onnx` *(đặt tại thư mục gốc `models\`)* | 2,2 MB | [k2-fsa/sherpa-onnx Releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |

> **Mẹo triển khai máy yếu / không GPU:** Có thể dùng bản `Hy-MT3-1.8B-Q4_K_M.gguf` (~1,1 GB — giảm 40% dung lượng và tăng tốc CPU) hoặc bật chế độ **Google Cloud** trực tiếp trong mục **Cài đặt** (không cần chép bộ model Offline).

---

## ⚖️ So sánh Model: Tốc độ & Chất lượng Dịch (Đo thực tế)

### 1. Nhận giọng Tiếng Việt (ASR Pass-2): `BKAI-GipFormer 70M` (Mới · Mặc định) vs `Zipformer-70k` (Cũ)

Đo đối đầu trực tiếp trên **43 câu / 279,6 giây (~5 phút)** băng ghi âm tọa đàm thực tế thuộc 5 lĩnh vực (Kiến trúc – Quy hoạch, AI & Giáo dục, Kinh tế – Tài chính, Xây dựng PCCC, Y khoa — cùng lát cắt Silero VAD v5, beam=4, 4 luồng CPU + 16 cụm BPE Hotwords DAU):

| Tiêu chí | `Zipformer-70k` *(Cũ · `Apache-2.0`)* | `BKAI-GipFormer 70M` *(Mới · `CC BY-NC 4.0`)* | Kết luận |
|---|---|---|---|
| **Huấn luyện & Dữ liệu** | 70.000h tiếng Việt (họ `hynt`) | 11.100h đồng thuận 3 hệ ASR + **115h Việt–Anh YouTube** + **học tăng cường RL tối ưu WER** | **BKAI hiện đại hơn** |
| **Dung lượng model `int8`** | `73,5 MB` | `75,4 MB` (`+1,9 MB`, tăng `0 MB` cho file `.exe`) | **Ngang nhau** |
| **Thời gian nạp lạnh** | `3.031 ms` | **`2.752 ms`** | **BKAI nhanh hơn ~10%** |
| **Tốc độ giải mã 279,6s speech** | `6.568 ms` (`RTF = 0,0235x` · **42,6×**) | **`6.554 ms`** (**`RTF = 0,0234x` · 42,7×**) | **Ngang nhau (Siêu nhanh)** |
| **Giọng 3 miền Bắc–Trung–Nam (`ViMD`)** | WER `7,22% – 7,45%` | **WER `6,53%`** *(Top #1 — lợi rõ cho giọng Đà Nẵng / miền Trung & Nam)* | **BKAI thắng rõ** |
| **Giáo dục / Giảng đường (`G-Group Edu`)** | WER `24,19% – 26,12%` | **WER `22,12%`** *(Top #1 — giảm 2–4% lỗi từ)* | **BKAI thắng rõ** |
| **Việt–Anh pha trộn (Code-switching)** | Hay nghe sai chữ tiếng Anh | **Nghe chuẩn thẳng thuật ngữ tiếng Anh** | **BKAI thắng áp đảo** |
| **Tự lọc từ đệm khẩu ngữ (`ờ/à/ừm`)** | Hay giữ rác `ờ`, `à`, `ơ`, `ừm` | **Tự lược sạch từ đệm** → dịch phía sau mượt hơn | **BKAI thắng rõ** |
| **Đọc tin tức chuẩn phòng thu (`VLSP`)** | **WER `6,59% – 10,38%`** | WER `10,60% – 10,74%` | **70k nhỉnh nhẹ** |
| **Giấy phép sử dụng** | **`Apache-2.0`** *(dùng tự do kể cả thương mại)* | **`CC BY-NC 4.0`** *(phi thương mại: giảng dạy, hội thảo trường học, nghiên cứu)* | **70k thoáng về thương mại** |

#### Ví dụ thực tế câu-theo-câu trên băng ghi âm hội thảo (Cùng 1 đoạn âm thanh)

| Lĩnh vực | `Zipformer-70k` (Cũ) | `BKAI-GipFormer 70M` (Mới) | Bản dịch `EN` đầu ra (`v1.1.6`) |
|---|---|---|---|
| **Kiến trúc** *(TS.KTS Ngô Viết Nam Sơn)* | `...mườ chữ cái này thì ờ nó tên là` **`CTY DE`** | `...mười chữ cái này thì nó tên là` **`CITY DESIGN`** | *"...these ten letters make up the name **city design**"* |
| **Kiến trúc** *(Triết lý đô thị)* | `đầu tiên đó là` **`COMMENTION`** `chữ C ha...` | `đầu tiên đó là` **`COMMUNICATION`** `chữ C ha...` | *"...first important thing... is **communication**..."* |
| **Kiến trúc** *(Đa ngành)* | `chữ Y là` **`INTERPLANDERY`** `là văn hóa hợp tác đa ngành` | `chữ Y là` **`INTERDISCIPLINARY`** `là văn hóa hợp tác đa ngành` | *"**Interdisciplinary** is a multi-disciplinary collaborative culture..."* |
| **Kiến trúc** *(Định hướng)* | `kế đến là` **`CRASION D`** `là văn hóa quản lý...` | `kế đến là` **`DIRECTION chữ D`** `là văn hóa quản lý...` | *"...next is **Direction**..."* |
| **AI & Giáo dục** *(VTV24)* | **`tinh thế`** `... dùng` **`A I`** `... điều khiển` **`A I`** | **`chính thế`** `... dùng` **`AI`** `... điều khiển` **`AI`** | *"...previously we used **AI** passively..."* |
| **Kinh tế** *(VTV Index)* | `...áp dụng` **`RUM TÍN DỤNG`** `từ năm nào ạ` | `...áp dụng` **`ROOM TÍN DỤNG`** `từ năm nào ạ` | *"...applying a **credit room** since which year?"* |

> **Tự động an toàn:** Trong DAU Voice `v1.1.6`, chế độ mặc định ưu tiên **`BKAI-GipFormer 70M`** nhưng có thể đổi sang **`Zipformer-70k (Apache-2.0)`** trong 1 cú click ở mục **Cài đặt**, và tự động lùi về `Zipformer-70k` nếu máy mới chưa chép model BKAI.

---

### 2. Dịch thuật & Lượng tử hóa: `Hy-MT3-1.8B Q8_0` vs `Q4_K_M` (GPU vs CPU) vs `Hybrid Cloud`

Đo trực tiếp trên **Intel i7-10700K · 16 GB RAM · NVIDIA GTX 1050 Ti (4 GB VRAM)** trên cùng **8 câu hội thảo 6 ngôn ngữ 2 chiều** (`VI → EN/JA/KO/ZH/FR`, `EN/JA/ZH → VI`):

| Tiêu chí | **GPU Vulkan `Q8_0`** *(1,82 GB)* | **GPU Vulkan `Q4_K_M`** *(1,29 GB · Chính hãng Tencent)* | **CPU-Universal `Q4_K_M`** *(không card rời)* | **Hybrid Google Cloud** *(Nghe Offline CPU + Dịch Cloud)* |
|---|---|---|---|---|
| **Tổng bộ model 6 ngôn ngữ** | `2,41 GB` *(bỏ trùng 70k)* | **`1,91 GB`** *(giảm `608 MB`)* | **`1,91 GB`** | **`667 MB`** *(nén `.zip`: **`496 MB`**)* |
| **Chi phí / Internet** | `0đ` · 100% Offline | **`0đ` · 100% Offline** | `0đ` · 100% Offline | ~15–25k/buổi *(tự dự phòng `Hy-MT3` nếu rớt mạng)* |
| **Tốc độ dịch TB (8 câu 6 NN)** | `1,72s` (`22,6 tok/s`) | **`1,60s` (`25,9 tok/s`, max `41,8 tok/s`)** | **`3,79s`** *(nhanh hơn `Q8_0` `4,74s` 1,25×; `VI→EN` còn **`2,76s`**)* | **`0,15 – 0,31s`** |
| **VRAM / RAM thực đo** | `3,47 GB` VRAM | **`2,68 GB` VRAM** *(tiết kiệm `798 MB` VRAM!)* | `~1,92 GB` RAM · `0` VRAM | `~270 MB` RAM · `0 MB` model dịch |
| **Chất lượng thuật ngữ** | **Xuất sắc (9,5/10)** | **Ngang `Q8_0` (9,4/10)** — giữ chuẩn 100% `BCR/FAR/cross-ventilation/dầm công-xôn` | **Giống bản GPU `Q4_K_M` (9,4/10)** | **Tốt (8/10)** — tự nhiên nhưng không ép Glossary sâu bằng Offline |

> **Khám phá quan trọng từ bài đo lượng tử hóa:** Toàn bộ **8 lõi nghe ASR + VAD (`667 MB`) đều đã lượng tử hóa sẵn (`int8` / `.ort quantized`)** — `71%` dung lượng nằm ở file `Hy-MT3`. Khi đổi sang **`Hy-MT3-1.8B-Q4_K_M.gguf` chính hãng Tencent** (`1,29 GB`), bộ 6 ngôn ngữ giảm còn **`1,91 GB`**, tiết kiệm gần **`800 MB` VRAM**, tăng tốc GPU lên **`25,9–41,8 tok/s`** và tăng tốc CPU thuần `VI→EN` từ `3,86s` xuống **`2,76s`** mà giữ nguyên 100% độ chuẩn thuật ngữ!

#### So sánh bản dịch thực tế trên cùng câu Kiến trúc chuyên sâu
> **Câu gốc:** *"Đồ án điều chỉnh mật độ xây dựng và hệ số sử dụng đất nhằm tối ưu thông gió đối lưu chéo cho công trình."*
> - **Offline `Hy-MT3-1.8B Q8_0 / Q4_K_M` + Từ điển DAU (`1,3–1,5s · 0đ`):**  
>   *"The design proposal for adjusting the **building coverage ratio** and **Floor Area Ratio** aims to optimize **cross-ventilation** for the facility."* ✅ *(Đúng 100% thuật ngữ Kiến trúc – Quy hoạch quốc tế)*
> - **Google Cloud Translate v2 (`0,31s`):**  
>   *"The project aims to adjust **building density** and **land use ratio** to optimize **cross-convection ventilation** for the building."* *(Nghĩa phổ thông, chưa chuẩn thuật ngữ chuyên ngành bằng bản Offline)*

### 3. Chọn nhanh cấu hình & gói Model tối ưu theo từng hội trường

| Kịch bản hội trường | Cài bản `.exe` nào? | Gói Model USB (`Dong-goi-Model-6-Ngon-Ngu.ps1`) |
|---|---|---|
| **Hội nghị lớn (PC có GPU rời ≥ 4 GB VRAM)** | `DAU-Voice-1.1.8-x64-setup.exe` | `-Profile StandardGPU` (`2,41 GB`, `Q8_0`) hoặc **`-Profile CompactCPU`** (`1,91 GB`, `Q4_K_M` — tiết kiệm `800 MB` VRAM & nhanh hơn) |
| **Laptop hội trường không card rời + có Wi-Fi** | `DAU-Voice-1.1.8-x64-CPU-setup.exe` | **`-Profile HybridNoMT`** (**`667 MB`** / nén `.zip` **`496 MB`**) + Hybrid Google Cloud (`0,15–0,31s/câu`) |
| **Laptop không card rời + mất mạng hoàn toàn** | `DAU-Voice-1.1.8-x64-CPU-setup.exe` | **`-Profile CompactCPU`** (`1,91 GB`, `Hy-MT3 Q4_K_M` `~2,8–3,8s/câu`, 1 cặp ngôn ngữ chính) |
| **Sự kiện thương mại thu phí (`Apache-2.0`)** | GPU hoặc CPU tùy máy | Thêm cờ `-IncludeCommercial70k` và chuyển ASR sang **`Zipformer-70k`** trong **Cài đặt** |

---

## ⚡ Tối ưu Phần cứng & Hiệu năng (Đo thực tế)

Kết quả kiểm thử thực tế trên máy cấu hình **Intel i7-10700K · 16 GB RAM · NVIDIA GTX 1050 Ti (4 GB VRAM)** — Windows 11 x64:

| Hạng mục đo đạc | Kết quả thực tế |
|---|---|
| Khởi động lạnh (Cold start) | **1,1 – 1,3 ms** |
| RAM ở trạng thái chờ (Idle RSS) | **10,9 – 12,2 MB** |
| Kích thước lõi & bộ cài bản **GPU Vulkan** | Lõi **75,1 MB** → bộ cài NSIS **14,70 MB** (0 DLL rời) |
| Kích thước lõi & bộ cài bản **CPU-Universal** | Lõi **31,9 MB** → bộ cài NSIS **10,08 MB** (**0 `vulkan-1.dll`**, 17 DLL gốc Windows) |
| Nhận giọng nói Tiếng Việt 2-Pass (**BKAI GipFormer 70M**) | Giải mã `279,6s` tọa đàm thực tế trong **`6,55s`** (`RTF = 0,0234x`, nhanh **42,7×** thời gian thực), bắt chuẩn thuật ngữ Việt–Anh (*City Design, Communication, Interdisciplinary, Direction, AI, Room tín dụng*) |
| Độ trễ dịch Offline **Vulkan GPU** (`Hy-MT3 Q8_0`) | **0,69–0,91s chữ đầu · 1,12–2,00s trọn câu** (`15,5–24,4 tok/s`, VRAM `3,1 GB / 4 GB`) |
| Độ trễ dịch trên bản **CPU-Universal** (không card rời) | **Hybrid Google Cloud: 0,15 – 0,31 giây/câu** (`0 MB` model dịch) · **100% Offline CPU (`Q8_0`): 4,2 – 4,6 giây/câu** (~2,0 GB RAM; dùng `Q4_K_M` ~1,1 GB nhanh hơn ~1,8–2 lần) |
| Tải đồng thời **100 điện thoại WebSocket** (EN/JA/ZH/VI) | Kết nối trong **96 ms**, phát phụ đề đủ 100 máy trong **552 ms**, đúng **3 lượt dịch** (không nhân 100 lần) |
| Kiểm thử **2 phòng song song** (Offline VI→EN+FR & Cloud VI→JA+KO) | **0% lẫn phụ đề**, mã PIN chủ tọa chặn `HTTP 403` chính xác |

---

## 🚀 Hướng dẫn Cài đặt & Triển khai

### Cách 1: Cài đặt nhanh bằng file `.exe` (Khuyến nghị cho máy Windows)

1. Tải đúng bản cài đặt tại trang [GitHub Releases](https://github.com/niitbeo/dau-voice/releases/latest):

| Phiên bản | File cài đặt | Dung lượng | Dùng cho máy nào? |
|---|---|---|---|
| **GPU Vulkan** | **`DAU-Voice-1.1.8-x64-setup.exe`** | ~14,7 MB | Máy có card rời NVIDIA/AMD hoặc Intel Iris Xe (dịch Offline `1,1–2,0s/câu`, hỗ trợ cả `Q8_0` & `Q4_K_M`). |
| **CPU-Universal** | **`DAU-Voice-1.1.8-x64-CPU-setup.exe`** | ~10,1 MB | **Mọi laptop / PC hội trường không có card rời** (0 `vulkan-1.dll`, không lỗi thiếu driver; dùng gói `HybridNoMT` `667 MB` hoặc `CompactCPU` `1,91 GB`). |

2. Chạy bộ cài → `Next` → `Install` (không cần quyền Admin, mất ~5 giây).
3. **Để chạy 100% Offline:** Chép thư mục `models\` (~2,50 GB gồm 6 ngôn ngữ ở bảng trên; với máy không card rời ưu tiên bản `Hy-MT3-1.8B-Q4_K_M.gguf` ~1,1 GB) vào:
   ```
   %USERPROFILE%\.cache\voicerecore\models\
   ```
4. **Hoặc chạy Hybrid / Google Cloud (Khuyến nghị cho laptop hội trường không card rời):** Mở ứng dụng **DAU Voice** → bấm **Cài đặt** → dán **Google Cloud API Key** (đã bật *Cloud Translation API* — giữ nhận giọng nói Offline CPU `0đ` và dịch siêu nhanh `0,17–0,27s/câu` không cần tải 1,8 GB model dịch) → bấm **Lưu khóa**.

### Cách 2: Biên dịch từ mã nguồn

#### Yêu cầu môi trường
- [Rust](https://rustup.rs/) (stable toolchain)
- **Windows:** Visual Studio 2022 Build Tools (C++ workload + CMake + Ninja), `libclang`, và (tùy chọn) [Vulkan SDK](https://vulkan.lunarg.com/) để tăng tốc GPU.
- **Đóng gói Desktop Tauri v2:** [Node.js 18+](https://nodejs.org/).

#### Biên dịch lõi Rust Server
```powershell
# Windows x64 — Tăng tốc GPU Vulkan (NVIDIA / AMD / Intel)
$env:LLAMA_STATIC_CRT = "1"
cargo build --release --features windows-vulkan
.\target\release\auravoice-rs.exe --port 18888

# Windows x64 — CPU thuần (không cần GPU rời)
$env:LLAMA_STATIC_CRT = "1"
cargo build --release
.\target\release\auravoice-rs.exe --port 18888
```

```bash
# macOS (Apple Silicon Metal GPU)
cargo build --release
./target/release/auravoice-rs --port 18888
```

#### Chạy bộ Unit Test (44 tests)
```powershell
cargo test --release --features windows-vulkan
```

#### Đóng gói Bộ cài Desktop Windows (Tauri v2 NSIS `.exe`)
```powershell
Copy-Item .\target\release\auravoice-rs.exe .\desktop-tauri\src-tauri\binaries\auravoice-rs-x86_64-pc-windows-msvc.exe
cd desktop-tauri
npm install
npx tauri build --bundles nsis
```
File cài đặt được xuất tại `desktop-tauri/src-tauri/target/release/bundle/nsis/DAU Voice_1.1.8_x64-setup.exe`.

### Chia sẻ ra Internet cho các phòng khác (Cloudflare Tunnel)
Để laptop ở các hội trường khác hoặc điện thoại 4G truy cập được Server trung tâm mà không cần mở port modem:
```powershell
cloudflared tunnel --url http://127.0.0.1:18888
```
Truy cập link `https://<domain>/rooms` để tạo phòng riêng cho từng hội thảo.

---

## 📁 Cấu trúc Dự án

```text
DAU-Voice/
├── src/
│   ├── main.rs            # Điểm khởi chạy Axum server & CLI flags (--port, --host, --admin-token)
│   ├── room.rs            # SharedCore (GPU/Cloud dùng chung) & RoomManager (Đa phòng + PIN + Reaper)
│   ├── server.rs          # HTTP API, WebSocket (/ws/studio, /ws/audience, /ws/audio), QR & Export
│   ├── asr.rs             # Bộ nghe ngoại tuyến sherpa-onnx (BKAI-GipFormer 70M, Zipformer-30M/70k + Hotwords, Moonshine v2, Kroko)
│   ├── mt_local.rs        # Bộ dịch ngoại tuyến llama.cpp (Hy-MT3-1.8B Vulkan/Metal/CPU + CJK Echo & Loop Guard)
│   ├── mt_cloud.rs        # Bộ dịch Google Cloud Translate v2 (HTTP/2 pool + auto retry + failover offline)
│   ├── google_stt.rs      # Nhận diện giọng nói Google Cloud STT (gRPC Streaming + REST fallback)
│   ├── refiner.rs         # Lọc nói lắp, chuẩn hóa học thuật Pass-2 & bộ nhớ từ vựng phiên họp
│   ├── stabilizer.rs      # Anti-Dangling Clause Committer & Local Agreement Stabilizer
│   ├── audio.rs           # Thu âm WASAPI Loopback / CoreAudio & bộ lấy mẫu 16 kHz liên tục
│   ├── ui.rs              # Giao diện Studio chính (nhúng AudioWorkletNode + Multi-Room + PIN)
│   ├── rooms.html         # Sảnh Quản lý Phiên dịch Đa phòng (/rooms)
│   ├── overlay.html       # Màn hình Chiếu LED / TV 4 bố cục (/overlay)
│   └── audience.html      # Giao diện Khán giả Di động tối ưu 100+ kết nối (/audience)
├── desktop-tauri/         # Ứng dụng Desktop Tauri v2 (Windows Job Object + CSPRNG token + đóng gói NSIS .exe)
├── docs/screenshots/      # Ảnh chụp giao diện thực tế
└── NOTICE.md              # Ghi công tác giả & bản quyền các model AI (BKAI CC BY-NC 4.0, Apache-2.0, MIT)
```

---

## 🔒 Bảo mật & Riêng tư

- **Khóa điều hành từ xa mặc định (`Admin Token` CSPRNG):** Cả bản Desktop Tauri v2 lẫn lõi CLI tự sinh mã quản trị ngẫu nhiên 32 ký tự hex ở mỗi lần khởi chạy (lưu phiên bằng cookie `HttpOnly; SameSite=Lax`, tự xóa khỏi thanh địa chỉ). Mọi điện thoại khán giả trên Wi-Fi hội trường hay khách từ Cloudflare Tunnel đều chỉ xem được `/audience` (bị chặn `HTTP 403` nếu truy cập `/`, `/rooms`, `/api/*`, kể cả khi đi qua `cloudflared` loopback có header `cf-connecting-ip` / `x-forwarded-for`).
- **Bảo vệ đa tầng:** Kiểm tra `Same-Origin` bắt buộc cho mọi lệnh `POST`, chống dò mã PIN chủ tọa (khóa 60 giây sau 5 lần nhập sai — `HTTP 429`), chống XSS & CSV Formula Injection, và tự dọn sạch lõi AI nền qua Windows Job Object (`KILL_ON_JOB_CLOSE`) kể cả khi ứng dụng bị tắt cưỡng bức.
- Toàn bộ khóa API (nếu dùng chế độ Cloud) chỉ được lưu cục bộ ngoài thư mục mã nguồn tại `~/.cache/voicerecore/cloud_config.json`, **không bao giờ** đưa vào Git. Xem thêm [NOTICE.md](NOTICE.md) về bản quyền model (`BKAI-GipFormer` theo `CC BY-NC 4.0`).

---

<div align="center">
  Phát triển cho <b>Đại học Kiến trúc Đà Nẵng (DAU)</b> · Xây dựng trên nền Rust, Tauri v2, sherpa-onnx & llama.cpp
</div>
