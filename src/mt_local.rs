use crate::config::find_lang;
use crate::stabilizer::WordStreamBuffer;
use anyhow::{anyhow, Context, Result};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use serde::Serialize;
use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const MT_N_CTX: u32 = 2048;
const MT_N_BATCH: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtPriority {
    Pass1 = 0,
    Fanout = 1,
    Pass2 = 2,
    Preview = 3,
    Backfill = 4,
}

impl MtPriority {
    fn idx(self) -> usize {
        self as usize
    }

    fn cap(self) -> usize {
        match self {
            Self::Pass1 => 16,
            Self::Fanout => 24, // Support 4-5 rapid consecutive sentences across 5+ QR audience languages without dropping subtitles
            Self::Pass2 => 8,
            Self::Preview => 1, // Always keep only the latest preview
            Self::Backfill => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalMtFlavor {
    GemmaX2,
    HyMt2,
    HyMt3,
    HyMt7B,
}

impl MetalMtFlavor {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Self::GemmaX2 => "Apple Metal GPU (GemmaX2-28-2B Q4_K_M)",
                Self::HyMt2 => "Apple Metal GPU (Hy-MT2-1.8B)",
                Self::HyMt3 => "Apple Metal GPU (Hy-MT3-1.8B Q8_0 • 102 NN)",
                Self::HyMt7B => "Apple Metal GPU (Hy-MT 7B)",
            }
        }
        #[cfg(all(not(target_os = "macos"), feature = "windows-vulkan"))]
        {
            match self {
                Self::GemmaX2 => "Vulkan GPU (GemmaX2-28-2B Q4_K_M)",
                Self::HyMt2 => "Vulkan GPU (Hy-MT2-1.8B)",
                Self::HyMt3 => "Vulkan GPU (Hy-MT3-1.8B Q8_0 • 102 NN)",
                Self::HyMt7B => "Vulkan GPU (Hy-MT 7B)",
            }
        }
        #[cfg(all(not(target_os = "macos"), not(feature = "windows-vulkan")))]
        {
            match self {
                Self::GemmaX2 => "Local Offline (GemmaX2-28-2B Q4_K_M)",
                Self::HyMt2 => "Local Offline (Hy-MT2-1.8B)",
                Self::HyMt3 => "Local Offline (Hy-MT3-1.8B Q8_0 • 102 NN)",
                Self::HyMt7B => "Local Offline (Hy-MT 7B)",
            }
        }
    }

    pub fn supports_lang(self, code: &str) -> bool {
        match self {
            // Hy-MT3 natively supports 102 languages (VI/EN/ZH/FR/JA/KO + Lao/Khmer)
            Self::GemmaX2 | Self::HyMt3 => true,
            Self::HyMt2 | Self::HyMt7B => metal_supports_lang(code),
        }
    }

    pub fn supports_pair(self, src_lang: &str, tgt_lang: &str) -> bool {
        self.supports_lang(src_lang) && self.supports_lang(tgt_lang)
    }
}

pub fn infer_quant_tag(path: &std::path::Path) -> &'static str {
    let low = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if low.contains("q8_0") {
        "Q8_0"
    } else if low.contains("q6_k") {
        "Q6_K"
    } else if low.contains("q5_k_m") {
        "Q5_K_M"
    } else if low.contains("q4_k_m") {
        "Q4_K_M"
    } else if low.contains("iq4_xs") {
        "IQ4_XS"
    } else if low.contains("q4_0") {
        "Q4_0"
    } else {
        "GGUF"
    }
}

pub fn format_model_label(flavor: MetalMtFlavor, path: &std::path::Path) -> String {
    let q = infer_quant_tag(path);
    #[cfg(target_os = "macos")]
    let prefix = "Apple Metal GPU";
    #[cfg(all(not(target_os = "macos"), feature = "windows-vulkan"))]
    let prefix = "Vulkan GPU";
    #[cfg(all(not(target_os = "macos"), not(feature = "windows-vulkan")))]
    let prefix = "Local Offline CPU";

    match flavor {
        MetalMtFlavor::GemmaX2 => format!("{prefix} (GemmaX2-28-2B {q})"),
        MetalMtFlavor::HyMt2 => format!("{prefix} (Hy-MT2-1.8B {q})"),
        MetalMtFlavor::HyMt3 => format!("{prefix} (Hy-MT3-1.8B {q} • 102 NN)"),
        MetalMtFlavor::HyMt7B => format!("{prefix} (Hy-MT 7B {q})"),
    }
}

pub fn infer_flavor_from_path(path: &std::path::Path) -> MetalMtFlavor {
    let low = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if low.contains("gemmax") {
        MetalMtFlavor::GemmaX2
    } else if low.contains("7b") {
        MetalMtFlavor::HyMt7B
    } else if low.contains("mt3") {
        MetalMtFlavor::HyMt3
    } else {
        MetalMtFlavor::HyMt2
    }
}

