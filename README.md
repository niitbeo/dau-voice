<div align="center">

<img src="desktop-tauri/src-tauri/icons/128x128.png" alt="DAU Voice Logo" width="88" height="88" />

# DAU Voice v2.0

**Hệ thống Phiên dịch & Phụ đề Hội nghị Đa phòng Thời gian thực (100% Pure Rust + Tauri v2)**  
*Phát triển cho Đại học Kiến trúc Đà Nẵng (DAU) — Chạy 100% Ngoại tuyến `0đ` hoặc Hybrid Google Cloud*

[![Rust](https://img.shields.io/badge/Core-100%25%20Pure%20Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![TinyASR](https://img.shields.io/badge/ASR-Telegram%20TinyASR%20(Apache--2.0)-0EA5E9)](crates/tinyasr)
[![Tauri v2](https://img.shields.io/badge/Desktop-Tauri%20v2%20%2B%20System%20Tray-24C8DB?logo=tauri)](https://tauri.app/)
[![Vulkan GPU](https://img.shields.io/badge/Inference-Vulkan%20%7C%20Metal%20%7C%20CPU-7C3AED)](#tối-ưu-phần-cứng--hiệu-năng)
[![Downloads](https://img.shields.io/badge/Windows%20Installer-v2.0.0%20(GPU%20%2B%20CPU)-4F46E5)](https://github.com/niitbeo/dau-voice/releases/latest)

[Tải bản cài đặt Windows (.exe)](https://github.com/niitbeo/dau-voice/releases/latest) · [Tính năng mới v2.0](#-có-gì-mới-ở-dau-voice-v200) · [Giao diện thực tế](#-giao-diện-thực-tế) · [So sánh Model](#-so-sánh-model-v20-tinyasr-vs-v118-đo-thực-tế) · [Kho Model 1-Click](#-bộ-model-ai-offline-6-ngôn-ngữ-chính-v20) · [Cài đặt & Biên dịch](#-hướng-dẫn-cài-đặt--triển-khai)

</div>

---

## Tổng quan

**DAU Voice v2.0** là hệ thống phiên dịch & phụ đề trực tiếp cho hội thảo quốc tế, giảng đường và sự kiện đa ngôn ngữ — được viết **100% bằng Pure Rust** (**Telegram `TinyASR`** `Apache-2.0` + `llama-cpp-2` `Hy-MT3 1.8B` + `cpal` + `axum`) và đóng gói thành ứng dụng Desktop **Tauri v2** siêu gọn có **Khay hệ thống (System Tray)** cho Windows.

Hệ thống hỗ trợ tối ưu **6 ngôn ngữ đối tác trọng điểm** (**Việt · Anh · Trung · Nhật · Hàn · Pháp**, tặng kèm **Tây Ban Nha · Ý · Bồ Đào Nha · Đức** miễn phí trong cùng file) cùng **tự động nhận diện 78 ngôn ngữ (`TinyLID`)** và dịch **102 ngôn ngữ Offline**, hoạt động theo **2 chế độ linh hoạt**:

1. **100% Ngoại tuyến (`0đ` chi phí API):** Nghe bằng **TinyASR thuần Rust trên CPU** (~31× thời gian thực, không tốn GPU) và dịch bằng **`Hy-MT3 1.8B`** trên GPU Vulkan / Apple Metal hoặc CPU — bảo mật dữ liệu nội bộ tuyệt đối, không phụ thuộc Internet hội trường.
2. **Hybrid / Google Cloud API:** Kết hợp nghe giọng nói Offline `TinyASR` (`0đ`) với Google Cloud Translate v2 (`0,15–0,31s/câu`) cho những laptop không có GPU rời hoặc cần mở đồng thời 10–20 phòng họp.

---

## 🚀 Có gì mới ở DAU Voice v2.0.0

- **🔥 Thay toàn bộ `sherpa-onnx` C++/ONNX bằng 100% Pure Rust Telegram `TinyASR` (`Apache-2.0`):**
  - Tổng bộ nghe **6 ngôn ngữ chính** giảm mạnh từ **`667 MB` → `246 MB`** *(tải qua mạng nén gzip chỉ còn **`211 MB`** — giảm 63% dung lượng!)*.
  - File cài đặt nhỏ kỷ lục: bản **CPU-Universal** chỉ còn **`5,77 MB`** (lõi `14,83 MB`, **0 `vulkan-1.dll`**) và bản **GPU Vulkan** chỉ còn **`10,40 MB`** (lõi `57,97 MB`).
  - **Tự điền dấu câu (`.` `,` `?`), viết hoa tên riêng, chữ số** ngay từ bước nhận giọng nói và hỗ trợ **ưu tiên từ khóa hội trường (`set_context_phrases`)**.
  - **Giấy phép thương mại sạch 100% (`Apache-2.0` + `MIT`):** Không còn model `CC BY-NC 4.0` giới hạn phi thương mại.
- **🌐 Tự động nhận diện 78 ngôn ngữ (`TinyLID` — `4,24 MB`):**
  - Chọn **`Tự động nhận diện (Đa ngôn ngữ)`** ở mục *Ngôn ngữ nói*: khi diễn giả Việt, Anh, Nhật, Hàn, Trung, Pháp lên phát biểu xen kẽ, hệ thống tự nhận biết trong **`55–74 ms`** (độ chính xác đo thực tế `10/10`) và tự chuyển bộ nghe tương ứng mà không cần kỹ thuật viên đổi tay.
- **📦 Kho Model AI tải 1-Click & Đổi ổ lưu (`D:\` / `E:\` chống đầy ổ C):**
  - Bấm nút **Kho Model** ngay trên thanh tiêu đề để tải trọn bộ 6 ngôn ngữ (`211 MB`) chỉ với **1 cú bấm**, theo dõi `%` trực tiếp, xóa bớt ngôn ngữ không dùng, và **chuyển nóng `Hy-MT3 Q4_K_M` ↔ `Q8_0`** không cần khởi động lại.
  - Hỗ trợ nhập thư mục lưu mới (VD: `D:\DAU-Voice-Models`) kèm tùy chọn **tự động di chuyển model cũ sang ổ mới** (chặn an toàn đường dẫn UNC, `..` và thư mục hệ thống Windows).
- **🛡️ Khay hệ thống (System Tray) & Chống bấm nhầm đóng hội nghị:**
  - Nếu **đang có phòng phiên dịch trực tiếp** mà người vận hành lỡ tay bấm nút `X` đóng cửa sổ, ứng dụng sẽ **tự thu gọn xuống Khay hệ thống Windows** (giữ nguyên âm thanh, màn chiếu LED và 100+ điện thoại QR chạy không đứt quãng!). Khi hội nghị đã dừng, bấm `X` hoặc chọn *Thoát hoàn toàn DAU Voice* từ khay sẽ thoát sạch và đóng lõi AI nền (`0` tiến trình dư).

---

## ✨ Tính năng Hội nghị Cốt lõi

- **🏢 Kiến trúc Đa phòng (Multi-Room — lên tới 24 phòng song song):**
  - Một máy chủ trung tâm phục vụ đồng thời nhiều hội trường (VD: *Phòng A dịch Việt → Anh*, *Phòng B dịch Việt → Nhật*).
  - **Dùng chung 1 lõi GPU VRAM (`SharedCore`) & bộ nhớ đệm `TinyASR` (`TinyAsrPool`)**, không nhân đôi bộ nhớ khi mở thêm phòng; trong khi **cô lập 100%** âm thanh, lịch sử (tới **5.000 câu/phòng**), mã QR, màn hình chiếu và mã PIN chủ tọa.
- **📱 Tối ưu 100+ điện thoại khán giả quét QR cùng lúc:**
  - Khán giả quét mã QR xem phụ đề ngay trên trình duyệt di động (`0 MB` cài đặt), tự chọn ngôn ngữ riêng (Song ngữ / Chỉ bản dịch / Nghe đọc TTS qua tai nghe).
  - **Khử trùng lặp theo ngôn ngữ (1-to-N Fanout Dedup):** 100 điện thoại chọn 3 ngôn ngữ chỉ kích hoạt đúng **3 lượt dịch/câu**; người chọn đúng ngôn ngữ diễn giả được gửi thẳng trong **`0 ms / 0đ`**.
  - Tự hồi phục kết nối iOS/Android sau khóa màn hình trong `< 3 giây` và dọn kết nối treo sau `75 giây`.
- **🎯 Chất lượng dịch thuật học thuật chuẩn hội nghị:**
  - Ngữ cảnh song ngữ trượt (**Bilingual Context Window**), chặn cắt câu lơ lửng (**Anti-Dangling Guard**), lọc nói lắp (**Disfluency Removal**), và từ điển chuyên ngành 6 ngôn ngữ (Kiến trúc – Quy hoạch, Xây dựng, CNTT/AI, Y – Dược, Kinh tế – Luật).
  - Nhịp nhả chữ êm mắt chuẩn Teleprompter (**`20 CPS` / `16 CPS`**) đồng bộ trên Studio, Màn hình LED và Điện thoại.
- **🎙️ Thu âm linh hoạt tại chỗ & từ xa (`AudioWorkletNode`):**
  - Thu trực tiếp âm thanh loa máy tính (**WASAPI Loopback** / **CoreAudio**) hoặc Micro Mixer hội trường; hỗ trợ thu từ xa qua trình duyệt Chrome (**Âm thanh Tab / YouTube** hoặc **Micro laptop**) bằng `AudioWorkletNode`.

---

## 🖼️ Giao diện thực tế

### 1. Bảng Điều khiển Studio Chính (`/`)
Giao diện 3 cột với nút **Kho Model** 1-click, lựa chọn *Tự động nhận diện (Đa ngôn ngữ)*, khung câu mới nhất (nhịp 20 CPS), xuất Biên bản / Phụ đề SRT / Excel và tóm tắt từ khóa chuyên ngành Offline `0đ`.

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

## 🏗️ Kiến trúc Hệ thống (v2.0 Pure Rust)

```mermaid
flowchart LR
  subgraph Sources["Nguồn âm thanh hội trường"]
    A1["PC chủ (WASAPI Loopback / Mixer Mic)"]
    A2["Laptop phòng xa (Chrome AudioWorkletNode)"]
  end

  subgraph Server["DAU Voice v2.0 Server (100% Pure Rust · Axum)"]
    RM["RoomManager (Tối đa 24 phòng + PIN chủ tọa)"]
    MM["ModelManager (Tải 1-Click HF · Đổi ổ D:/E: · Q4/Q8 Hot-Swap)"]
    subgraph Room["Mỗi Phòng độc lập (AppState)"]
      ASR["Telegram TinyASR (Pure Rust INT4 + Silero VAD + TinyLID 78 NN)"]
      STAB["Stabilizer & Disfluency Filter"]
      HIST["Lịch sử 5.000 câu · Từ điển · Xuất MD/SRT/CSV"]
    end
    subgraph Core["SharedCore (Dùng chung toàn Server)"]
      POOL["TinyAsrPool (LRU cache 3 ngôn ngữ)"]
      GPU["Hy-MT3-1.8B Vulkan/Metal/CPU (1 bản VRAM)"]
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
  MM -.-> Core
  RM --> ASR --> STAB
  POOL -.-> ASR
  STAB --> GPU
  STAB --> CLOUD
  GPU --> HIST
  CLOUD --> HIST
  HIST --> S1
  HIST --> S2
  HIST --> S3
```

---

## 🧠 Bộ Model AI Offline 6 Ngôn ngữ Chính (v2.0)

Trong **DAU Voice v2.0**, bạn có thể bấm **Kho Model** ngay trong ứng dụng để tự tải về (hoặc đổi thư mục lưu sang `D:\DAU-Voice-Models`). Toàn bộ gói Offline gọn nhất (**`CompactCPU`**) chỉ còn **`1,50 GB`** (giảm từ `2,50 GB` ở v1.1.6!):

| Vai trò | File Model (Chính hãng) | Tải về (.gz) | Ổ đĩa | Giấy phép |
|---|---|---:|---:|---|
| **Lọc tiếng ồn & Ngắt câu** | `tinyasr/silero_vad.onnx` | 1,85 MB | 2,10 MB | MIT |
| **Tự nhận diện 78 ngôn ngữ** | `tinyasr/tinylid.bin` | 3,70 MB | 4,24 MB | Apache-2.0 |
| **Nghe Tiếng Việt** *(dấu câu + viết hoa + số)* | `tinyasr/vi.tzf` | 35,09 MB | 39,27 MB | Apache-2.0 |
| **Nghe Tiếng Anh** *(+ Tây Ban Nha, Ý, Bồ Đào Nha)* | `tinyasr/en-es-it-pt.tzf` | 30,71 MB | 35,21 MB | Apache-2.0 |
| **Nghe Tiếng Trung** *(Giản thể & Phồn thể)* | `tinyasr/zh.tzf` | 35,52 MB | 47,54 MB | Apache-2.0 |
| **Nghe Tiếng Nhật** *(Kanji + Kana + dấu câu)* | `tinyasr/ja.tzf` | 36,97 MB | 41,30 MB | Apache-2.0 |
| **Nghe Tiếng Hàn** *(chống lặp từ)* | `tinyasr/ko.tzf` | 36,02 MB | 40,28 MB | Apache-2.0 |
| **Nghe Tiếng Pháp** *(+ Tiếng Đức)* | `tinyasr/fr-de.tzf` | 30,78 MB | 35,30 MB | Apache-2.0 |
| **Cộng toàn bộ lõi Nghe 6 NN (+4 NN châu Âu)** | **8 file TinyASR** | **`210,6 MB`** | **`245,2 MB`** | **Apache-2.0** |
| **Dịch 102 NN Gọn (Khuyên dùng)** | `hy-mt2-1.8b-gguf/Hy-MT3-1.8B-Q4_K_M.gguf` | 1.286 MB | 1.286 MB | Tencent Open |
| **Dịch 102 NN Chuẩn gốc GPU (Tùy chọn)** | `hy-mt2-1.8b-gguf/Hy-MT3-1.8B-Q8_0.gguf` | 1.820 MB | 1.820 MB | Tencent Open |

---

## ⚖️ So sánh Model: v2.0 `TinyASR` vs v1.1.8 (Đo thực tế)

### 1. Bộ Nhận dạng Giọng nói 6 Ngôn ngữ: `Telegram TinyASR` (v2.0) vs `sherpa-onnx` cũ (v1.1.8)

Đo trực tiếp trên **10 băng ghi âm hội thảo thực tế (`540 giây` — 9 phút)** thuộc đủ 6 ngôn ngữ (`VI`, `EN`, `JA`, `KO`, `ZH`, `FR`, chạy 100% trên CPU 4 luồng, `0 MB VRAM`):

| Tiêu chí | v1.1.8 (`BKAI + Moonshine v2 + Kroko`) | **v2.0 (`Telegram TinyASR` Pure Rust)** | Chênh lệch |
|---|---|---|---|
| **Tổng dung lượng 6 ngôn ngữ** | `667 MB` (7 thư mục ONNX) | **`246 MB`** *(tải về `211 MB`)* | **Nhẹ hơn 2,7× (-63%)** |
| **Ngôn ngữ tặng kèm miễn phí** | Không có | **+4 NN (`ES`, `IT`, `PT`, `DE`) + `TinyLID` 78 NN** | **Vượt trội** |
| **Tự động nhận diện ngôn ngữ nói** | Phải chọn tay từng ngôn ngữ | **`TinyLID` `10/10` (100%) trong `55–74 ms`** | **Tự động hoàn toàn** |
| **Dấu câu, viết hoa, chữ số (VI)** | Không có (ALL-CAPS, không chấm phẩy) | **Có sẵn tự nhiên** (*"Nghị định 136"*, *"Lê Công Thành"*, dấu `?` `,` `.`) | **Dịch sát nghĩa hơn** |
| **5 ngoại ngữ (EN/JA/KO/ZH/FR)** | Lỗi từ vựng học thuật, KO hay lặp chữ | **Thắng 5/5** (*Cooper Union, Harvard, RIBA, HQE, Agenda 21, 談笑*, `0` lỗi lặp KO) | **Chuẩn hơn rõ rệt** |
| **Tốc độ xử lý CPU (540s audio)** | ~20–42× realtime (tùy model) | **`31,6×` realtime** (`540s` trong `17,11s`, nạp `218–365 ms`) | **Nhanh & đồng đều** |
| **Kích thước bộ cài CPU `.exe`** | `10,08 MB` (lõi `31,9 MB`) | **`5,77 MB`** (lõi **`14,83 MB`**, `0` C++ ONNX) | **Giảm 43%** |
| **Bản quyền thương mại** | `CC BY-NC 4.0` (BKAI phi thương mại) | **`Apache-2.0` 100%** (tự do học thuật & thương mại) | **Sạch hoàn toàn** |

### 2. Dịch thuật 102 Ngôn ngữ: `Hy-MT3-1.8B Q4_K_M` vs `Q8_0` vs `Hybrid Google Cloud`

Đo trực tiếp trên **Intel i7-10700K · 16 GB RAM · NVIDIA GTX 1050 Ti (4 GB VRAM)** trên 8 câu hội thảo 6 ngôn ngữ 2 chiều:

| Tiêu chí | **GPU Vulkan `Q4_K_M`** *(Khuyên dùng)* | **GPU Vulkan `Q8_0`** | **CPU-Universal `Q4_K_M`** *(không card rời)* | **Hybrid Google Cloud** |
|---|---|---|---|---|
| **Tổng bộ model 6 NN (v2.0)** | **`1,50 GB`** (`TinyASR` + `Q4_K_M`) | `2,02 GB` (`TinyASR` + `Q8_0`) | **`1,50 GB`** | **`246 MB`** *(tải `211 MB`)* |
| **Chi phí / Internet** | **`0đ` · 100% Offline** | `0đ` · 100% Offline | `0đ` · 100% Offline | ~15–25k/buổi *(tự dự phòng Offline)* |
| **Tốc độ dịch TB (8 câu 6 NN)** | **`1,60s` (`25,9 tok/s`, max `41,8 tok/s`)** | `1,72s` (`22,6 tok/s`) | **`3,79s`** (`VI→EN`: **`2,76s`**) | **`0,15 – 0,31s`** |
| **VRAM / RAM thực đo** | **`2,68 GB` VRAM** *(nhẹ hơn Q8 `798 MB`)* | `3,47 GB` VRAM | `~1,92 GB` RAM · `0` VRAM | `~180 MB` RAM · `0` VRAM |
| **Chất lượng thuật ngữ** | **9,4 / 10** *(giữ chuẩn 100% BCR/FAR/cross-ventilation)* | **9,5 / 10** | **9,4 / 10** | **8,0 / 10** |

---

## ⚡ Tối ưu Phần cứng & Hiệu năng (Đo thực tế v2.0.0)

Kiểm thử thực tế trên **Intel i7-10700K · 16 GB RAM · NVIDIA GTX 1050 Ti (4 GB VRAM)** — Windows 11 x64:

| Hạng mục đo đạc | Kết quả thực tế v2.0.0 |
|---|---|
| Khởi động lạnh (Cold start) | **~1,1 – 1,5 ms** |
| RAM ở trạng thái chờ (Idle RSS) | **~11 – 13 MB** |
| Kích thước lõi & bộ cài **GPU Vulkan** | Lõi **`57,97 MB`** → bộ cài NSIS **`10,40 MB`** (0 DLL rời) |
| Kích thước lõi & bộ cài **CPU-Universal** | Lõi **`14,83 MB`** → bộ cài NSIS **`5,77 MB`** (**0 `vulkan-1.dll`**, 14 DLL gốc Windows) |
| Nạp lạnh bộ nghe `TinyASR` / `TinyLID` | `TinyLID`: **`28 ms`** · `TinyASR`: **`218 – 365 ms`** (CPU thuần, 0 VRAM) |
| Tốc độ nhận giọng `TinyASR` (6 ngôn ngữ) | **`31,6×` thời gian thực** trên 4 luồng CPU (`0%` tải GPU) |
| Độ trễ dịch Offline **Vulkan GPU** (`Hy-MT3 Q4_K_M`) | **`0,6 – 1,6s/câu`** (`25,9 – 41,8 tok/s`, VRAM `2,68 GB`) |
| Kiểm thử đơn vị (Unit tests) | **`48 / 48` PASS**, **0 cảnh báo biên dịch** |
| Tải đồng thời **100 điện thoại WebSocket** | Kết nối trong **`96 ms`**, phát phụ đề đủ 100 máy trong **`552 ms`**, đúng **3 lượt dịch** |

---

## 🚀 Hướng dẫn Cài đặt & Triển khai

### Cách 1: Cài đặt nhanh bằng file `.exe` (Khuyến nghị cho máy Windows)

1. Tải đúng bản cài đặt tại trang [GitHub Releases](https://github.com/niitbeo/dau-voice/releases/latest):

| Phiên bản | File cài đặt | Dung lượng | Dùng cho máy nào? |
|---|---|---:|---|
| **GPU Vulkan** | **`DAU-Voice-2.0.0-x64-setup.exe`** | **10,40 MB** | Máy có card rời NVIDIA/AMD hoặc Intel Iris Xe (dịch Offline `0,6–1,6s/câu`). |
| **CPU-Universal** | **`DAU-Voice-2.0.0-x64-CPU-setup.exe`** | **5,77 MB** | **Mọi laptop / PC hội trường không có card rời** (0 `vulkan-1.dll`, không bao giờ báo thiếu driver). |

2. Chạy bộ cài → `Next` → `Install` (không cần quyền Admin, mất ~5 giây).
3. Chạy 1 lần file **`Mo-Cong-QR-Firewall.bat`** (quyền Admin) để Windows Firewall mở cổng `18888` cho điện thoại quét QR trong mạng Wi-Fi LAN.
4. **Nạp Model AI chỉ trong 1 cú bấm (không cần USB nếu máy có mạng):**
   - Mở **DAU Voice** → bấm nút **Kho Model** trên thanh tiêu đề.
   - *(Chống đầy ổ C)* Nhập thư mục mới như `D:\DAU-Voice-Models` → bấm **Đổi thư mục**.
   - Bấm **Tải trọn bộ 6 NN** (`211 MB`) → tải thêm **`Hy-MT3 Q4_K_M`** (`1,26 GB`) nếu chạy 100% Offline, hoặc dán **Google Cloud API Key** trong tab **Cài đặt chung** nếu dùng chế độ Hybrid.
5. **Hoặc cài qua USB cho máy hội trường không có Internet:** Chạy `dist\Dong-goi-Model-6-Ngon-Ngu.ps1 -Profile CompactCPU -CreateArchive` (`1,50 GB`) rồi nháy đúp `Cai-Model-Vao-May-Moi.bat` trên máy mới.

### Cách 2: Biên dịch từ mã nguồn

#### Yêu cầu môi trường
- [Rust](https://rustup.rs/) (stable toolchain ≥ 1.85, hỗ trợ `edition = "2024"` cho `crates/tinyasr`)
- **Windows:** Visual Studio 2022 Build Tools (C++ workload + CMake + Ninja), `libclang`, và (tùy chọn) [Vulkan SDK](https://vulkan.lunarg.com/) để tăng tốc GPU.
- **Đóng gói Desktop Tauri v2:** [Node.js 18+](https://nodejs.org/).

#### Biên dịch lõi Rust Server
```powershell
# Windows x64 — Tăng tốc GPU Vulkan (NVIDIA / AMD / Intel)
$env:LLAMA_STATIC_CRT = "1"
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --features windows-vulkan
.\target\release\auravoice-rs.exe --port 18888

# Windows x64 — CPU thuần (không cần GPU rời, 0 vulkan-1.dll)
$env:LLAMA_STATIC_CRT = "1"
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release
.\target\release\auravoice-rs.exe --port 18888
```

```bash
# macOS (Apple Silicon Metal GPU)
cargo build --release
./target/release/auravoice-rs --port 18888
```

#### Chạy bộ Unit Test (48 tests)
```powershell
cargo test --release
```

#### Đóng gói Bộ cài Desktop Windows (Tauri v2 NSIS `.exe`)
```powershell
Copy-Item .\target\release\auravoice-rs.exe .\desktop-tauri\src-tauri\binaries\auravoice-rs-x86_64-pc-windows-msvc.exe
cd desktop-tauri
npm install
npx tauri build --bundles nsis
```
File cài đặt được xuất tại `desktop-tauri/src-tauri/target/release/bundle/nsis/DAU Voice_2.0.0_x64-setup.exe`.

### Chia sẻ ra Internet cho các phòng khác (Cloudflare Tunnel)
```powershell
cloudflared tunnel --url http://127.0.0.1:18888
```
Truy cập link `https://<domain>/rooms` để tạo phòng riêng cho từng hội thảo.

---

## 📁 Cấu trúc Dự án

```text
DAU-Voice/
├── crates/
│   └── tinyasr/           # Lõi nhận diện giọng nói 100% Pure Rust (Telegram TinyASR + TinyLID + Silero VAD · Apache-2.0)
├── src/
│   ├── main.rs            # Điểm khởi chạy Axum server & CLI flags (--port, --host, --admin-token)
│   ├── config.rs          # Cấu hình ngôn ngữ, StorageConfig (đổi ổ D:/E:), phát hiện model & dung lượng đĩa
│   ├── model_manager.rs   # Kho Model AI tải 1-Click từ Hugging Face (streaming + gzip + atomic .part + di chuyển ổ)
│   ├── room.rs            # SharedCore (GPU/TinyAsrPool/ModelManager dùng chung) & RoomManager (Đa phòng + PIN)
│   ├── server.rs          # HTTP API (/api/models/*, /api/rooms/*), WebSocket, QR & Export MD/SRT/CSV
│   ├── asr.rs             # TinyAsrPool, preflight, luồng nghe live, hotwords & 78-lang Auto-LID switching
│   ├── mt_local.rs        # Bộ dịch ngoại tuyến llama.cpp (Hy-MT3-1.8B Vulkan/Metal/CPU + Q4/Q8 hot-swap)
│   ├── mt_cloud.rs        # Bộ dịch Google Cloud Translate v2 (HTTP/2 pool + auto retry + failover offline)
│   ├── google_stt.rs      # Nhận diện giọng nói Google Cloud STT (gRPC Streaming + REST fallback)
│   ├── refiner.rs         # Lọc nói lắp, chuẩn hóa học thuật Pass-2 & bộ nhớ từ vựng phiên họp
│   ├── stabilizer.rs      # Anti-Dangling Clause Committer & Local Agreement Stabilizer
│   ├── audio.rs           # Thu âm WASAPI Loopback / CoreAudio & bộ lấy mẫu 16 kHz liên tục
│   ├── ui.rs              # Giao diện Studio chính (Kho Model AI + Auto-LID + AudioWorkletNode + Multi-Room)
│   ├── rooms.html         # Sảnh Quản lý Phiên dịch Đa phòng (/rooms)
│   ├── overlay.html       # Màn hình Chiếu LED / TV 4 bố cục (/overlay)
│   └── audience.html      # Giao diện Khán giả Di động tối ưu 100+ kết nối (/audience)
├── desktop-tauri/         # Ứng dụng Desktop Tauri v2 (System Tray + bảo vệ phòng đang chạy + Job Object + NSIS)
├── dist/                  # Script đóng gói USB (v2.0), Mo-Cong-QR-Firewall.bat & Hướng dẫn cài đặt
├── docs/screenshots/      # Ảnh chụp giao diện thực tế
└── NOTICE.md              # Ghi công tác giả & bản quyền mã nguồn mở (Apache-2.0 / MIT)
```

---

## 🔒 Bảo mật & Riêng tư

- **Khóa điều hành từ xa mặc định (`Admin Token` CSPRNG):** Cả bản Desktop Tauri v2 lẫn lõi CLI tự sinh mã quản trị ngẫu nhiên 32 ký tự hex ở mỗi lần khởi chạy (lưu phiên bằng cookie `HttpOnly; SameSite=Lax`, tự xóa khỏi thanh địa chỉ). Điện thoại khán giả trên Wi-Fi hội trường hay khách từ Cloudflare Tunnel chỉ xem được `/audience` (bị chặn `HTTP 403` nếu truy cập `/`, `/rooms`, `/api/*`).
- **Kho Model an toàn tuyệt đối:** Chỉ tải từ danh sách URL Hugging Face cố định đã kiểm duyệt (`MODEL_CATALOG`, không nhận URL tùy ý chống SSRF); chặn đường dẫn mạng UNC (`\\...`), traversal (`..`) và thư mục hệ thống Windows (`C:\Windows`, `C:\Program Files`) khi đổi ổ lưu.
- **Bảo vệ đa tầng:** Kiểm tra `Same-Origin`, chống dò mã PIN chủ tọa (`HTTP 429`), chống XSS & CSV Formula Injection, và tự dọn sạch lõi AI nền qua Windows Job Object (`KILL_ON_JOB_CLOSE`). Xem thêm [NOTICE.md](NOTICE.md).

---

<div align="center">
  Phát triển cho <b>Đại học Kiến trúc Đà Nẵng (DAU)</b> · Xây dựng trên nền 100% Pure Rust, Telegram TinyASR, Tauri v2 & llama.cpp
</div>
