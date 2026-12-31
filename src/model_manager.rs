use crate::config::{validate_custom_models_dir, DiscoveredModels, StorageConfig};
use anyhow::{anyhow, Result};
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use serde::Serialize;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Curated, strictly-allowlisted official Hugging Face model catalog (zero arbitrary URL SSRF).
#[derive(Debug, Clone, Serialize)]
pub struct CatalogItem {
    pub id: &'static str,
    pub group: &'static str, // "asr" | "mt"
    pub title_vi: &'static str,
    pub subtitle_vi: &'static str,
    pub url: &'static str,
    /// Relative path inside `models_root` (e.g. "tinyasr/vi.tzf").
    pub rel_path: &'static str,
    pub gzipped: bool,
    pub download_mb: f64,
    pub disk_mb: f64,
    pub required_for_core6: bool,
}

pub const MODEL_CATALOG: &[CatalogItem] = &[
    CatalogItem {
        id: "tinyasr-vad",
        group: "asr",
        title_vi: "Lọc tiếng ồn & Ngắt câu (Silero VAD)",
        subtitle_vi: "Bắt buộc cho tất cả ngôn ngữ nghe Offline",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/silero_vad.onnx.gz",
        rel_path: "tinyasr/silero_vad.onnx",
        gzipped: true,
        download_mb: 1.85,
        disk_mb: 2.10,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-lid",
        group: "asr",
        title_vi: "Tự động nhận diện 78 ngôn ngữ (TinyLID)",
        subtitle_vi: "Tự biết diễn giả đang nói tiếng Việt/Anh/Nhật/Hàn/Trung/Pháp",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/tinylid.bin.gz",
        rel_path: "tinyasr/tinylid.bin",
        gzipped: true,
        download_mb: 3.70,
        disk_mb: 4.24,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-vi",
        group: "asr",
        title_vi: "Nghe Tiếng Việt (TinyASR VI)",
        subtitle_vi: "Có sẵn dấu câu, viết hoa, chữ số & thuật ngữ chuyên ngành",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/vi.tzf.gz",
        rel_path: "tinyasr/vi.tzf",
        gzipped: true,
        download_mb: 35.09,
        disk_mb: 39.27,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-en",
        group: "asr",
        title_vi: "Nghe Tiếng Anh (+ Tây Ban Nha, Ý, Bồ Đào Nha)",
        subtitle_vi: "1 file duy nhất phủ 4 ngôn ngữ Âu – Mỹ",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/en-es-it-pt.tzf.gz",
        rel_path: "tinyasr/en-es-it-pt.tzf",
        gzipped: true,
        download_mb: 30.71,
        disk_mb: 35.21,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-zh",
        group: "asr",
        title_vi: "Nghe Tiếng Trung (Giản thể & Phồn thể)",
        subtitle_vi: "Bắt chuẩn cả tên riêng tiếng Anh xen tiếng Trung",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/zh.tzf.gz",
        rel_path: "tinyasr/zh.tzf",
        gzipped: true,
        download_mb: 35.52,
        disk_mb: 47.54,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-ja",
        group: "asr",
        title_vi: "Nghe Tiếng Nhật (Kanji + Kana)",
        subtitle_vi: "Tự điền dấu câu Nhật chuẩn hội nghị",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/ja.tzf.gz",
        rel_path: "tinyasr/ja.tzf",
        gzipped: true,
        download_mb: 36.97,
        disk_mb: 41.30,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-ko",
        group: "asr",
        title_vi: "Nghe Tiếng Hàn",
        subtitle_vi: "Không lặp chữ, chuẩn hội thảo học thuật",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/ko.tzf.gz",
        rel_path: "tinyasr/ko.tzf",
        gzipped: true,
        download_mb: 36.02,
        disk_mb: 40.28,
        required_for_core6: true,
    },
    CatalogItem {
        id: "tinyasr-fr",
        group: "asr",
        title_vi: "Nghe Tiếng Pháp (+ Tiếng Đức)",
        subtitle_vi: "1 file duy nhất phủ cả Pháp & Đức",
        url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/fr-de.tzf.gz",
        rel_path: "tinyasr/fr-de.tzf",
        gzipped: true,
        download_mb: 30.78,
        disk_mb: 35.30,
        required_for_core6: true,
    },
    CatalogItem {
        id: "hymt3-q4",
        group: "mt",
        title_vi: "Dịch Offline 102 NN — Hy-MT3 1.8B Gọn (Q4_K_M)",
        subtitle_vi: "Khuyên dùng: nhẹ 1,26 GB, chạy nhanh trên cả laptop không card rời",
        url: "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/main/Hy-MT3-1.8B-Q4_K_M.gguf",
        rel_path: "hy-mt2-1.8b-gguf/Hy-MT3-1.8B-Q4_K_M.gguf",
        gzipped: false,
        download_mb: 1286.0,
        disk_mb: 1286.0,
        required_for_core6: false,
    },
    CatalogItem {
        id: "hymt3-q8",
        group: "mt",
        title_vi: "Dịch Offline 102 NN — Hy-MT3 1.8B Chuẩn gốc (Q8_0)",
        subtitle_vi: "Chất lượng tối đa cho PC có card đồ họa rời ≥ 4 GB VRAM",
        url: "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/main/Hy-MT3-1.8B-Q8_0.gguf",
        rel_path: "hy-mt2-1.8b-gguf/Hy-MT3-1.8B-Q8_0.gguf",
        gzipped: false,
        download_mb: 1820.1,
        disk_mb: 1820.1,
        required_for_core6: false,
    },
];