#[allow(dead_code)]
fn infer_src_lang(text: &str) -> &'static str {
    let has_vi_diacritics = text.chars().any(|c| {
        matches!(
            c,
            'ă' | 'Ă' | 'â' | 'Â' | 'đ' | 'Đ' | 'ê' | 'Ê' | 'ô' | 'Ô' | 'ơ' | 'Ơ' | 'ư' | 'Ư'
                | 'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ'
                | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ'
                | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị'
                | 'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ'
                | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' | 'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ'
                | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ'
        )
    });
    if has_vi_diacritics {
        "vie_Latn"
    } else {
        "eng_Latn"
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MetalTranslationResult {
    pub translation: String,
    pub first_token_ms: f64,
    pub total_ms: f64,
    pub tokens: usize,
    pub tok_per_sec: f64,
    pub backend: String,
}

struct MtRequest {
    text: String,
    src_lang: String,
    tgt_lang: String,
    glossary: Vec<(String, String)>,
    context_prev: Vec<String>,
    domain_hint: String,
    token_tx: Option<mpsc::UnboundedSender<String>>,
    cancel_gen: Option<(Arc<AtomicU64>, u64)>,
    reply: oneshot::Sender<Result<MetalTranslationResult>>,
}

struct MtQueueState {
    lanes: [VecDeque<MtRequest>; 5],
    closed: bool,
}

struct MtQueue {
    state: Mutex<MtQueueState>,
    cv: Condvar,
}

impl MtQueue {
    fn new() -> Self {
        Self {
            state: Mutex::new(MtQueueState {
                lanes: std::array::from_fn(|_| VecDeque::new()),
                closed: false,
            }),
            cv: Condvar::new(),
        }
    }

    fn push(&self, priority: MtPriority, req: MtRequest) -> Result<()> {
        let mut g = self
            .state
            .lock()
            .map_err(|_| anyhow!("Local MT queue mutex poisoned"))?;
        if g.closed {
            return Err(anyhow!("Local MT worker queue closed"));
        }
        let lane = &mut g.lanes[priority.idx()];
        let cap = priority.cap();
        while lane.len() >= cap {
            if let Some(evicted) = lane.pop_front() {
                drop(evicted.token_tx);
                let _ = evicted
                    .reply
                    .send(Err(anyhow!("Local MT request superseded or queue full")));
            }
        }
        lane.push_back(req);
        self.cv.notify_one();
        Ok(())
    }

    fn pop_blocking(&self) -> Option<MtRequest> {
        let mut g = self.state.lock().ok()?;
        loop {
            for lane in &mut g.lanes {
                while let Some(req) = lane.pop_front() {
                    if is_cancelled(req.cancel_gen.as_ref()) {
                        drop(req.token_tx);
                        let _ = req.reply.send(Err(anyhow!("Cancelled stale MT request")));
                        continue;
                    }
                    return Some(req);
                }
            }
            if g.closed {
                return None;
            }
            g = self.cv.wait(g).ok()?;
        }
    }

    fn close(&self) {
        if let Ok(mut g) = self.state.lock() {
            g.closed = true;
            for lane in &mut g.lanes {
                while let Some(req) = lane.pop_front() {
                    drop(req.token_tx);
                    let _ = req
                        .reply
                        .send(Err(anyhow!("Model dịch đang được tải lại / chuyển đổi")));
                }
            }
            self.cv.notify_all();
        }
    }
}

fn is_cancelled(cancel_gen: Option<&(Arc<AtomicU64>, u64)>) -> bool {
    cancel_gen
        .map(|(gen_ref, expected)| gen_ref.load(Ordering::Relaxed) != *expected)
        .unwrap_or(false)
}

/// In-process local GGUF translator powered by `llama-cpp-2` (`Hy-MT2-1.8B`, `GemmaX2-28-2B`, or `HY-MT1.5-7B`).
/// Uses a bounded priority queue (Pass1 > Fanout > Pass2 > Preview > Backfill) with pre-execution
/// and per-token cancellation so stale previews never stall live conference translation.
#[derive(Clone)]
pub struct MetalMtEngine {
    queue: Arc<MtQueue>,
    loaded: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    flavor: MetalMtFlavor,
    display_label: Arc<String>,
    model_path: Arc<PathBuf>,
}

static SHARED_LLAMA_BACKEND: std::sync::OnceLock<std::result::Result<LlamaBackend, String>> =
    std::sync::OnceLock::new();

fn shared_llama_backend() -> Result<&'static LlamaBackend> {
    let res = SHARED_LLAMA_BACKEND.get_or_init(|| {
        LlamaBackend::init().map_err(|e| format!("LlamaBackend::init failed: {e}"))
    });
    match res {
        Ok(b) => Ok(b),
        Err(e) => Err(anyhow!("{e}")),
    }
}

impl MetalMtEngine {
    #[allow(dead_code)]
    pub fn spawn(model_path: PathBuf) -> Self {
        let flavor = infer_flavor_from_path(&model_path);
        Self::spawn_with_flavor(model_path, flavor)
    }

