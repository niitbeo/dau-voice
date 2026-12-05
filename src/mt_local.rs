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
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetalMtFlavor {
    GemmaX2,
    HyMt2,
    HyMt7B,
}

impl MetalMtFlavor {
    pub fn label(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Self::GemmaX2 => "Apple Metal GPU (GemmaX2-28-2B Q4_K_M)",
                Self::HyMt2 => "Apple Metal GPU (Hy-MT2-1.8B Q4_K_M)",
                Self::HyMt7B => "Apple Metal GPU (HY-MT1.5-7B Q4_K_M)",
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Self::GemmaX2 => "Local Offline (GemmaX2-28-2B Q4_K_M)",
                Self::HyMt2 => "Local Offline (Hy-MT2-1.8B Q4_K_M)",
                Self::HyMt7B => "Local Offline (HY-MT1.5-7B Q4_K_M)",
            }
        }
    }

    pub fn supports_lang(self, code: &str) -> bool {
        match self {
            Self::GemmaX2 => true,
            Self::HyMt2 | Self::HyMt7B => metal_supports_lang(code),
        }
    }

    pub fn supports_pair(self, src_lang: &str, tgt_lang: &str) -> bool {
        self.supports_lang(src_lang) && self.supports_lang(tgt_lang)
    }
}