pub fn find_catalog_item(id: &str) -> Option<&'static CatalogItem> {
    MODEL_CATALOG.iter().find(|c| c.id == id)
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub id: String,
    pub state: String, // "queued" | "downloading" | "extracting" | "done" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelItemStatus {
    pub id: &'static str,
    pub group: &'static str,
    pub title_vi: &'static str,
    pub subtitle_vi: &'static str,
    pub download_mb: f64,
    pub disk_mb: f64,
    pub required_for_core6: bool,
    pub installed: bool,
    pub actual_mb: f64,
    pub progress: Option<DownloadProgress>,
}

pub struct ModelManager {
    jobs: RwLock<HashMap<String, DownloadProgress>>,
    client: reqwest::Client,
}

impl ModelManager {
    pub fn new() -> Arc<Self> {
        let client = reqwest::Client::builder()
            .user_agent("DAU-Voice/2.0.0")
            .connect_timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Arc::new(Self {
            jobs: RwLock::new(HashMap::new()),
            client,
        })
    }

    pub async fn status_list(&self, models: &DiscoveredModels) -> Vec<ModelItemStatus> {
        let jobs = self.jobs.read().await;
        MODEL_CATALOG
            .iter()
            .map(|c| {
                let target = models.models_root.join(c.rel_path);
                let meta = std::fs::metadata(&target).ok();
                let installed = meta.as_ref().map(|m| m.is_file() && m.len() > 10_000).unwrap_or(false);
                let actual_mb = meta
                    .map(|m| (m.len() as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0)
                    .unwrap_or(0.0);
                ModelItemStatus {
                    id: c.id,
                    group: c.group,
                    title_vi: c.title_vi,
                    subtitle_vi: c.subtitle_vi,
                    download_mb: c.download_mb,
                    disk_mb: c.disk_mb,
                    required_for_core6: c.required_for_core6,
                    installed,
                    actual_mb,
                    progress: jobs.get(c.id).cloned(),
                }
            })
            .collect()
    }

    pub async fn any_downloading(&self) -> bool {
        self.jobs
            .read()
            .await
            .values()
            .any(|p| p.state == "queued" || p.state == "downloading" || p.state == "extracting")
    }

    /// Enqueue one or more curated catalog IDs (or `"pack-6-langs"` for all 8 core TinyASR files)
    /// to download sequentially in the background, invoking `on_complete` after each file finishes.
    pub async fn start_downloads<F>(
        self: &Arc<Self>,
        ids: Vec<String>,
        models_root: PathBuf,
        on_complete: F,
    ) -> Result<Vec<String>>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let mut resolved: Vec<&'static CatalogItem> = Vec::new();
        for raw_id in ids {
            if raw_id == "pack-6-langs" {
                for item in MODEL_CATALOG.iter().filter(|c| c.required_for_core6) {
                    if !resolved.iter().any(|x| x.id == item.id) {
                        resolved.push(item);
                    }
                }
            } else if let Some(item) = find_catalog_item(&raw_id) {
                if !resolved.iter().any(|x| x.id == item.id) {
                    resolved.push(item);
                }
            } else {
                return Err(anyhow!("Mã model không hợp lệ: {raw_id}"));
            }
        }
        if resolved.is_empty() {
            return Err(anyhow!("Chưa chọn model nào để tải."));
        }

        // Skip already active downloads
        let mut to_run: Vec<&'static CatalogItem> = Vec::new();
        {
            let mut guard = self.jobs.write().await;
            for item in resolved {
                let busy = guard
                    .get(item.id)
                    .map(|p| p.state == "queued" || p.state == "downloading" || p.state == "extracting")
                    .unwrap_or(false);
                if busy {
                    continue;
                }
                guard.insert(
                    item.id.to_string(),
                    DownloadProgress {
                        id: item.id.to_string(),
                        state: "queued".to_string(),
                        downloaded_bytes: 0,
                        total_bytes: (item.download_mb * 1024.0 * 1024.0) as u64,
                        percent: 0.0,
                        message: "Đang chờ tải...".to_string(),
                    },
                );
                to_run.push(item);
            }
        }

        let started_ids: Vec<String> = to_run.iter().map(|i| i.id.to_string()).collect();
        if to_run.is_empty() {
            return Ok(started_ids);
        }

        let mgr = self.clone();
        let cb = Arc::new(on_complete);
        tokio::spawn(async move {
            for item in to_run {
                let res = mgr.download_one(item, &models_root).await;
                match res {
                    Ok(()) => {
                        let mut g = mgr.jobs.write().await;
                        if let Some(p) = g.get_mut(item.id) {
                            p.state = "done".to_string();
                            p.percent = 100.0;
                            p.message = "Đã tải xong & sẵn sàng!".to_string();
                        }
                        drop(g);
                        cb();
                    }
                    Err(e) => {
                        tracing::warn!("Model download failed ({}): {e}", item.id);
                        let mut g = mgr.jobs.write().await;
                        g.insert(
                            item.id.to_string(),
                            DownloadProgress {
                                id: item.id.to_string(),
                                state: "error".to_string(),
                                downloaded_bytes: 0,
                                total_bytes: 0,
                                percent: 0.0,
                                message: format!("Lỗi tải: {e}"),
                            },
                        );
                    }
                }
            }
        });

        Ok(started_ids)
    }