    pub fn spawn_with_flavor(model_path: PathBuf, flavor: MetalMtFlavor) -> Self {
        let queue = Arc::new(MtQueue::new());
        let queue_bg = queue.clone();
        let loaded = Arc::new(AtomicBool::new(false));
        let loaded_clone = loaded.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let failed_clone = failed.clone();
        let display_label = Arc::new(format_model_label(flavor, &model_path));
        let label_bg = display_label.clone();
        let saved_path = Arc::new(model_path.clone());

        std::thread::Builder::new()
            .name(format!("auravoice-mt-{:?}", flavor).to_lowercase())
            .spawn(move || {
                // Keep worker alive with retry cooldown instead of exiting permanently on load error.
                let mut model_opt: Option<LlamaModel> = None;
                let mut last_fail_at: Option<Instant> = None;

                while let Some(req) = queue_bg.pop_blocking() {
                    if is_cancelled(req.cancel_gen.as_ref()) {
                        drop(req.token_tx);
                        let _ = req.reply.send(Err(anyhow!("Cancelled stale MT request")));
                        continue;
                    }

                    // Lazy-load model on first request (preserving <2ms cold start)
                    if model_opt.is_none() {
                        if let Some(t_fail) = last_fail_at {
                            if t_fail.elapsed() < Duration::from_secs(30) {
                                drop(req.token_tx);
                                let _ = req.reply.send(Err(anyhow!(
                                    "Model {} đang tạm nghỉ sau lỗi nạp gần đây",
                                    label_bg
                                )));
                                continue;
                            }
                        }
                        let t_load = Instant::now();
                        tracing::info!(
                            "Loading {} from {}",
                            label_bg,
                            model_path.display()
                        );
                        let backend = match shared_llama_backend() {
                            Ok(b) => b,
                            Err(e) => {
                                failed_clone.store(true, Ordering::SeqCst);
                                last_fail_at = Some(Instant::now());
                                drop(req.token_tx);
                                let _ = req.reply.send(Err(e));
                                continue;
                            }
                        };
                        #[cfg(any(
                            target_os = "macos",
                            feature = "windows-vulkan",
                            feature = "windows-cuda"
                        ))]
                        let n_gpu_layers: u32 = 99;
                        #[cfg(not(any(
                            target_os = "macos",
                            feature = "windows-vulkan",
                            feature = "windows-cuda"
                        )))]
                        let n_gpu_layers: u32 = 0;

                        let mparams = LlamaModelParams::default().with_n_gpu_layers(n_gpu_layers);
                        match LlamaModel::load_from_file(backend, &model_path, &mparams) {
                            Ok(m) => {
                                tracing::info!(
                                    "{} loaded in {:.0} ms ({:.1} MB, gpu_layers={})",
                                    label_bg,
                                    t_load.elapsed().as_secs_f64() * 1000.0,
                                    m.size() as f64 / (1024.0 * 1024.0),
                                    n_gpu_layers
                                );
                                failed_clone.store(false, Ordering::SeqCst);
                                loaded_clone.store(true, Ordering::SeqCst);
                                model_opt = Some(m);
                            }
                            Err(e) => {
                                tracing::error!("Không nạp được GGUF ({}): {e}", label_bg);
                                failed_clone.store(true, Ordering::SeqCst);
                                last_fail_at = Some(Instant::now());
                                drop(req.token_tx);
                                let _ = req.reply.send(Err(anyhow!(
                                    "Không nạp được GGUF ({}): {e}",
                                    label_bg
                                )));
                                continue;
                            }
                        }
                    }

                    let backend = match shared_llama_backend() {
                        Ok(b) => b,
                        Err(e) => {
                            drop(req.token_tx);
                            let _ = req.reply.send(Err(e));
                            continue;
                        }
                    };
                    let ctx_failed_err: Option<String> = {
                        let model = model_opt.as_ref().unwrap();
                        #[cfg(any(
                            target_os = "macos",
                            feature = "windows-vulkan",
                            feature = "windows-cuda"
                        ))]
                        let max_threads = 8usize;
                        #[cfg(not(any(
                            target_os = "macos",
                            feature = "windows-vulkan",
                            feature = "windows-cuda"
                        )))]
                        let max_threads = 6usize;

                        let n_threads = std::thread::available_parallelism()
                            .map(|n| (n.get() / 2).clamp(2, max_threads) as i32)
                            .unwrap_or(4);
                        let ctx_params = LlamaContextParams::default()
                            .with_n_ctx(NonZeroU32::new(MT_N_CTX))
                            .with_n_batch(MT_N_BATCH as u32)
                            .with_n_threads(n_threads)
                            .with_n_threads_batch(n_threads);
                        match model.new_context(backend, ctx_params) {
                            Ok(mut ctx) => {
                                // Process current request and keep reusing this warm context for all subsequent requests
                                let mut cur_req = Some(req);
                                while let Some(r) =
                                    cur_req.take().or_else(|| queue_bg.pop_blocking())
                                {
                                    let MtRequest {
                                        text,
                                        src_lang,
                                        tgt_lang,
                                        glossary,
                                        context_prev,
                                        domain_hint,
                                        token_tx,
                                        cancel_gen,
                                        reply,
                                    } = r;
                                    let res = run_metal_translation(
                                        flavor,
                                        &label_bg,
                                        model,
                                        &mut ctx,
                                        &text,
                                        &src_lang,
                                        &tgt_lang,
                                        &glossary,
                                        &context_prev,
                                        &domain_hint,
                                        token_tx.as_ref(),
                                        cancel_gen.as_ref(),
                                    );
                                    drop(token_tx);
                                    let _ = reply.send(res);
                                }
                                None
                            }
                            Err(e) => {
                                let msg = e.to_string();
                                drop(req.token_tx);
                                let _ = req.reply.send(Err(anyhow!("new_context failed: {msg}")));
                                Some(msg)
                            }
                        }
                    };
                    if let Some(err_str) = ctx_failed_err {
                        tracing::error!("new_context failed ({}): {err_str}", label_bg);
                        failed_clone.store(true, Ordering::SeqCst);
                        loaded_clone.store(false, Ordering::SeqCst);
                        model_opt = None;
                        last_fail_at = Some(Instant::now());
                        continue;
                    }
                    break;
                }
            })
            .expect("spawn local mt thread");

        Self {
            queue,
            loaded,
            failed,
            flavor,
            display_label,
            model_path: saved_path,
        }
    }

    pub fn model_path(&self) -> &std::path::Path {
        self.model_path.as_path()
    }

    pub fn shutdown(&self) {
        self.queue.close();
    }

    pub fn flavor(&self) -> MetalMtFlavor {
        self.flavor
    }

    pub fn label(&self) -> &str {
        self.display_label.as_str()
    }

    #[allow(dead_code)]
    pub fn supports_lang(&self, code: &str) -> bool {
        self.flavor.supports_lang(code)
    }

    pub fn supports_pair(&self, src_lang: &str, tgt_lang: &str) -> bool {
        self.flavor.supports_pair(src_lang, tgt_lang)
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.load(Ordering::Relaxed)
    }

    pub fn is_healthy(&self) -> bool {
        !self.failed.load(Ordering::Relaxed)
    }

    /// Fire-and-forget background pre-warm when user clicks Start Capture.
    pub fn warmup_async(&self) {
        if self.is_loaded() {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let _ = me
                .translate_with_priority(
                    String::new(),
                    "vie_Latn".to_string(),
                    "eng_Latn".to_string(),
                    vec![],
                    vec![],
                    String::new(),
                    None,
                    MtPriority::Backfill,
                    None,
                )
                .await;
        });
    }

    #[allow(dead_code)]
    pub async fn translate(
        &self,
        text: String,
        tgt_lang: String,
        glossary: Vec<(String, String)>,
        context_prev: Vec<String>,
        token_tx: Option<mpsc::UnboundedSender<String>>,
    ) -> Result<MetalTranslationResult> {
        let src_lang = infer_src_lang(&text).to_string();
        self.translate_full(text, src_lang, tgt_lang, glossary, context_prev, String::new(), token_tx)
            .await
    }

    #[allow(dead_code)]
    pub async fn translate_with_domain(
        &self,
        text: String,
        tgt_lang: String,
        glossary: Vec<(String, String)>,
        context_prev: Vec<String>,
        domain_hint: String,
        token_tx: Option<mpsc::UnboundedSender<String>>,
    ) -> Result<MetalTranslationResult> {
        let src_lang = infer_src_lang(&text).to_string();
        self.translate_full(text, src_lang, tgt_lang, glossary, context_prev, domain_hint, token_tx)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn translate_full(
        &self,
        text: String,
        src_lang: String,
        tgt_lang: String,
        glossary: Vec<(String, String)>,
        context_prev: Vec<String>,
        domain_hint: String,
        token_tx: Option<mpsc::UnboundedSender<String>>,
    ) -> Result<MetalTranslationResult> {
        self.translate_with_priority(
            text,
            src_lang,
            tgt_lang,
            glossary,
            context_prev,
            domain_hint,
            token_tx,
            MtPriority::Pass1,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn translate_with_priority(
        &self,
        text: String,
        src_lang: String,
        tgt_lang: String,
        glossary: Vec<(String, String)>,
        context_prev: Vec<String>,
        domain_hint: String,
        token_tx: Option<mpsc::UnboundedSender<String>>,
        priority: MtPriority,
        cancel_gen: Option<(Arc<AtomicU64>, u64)>,
    ) -> Result<MetalTranslationResult> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.queue.push(
            priority,
            MtRequest {
                text,
                src_lang,
                tgt_lang,
                glossary,
                context_prev,
                domain_hint,
                token_tx,
                cancel_gen,
                reply: reply_tx,
            },
        )?;
        reply_rx.await.context("Local MT worker dropped reply")?
    }
}

/// Official `Tencent-Hunyuan/Hy-MT` SFT prompt template:
/// Ultra-concise (~45% fewer prompt tokens than verbose instructions), maximizes glossary adherence,
/// accelerates Apple Metal GPU prefill, and avoids language leaks or meta-note repetition.
fn build_hymt2_prompt(
    clean: &str,
    tgt_lang: &str,
    glossary: &[(String, String)],
    context_prev: &[String],
    domain_hint: &str,
) -> String {
    let info = find_lang(tgt_lang);
    let prev_items: Vec<&str> = context_prev
        .iter()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let has_bilingual_ctx = prev_items.iter().any(|s| s.contains(" => "));
    let bg = if has_bilingual_ctx {
        prev_items.join("\n")
    } else {
        prev_items.join(" ")
    };
    let glossary_capped = &glossary[..glossary.len().min(12)];

    let user_msg = if matches!(info.code, "zho_Hans" | "zho_Hant" | "jpn_Jpan") {
        // Tencent Hy-MT3 uses Chinese instructions for ZH and JA (avoids SOV clause omission in VI->JA)
        let tgt_zh = match info.code {
            "zho_Hant" => "繁体中文",
            "jpn_Jpan" => "日语",
            _ => "简体中文",
        };
        let mut blocks: Vec<String> = Vec::new();
        if !domain_hint.trim().is_empty() {
            let compact = domain_hint.split('.').next().unwrap_or(domain_hint).trim();
            if !compact.is_empty() {
                blocks.push(format!("领域：{compact}。"));
            }
        } else {
            blocks.push("场景：现场会议与演讲同声传译。".to_string());
        }
        if !glossary_capped.is_empty() {
            let mut lines = vec!["参考下面的翻译：".to_string()];
            for (src, tgt) in glossary_capped {
                lines.push(format!("{src} 翻译成 {tgt}"));
            }
            blocks.push(lines.join("\n"));
        }
        if !bg.is_empty() {
            blocks.push(format!(
                "{bg}\n参考上面的信息，把下面的文本翻译成{tgt_zh}，注意不需要翻译上文，只需要输出翻译后的结果，不要额外解释：\n\n{clean}"
            ));
        } else {
            blocks.push(format!(
                "将以下文本翻译为{tgt_zh}，注意只需要输出翻译后的结果，不要额外解释：\n\n{clean}"
            ));
        }
        blocks.join("\n")
    } else {
        // Exact official Tencent Hy-MT3 SFT prompt format (clean standard language name)
        let tgt_name = info.english;
        let mut blocks: Vec<String> = Vec::new();
        if !domain_hint.trim().is_empty() {
            let compact = domain_hint.split('.').next().unwrap_or(domain_hint).trim();
            if !compact.is_empty() {
                blocks.push(format!("Domain: {compact}."));
            }
        } else {
            blocks.push("Context: Live conference presentation before an audience.".to_string());
        }
        if !glossary_capped.is_empty() {
            let mut lines = vec!["Reference the following translations:".to_string()];
            for (src, tgt) in glossary_capped {
                lines.push(format!("{src} translates to {tgt}"));
            }
            blocks.push(lines.join("\n"));
        }
        let rule_clause = if !glossary_capped.is_empty() {
            "Note that you must ONLY output the translated result without any additional explanation:"
        } else {
            "Note that you should only output the translated result without any additional explanation:"
        };
        if !bg.is_empty() {
            blocks.push(format!(
                "{bg}\nReference the above context (do not translate it). Translate the following text into {tgt_name}. {rule_clause}\n\n{clean}"
            ));
        } else {
            blocks.push(format!(
                "Translate the following text into {tgt_name}. {rule_clause}\n\n{clean}"
            ));
        }
        blocks.join("\n\n")
    };

    // Exact Hunyuan-MT2 chat template verified from Hy-MT2-1.8B-Q4_K_M.gguf metadata
    format!("<｜hy_begin▁of▁sentence｜><｜hy_User｜>{user_msg}<｜hy_Assistant｜>")
}

fn gemmax_lang_name(code: &str) -> &'static str {
    let info = find_lang(code);
    match info.english {
        "Simplified Chinese" | "Traditional Chinese" => "Chinese",
        other => other,
    }
}