#[allow(dead_code)]
fn infer_flavor_from_path(path: &std::path::Path) -> MetalMtFlavor {
    let low = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if low.contains("gemmax") {
        MetalMtFlavor::GemmaX2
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
    reply: oneshot::Sender<Result<MetalTranslationResult>>,
}

/// In-process Apple Metal GPU Translator powered by `llama-cpp-2` + GGUF (`GemmaX2-28-2B` or `Hy-MT2-1.8B`).
/// Runs on a dedicated GPU owner thread with ONE persistent warm Metal KV cache context
/// (`ctx.clear_kv_cache()` between sentences) — zero subprocess, zero HTTP overhead, live token streaming!
#[derive(Clone)]
pub struct MetalMtEngine {
    tx: mpsc::UnboundedSender<MtRequest>,
    loaded: Arc<AtomicBool>,
    flavor: MetalMtFlavor,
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
        let (tx, mut rx) = mpsc::unbounded_channel::<MtRequest>();
        let loaded = Arc::new(AtomicBool::new(false));
        let loaded_clone = loaded.clone();

        std::thread::Builder::new()
            .name(format!("auravoice-metal-{:?}", flavor).to_lowercase())
            .spawn(move || {
                // Lazy-initialize shared backend + model + ONE warm Metal GPU context on the first request
                // so app cold-start stays < 1 ms!
                let Some(first_req) = rx.blocking_recv() else {
                    return;
                };

                let t_load = Instant::now();
                tracing::info!(
                    "Loading {} onto Apple Metal GPU: {}",
                    flavor.label(),
                    model_path.display()
                );
                let backend = match shared_llama_backend() {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = first_req.reply.send(Err(e));
                        return;
                    }
                };
                let mparams = LlamaModelParams::default().with_n_gpu_layers(99);
                let model = match LlamaModel::load_from_file(backend, &model_path, &mparams) {
                    Ok(m) => m,
                    Err(e) => {
                        let _ = first_req
                            .reply
                            .send(Err(anyhow!("Không nạp được GGUF ({}): {e}", flavor.label())));
                        return;
                    }
                };
                let n_threads = std::thread::available_parallelism()
                    .map(|n| (n.get() / 2).clamp(2, 8) as i32)
                    .unwrap_or(4);
                let ctx_params = LlamaContextParams::default()
                    .with_n_ctx(NonZeroU32::new(1024))
                    .with_n_batch(512)
                    .with_n_threads(n_threads)
                    .with_n_threads_batch(n_threads);
                let mut ctx = match model.new_context(backend, ctx_params) {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = first_req
                            .reply
                            .send(Err(anyhow!("new_context Metal GPU failed: {e}")));
                        return;
                    }
                };

                tracing::info!(
                    "{} + warm Metal KV context ready in {:.0} ms ({:.1} MB)",
                    flavor.label(),
                    t_load.elapsed().as_secs_f64() * 1000.0,
                    model.size() as f64 / (1024.0 * 1024.0)
                );
                loaded_clone.store(true, Ordering::SeqCst);

                let MtRequest {
                    text,
                    src_lang,
                    tgt_lang,
                    glossary,
                    context_prev,
                    domain_hint,
                    token_tx,
                    reply,
                } = first_req;
                let res0 = run_metal_translation(
                    flavor,
                    &model,
                    &mut ctx,
                    &text,
                    &src_lang,
                    &tgt_lang,
                    &glossary,
                    &context_prev,
                    &domain_hint,
                    token_tx.as_ref(),
                );
                // Drop token_tx BEFORE sending reply so any streaming forwarder sees EOF immediately!
                drop(token_tx);
                let _ = reply.send(res0);

                // Reuse the exact same warm Metal GPU context across all subsequent translations!
                while let Some(req) = rx.blocking_recv() {
                    let MtRequest {
                        text,
                        src_lang,
                        tgt_lang,
                        glossary,
                        context_prev,
                        domain_hint,
                        token_tx,
                        reply,
                    } = req;
                    let res = run_metal_translation(
                        flavor,
                        &model,
                        &mut ctx,
                        &text,
                        &src_lang,
                        &tgt_lang,
                        &glossary,
                        &context_prev,
                        &domain_hint,
                        token_tx.as_ref(),
                    );
                    drop(token_tx);
                    let _ = reply.send(res);
                }
            })
            .expect("spawn metal mt thread");

        Self { tx, loaded, flavor }
    }

    pub fn flavor(&self) -> MetalMtFlavor {
        self.flavor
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

    /// Fire-and-forget background Metal GPU pre-warm when user clicks Start Capture
    /// (preserves 0.3 ms app cold-start & 11 MB idle RAM, while ensuring first academic sentence finishes in ~1.0s!).
    pub fn warmup_async(&self) {
        if self.is_loaded() {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let _ = me
                .translate_full(
                    String::new(),
                    "vie_Latn".to_string(),
                    "eng_Latn".to_string(),
                    vec![],
                    vec![],
                    String::new(),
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
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(MtRequest {
                text,
                src_lang,
                tgt_lang,
                glossary,
                context_prev,
                domain_hint,
                token_tx,
                reply: reply_tx,
            })
            .map_err(|_| anyhow!("Metal MT worker channel closed"))?;
        reply_rx.await.context("Metal MT worker dropped reply")?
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
    let bg = context_prev
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    let user_msg = if info.code == "zho_Hans" || info.code == "zho_Hant" {
        let tgt_zh = if info.code == "zho_Hant" {
            "繁体中文"
        } else {
            "简体中文"
        };
        let mut blocks: Vec<String> = Vec::new();
        if !glossary.is_empty() {
            let mut lines = vec!["参考下面的翻译：".to_string()];
            for (src, tgt) in glossary {
                lines.push(format!("{src} 翻译成 {tgt}"));
            }
            blocks.push(lines.join("\n"));
        }
        if !bg.is_empty() {
            blocks.push(format!(
                "{bg}\n参考上面的信息，把下面的文本翻译成{tgt_zh}，注意不需要翻译上文，也不要额外解释：\n{clean}"
            ));
        } else {
            blocks.push(format!(
                "将以下文本翻译为{tgt_zh}，注意只需要输出翻译后的结果，不要额外解释：\n{clean}"
            ));
        }
        blocks.join("\n")
    } else {
        let tgt_spec = match info.code {
            "kor_Hang" => "polite formal Korean",
            "jpn_Jpan" => "polite formal Japanese",
            _ => info.english,
        };
        let mut blocks: Vec<String> = Vec::new();
        if !glossary.is_empty() {
            let mut lines = vec!["Reference the following translations:".to_string()];
            for (src, tgt) in glossary {
                lines.push(format!("{src} translates to {tgt}"));
            }
            blocks.push(lines.join("\n"));
        } else if !domain_hint.trim().is_empty() {
            // Concise 1-line domain hint ONLY when no explicit glossary matched
            let compact = domain_hint.split('.').next().unwrap_or(domain_hint).trim();
            if !compact.is_empty() {
                blocks.push(format!("Domain: {compact}."));
            }
        }
        if !bg.is_empty() {
            blocks.push(format!(
                "{bg}\nReference the above context (do not translate it). Translate the following segment into {tgt_spec}, without additional explanation:\n{clean}"
            ));
        } else {
            blocks.push(format!(
                "Translate the following segment into {tgt_spec}, without additional explanation.\n{clean}"
            ));
        }
        blocks.join("\n")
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
    let src_name = gemmax_lang_name(src_lang);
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

#[allow(clippy::too_many_arguments)]
fn run_metal_translation(
    flavor: MetalMtFlavor,
    model: &LlamaModel,
    ctx: &mut llama_cpp_2::context::LlamaContext<'_>,
    text: &str,
    src_lang: &str,
    tgt_lang: &str,
    glossary: &[(String, String)],
    context_prev: &[String],
    domain_hint: &str,
    token_tx: Option<&mpsc::UnboundedSender<String>>,
) -> Result<MetalTranslationResult> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(MetalTranslationResult {
            translation: String::new(),
            first_token_ms: 0.0,
            total_ms: 0.0,
            tokens: 0,
            tok_per_sec: 0.0,
            backend: flavor.label().to_string(),
        });
    }

    let t0 = Instant::now();
    ctx.clear_kv_cache();
    let prompt = match flavor {
        MetalMtFlavor::GemmaX2 => build_gemmax2_prompt(clean, src_lang, tgt_lang),
        MetalMtFlavor::HyMt2 | MetalMtFlavor::HyMt7B => {
            build_hymt2_prompt(clean, tgt_lang, glossary, context_prev, domain_hint)
        }
    };
    let vocab = model.vocab();
    let add_bos = matches!(flavor, MetalMtFlavor::GemmaX2);
    let prompt_tokens = vocab.tokenize(prompt.as_bytes(), add_bos, true);
    if prompt_tokens.is_empty() {
        return Err(anyhow!("Prompt tokenization returned 0 tokens"));
    }

    let mut batch = LlamaBatch::new(512, 1);
    let last_idx = (prompt_tokens.len() - 1) as i32;
    for (i, &tok) in prompt_tokens.iter().enumerate() {
        batch
            .add(tok, i as i32, &[0], i as i32 == last_idx)
            .map_err(|e| anyhow!("batch.add prompt failed: {e}"))?;
    }
    ctx.decode(&mut batch)
        .map_err(|e| anyhow!("prompt decode failed: {e}"))?;

    let mut sampler = LlamaSampler::greedy();
    let max_new = (clean.split_whitespace().count() * 6)
        .max(clean.chars().count() * 2)
        .clamp(64, 256);

    let mut n_cur = prompt_tokens.len() as i32;
    let mut raw_bytes: Vec<u8> = Vec::with_capacity(512);
    let mut utf8_emitted_len = 0usize;
    let mut word_buf = WordStreamBuffer::new(75);
    let mut generated = 0usize;
    let mut first_token_ms = 0.0f64;

    for _ in 0..max_new {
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
        if matches!(flavor, MetalMtFlavor::GemmaX2) {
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
    let translation = clean_mt_output(&raw_text);

    Ok(MetalTranslationResult {
        translation,
        first_token_ms: (first_token_ms * 10.0).round() / 10.0,
        total_ms: (total_ms * 10.0).round() / 10.0,
        tokens: generated,
        tok_per_sec,
        backend: flavor.label().to_string(),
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
    use super::{build_gemmax2_prompt, metal_supports_lang, MetalMtFlavor};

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
    }
}