    async fn download_one(&self, item: &'static CatalogItem, models_root: &Path) -> Result<()> {
        let final_path = models_root.join(item.rel_path);
        if let Some(parent) = final_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let part_path = final_path.with_extension(if item.gzipped { "gz.part" } else { "part" });

        {
            let mut g = self.jobs.write().await;
            g.insert(
                item.id.to_string(),
                DownloadProgress {
                    id: item.id.to_string(),
                    state: "downloading".to_string(),
                    downloaded_bytes: 0,
                    total_bytes: (item.download_mb * 1024.0 * 1024.0) as u64,
                    percent: 0.0,
                    message: "Đang kết nối máy chủ Hugging Face...".to_string(),
                },
            );
        }

        let resp = self
            .client
            .get(item.url)
            .send()
            .await
            .map_err(|e| anyhow!("Không kết nối được Hugging Face: {e}"))?;
        if !resp.status().is_success() {
            return Err(anyhow!("HTTP {}", resp.status()));
        }
        let total = resp
            .content_length()
            .unwrap_or((item.download_mb * 1024.0 * 1024.0) as u64);

        let mut file = std::fs::File::create(&part_path)?;
        let mut downloaded: u64 = 0;
        let mut stream = resp.bytes_stream();
        let mut last_tick = std::time::Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| anyhow!("Đứt mạng giữa chừng: {e}"))?;
            file.write_all(&chunk)?;
            downloaded += chunk.len() as u64;
            if last_tick.elapsed().as_millis() >= 250 || downloaded >= total {
                last_tick = std::time::Instant::now();
                let pct = if total > 0 {
                    ((downloaded as f64 / total as f64) * 100.0).min(99.0)
                } else {
                    0.0
                };
                let mut g = self.jobs.write().await;
                if let Some(p) = g.get_mut(item.id) {
                    p.state = "downloading".to_string();
                    p.downloaded_bytes = downloaded;
                    p.total_bytes = total;
                    p.percent = (pct * 10.0).round() / 10.0;
                    p.message = format!(
                        "Đang tải {:.1} / {:.1} MB",
                        downloaded as f64 / (1024.0 * 1024.0),
                        total as f64 / (1024.0 * 1024.0)
                    );
                }
            }
        }
        file.flush()?;
        drop(file);

        if item.gzipped {
            {
                let mut g = self.jobs.write().await;
                if let Some(p) = g.get_mut(item.id) {
                    p.state = "extracting".to_string();
                    p.percent = 99.0;
                    p.message = "Đang giải nén model...".to_string();
                }
            }
            let src = part_path.clone();
            let dst_tmp = final_path.with_extension("extract.part");
            let dst = final_path.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                let gz_file = std::fs::File::open(&src)?;
                let mut decoder = GzDecoder::new(std::io::BufReader::new(gz_file));
                let mut out = std::io::BufWriter::new(std::fs::File::create(&dst_tmp)?);
                std::io::copy(&mut decoder, &mut out)?;
                out.flush()?;
                drop(out);
                let _ = std::fs::remove_file(&src);
                if dst.exists() {
                    let _ = std::fs::remove_file(&dst);
                }
                std::fs::rename(&dst_tmp, &dst)?;
                Ok(())
            })
            .await
            .map_err(|e| anyhow!("Lỗi giải nén: {e}"))??;
        } else {
            if final_path.exists() {
                let _ = std::fs::remove_file(&final_path);
            }
            std::fs::rename(&part_path, &final_path)?;
        }

        Ok(())
    }

    pub async fn delete_model(&self, id: &str, models_root: &Path) -> Result<()> {
        let item = find_catalog_item(id).ok_or_else(|| anyhow!("Mã model không hợp lệ: {id}"))?;
        let target = models_root.join(item.rel_path);
        if target.is_file() {
            std::fs::remove_file(&target)?;
        }
        self.jobs.write().await.remove(id);
        Ok(())
    }
}