/// Official `xiaomi-research/gemmax` translation instruction template:
/// `Translate this from <src> to <tgt>:\n<src>: <text>\n<tgt>:`
fn build_gemmax2_prompt(clean: &str, src_lang: &str, tgt_lang: &str) -> String {
    let eff_src = if src_lang.trim().is_empty() || src_lang == "auto" {
        infer_src_lang(clean)
    } else {
        src_lang
    };
    let src_name = gemmax_lang_name(eff_src);
    let tgt_name = gemmax_lang_name(tgt_lang);
    format!("Translate this from {src_name} to {tgt_name}:\n{src_name}: {clean}\n{tgt_name}:")
}

fn clean_mt_output(raw: &str) -> String {
    let mut s = raw.to_string();
    // Strip any accidental <think>...</think>
    while let (Some(start), Some(end)) = (s.find("<think>"), s.find("</think>")) {
        if end > start {
            s.replace_range(start..end + "</think>".len(), "");
        } else {
            break;
        }
    }
    let mut trimmed = s.trim().to_string();
    for prefix in [
        "Translation:",
        "Translated text:",
        "Output:",
        "Lao:",
        "English:",
        "Japanese:",
        "Thai:",
        "Korean:",
        "Vietnamese:",
        "Chinese:",
        "French:",
        "German:",
        "Spanish:",
        "Russian:",
        "Indonesian:",
        "Khmer:",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            trimmed = rest.trim().to_string();
        }
    }
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('“') && trimmed.ends_with('”')))
    {
        let mut chars = trimmed.chars();
        chars.next();
        chars.next_back();
        trimmed = chars.as_str().trim().to_string();
    }
    trimmed
}

/// Guard against 1.8B Hy-MT3 copying previous translations verbatim when translating
/// FROM or TO CJK languages (`JA/KO/ZH <-> VI/EN`): omit bilingual `=> prev_mt` echo context
/// for CJK source OR target pairs (while keeping glossary + domain hint intact).
fn sanitize_context_for_hymt(src_lang: &str, tgt_lang: &str, context_prev: &[String]) -> Vec<String> {
    let is_cjk = |l: &str| matches!(l, "jpn_Jpan" | "kor_Hang" | "zho_Hans" | "zho_Hant");
    if is_cjk(src_lang) || is_cjk(tgt_lang) {
        return Vec::new();
    }
    context_prev.to_vec()
}

/// Collapse degenerate 1.8B MT phrase repetition loops (e.g. `"Từ 94 đến 98 đến 98 đến 98"` -> `"Từ 94 đến 98"`).
fn collapse_mt_phrase_loops(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 6 {
        return text.to_string();
    }
    let norm = |w: &str| -> String {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0usize;
    while i < words.len() {
        let mut collapsed = false;
        for span in [3usize, 2, 1] {
            if i + span * 3 <= words.len() {
                let pat: Vec<String> = (0..span).map(|k| norm(words[i + k])).collect();
                if pat.iter().any(|p| p.is_empty()) {
                    continue;
                }
                let mut reps = 1usize;
                while i + (reps + 1) * span <= words.len() {
                    let ok = (0..span).all(|k| norm(words[i + reps * span + k]) == pat[k]);
                    if ok {
                        reps += 1;
                    } else {
                        break;
                    }
                }
                if reps >= 3 {
                    out.extend_from_slice(&words[i..i + span]);
                    i += reps * span;
                    collapsed = true;
                    break;
                }
            }
        }
        if !collapsed {
            out.push(words[i]);
            i += 1;
        }
    }
    out.join(" ")
}

/// Belt-and-suspenders post-guard: if local MT echoes a verbatim >=28-char tail from any
/// previous target translation in `context_prev`, trim the echoed suffix cleanly.
fn strip_context_echo(output: &str, context_prev: &[String]) -> String {
    let mut best_cut: Option<usize> = None;
    for item in context_prev {
        let Some((_, prev_mt)) = item.split_once(" => ") else {
            continue;
        };
        let pm = prev_mt.trim();
        let pm_chars: Vec<char> = pm.chars().collect();
        if pm_chars.len() < 28 {
            continue;
        }
        let probe: String = pm_chars[..28].iter().collect();
        if let Some(pos) = output.find(&probe) {
            if pos >= 12 {
                best_cut = Some(best_cut.map(|c| c.min(pos)).unwrap_or(pos));
            }
        }
    }
    if let Some(cut) = best_cut {
        output[..cut]
            .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '—' | '-'))
            .trim()
            .to_string()
    } else {
        output.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn run_metal_translation(
    flavor: MetalMtFlavor,
    backend_label: &str,
    model: &LlamaModel,
    ctx: &mut llama_cpp_2::context::LlamaContext<'_>,
    text: &str,
    src_lang: &str,
    tgt_lang: &str,
    glossary: &[(String, String)],
    context_prev: &[String],
    domain_hint: &str,
    token_tx: Option<&mpsc::UnboundedSender<String>>,
    cancel_gen: Option<&(Arc<AtomicU64>, u64)>,
) -> Result<MetalTranslationResult> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(MetalTranslationResult {
            translation: String::new(),
            first_token_ms: 0.0,
            total_ms: 0.0,
            tokens: 0,
            tok_per_sec: 0.0,
            backend: backend_label.to_string(),
        });
    }
    if is_cancelled(cancel_gen) {
        return Err(anyhow!("Cancelled stale MT request"));
    }

    let t0 = Instant::now();
    ctx.clear_kv_cache();
    let safe_ctx = sanitize_context_for_hymt(src_lang, tgt_lang, context_prev);
    let prompt = match flavor {
        MetalMtFlavor::GemmaX2 => build_gemmax2_prompt(clean, src_lang, tgt_lang),
        MetalMtFlavor::HyMt2 | MetalMtFlavor::HyMt3 | MetalMtFlavor::HyMt7B => {
            build_hymt2_prompt(clean, tgt_lang, glossary, &safe_ctx, domain_hint)
        }
    };
    let vocab = model.vocab();
    let add_bos = matches!(flavor, MetalMtFlavor::GemmaX2);
    let mut prompt_tokens = vocab.tokenize(prompt.as_bytes(), add_bos, true);
    if prompt_tokens.is_empty() {
        return Err(anyhow!("Prompt tokenization returned 0 tokens"));
    }
    let max_prompt = (MT_N_CTX as usize).saturating_sub(160);
    if prompt_tokens.len() > max_prompt {
        tracing::warn!(
            "Prompt tokens ({}) exceeded safe budget ({}); truncating prefix",
            prompt_tokens.len(),
            max_prompt
        );
        let drop_n = prompt_tokens.len() - max_prompt;
        prompt_tokens.drain(..drop_n);
    }

    // Chunked prompt prefill safely handles prompts > 512 tokens without batch overflow!
    let mut batch = LlamaBatch::new(MT_N_BATCH, 1);
    let total_prompt = prompt_tokens.len();
    let mut offset = 0usize;
    while offset < total_prompt {
        if is_cancelled(cancel_gen) {
            return Err(anyhow!("Cancelled stale MT request"));
        }
        batch.clear();
        let end = (offset + MT_N_BATCH).min(total_prompt);
        for (i, &tok) in prompt_tokens[offset..end].iter().enumerate() {
            let pos = (offset + i) as i32;
            let is_last = offset + i + 1 == total_prompt;
            batch
                .add(tok, pos, &[0], is_last)
                .map_err(|e| anyhow!("batch.add prompt failed: {e}"))?;
        }
        ctx.decode(&mut batch)
            .map_err(|e| anyhow!("prompt decode failed: {e}"))?;
        offset = end;
    }

    // Official Hy-MT3 repetition_penalty = 1.05 prevents loops without distorting exact wording
    let mut sampler = LlamaSampler::chain_simple([
        LlamaSampler::penalties(model.n_vocab(), 64, 1.05, 0.0, 0.0),
        LlamaSampler::greedy(),
    ]);
    let ctx_room = (MT_N_CTX as usize).saturating_sub(total_prompt + 1);
    let max_new = (clean.split_whitespace().count() * 6)
        .max(clean.chars().count() * 2)
        .clamp(64, 256)
        .min(ctx_room.max(1));

    let mut n_cur = total_prompt as i32;
    let mut raw_bytes: Vec<u8> = Vec::with_capacity(512);
    let mut utf8_emitted_len = 0usize;
    let mut word_buf = WordStreamBuffer::new(75);
    let mut generated = 0usize;
    let mut first_token_ms = 0.0f64;

    for _ in 0..max_new {
        if is_cancelled(cancel_gen) {
            return Err(anyhow!("Cancelled stale MT request"));
        }
        let token = sampler.sample(&ctx, batch.n_tokens() - 1);
        sampler.accept(token);
        if vocab.is_eog(token) {
            break;
        }
        generated += 1;
        if generated == 1 {
            first_token_ms = t0.elapsed().as_secs_f64() * 1000.0;
        }

        let piece = vocab.token_to_piece(token, false, None);
        // Stop on newline for single-line spoken utterances across ALL flavors (prevents multi-paragraph context echo!)
        if matches!(flavor, MetalMtFlavor::GemmaX2) || !clean.contains('\n') {
            let has_content_so_far = raw_bytes.iter().any(|&b| !b.is_ascii_whitespace());
            if has_content_so_far && piece.iter().any(|&b| b == b'\n' || b == b'\r') {
                if let Some(pos) = piece.iter().position(|&b| b == b'\n' || b == b'\r') {
                    raw_bytes.extend_from_slice(&piece[..pos]);
                    if let Some(tx) = token_tx {
                        let full = String::from_utf8_lossy(&raw_bytes);
                        let clean_full = full.trim_end_matches('\u{FFFD}');
                        if clean_full.len() > utf8_emitted_len {
                            let delta = &clean_full[utf8_emitted_len..];
                            if let Some(word_ready) = word_buf.push_piece(delta) {
                                let _ = tx.send(word_ready);
                            }
                        }
                    }
                }
                break;
            }
        }
        raw_bytes.extend_from_slice(&piece);

        // Emit ONLY clean complete words (buffered by WordStreamBuffer) to eliminate half-word flicker!
        if let Some(tx) = token_tx {
            let full = String::from_utf8_lossy(&raw_bytes);
            if full.len() > utf8_emitted_len && !full.contains("<think>") {
                let clean_full = full.trim_end_matches('\u{FFFD}');
                if clean_full.len() > utf8_emitted_len {
                    let delta = &clean_full[utf8_emitted_len..];
                    utf8_emitted_len = clean_full.len();
                    if let Some(word_ready) = word_buf.push_piece(delta) {
                        let _ = tx.send(word_ready);
                    }
                }
            }
        }

        batch.clear();
        batch
            .add(token, n_cur, &[0], true)
            .map_err(|e| anyhow!("batch.add token failed: {e}"))?;
        n_cur += 1;
        ctx.decode(&mut batch)
            .map_err(|e| anyhow!("token decode failed: {e}"))?;
    }

    if let Some(tx) = token_tx {
        if let Some(final_words) = word_buf.flush() {
            let _ = tx.send(final_words);
        }
    }

    let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let tok_per_sec = if total_ms > 0.0 {
        (generated as f64 / (total_ms / 1000.0) * 10.0).round() / 10.0
    } else {
        0.0
    };
    let raw_text = String::from_utf8_lossy(&raw_bytes).to_string();
    let translation =
        collapse_mt_phrase_loops(&strip_context_echo(&clean_mt_output(&raw_text), context_prev));

    Ok(MetalTranslationResult {
        translation,
        first_token_ms: (first_token_ms * 10.0).round() / 10.0,
        total_ms: (total_ms * 10.0).round() / 10.0,
        tokens: generated,
        tok_per_sec,
        backend: backend_label.to_string(),
    })
}