/// Safely change the custom models storage directory (e.g. `D:\DAU-Voice-Models`) and optionally
/// migrate existing `tinyasr` and `hy-mt2-1.8b-gguf` subdirectories to the new location.
pub fn change_models_storage_dir(
    cache_root: &Path,
    old_models_root: &Path,
    new_dir_str: &str,
    move_existing: bool,
) -> Result<(PathBuf, usize)> {
    let new_dir = validate_custom_models_dir(new_dir_str)?;
    std::fs::create_dir_all(&new_dir)
        .map_err(|e| anyhow!("Không thể tạo thư mục '{}': {e}", new_dir.display()))?;

    // Verify write permission with a quick probe file
    let probe = new_dir.join(".dau_voice_write_test");
    std::fs::write(&probe, b"ok")
        .map_err(|e| anyhow!("Không có quyền ghi vào thư mục '{}': {e}", new_dir.display()))?;
    let _ = std::fs::remove_file(&probe);

    let mut moved_files = 0usize;
    if move_existing && old_models_root != new_dir && old_models_root.is_dir() {
        for sub in ["tinyasr", "hy-mt2-1.8b-gguf", "hy-mt3-1.8b-gguf"] {
            let src_sub = old_models_root.join(sub);
            if !src_sub.is_dir() {
                continue;
            }
            let dst_sub = new_dir.join(sub);
            std::fs::create_dir_all(&dst_sub)?;
            for entry in std::fs::read_dir(&src_sub)?.flatten() {
                let sp = entry.path();
                if !sp.is_file() {
                    continue;
                }
                let dp = dst_sub.join(entry.file_name());
                let src_len = std::fs::metadata(&sp)?.len();
                if dp.is_file() && std::fs::metadata(&dp).map(|m| m.len() == src_len).unwrap_or(false) {
                    continue;
                }
                if std::fs::rename(&sp, &dp).is_err() {
                    std::fs::copy(&sp, &dp)?;
                    if std::fs::metadata(&dp)?.len() == src_len {
                        let _ = std::fs::remove_file(&sp);
                    }
                }
                moved_files += 1;
            }
        }
    }

    let mut cfg = StorageConfig::load(cache_root);
    cfg.models_dir = Some(new_dir.to_string_lossy().to_string());
    cfg.save(cache_root)?;
    Ok((new_dir, moved_files))
}