/// Languages reliably supported by local Apple Metal Hy-MT2-1.8B without script hallucination.
/// Lao (`lao_Laoo`) and Khmer (`khm_Khmr`) can hallucinate wrong scripts and stall ~10s on 1.8B GGUF,
/// so they must always route away from Hy-MT2-1.8B (either GemmaX2-28-2B offline or Cloud Translate).
pub fn metal_supports_lang(code: &str) -> bool {
    !matches!(code, "lao_Laoo" | "khm_Khmr")
}

#[cfg(test)]
mod tests {
    use super::{
        build_gemmax2_prompt, build_hymt2_prompt, collapse_mt_phrase_loops, metal_supports_lang,
        sanitize_context_for_hymt, strip_context_echo, MetalMtFlavor,
    };

    #[test]
    fn test_cjk_to_vi_context_echo_guard() {
        let ctx = vec![
            "共有したり => cứ mỗi lần gặp những khoảnh khắc như vậy, tôi cũng thấy rằng đây đúng là điều rất quan trọng".to_string(),
        ];
        // Both CJK sources AND CJK targets must drop bilingual echo context to prevent 1.8B verbatim copy
        assert!(sanitize_context_for_hymt("jpn_Jpan", "vie_Latn", &ctx).is_empty());
        assert!(sanitize_context_for_hymt("kor_Hang", "vie_Latn", &ctx).is_empty());
        assert!(sanitize_context_for_hymt("zho_Hans", "vie_Latn", &ctx).is_empty());
        assert!(sanitize_context_for_hymt("vie_Latn", "jpn_Jpan", &ctx).is_empty());
        assert!(sanitize_context_for_hymt("vie_Latn", "kor_Hang", &ctx).is_empty());
        assert!(sanitize_context_for_hymt("vie_Latn", "zho_Hans", &ctx).is_empty());
        // Vietnamese -> English keeps full bilingual context
        assert_eq!(sanitize_context_for_hymt("vie_Latn", "eng_Latn", &ctx).len(), 1);

        // Collapse degenerate MT repetition loops (FR -> VI "đến 98" × 3)
        assert_eq!(
            collapse_mt_phrase_loops("Từ 94 đến 98 đến 98 đến 98 bạn có quy trình tiếng Anh"),
            "Từ 94 đến 98 bạn có quy trình tiếng Anh"
        );

        // Post-guard strips verbatim tail echoed from previous translation
        let echoed = "Như tôi đã nói, việc tạo ra khu phố đó cũng là công việc của tôi, cứ mỗi lần gặp những khoảnh khắc như vậy, tôi cũng thấy rằng đây đúng là điều rất quan trọng";
        assert_eq!(
            strip_context_echo(echoed, &ctx),
            "Như tôi đã nói, việc tạo ra khu phố đó cũng là công việc của tôi"
        );
    }

    #[test]
    fn test_metal_supports_lang_guards_lao_and_khmer() {
        assert!(!metal_supports_lang("lao_Laoo"));
        assert!(!metal_supports_lang("khm_Khmr"));
        assert!(metal_supports_lang("eng_Latn"));
        assert!(metal_supports_lang("jpn_Jpan"));
        assert!(metal_supports_lang("tha_Thai"));
        assert!(metal_supports_lang("kor_Hang"));
        assert!(metal_supports_lang("vie_Latn"));
        assert!(MetalMtFlavor::HyMt7B.supports_pair("vie_Latn", "eng_Latn"));
        assert!(!MetalMtFlavor::HyMt7B.supports_pair("vie_Latn", "lao_Laoo"));
    }

    #[test]
    fn test_gemmax2_flavor_supports_all_partner_langs_including_lao() {
        assert!(MetalMtFlavor::GemmaX2.supports_lang("lao_Laoo"));
        assert!(MetalMtFlavor::GemmaX2.supports_lang("eng_Latn"));
        assert!(MetalMtFlavor::GemmaX2.supports_lang("jpn_Jpan"));
        assert!(MetalMtFlavor::GemmaX2.supports_lang("tha_Thai"));
        assert!(MetalMtFlavor::GemmaX2.supports_lang("kor_Hang"));
        assert!(!MetalMtFlavor::HyMt2.supports_lang("lao_Laoo"));
        assert!(MetalMtFlavor::HyMt2.supports_lang("eng_Latn"));
        assert!(!MetalMtFlavor::HyMt2.supports_pair("lao_Laoo", "vie_Latn"));
        assert!(MetalMtFlavor::GemmaX2.supports_pair("lao_Laoo", "vie_Latn"));
    }

    #[test]
    fn test_build_gemmax2_prompt_formatting() {
        let p_lo = build_gemmax2_prompt("Xin chào đại biểu", "vie_Latn", "lao_Laoo");
        assert_eq!(
            p_lo,
            "Translate this from Vietnamese to Lao:\nVietnamese: Xin chào đại biểu\nLao:"
        );
        let p_en = build_gemmax2_prompt("Xin chào", "vie_Latn", "eng_Latn");
        assert_eq!(
            p_en,
            "Translate this from Vietnamese to English:\nVietnamese: Xin chào\nEnglish:"
        );
        // "auto" with Vietnamese diacritics must infer Vietnamese, not fall back to English!
        let p_auto_vi = build_gemmax2_prompt("Xin chào đại biểu", "auto", "lao_Laoo");
        assert_eq!(
            p_auto_vi,
            "Translate this from Vietnamese to Lao:\nVietnamese: Xin chào đại biểu\nLao:"
        );
    }

    #[test]
    fn test_build_hymt2_prompt_bilingual_context_and_conference_register() {
        let ctx = vec![
            "Chúng tôi thuyết trình trước khán giả. => We are presenting to an audience.".to_string(),
            "Nhiều người không tương tác. => Many people do not interact.".to_string(),
        ];
        let glossary = vec![("ở dưới".to_string(), "in the audience".to_string())];
        let p = build_hymt2_prompt(
            "Họ nghe điện thoại ở dưới.",
            "eng_Latn",
            &glossary,
            &ctx,
            "",
        );
        assert!(p.contains("Context: Live conference presentation before an audience."));
        assert!(p.contains("ở dưới translates to in the audience"));
        assert!(p.contains("Chúng tôi thuyết trình trước khán giả. => We are presenting to an audience.\nNhiều người không tương tác. => Many people do not interact."));

        let p_zh = build_hymt2_prompt("Xin chào đại biểu", "zho_Hans", &[], &[], "");
        assert!(p_zh.contains("场景：现场会议与演讲同声传译。"));
    }

    #[test]
    fn test_infer_quant_tag_and_format_label() {
        use super::{format_model_label, infer_quant_tag};
        use std::path::Path;

        assert_eq!(infer_quant_tag(Path::new("Hy-MT3-1.8B-Q8_0.gguf")), "Q8_0");
        assert_eq!(infer_quant_tag(Path::new("Hy-MT3-1.8B-Q4_K_M.gguf")), "Q4_K_M");
        assert_eq!(infer_quant_tag(Path::new("Hy-MT3-1.8B.i1-Q6_K.gguf")), "Q6_K");
        assert_eq!(infer_quant_tag(Path::new("Hy-MT3-1.8B.i1-IQ4_XS.gguf")), "IQ4_XS");

        let lbl = format_model_label(MetalMtFlavor::HyMt3, Path::new("Hy-MT3-1.8B-Q4_K_M.gguf"));
        assert!(lbl.contains("Hy-MT3-1.8B Q4_K_M"));
    }
}
