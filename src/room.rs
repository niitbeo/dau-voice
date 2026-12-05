use crate::asr::RustAsrEngine;
use crate::audio::{start_mic_capture, MicCaptureHandle};
use crate::config::{detect_lan_ip, DiscoveredModels, SharedCloudConfig, SharedGlossary};
use crate::google_stt::{start_google_grpc_stream, GoogleGrpcHandle, GoogleStreamEvent};
use crate::mt_cloud::CloudTranslator;
use crate::mt_local::{MetalMtEngine, MetalMtFlavor};
use crate::refiner::{normalize_vi_caps, ScientificRefiner, SessionBrain};
use crate::soniox_asr::{start_soniox_stream, SonioxEvent, SonioxHandle};
use crate::stabilizer::{ClauseCommitter, PrefixStabilizer};
use crate::usage::ApiUsageTracker;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, Mutex, RwLock};

#[derive(Debug, Clone, Serialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub timestamp: String,
    pub source_text: String,
    pub translation: String,
    pub draft_translation: String,
    pub refined_source: Option<String>,
    pub refined_translation: Option<String>,
    pub phonetic_fixes: Vec<String>,
    pub applied_terms: Vec<String>,
    pub is_refined: bool,
    pub refine_changed: bool,
    pub refine_ms: f64,
    pub refine_backend: String,
    pub refine_note: String,
    pub source_lang: String,
    pub target_lang: String,
    pub asr_ms: f64,
    pub mt_ms: f64,
    pub first_token_ms: f64,
    pub tok_per_sec: f64,
    pub backend: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineSettings {
    pub running: bool,
    pub mt_mode: String,          // "two-pass-hybrid" | "offline-metal" | "cloud-google"
    pub asr_model: String,        // "zipformer-vi" | "zipformer-multi" | "whisper-turbo" | "moonshine-en" | ...
    pub source_lang: String,      // "vie_Latn" | "eng_Latn" | ...
    pub target_lang: String,      // "eng_Latn" | "vie_Latn" | ...
    pub pass2_scientific: bool,   // Zero-Slide Two-Pass Academic Terminology Refinement toggle
    pub pass2_backend: String,    // "auto" | "offline-metal" | "gemini"
    pub domain_override: String,  // "auto" | "architecture_urban" | "structural_civil" | "ai_computing" | "medical_bio" | "economics_law" | "physics_env_energy" | "academic_research"
    pub refine_update_led: bool,  // Smoothly update latest LED sentence when Pass-2 refines
    pub device_info: String,
    pub active_asr_name: String,
}

pub struct AudienceClient {
    pub lang: String, // "main" or NLLB lang code e.g. "kor_Hang"
    pub tx: mpsc::UnboundedSender<String>,
}

pub struct ActivePipeline {
    mic: MicCaptureHandle,
    asr_thread: Option<std::thread::JoinHandle<()>>,
    soniox: Option<SonioxHandle>,
    google_grpc: Option<GoogleGrpcHandle>,
    soniox_ev_task: Option<tokio::task::JoinHandle<()>>,
}

impl ActivePipeline {
    pub async fn stop_async(mut self) {
        if let Some(sx) = self.soniox.take() {
            sx.stop().await;
        }
        if let Some(gg) = self.google_grpc.take() {
            gg.stop().await;
        }
        if let Some(ev) = self.soniox_ev_task.take() {
            ev.abort();
        }
        let mic = self.mic;
        let th = self.asr_thread.take();
        tokio::task::spawn_blocking(move || {
            mic.stop();
            if let Some(h) = th {
                let _ = h.join();
            }
        })
        .await
        .ok();
    }
}

pub struct AppState {
    pub port: u16,
    pub lan_ip: String,
    pub cold_start_ms: f64,
    pub models: DiscoveredModels,
    pub cloud_cfg: SharedCloudConfig,
    #[allow(dead_code)]
    pub glossary: SharedGlossary,
    pub metal_mt: Option<MetalMtEngine>,
    pub metal_gemmax2: Option<MetalMtEngine>,
    pub metal_hymt7b: Option<MetalMtEngine>,
    pub cloud_mt: CloudTranslator,
    pub refiner: ScientificRefiner,

    pub brain: Mutex<SessionBrain>,
    pub gemini_key_runtime: RwLock<String>,
    pub usage: Arc<ApiUsageTracker>,
    pub settings: RwLock<EngineSettings>,
    pub history: RwLock<VecDeque<HistoryEntry>>,
    pub audience_cache: RwLock<HashMap<(u64, String), String>>,
    pub audience_clients: RwLock<HashMap<u64, AudienceClient>>,
    pub studio_tx: broadcast::Sender<String>,
    pub rms_tx: broadcast::Sender<f32>,
    pub pipeline: Mutex<Option<ActivePipeline>>,

    next_entry_id: AtomicU64,
    next_client_id: AtomicU64,
}

impl AppState {
    pub fn new(port: u16, cold_start_ms: f64) -> Arc<Self> {
        let models = DiscoveredModels::discover();
        let cloud_cfg = SharedCloudConfig::load_readonly(&models.cache_root);
        let glossary = SharedGlossary::load_readonly(&models.cache_root);
        let metal_hymt2 = models
            .hy_mt2_gguf
            .clone()
            .map(|p| MetalMtEngine::spawn_with_flavor(p, MetalMtFlavor::HyMt2));
        let metal_gemmax2 = models
            .gemmax2_2b_gguf
            .clone()
            .map(|p| MetalMtEngine::spawn_with_flavor(p, MetalMtFlavor::GemmaX2));
        let metal_hymt7b = models
            .hy_mt15_7b_gguf
            .clone()
            .map(|p| MetalMtEngine::spawn_with_flavor(p, MetalMtFlavor::HyMt7B));
        // Method B Smart Offline Default: Hy-MT2-1.8B primary (EN/JA/TH/KO/ZH) + auto GemmaX2-2B fallback for Lao
        let metal_mt = metal_hymt2.clone().or_else(|| metal_gemmax2.clone());
        let usage = Arc::new(ApiUsageTracker::new());
        let cloud_mt = CloudTranslator::new(cloud_cfg.google_api_key.clone(), usage.clone());
        let (studio_tx, _) = broadcast::channel(256);
        let (rms_tx, _) = broadcast::channel(64);
        let default_mt = if metal_mt.is_some() {
            "offline-metal"
        } else if cloud_mt.has_google_key() {
            "two-pass-hybrid"
        } else {
            "cloud-google"
        };
        let default_asr = if models.zipformer_vi.is_some() {
            "zipformer-vi"
        } else if models.whisper_turbo.is_some() {
            "whisper-turbo"
        } else if !cloud_cfg.google_api_key.trim().is_empty() {
            "google-cloud-stt"
        } else {
            "zipformer-vi"
        };
        let init_gemini = cloud_cfg.gemini_api_key.clone();

        Arc::new(Self {
            port,
            lan_ip: detect_lan_ip(),
            cold_start_ms,
            models,
            cloud_cfg,
            glossary,
            metal_mt,
            metal_gemmax2,
            metal_hymt7b,
            cloud_mt,
            refiner: ScientificRefiner::new(),
            brain: Mutex::new(SessionBrain::default()),
            gemini_key_runtime: RwLock::new(init_gemini),
            usage,
            settings: RwLock::new(EngineSettings {
                running: false,
                mt_mode: default_mt.to_string(),
                asr_model: default_asr.to_string(),
                source_lang: "vie_Latn".to_string(),
                target_lang: "eng_Latn".to_string(),
                pass2_scientific: true,
                pass2_backend: "auto".to_string(),
                domain_override: "auto".to_string(),
                refine_update_led: true,
                device_info: String::new(),
                active_asr_name: String::new(),
            }),
            history: RwLock::new(VecDeque::with_capacity(64)),
            audience_cache: RwLock::new(HashMap::new()),
            audience_clients: RwLock::new(HashMap::new()),
            studio_tx,
            rms_tx,
            pipeline: Mutex::new(None),
            next_entry_id: AtomicU64::new(1),
            next_client_id: AtomicU64::new(1),
        })
    }

    pub fn audience_url(&self) -> String {
        format!("http://{}:{}/audience", self.lan_ip, self.port)
    }

    pub fn select_metal_for(
        &self,
        mt_mode: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> Option<&MetalMtEngine> {
        if mt_mode == "offline-gemmax2" {
            self.metal_gemmax2
                .as_ref()
                .filter(|m| m.supports_pair(src_lang, tgt_lang))
                .or_else(|| {
                    self.metal_mt
                        .as_ref()
                        .filter(|m| m.supports_pair(src_lang, tgt_lang))
                })
        } else if mt_mode == "offline-hymt7b" {
            self.metal_hymt7b
                .as_ref()
                .filter(|m| m.supports_pair(src_lang, tgt_lang))
                .or_else(|| {
                    self.metal_mt
                        .as_ref()
                        .filter(|m| m.supports_pair(src_lang, tgt_lang))
                })
                .or_else(|| {
                    self.metal_gemmax2
                        .as_ref()
                        .filter(|m| m.supports_pair(src_lang, tgt_lang))
                })
        } else {
            // Method B Smart Offline ("offline-metal" / "offline-hymt2"):
            // Hy-MT2-1.8B for EN/JA/TH/KO/ZH + auto GemmaX2-2B for Lao/Khmer
            self.metal_mt
                .as_ref()
                .filter(|m| m.supports_pair(src_lang, tgt_lang))
                .or_else(|| {
                    self.metal_gemmax2
                        .as_ref()
                        .filter(|m| m.supports_pair(src_lang, tgt_lang))
                })
        }
    }

    pub fn is_offline_mt_mode(mt_mode: &str) -> bool {
        matches!(
            mt_mode,
            "offline-metal" | "offline-hymt2" | "offline-gemmax2" | "offline-hymt7b"
        )
    }

    pub fn broadcast_usage(&self) {
        let msg = serde_json::json!({
            "type": "usage",
            "usage": self.usage.snapshot(),
        })
        .to_string();
        let _ = self.studio_tx.send(msg);
    }

    pub async fn reset_brain(&self) -> SessionBrain {
        let mut b = self.brain.lock().await;
        *b = SessionBrain::default();
        let snap = b.clone();
        drop(b);
        let _ = self
            .studio_tx
            .send(serde_json::json!({ "type": "brain", "brain": snap }).to_string());
        snap
    }

    pub async fn clear_all(&self) {
        self.history.write().await.clear();
        self.audience_cache.write().await.clear();
        let snap = self.reset_brain().await;
        let _ = self.studio_tx.send(
            serde_json::json!({ "type": "cleared", "brain": snap }).to_string(),
        );
    }

    pub async fn register_audience(
        &self,
        lang: String,
    ) -> (u64, mpsc::UnboundedReceiver<String>) {
        let id = self.next_client_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::unbounded_channel();
        self.audience_clients
            .write()
            .await
            .insert(id, AudienceClient { lang, tx });
        self.broadcast_audience_stats().await;
        (id, rx)
    }

    pub async fn unregister_audience(&self, id: u64) {
        self.audience_clients.write().await.remove(&id);
        self.broadcast_audience_stats().await;
    }

    pub async fn set_audience_lang(&self, id: u64, lang: String) {
        if let Some(c) = self.audience_clients.write().await.get_mut(&id) {
            c.lang = lang;
        }
        self.broadcast_audience_stats().await;
    }

    pub async fn audience_language_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for c in self.audience_clients.read().await.values() {
            *counts.entry(c.lang.clone()).or_insert(0) += 1;
        }
        counts
    }

    pub async fn broadcast_audience_stats(&self) {
        let counts = self.audience_language_counts().await;
        let total: usize = counts.values().sum();
        let msg = serde_json::json!({
            "type": "audience_stats",
            "total": total,
            "counts": counts,
        })
        .to_string();
        let _ = self.studio_tx.send(msg);
    }

    /// Pass-1: Immediate fast translation (<250-600ms) published straight to Studio, LED & QR.
    /// Pass-2 (async background): Zero-Slide Self-Learning Scientific Refiner updates the entry
    /// in-place once full meaning + phonetic ASR repairs + academic terms are verified!
    pub async fn translate_and_publish(
        self: &Arc<Self>,
        raw_text: String,
        src_lang_override: Option<String>,
        tgt_lang_override: Option<String>,
        mt_mode_override: Option<String>,
        asr_ms: f64,
    ) -> Result<HistoryEntry> {
        let raw_clean = raw_text.trim().to_string();
        if raw_clean.is_empty() {
            return Err(anyhow!("Văn bản trống"));
        }

        let settings = self.settings.read().await.clone();
        let src_lang = src_lang_override.unwrap_or(settings.source_lang);
        let tgt_lang = tgt_lang_override.unwrap_or(settings.target_lang);
        let mt_mode = mt_mode_override.unwrap_or(settings.mt_mode);
        let entry_id = self.next_entry_id.fetch_add(1, Ordering::Relaxed);

        // Normalize ALL-CAPS Zipformer output into readable sentence-case for Pass-1 display & MT
        let clean = normalize_vi_caps(&raw_clean);

        // Grab last 4 source sentences for discourse context
        let ctx_prev: Vec<String> = {
            let hist = self.history.read().await;
            hist.iter()
                .rev()
                .take(4)
                .map(|h| {
                    h.refined_source
                        .clone()
                        .unwrap_or_else(|| h.source_text.clone())
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        };

        let start_ev = serde_json::json!({
            "type": "mt_start",
            "id": entry_id,
            "source_text": clean,
            "source_lang": src_lang,
            "target_lang": tgt_lang,
            "asr_ms": asr_ms,
        })
        .to_string();
        let _ = self.studio_tx.send(start_ev);

        // Choose Pass-1 fast engine:
        // - "offline-metal" -> 100% offline Apple Metal GPU Hy-MT2 ($0 API), with free $0 endpoint ONLY for Lao/Khmer
        // - "two-pass-hybrid" or "cloud-google" -> ultra-fast Cloud draft (~150-250ms!)
        let is_offline_mode = Self::is_offline_mt_mode(&mt_mode);
        let selected_metal = self.select_metal_for(&mt_mode, &src_lang, &tgt_lang).cloned();
        let metal_ok = selected_metal.is_some();
        let use_cloud_pass1 =
            ((mt_mode == "cloud-google" || mt_mode == "two-pass-hybrid")
                && (self.cloud_mt.has_google_key() || !metal_ok))
            || !metal_ok;

        let (translation, mt_ms, first_token_ms, tok_per_sec, backend) = if !use_cloud_pass1
            && metal_ok
        {
            let metal = selected_metal.unwrap();
            let (tok_tx, mut tok_rx) = mpsc::unbounded_channel::<String>();
            let studio_tx = self.studio_tx.clone();
            let state_stream = self.clone();
            let clean_stream = clean.clone();
            let src_stream = src_lang.clone();
            let tgt_stream = tgt_lang.clone();

            let forwarder = tokio::spawn(async move {
                let mut mt_stab = PrefixStabilizer::new(80);
                while let Some(partial_mt) = tok_rx.recv().await {
                    let stab = mt_stab.update(&partial_mt);
                    if !stab.should_emit && !stab.confirmed_grew {
                        continue;
                    }
                    let ev = serde_json::json!({
                        "type": "mt_stream",
                        "id": entry_id,
                        "source_text": clean_stream,
                        "translation": stab.full,
                        "confirmed": stab.confirmed,
                        "tentative": stab.tentative,
                        "source_lang": src_stream,
                        "target_lang": tgt_stream,
                    })
                    .to_string();
                    let _ = studio_tx.send(ev.clone());
                    let targets: Vec<mpsc::UnboundedSender<String>> = {
                        let clients = state_stream.audience_clients.read().await;
                        clients
                            .values()
                            .filter(|c| c.lang == "main" || c.lang == tgt_stream)
                            .map(|c| c.tx.clone())
                            .collect()
                    };
                    for tx in targets {
                        let _ = tx.send(ev.clone());
                    }
                }
            });

            let res = metal
                .translate_full(
                    clean.clone(),
                    src_lang.clone(),
                    tgt_lang.clone(),
                    vec![],
                    vec![],
                    String::new(),
                    Some(tok_tx),
                )
                .await?;
            let _ = forwarder.await;
            if res.tokens > 0 {
                self.usage.add_local_metal_tokens(res.tokens as u64);
                self.broadcast_usage();
            }
            (
                res.translation,
                res.total_ms,
                res.first_token_ms,
                res.tok_per_sec,
                format!("Tầng 1 • {} (0đ Offline)", res.backend),
            )
        } else if is_offline_mode {
            let res = self.cloud_mt.translate_free(&clean, &src_lang, &tgt_lang).await?;
            (
                res.translation,
                res.total_ms,
                res.total_ms,
                0.0,
                format!("Tầng 1 • {}", res.backend),
            )
        } else {
            let res = self.cloud_mt.translate(&clean, &src_lang, &tgt_lang).await?;
            (
                res.translation,
                res.total_ms,
                res.total_ms,
                0.0,
                format!("Tầng 1 • {}", res.backend),
            )
        };

        let entry = HistoryEntry {
            id: entry_id,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            source_text: clean.clone(),
            translation: translation.clone(),
            draft_translation: translation.clone(),
            refined_source: None,
            refined_translation: None,
            phonetic_fixes: vec![],
            applied_terms: vec![],
            is_refined: false,
            refine_changed: false,
            refine_ms: 0.0,
            refine_backend: String::new(),
            refine_note: String::new(),
            source_lang: src_lang.clone(),
            target_lang: tgt_lang.clone(),
            asr_ms,
            mt_ms,
            first_token_ms,
            tok_per_sec,
            backend,
        };

        {
            let mut hist = self.history.write().await;
            if hist.len() >= 60 {
                hist.pop_front();
            }
            hist.push_back(entry.clone());
        }
        self.audience_cache
            .write()
            .await
            .insert((entry_id, tgt_lang.clone()), translation.clone());

        let final_msg = serde_json::json!({
            "type": "final",
            "entry": entry,
        })
        .to_string();
        let _ = self.studio_tx.send(final_msg);
        self.broadcast_usage();

        // Multi-language QR Audience 1-to-N parallel fan-out for Pass-1 immediate view
        self.fanout_to_audience(entry.clone(), vec![], ctx_prev.clone(), false)
            .await;

        // Spawn non-blocking Pass-2 Zero-Slide Scientific Refiner in background!
        let word_count = clean.split_whitespace().count();
        if settings.pass2_scientific && word_count >= 3 && src_lang != tgt_lang {
            let state_bg = self.clone();
            let entry_bg = entry.clone();
            let ctx_bg = ctx_prev;
            let pass2_backend = settings.pass2_backend.clone();
            let update_led = settings.refine_update_led;
            tokio::spawn(async move {
                state_bg
                    .run_pass2_refinement(entry_bg, ctx_bg, pass2_backend, update_led)
                    .await;
            });
        }

        Ok(entry)
    }

    /// Publishes an instant Pass-1 entry when Cloud ASR (Soniox Real-Time Pro) already returned
    /// an inline Pass-1 translation (<200ms), then immediately spawns Pass-2 Academic Refinement
    /// on Apple M2 Metal GPU (0% Slide, 7-discipline terminology)!
    pub async fn publish_soniox_final(
        self: &Arc<Self>,
        raw_orig: String,
        inline_trans: String,
        detected_lang: String,
        asr_ms: f64,
    ) -> Result<HistoryEntry> {
        let clean = raw_orig.trim().to_string();
        if clean.is_empty() {
            return Err(anyhow!("Văn bản trống"));
        }
        let settings = self.settings.read().await.clone();
        let tgt_lang = settings.target_lang.clone();

        // If Soniox inline translation is empty or same-language, route through regular translate_and_publish
        if inline_trans.trim().is_empty() || detected_lang == tgt_lang {
            return self
                .translate_and_publish(clean, Some(detected_lang), Some(tgt_lang), None, asr_ms)
                .await;
        }

        let entry_id = self.next_entry_id.fetch_add(1, Ordering::Relaxed);
        let ctx_prev: Vec<String> = {
            let hist = self.history.read().await;
            hist.iter()
                .rev()
                .take(4)
                .map(|h| {
                    h.refined_source
                        .clone()
                        .unwrap_or_else(|| h.source_text.clone())
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        };

        let trans = inline_trans.trim().to_string();
        let entry = HistoryEntry {
            id: entry_id,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            source_text: clean.clone(),
            translation: trans.clone(),
            draft_translation: trans.clone(),
            refined_source: None,
            refined_translation: None,
            phonetic_fixes: vec![],
            applied_terms: vec![],
            is_refined: false,
            refine_changed: false,
            refine_ms: 0.0,
            refine_backend: String::new(),
            refine_note: String::new(),
            source_lang: detected_lang.clone(),
            target_lang: tgt_lang.clone(),
            asr_ms,
            mt_ms: asr_ms,
            first_token_ms: asr_ms,
            tok_per_sec: 0.0,
            backend: "Tầng 1 • Soniox Cloud Pro (Nghe + Dịch inline)".to_string(),
        };

        {
            let mut hist = self.history.write().await;
            if hist.len() >= 60 {
                hist.pop_front();
            }
            hist.push_back(entry.clone());
        }
        self.audience_cache
            .write()
            .await
            .insert((entry_id, tgt_lang.clone()), trans);

        let _ = self
            .studio_tx
            .send(serde_json::json!({ "type": "final", "entry": entry }).to_string());

        self.fanout_to_audience(entry.clone(), vec![], ctx_prev.clone(), false)
            .await;

        let word_count = clean.split_whitespace().count();
        if settings.pass2_scientific && word_count >= 3 && detected_lang != tgt_lang {
            let state_bg = self.clone();
            let entry_bg = entry.clone();
            let pass2_backend = settings.pass2_backend.clone();
            let update_led = settings.refine_update_led;
            tokio::spawn(async move {
                state_bg
                    .run_pass2_refinement(entry_bg, ctx_prev, pass2_backend, update_led)
                    .await;
            });
        }

        Ok(entry)
    }

    /// Background Pass-2 Zero-Slide Scientific Refinement (never blocks Pass-1!).
    pub async fn run_pass2_refinement(
        self: &Arc<Self>,
        entry: HistoryEntry,
        recent_context: Vec<String>,
        pass2_backend: String,
        update_led: bool,
    ) {
        let gemini_key = self.gemini_key_runtime.read().await.clone();

        let cur_mt_mode = self.settings.read().await.mt_mode.clone();
        let active_metal = self.select_metal_for(&cur_mt_mode, &entry.source_lang, &entry.target_lang);

        // Serialize SessionBrain updates in arrival order so learned terms accumulate cleanly
        let (outcome_res, brain_snap) = {
            let mut brain = self.brain.lock().await;
            let res = self
                .refiner
                .refine(
                    &entry.source_text,
                    &entry.draft_translation,
                    &entry.source_lang,
                    &entry.target_lang,
                    &recent_context,
                    &mut brain,
                    &pass2_backend,
                    &gemini_key,
                    active_metal,
                )
                .await;
            (res, brain.clone())
        };

        let Ok(outcome) = outcome_res else {
            tracing::warn!("Pass-2 refinement error: {:?}", outcome_res.err());
            return;
        };

        if outcome.gemini_in_tokens > 0 || outcome.gemini_out_tokens > 0 {
            self.usage
                .add_gemini_tokens(outcome.gemini_in_tokens, outcome.gemini_out_tokens);
        }
        if outcome.local_tokens > 0 {
            self.usage.add_local_metal_tokens(outcome.local_tokens);
        }
        self.broadcast_usage();

        let mut updated_entry_opt: Option<HistoryEntry> = None;
        let source_repaired = outcome.changed && outcome.refined_source != entry.source_text;
        {
            let mut hist = self.history.write().await;
            if let Some(slot) = hist.iter_mut().find(|h| h.id == entry.id) {
                slot.is_refined = true;
                slot.refine_changed = outcome.changed;
                slot.refine_ms = outcome.refine_ms;
                slot.refine_backend = outcome.backend.clone();
                slot.refine_note = outcome.guard_note.clone();
                if outcome.changed {
                    slot.refined_source = Some(outcome.refined_source.clone());
                    slot.refined_translation = Some(outcome.refined_translation.clone());
                    slot.translation = outcome.refined_translation.clone();
                    slot.phonetic_fixes = outcome.phonetic_fixes.clone();
                    slot.applied_terms = outcome.applied_terms.clone();
                }
                updated_entry_opt = Some(slot.clone());
            }
        }

        let Some(updated_entry) = updated_entry_opt else {
            return;
        };

        if outcome.changed {
            self.audience_cache
                .write()
                .await
                .insert((entry.id, entry.target_lang.clone()), outcome.refined_translation.clone());
        }

        let refined_ev = serde_json::json!({
            "type": "refined",
            "entry": updated_entry,
            "brain": brain_snap,
            "update_led": update_led,
        })
        .to_string();
        let _ = self.studio_tx.send(refined_ev);

        // Sync refined translation to matching-language QR phones, and re-translate other-language QR phones
        // whenever Pass-2 repaired an ASR phonetic error!
        if outcome.changed {
            let matching_txs: Vec<mpsc::UnboundedSender<String>> = {
                let clients = self.audience_clients.read().await;
                clients
                    .values()
                    .filter(|c| c.lang == "main" || c.lang == updated_entry.target_lang)
                    .map(|c| c.tx.clone())
                    .collect()
            };
            let qr_patch = serde_json::json!({
                "type": "refined",
                "id": updated_entry.id,
                "source_text": updated_entry.refined_source.clone().unwrap_or_else(|| updated_entry.source_text.clone()),
                "translation": updated_entry.translation,
                "phonetic_fixes": updated_entry.phonetic_fixes,
                "refine_ms": updated_entry.refine_ms,
                "refine_backend": updated_entry.refine_backend,
            })
            .to_string();
            for tx in matching_txs {
                let _ = tx.send(qr_patch.clone());
            }

            if source_repaired {
                let mut repaired_entry = updated_entry.clone();
                repaired_entry.source_text = updated_entry
                    .refined_source
                    .clone()
                    .unwrap_or_else(|| updated_entry.source_text.clone());
                let learned_terms = brain_snap.auto_terms.clone();
                self.fanout_to_audience(repaired_entry, learned_terms, recent_context, true)
                    .await;
            }
        }
    }

    async fn fanout_to_audience(
        self: &Arc<Self>,
        entry: HistoryEntry,
        glossary: Vec<(String, String)>,
        ctx_prev: Vec<String>,
        is_refine_patch: bool,
    ) {
        let mut by_lang: HashMap<String, Vec<mpsc::UnboundedSender<String>>> = HashMap::new();
        {
            let clients = self.audience_clients.read().await;
            for c in clients.values() {
                let effective = if c.lang == "main" {
                    entry.target_lang.clone()
                } else {
                    c.lang.clone()
                };
                by_lang.entry(effective).or_default().push(c.tx.clone());
            }
        }

        for (lang, senders) in by_lang {
            if lang == entry.target_lang {
                if !is_refine_patch {
                    let payload = serde_json::json!({
                        "type": "final",
                        "id": entry.id,
                        "timestamp": entry.timestamp,
                        "source_text": entry.source_text,
                        "translation": entry.translation,
                        "source_lang": entry.source_lang,
                        "target_lang": lang,
                        "mt_ms": entry.mt_ms,
                        "backend": entry.backend,
                    })
                    .to_string();
                    for tx in senders {
                        let _ = tx.send(payload.clone());
                    }
                }
                continue;
            }

            let state = self.clone();
            let entry_c = entry.clone();
            let glossary_c = glossary.clone();
            let ctx_c = ctx_prev.clone();
            tokio::spawn(async move {
                let cur_mt = state.settings.read().await.mt_mode.clone();
                let is_offline_mode = AppState::is_offline_mt_mode(&cur_mt);
                let result: Result<(String, f64, String)> = if is_offline_mode {
                    if let Some(metal) = state.select_metal_for(&cur_mt, &entry_c.source_lang, &lang) {
                        metal
                            .translate_full(
                                entry_c.source_text.clone(),
                                entry_c.source_lang.clone(),
                                lang.clone(),
                                glossary_c,
                                ctx_c,
                                String::new(),
                                None,
                            )
                            .await
                            .map(|r| {
                                if r.tokens > 0 {
                                    state.usage.add_local_metal_tokens(r.tokens as u64);
                                }
                                (r.translation, r.total_ms, r.backend)
                            })
                    } else {
                        state
                            .cloud_mt
                            .translate_free(&entry_c.source_text, &entry_c.source_lang, &lang)
                            .await
                            .map(|r| (r.translation, r.total_ms, r.backend))
                    }
                } else if !is_refine_patch && state.cloud_mt.has_google_key() {
                    state
                        .cloud_mt
                        .translate(&entry_c.source_text, &entry_c.source_lang, &lang)
                        .await
                        .map(|r| (r.translation, r.total_ms, r.backend))
                } else if let Some(metal) = state.select_metal_for(&cur_mt, &entry_c.source_lang, &lang) {
                    metal
                        .translate_full(
                            entry_c.source_text.clone(),
                            entry_c.source_lang.clone(),
                            lang.clone(),
                            glossary_c,
                            ctx_c,
                            String::new(),
                            None,
                        )
                        .await
                        .map(|r| {
                            if r.tokens > 0 {
                                state.usage.add_local_metal_tokens(r.tokens as u64);
                            }
                            (r.translation, r.total_ms, r.backend)
                        })
                } else {
                    state
                        .cloud_mt
                        .translate(&entry_c.source_text, &entry_c.source_lang, &lang)
                        .await
                        .map(|r| (r.translation, r.total_ms, r.backend))
                };

                if let Ok((translated, ms, backend)) = result {
                    state
                        .audience_cache
                        .write()
                        .await
                        .insert((entry_c.id, lang.clone()), translated.clone());
                    let msg_type = if is_refine_patch { "refined" } else { "final" };
                    let payload = serde_json::json!({
                        "type": msg_type,
                        "id": entry_c.id,
                        "timestamp": entry_c.timestamp,
                        "source_text": entry_c.source_text,
                        "translation": translated,
                        "source_lang": entry_c.source_lang,
                        "target_lang": lang,
                        "mt_ms": ms,
                        "backend": backend,
                        "phonetic_fixes": entry_c.phonetic_fixes,
                        "refine_ms": entry_c.refine_ms,
                        "refine_backend": backend,
                    })
                    .to_string();
                    for tx in senders {
                        let _ = tx.send(payload.clone());
                    }
                    state.broadcast_usage();
                }
            });
        }
    }

    pub async fn backfill_client(self: &Arc<Self>, tx: &mpsc::UnboundedSender<String>, lang: &str) {
        let entries: Vec<HistoryEntry> = self
            .history
            .read()
            .await
            .iter()
            .rev()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();

        let total_entries = entries.len();
        let allow_offline_from = total_entries.saturating_sub(2);
        let mut offline_translated = 0usize;
        let mut items = Vec::with_capacity(total_entries);
        for (idx, e) in entries.into_iter().enumerate() {
            let eff_lang = if lang == "main" {
                e.target_lang.clone()
            } else {
                lang.to_string()
            };
            let effective_src = e
                .refined_source
                .clone()
                .unwrap_or_else(|| e.source_text.clone());

            let cached_opt = {
                self.audience_cache
                    .read()
                    .await
                    .get(&(e.id, eff_lang.clone()))
                    .cloned()
            };
            let cur_mt = self.settings.read().await.mt_mode.clone();
            let is_offline_mode = Self::is_offline_mt_mode(&cur_mt);
            let tr = if eff_lang == e.target_lang {
                e.translation.clone()
            } else if let Some(cached) = cached_opt {
                cached
            } else if is_offline_mode {
                if idx < allow_offline_from || offline_translated >= 2 {
                    e.translation.clone()
                } else if let Some(metal) = self.select_metal_for(&cur_mt, &e.source_lang, &eff_lang) {
                    offline_translated += 1;
                    match metal
                        .translate_full(
                            effective_src.clone(),
                            e.source_lang.clone(),
                            eff_lang.clone(),
                            vec![],
                            vec![],
                            String::new(),
                            None,
                        )
                        .await
                    {
                        Ok(r) => {
                            self.audience_cache
                                .write()
                                .await
                                .insert((e.id, eff_lang.clone()), r.translation.clone());
                            r.translation
                        }
                        Err(_) => e.translation.clone(),
                    }
                } else {
                    match self
                        .cloud_mt
                        .translate_free(&effective_src, &e.source_lang, &eff_lang)
                        .await
                    {
                        Ok(r) => {
                            self.audience_cache
                                .write()
                                .await
                                .insert((e.id, eff_lang.clone()), r.translation.clone());
                            r.translation
                        }
                        Err(_) => e.translation.clone(),
                    }
                }
            } else if self.cloud_mt.has_google_key() {
                match self
                    .cloud_mt
                    .translate(&effective_src, &e.source_lang, &eff_lang)
                    .await
                {
                    Ok(r) => {
                        self.audience_cache
                            .write()
                            .await
                            .insert((e.id, eff_lang.clone()), r.translation.clone());
                        r.translation
                    }
                    Err(_) => e.translation.clone(),
                }
            } else if idx < allow_offline_from || offline_translated >= 2 {
                e.translation.clone()
            } else if let Some(metal) = self.select_metal_for(&cur_mt, &e.source_lang, &eff_lang) {
                offline_translated += 1;
                match metal
                    .translate_full(
                        effective_src.clone(),
                        e.source_lang.clone(),
                        eff_lang.clone(),
                        vec![],
                        vec![],
                        String::new(),
                        None,
                    )
                    .await
                {
                    Ok(r) => {
                        self.audience_cache
                            .write()
                            .await
                            .insert((e.id, eff_lang.clone()), r.translation.clone());
                        r.translation
                    }
                    Err(_) => e.translation.clone(),
                }
            } else {
                e.translation.clone()
            };

            items.push(serde_json::json!({
                "id": e.id,
                "timestamp": e.timestamp,
                "source_text": effective_src,
                "translation": tr,
                "source_lang": e.source_lang,
                "target_lang": eff_lang,
                "mt_ms": e.mt_ms,
                "backend": e.backend,
                "is_refined": e.is_refined && e.refine_changed,
                "phonetic_fixes": e.phonetic_fixes,
            }));
        }

        let msg = serde_json::json!({
            "type": "history",
            "lang": lang,
            "items": items,
        })
        .to_string();
        let _ = tx.send(msg);
    }

    pub async fn start_live_capture(
        self: &Arc<Self>,
        device_index: Option<usize>,
        asr_model: String,
        mt_mode: String,
        source_lang: String,
        target_lang: String,
    ) -> Result<EngineSettings> {
        self.stop_live_capture().await;
        if mt_mode == "offline-gemmax2" {
            if let Some(metal) = &self.metal_gemmax2 {
                metal.warmup_async();
            }
        } else if mt_mode == "offline-hymt7b" {
            if let Some(metal) = self.metal_hymt7b.as_ref().or(self.metal_mt.as_ref()) {
                metal.warmup_async();
            }
        } else if let Some(metal) = &self.metal_mt {
            metal.warmup_async();
        }

        let (pcm_tx, pcm_rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);
        let (mic, dev_info) = start_mic_capture(device_index, pcm_tx, self.rms_tx.clone())?;

        if asr_model == "google-cloud-stt" {
            let api_key = self.cloud_cfg.google_api_key.clone();
            let boost_phrases = self.brain.lock().await.stt_boost_phrases(&source_lang);
            let (audio_tx, audio_rx) = mpsc::channel::<Vec<f32>>(64);
            let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<GoogleStreamEvent>();

            let grpc_handle = match start_google_grpc_stream(
                api_key,
                source_lang.clone(),
                target_lang.clone(),
                boost_phrases,
                audio_rx,
                ev_tx,
            )
            .await
            {
                Ok(h) => h,
                Err(e) => {
                    tokio::task::spawn_blocking(move || mic.stop()).await.ok();
                    return Err(e);
                }
            };

            // Bridge blocking std::sync::mpsc PCM chunks straight into full-duplex HTTP/2 gRPC stream
            let usage_stt = self.usage.clone();
            let studio_tx_stt = self.studio_tx.clone();
            let bridge_thread = std::thread::Builder::new()
                .name("auravoice-google-pcm".into())
                .spawn(move || {
                    let mut chunks = 0u64;
                    while let Ok(chunk) = pcm_rx.recv() {
                        if audio_tx.blocking_send(chunk).is_err() {
                            break;
                        }
                        usage_stt.add_google_stt_ms(100);
                        chunks += 1;
                        if chunks % 10 == 0 {
                            let _ = studio_tx_stt.send(
                                serde_json::json!({
                                    "type": "usage",
                                    "usage": usage_stt.snapshot(),
                                })
                                .to_string(),
                            );
                        }
                    }
                })?;

            let state_bg = self.clone();
            let tgt_l = target_lang.clone();
            let ev_task = tokio::spawn(async move {
                // Dedicated FIFO commit worker guarantees strict chronological ordering when
                // ClauseCommitter slices nonstop speech into crisp 10–22 word sentences!
                let (commit_tx, mut commit_rx) =
                    mpsc::unbounded_channel::<(String, String, String, f64)>();
                let st_commit = state_bg.clone();
                let commit_worker = tokio::spawn(async move {
                    while let Some((txt, det, tl, lat)) = commit_rx.recv().await {
                        if let Err(e) = st_commit
                            .translate_and_publish(txt, Some(det), Some(tl), None, lat)
                            .await
                        {
                            tracing::warn!("Google gRPC commit translate error: {e}");
                        }
                    }
                });

                let mut src_stab = PrefixStabilizer::new(90);
                let mut committer = ClauseCommitter::new();
                let mt_stab = Arc::new(Mutex::new(PrefixStabilizer::new(90)));
                let extra_mt_stabs: Arc<Mutex<HashMap<String, Arc<Mutex<PrefixStabilizer>>>>> =
                    Arc::new(Mutex::new(HashMap::new()));
                let turn_gen = Arc::new(AtomicU64::new(1));
                let partial_inflight = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let mut last_tr_words = 0usize;
                let mut last_tr_at = std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(5))
                    .unwrap_or_else(std::time::Instant::now);

                while let Some(ev) = ev_rx.recv().await {
                    match ev {
                        GoogleStreamEvent::Partial {
                            confirmed,
                            tentative,
                            full,
                            detected_lang,
                            latency_ms,
                        } => {
                            // Combine Google's high-stability confirmed prefix with monotonic LocalAgreement-2
                            let stab = src_stab.update(&full);
                            let eff_conf = if confirmed.split_whitespace().count()
                                >= stab.confirmed.split_whitespace().count()
                                && !confirmed.is_empty()
                            {
                                confirmed.clone()
                            } else {
                                stab.confirmed.clone()
                            };
                            let eff_tent = if eff_conf == confirmed {
                                tentative.clone()
                            } else {
                                stab.tentative.clone()
                            };

                            // Incrementally slice completed crisp clauses (10–22 words) so nonstop YouTube
                            // speakers NEVER pile up into 80–120 word walls of text!
                            let step = committer.on_partial(&eff_conf, &eff_tent);
                            if !step.to_commit.is_empty() {
                                turn_gen.fetch_add(1, Ordering::SeqCst);
                                mt_stab.lock().await.reset();
                                extra_mt_stabs.lock().await.clear();
                                last_tr_words = 0;
                                for clause in step.to_commit {
                                    tracing::info!(
                                        "Google gRPC Clause [{:.0}ms] ({}): {}",
                                        latency_ms,
                                        detected_lang,
                                        clause
                                    );
                                    let _ = commit_tx.send((
                                        clause,
                                        detected_lang.clone(),
                                        tgt_l.clone(),
                                        latency_ms,
                                    ));
                                }
                            }

                            if !step.rem_full.is_empty() {
                                let partial_msg = serde_json::json!({
                                    "type": "asr_partial",
                                    "text": step.rem_full,
                                    "confirmed": step.rem_confirmed,
                                    "tentative": step.rem_tentative,
                                    "detected_lang": detected_lang,
                                    "asr_ms": latency_ms,
                                    "engine_name": "Google Cloud STT gRPC Streaming",
                                })
                                .to_string();
                                let _ = state_bg.studio_tx.send(partial_msg.clone());
                                let aud_txs: Vec<mpsc::UnboundedSender<String>> = {
                                    let clients = state_bg.audience_clients.read().await;
                                    clients.values().map(|c| c.tx.clone()).collect()
                                };
                                for tx in aud_txs {
                                    let _ = tx.send(partial_msg.clone());
                                }
                            }

                            // Wait-k calm phrase cadence on FREE local Apple M2 Metal GPU (0 đ)!
                            // Updates smoothly by completed phrase (~1.8–2.2s) instead of frantic 80ms flicker,
                            // reserving paid Google Cloud Translate v2 strictly for 1 call per finalized sentence.
                            let stable_src = step.rem_confirmed.trim();
                            let wc = stable_src.split_whitespace().count();
                            let elapsed_ms = last_tr_at.elapsed().as_millis();
                            let grew_enough = wc >= 8
                                && (wc >= last_tr_words + 8
                                    || (wc > last_tr_words && elapsed_ms >= 2200));
                            let metal_ready = state_bg
                                .metal_mt
                                .as_ref()
                                .map(|m| m.is_loaded())
                                .unwrap_or(false);
                            if grew_enough
                                && elapsed_ms >= 1800
                                && metal_ready
                                && !partial_inflight.swap(true, Ordering::SeqCst)
                            {
                                last_tr_words = wc;
                                last_tr_at = std::time::Instant::now();
                                let st = state_bg.clone();
                                let snap_src = stable_src.to_string();
                                let det = detected_lang.clone();
                                let tl = tgt_l.clone();
                                let gen_now = turn_gen.load(Ordering::SeqCst);
                                let gen_ref = turn_gen.clone();
                                let inflight_ref = partial_inflight.clone();
                                let mt_stab_ref = mt_stab.clone();
                                let extra_stabs_ref = extra_mt_stabs.clone();
                                tokio::spawn(async move {
                                    let cur_mt = st.settings.read().await.mt_mode.clone();
                                    let Some(metal) = st.select_metal_for(&cur_mt, &det, &tl).cloned() else {
                                        inflight_ref.store(false, Ordering::SeqCst);
                                        return;
                                    };

                                    if det != tl && gen_ref.load(Ordering::SeqCst) == gen_now {
                                        let targets: Vec<mpsc::UnboundedSender<String>> = {
                                            let clients = st.audience_clients.read().await;
                                            clients
                                                .values()
                                                .filter(|c| c.lang == "main" || c.lang == tl)
                                                .map(|c| c.tx.clone())
                                                .collect()
                                        };
                                        run_metal_preview_stream(
                                            &st,
                                            &metal,
                                            &snap_src,
                                            &det,
                                            &tl,
                                            gen_now,
                                            &gen_ref,
                                            mt_stab_ref,
                                            true,
                                            targets,
                                        )
                                        .await;
                                    }

                                    // Snapshot active extra audience languages (e.g. kor_Hang, jpn_Jpan)
                                    let mut extra_by_lang: HashMap<String, Vec<mpsc::UnboundedSender<String>>> = HashMap::new();
                                    {
                                        let clients = st.audience_clients.read().await;
                                        for c in clients.values() {
                                            if c.lang != "main" && c.lang != tl {
                                                extra_by_lang
                                                    .entry(c.lang.clone())
                                                    .or_default()
                                                    .push(c.tx.clone());
                                            }
                                        }
                                    }

                                    for (extra_lang, senders) in extra_by_lang
                                        .into_iter()
                                        .take(2)
                                    {
                                        let Some(extra_metal) = st.select_metal_for(&cur_mt, &det, &extra_lang).cloned() else {
                                            continue;
                                        };
                                        if gen_ref.load(Ordering::SeqCst) != gen_now {
                                            break;
                                        }
                                        if extra_lang == det {
                                            let st_ev = serde_json::json!({
                                                "type": "mt_stream",
                                                "id": 0,
                                                "source_text": snap_src,
                                                "translation": snap_src,
                                                "confirmed": snap_src,
                                                "tentative": "",
                                                "source_lang": det,
                                                "target_lang": extra_lang,
                                            })
                                            .to_string();
                                            for tx in senders {
                                                let _ = tx.send(st_ev.clone());
                                            }
                                            continue;
                                        }
                                        let lang_stab = {
                                            let mut map = extra_stabs_ref.lock().await;
                                            map.entry(extra_lang.clone())
                                                .or_insert_with(|| Arc::new(Mutex::new(PrefixStabilizer::new(90))))
                                                .clone()
                                        };
                                        run_metal_preview_stream(
                                            &st,
                                            &extra_metal,
                                            &snap_src,
                                            &det,
                                            &extra_lang,
                                            gen_now,
                                            &gen_ref,
                                            lang_stab,
                                            false,
                                            senders,
                                        )
                                        .await;
                                    }
                                    inflight_ref.store(false, Ordering::SeqCst);
                                });
                            }
                        }
                        GoogleStreamEvent::Final {
                            text,
                            detected_lang,
                            latency_ms,
                        } => {
                            let tail_clauses = committer.on_final(&text);
                            turn_gen.fetch_add(1, Ordering::SeqCst);
                            src_stab.reset();
                            mt_stab.lock().await.reset();
                            extra_mt_stabs.lock().await.clear();
                            last_tr_words = 0;
                            for clause in tail_clauses {
                                tracing::info!(
                                    "Google gRPC Final [{:.0}ms] ({}): {}",
                                    latency_ms,
                                    detected_lang,
                                    clause
                                );
                                let _ = commit_tx.send((
                                    clause,
                                    detected_lang.clone(),
                                    tgt_l.clone(),
                                    latency_ms,
                                ));
                            }
                        }
                        GoogleStreamEvent::Error(err_msg) => {
                            tracing::error!("Google gRPC error: {err_msg}");
                            let _ = state_bg.studio_tx.send(
                                serde_json::json!({
                                    "type": "asr_partial",
                                    "text": err_msg,
                                    "confirmed": "",
                                    "tentative": "",
                                    "detected_lang": "vie_Latn",
                                    "asr_ms": 0.0,
                                    "engine_name": "Google STT Error",
                                })
                                .to_string(),
                            );
                        }
                    }
                }
                drop(commit_tx);
                let _ = commit_worker.await;
            });

            let mut s = self.settings.write().await;
            s.running = true;
            s.asr_model = asr_model;
            s.mt_mode = mt_mode;
            s.source_lang = source_lang;
            s.target_lang = target_lang;
            s.device_info = dev_info;
            s.active_asr_name = "Google Cloud STT gRPC Streaming (<300ms • 4 NN)".to_string();
            let snap = s.clone();
            drop(s);

            *self.pipeline.lock().await = Some(ActivePipeline {
                mic,
                asr_thread: Some(bridge_thread),
                soniox: None,
                google_grpc: Some(grpc_handle),
                soniox_ev_task: Some(ev_task),
            });
            let _ = self
                .studio_tx
                .send(serde_json::json!({ "type": "status", "settings": snap }).to_string());
            return Ok(snap);
        }

        if asr_model == "soniox-cloud" {
            let api_key = self.cloud_cfg.soniox_api_key.clone();
            let (audio_tx, audio_rx) = mpsc::channel::<Vec<f32>>(64);
            let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<SonioxEvent>();

            let soniox_handle = match start_soniox_stream(
                api_key,
                source_lang.clone(),
                target_lang.clone(),
                audio_rx,
                ev_tx,
            )
            .await
            {
                Ok(h) => h,
                Err(e) => {
                    tokio::task::spawn_blocking(move || mic.stop()).await.ok();
                    return Err(e);
                }
            };

            // Bridge blocking std::sync::mpsc PCM chunks to async Soniox WebSocket channel
            let usage_sx = self.usage.clone();
            let studio_tx_sx = self.studio_tx.clone();
            let bridge_thread = std::thread::Builder::new()
                .name("auravoice-soniox-pcm".into())
                .spawn(move || {
                    let mut chunks = 0u64;
                    while let Ok(chunk) = pcm_rx.recv() {
                        if audio_tx.blocking_send(chunk).is_err() {
                            break;
                        }
                        usage_sx.add_soniox_stt_ms(100);
                        chunks += 1;
                        if chunks % 10 == 0 {
                            let _ = studio_tx_sx.send(
                                serde_json::json!({
                                    "type": "usage",
                                    "usage": usage_sx.snapshot(),
                                })
                                .to_string(),
                            );
                        }
                    }
                })?;

            // Forward Soniox partial & final events into Studio + LED + QR + Pass-2 Academic Refiner
            let state_bg = self.clone();
            let tgt_for_partial = target_lang.clone();
            let ev_task = tokio::spawn(async move {
                let mut src_stab = PrefixStabilizer::new(110);
                let mut mt_stab = PrefixStabilizer::new(110);
                while let Some(ev) = ev_rx.recv().await {
                    match ev {
                        SonioxEvent::Partial {
                            orig,
                            trans,
                            detected_lang,
                            latency_ms,
                        } => {
                            let s_orig = src_stab.update(&orig);
                            if s_orig.should_emit {
                                let _ = state_bg.studio_tx.send(
                                    serde_json::json!({
                                        "type": "asr_partial",
                                        "text": s_orig.full,
                                        "confirmed": s_orig.confirmed,
                                        "tentative": s_orig.tentative,
                                        "detected_lang": detected_lang,
                                        "asr_ms": latency_ms,
                                        "engine_name": "Soniox Cloud Pro (60 NN)",
                                    })
                                    .to_string(),
                                );
                            }
                            if !trans.is_empty() {
                                let s_mt = mt_stab.update(&trans);
                                if s_mt.should_emit {
                                    let st_ev = serde_json::json!({
                                        "type": "mt_stream",
                                        "id": 0,
                                        "source_text": s_orig.full,
                                        "translation": s_mt.full,
                                        "confirmed": s_mt.confirmed,
                                        "tentative": s_mt.tentative,
                                        "source_lang": detected_lang,
                                        "target_lang": tgt_for_partial,
                                    })
                                    .to_string();
                                    let _ = state_bg.studio_tx.send(st_ev.clone());
                                    let targets: Vec<mpsc::UnboundedSender<String>> = {
                                        let clients = state_bg.audience_clients.read().await;
                                        clients
                                            .values()
                                            .filter(|c| c.lang == "main" || c.lang == tgt_for_partial)
                                            .map(|c| c.tx.clone())
                                            .collect()
                                    };
                                    for tx in targets {
                                        let _ = tx.send(st_ev.clone());
                                    }
                                }
                            }
                        }
                        SonioxEvent::Final {
                            orig,
                            trans,
                            detected_lang,
                            latency_ms,
                        } => {
                            src_stab.reset();
                            mt_stab.reset();
                            let st = state_bg.clone();
                            tokio::spawn(async move {
                                let _ = st
                                    .publish_soniox_final(orig, trans, detected_lang, latency_ms)
                                    .await;
                            });
                        }
                        SonioxEvent::Error(err_msg) => {
                            tracing::error!("Soniox runtime error: {err_msg}");
                            let _ = state_bg.studio_tx.send(
                                serde_json::json!({
                                    "type": "asr_partial",
                                    "text": format!("Lỗi Soniox: {err_msg}"),
                                    "detected_lang": "vie_Latn",
                                    "asr_ms": 0.0,
                                    "engine_name": "Soniox Error",
                                })
                                .to_string(),
                            );
                        }
                    }
                }
            });

            let mut s = self.settings.write().await;
            s.running = true;
            s.asr_model = asr_model;
            s.mt_mode = mt_mode;
            s.source_lang = source_lang;
            s.target_lang = target_lang;
            s.device_info = dev_info;
            s.active_asr_name = "Soniox Cloud Pro (60 NN • WebSocket Rust)".to_string();
            let snap = s.clone();
            drop(s);

            *self.pipeline.lock().await = Some(ActivePipeline {
                mic,
                asr_thread: Some(bridge_thread),
                soniox: Some(soniox_handle),
                google_grpc: None,
                soniox_ev_task: Some(ev_task),
            });

            let _ = self
                .studio_tx
                .send(serde_json::json!({ "type": "status", "settings": snap }).to_string());
            return Ok(snap);
        }

        // Offline Pure Rust `sherpa-onnx` path
        let mut engine = match RustAsrEngine::load(&asr_model, &self.models) {
            Ok(e) => e,
            Err(e) => {
                tokio::task::spawn_blocking(move || mic.stop()).await.ok();
                return Err(e);
            }
        };
        let active_asr_name = match &engine {
            RustAsrEngine::OnlineStreaming { name, .. } => name.clone(),
            RustAsrEngine::HybridViTwoPass { name, .. } => name.clone(),
            RustAsrEngine::OfflineVad { name, .. } => name.clone(),
        };

        let state_bg = self.clone();
        let rt_handle = tokio::runtime::Handle::current();
        let tgt_l_off = target_lang.clone();

        let asr_thread = std::thread::Builder::new()
            .name("auravoice-asr".into())
            .spawn(move || {
                let mut asr_stab = PrefixStabilizer::new(100);
                let mt_stab = Arc::new(Mutex::new(PrefixStabilizer::new(100)));
                let extra_mt_stabs = Arc::new(Mutex::new(HashMap::<String, Arc<Mutex<PrefixStabilizer>>>::new()));
                let turn_gen = Arc::new(AtomicU64::new(1));
                let partial_inflight = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let mut last_tr_words = 0usize;
                let mut last_tr_at = std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(5))
                    .unwrap_or_else(std::time::Instant::now);
                let silence_pad = vec![0.0f32; 4800]; // 0.30s silence padding when ScreenCaptureKit pauses
                let mut idle_ticks = 0u32;

                loop {
                    let chunk = match pcm_rx.recv_timeout(std::time::Duration::from_millis(300)) {
                        Ok(c) => {
                            idle_ticks = 0;
                            c
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            if idle_ticks < 6 {
                                idle_ticks += 1;
                                silence_pad.clone()
                            } else {
                                continue;
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    let events = engine.push_audio(&chunk);
                    for ev in events {
                        if !ev.is_final {
                            let norm = normalize_vi_caps(&ev.text);
                            let stab = asr_stab.update(&norm);
                            if !stab.should_emit {
                                continue;
                            }
                            let partial_msg = serde_json::json!({
                                "type": "asr_partial",
                                "text": stab.full,
                                "confirmed": stab.confirmed,
                                "tentative": stab.tentative,
                                "detected_lang": ev.detected_lang,
                                "asr_ms": ev.asr_ms,
                                "engine_name": ev.engine_name,
                            })
                            .to_string();
                            let _ = state_bg.studio_tx.send(partial_msg.clone());
                            let aud_txs: Vec<mpsc::UnboundedSender<String>> = {
                                let guard = state_bg.audience_clients.blocking_read();
                                guard.values().map(|c| c.tx.clone()).collect()
                            };
                            for tx in aud_txs {
                                let _ = tx.send(partial_msg.clone());
                            }

                            // 100% Free Apple Metal GPU live mid-sentence preview for Offline Pure Rust ASR ($0 API)!
                            let wc = stab.full.split_whitespace().count();
                            let elapsed_ms = last_tr_at.elapsed().as_millis();
                            if wc >= 4
                                && wc >= last_tr_words + 3
                                && elapsed_ms >= 650
                                && state_bg.metal_mt.is_some()
                                && !partial_inflight.swap(true, Ordering::SeqCst)
                            {
                                last_tr_words = wc;
                                last_tr_at = std::time::Instant::now();
                                let st = state_bg.clone();
                                let snap_src = stab.full.clone();
                                let det = ev.detected_lang.clone();
                                let tl = tgt_l_off.clone();
                                let gen_now = turn_gen.load(Ordering::SeqCst);
                                let gen_ref = turn_gen.clone();
                                let inflight_ref = partial_inflight.clone();
                                let mt_stab_ref = mt_stab.clone();
                                let extra_stabs_ref = extra_mt_stabs.clone();
                                rt_handle.spawn(async move {
                                    let cur_mt = st.settings.read().await.mt_mode.clone();
                                    let Some(metal) = st.select_metal_for(&cur_mt, &det, &tl).cloned() else {
                                        inflight_ref.store(false, Ordering::SeqCst);
                                        return;
                                    };

                                    if det != tl && gen_ref.load(Ordering::SeqCst) == gen_now {
                                        let targets: Vec<mpsc::UnboundedSender<String>> = {
                                            let clients = st.audience_clients.read().await;
                                            clients
                                                .values()
                                                .filter(|c| c.lang == "main" || c.lang == tl)
                                                .map(|c| c.tx.clone())
                                                .collect()
                                        };
                                        run_metal_preview_stream(
                                            &st,
                                            &metal,
                                            &snap_src,
                                            &det,
                                            &tl,
                                            gen_now,
                                            &gen_ref,
                                            mt_stab_ref,
                                            true,
                                            targets,
                                        )
                                        .await;
                                    }

                                    let mut extra_by_lang: HashMap<String, Vec<mpsc::UnboundedSender<String>>> = HashMap::new();
                                    {
                                        let clients = st.audience_clients.read().await;
                                        for c in clients.values() {
                                            if c.lang != "main" && c.lang != tl {
                                                extra_by_lang
                                                    .entry(c.lang.clone())
                                                    .or_default()
                                                    .push(c.tx.clone());
                                            }
                                        }
                                    }

                                    for (extra_lang, senders) in extra_by_lang
                                        .into_iter()
                                        .take(2)
                                    {
                                        let Some(extra_metal) = st.select_metal_for(&cur_mt, &det, &extra_lang).cloned() else {
                                            continue;
                                        };
                                        if gen_ref.load(Ordering::SeqCst) != gen_now {
                                            break;
                                        }
                                        if extra_lang == det {
                                            let st_ev = serde_json::json!({
                                                "type": "mt_stream",
                                                "id": 0,
                                                "source_text": snap_src,
                                                "translation": snap_src,
                                                "confirmed": snap_src,
                                                "tentative": "",
                                                "source_lang": det,
                                                "target_lang": extra_lang,
                                            })
                                            .to_string();
                                            for tx in senders {
                                                let _ = tx.send(st_ev.clone());
                                            }
                                            continue;
                                        }
                                        let lang_stab = {
                                            let mut map = extra_stabs_ref.lock().await;
                                            map.entry(extra_lang.clone())
                                                .or_insert_with(|| Arc::new(Mutex::new(PrefixStabilizer::new(90))))
                                                .clone()
                                        };
                                        run_metal_preview_stream(
                                            &st,
                                            &extra_metal,
                                            &snap_src,
                                            &det,
                                            &extra_lang,
                                            gen_now,
                                            &gen_ref,
                                            lang_stab,
                                            false,
                                            senders,
                                        )
                                        .await;
                                    }
                                    inflight_ref.store(false, Ordering::SeqCst);
                                });
                            }
                        } else {
                            turn_gen.fetch_add(1, Ordering::SeqCst);
                            asr_stab.reset();
                            last_tr_words = 0;
                            let mt_stab_reset = mt_stab.clone();
                            let extra_stabs_reset = extra_mt_stabs.clone();
                            let st = state_bg.clone();
                            let tl = tgt_l_off.clone();
                            rt_handle.spawn(async move {
                                mt_stab_reset.lock().await.reset();
                                extra_stabs_reset.lock().await.clear();
                                let _ = st
                                    .translate_and_publish(
                                        ev.text,
                                        Some(ev.detected_lang),
                                        Some(tl),
                                        None,
                                        ev.asr_ms,
                                    )
                                    .await;
                            });
                        }
                    }
                }
            })?;

        let mut s = self.settings.write().await;
        s.running = true;
        s.asr_model = asr_model;
        s.mt_mode = mt_mode;
        s.source_lang = source_lang;
        s.target_lang = target_lang;
        s.device_info = dev_info;
        s.active_asr_name = active_asr_name;
        let snap = s.clone();
        drop(s);

        *self.pipeline.lock().await = Some(ActivePipeline {
            mic,
            asr_thread: Some(asr_thread),
            soniox: None,
            google_grpc: None,
            soniox_ev_task: None,
        });

        let _ = self.studio_tx.send(
            serde_json::json!({ "type": "status", "settings": snap }).to_string(),
        );
        Ok(snap)
    }

    pub async fn stop_live_capture(&self) {
        let old = self.pipeline.lock().await.take();
        if let Some(p) = old {
            p.stop_async().await;
        }
        let mut s = self.settings.write().await;
        s.running = false;
        let snap = s.clone();
        drop(s);
        let _ = self.studio_tx.send(
            serde_json::json!({ "type": "status", "settings": snap }).to_string(),
        );
        let clients = self.audience_clients.read().await;
        let stop_msg = serde_json::json!({ "type": "live_end" }).to_string();
        for c in clients.values() {
            let _ = c.tx.send(stop_msg.clone());
        }
    }
}

/// Emits one calm Wait-k stabilized phrase preview on free local Apple M2 Metal GPU (`0 đ`).
#[allow(clippy::too_many_arguments)]
async fn run_metal_preview_stream(
    st: &Arc<AppState>,
    metal: &MetalMtEngine,
    snap_src: &str,
    det: &str,
    tgt_lang: &str,
    gen_now: u64,
    gen_ref: &Arc<AtomicU64>,
    stab_mutex: Arc<Mutex<PrefixStabilizer>>,
    send_studio: bool,
    targets: Vec<mpsc::UnboundedSender<String>>,
) {
    if !metal.supports_pair(det, tgt_lang) {
        return;
    }
    if let Ok(res) = metal
        .translate_full(
            snap_src.to_string(),
            det.to_string(),
            tgt_lang.to_string(),
            vec![],
            vec![],
            String::new(),
            None,
        )
        .await
    {
        if res.tokens > 0 {
            st.usage.add_local_metal_tokens(res.tokens as u64);
            st.broadcast_usage();
        }
        if gen_ref.load(Ordering::SeqCst) != gen_now || res.translation.trim().is_empty() {
            return;
        }
        let mstab = {
            let mut g = stab_mutex.lock().await;
            g.update(&res.translation)
        };
        if mstab.full.trim().is_empty() {
            return;
        }
        let st_ev = serde_json::json!({
            "type": "mt_stream",
            "id": 0,
            "source_text": snap_src,
            "translation": mstab.full,
            "confirmed": mstab.confirmed,
            "tentative": mstab.tentative,
            "source_lang": det,
            "target_lang": tgt_lang,
        })
        .to_string();
        if send_studio {
            let _ = st.studio_tx.send(st_ev.clone());
        }
        for tx in &targets {
            let _ = tx.send(st_ev.clone());
        }
    }
}

#[cfg(test)]
mod e2e_tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn load_wav_16k_f32(path: &str) -> Vec<f32> {
        let wave = sherpa_onnx::Wave::read(path).expect("read wav");
        wave.samples().to_vec()
    }

    async fn run_google_grpc_wav(
        state: &Arc<AppState>,
        title: &str,
        wav_path: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) {
        println!("\n==================== {title} ====================");
        let samples = load_wav_16k_f32(wav_path);
        let dur_ms = (samples.len() as f64 / 16000.0 * 1000.0).round() as u64;
        println!("WAV: {wav_path} ({dur_ms} ms @ 16 kHz)");

        let api_key = state.cloud_cfg.google_api_key.clone();
        let boost = state.brain.lock().await.stt_boost_phrases(src_lang);
        println!("Boost phrases injected: {} {:?}", boost.len(), &boost[..boost.len().min(5)]);

        let (audio_tx, audio_rx) = mpsc::channel::<Vec<f32>>(64);
        let (ev_tx, mut ev_rx) = mpsc::unbounded_channel::<GoogleStreamEvent>();
        let handle = start_google_grpc_stream(
            api_key,
            src_lang.to_string(),
            tgt_lang.to_string(),
            boost,
            audio_rx,
            ev_tx,
        )
        .await
        .expect("start_google_grpc_stream");

        let t0 = Instant::now();
        // Feed 100ms chunks at EXACT 1.0x real-time pace!
        let feeder = tokio::spawn(async move {
            for chunk in samples.chunks(1600) {
                if audio_tx.send(chunk.to_vec()).await.is_err() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            // Keep sender alive 2.4s so ScreenCaptureKit idle-silence heartbeat triggers is_final!
            tokio::time::sleep(Duration::from_millis(2400)).await;
            drop(audio_tx);
        });

        let mut first_partial_ms: Option<u128> = None;
        let mut first_mt_stream_ms: Option<u128> = None;
        let mut partial_count = 0usize;
        let mut finals: Vec<(u128, String, String)> = Vec::new();
        let mut last_tr_words = 0usize;
        let mut last_tr_at = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        let mut mt_stab = PrefixStabilizer::new(0);

        loop {
            match tokio::time::timeout(Duration::from_millis(3200), ev_rx.recv()).await {
                Ok(Some(GoogleStreamEvent::Partial {
                    confirmed,
                    tentative,
                    full: _,
                    detected_lang,
                    ..
                })) => {
                    partial_count += 1;
                    let ms = t0.elapsed().as_millis();
                    if first_partial_ms.is_none() {
                        first_partial_ms = Some(ms);
                        println!("  [+{ms}ms] FIRST LIVE WORD: CONF={confirmed:?} | TENT={tentative:?}");
                    }
                    let stable = confirmed.trim();
                    let wc = stable.split_whitespace().count();
                    if wc >= 4 && wc >= last_tr_words + 3 && last_tr_at.elapsed().as_millis() >= 550 {
                        last_tr_words = wc;
                        last_tr_at = Instant::now();
                        if let Ok(tr) = state.cloud_mt.translate(stable, &detected_lang, tgt_lang).await {
                            let mt_ms_now = t0.elapsed().as_millis();
                            if first_mt_stream_ms.is_none() {
                                first_mt_stream_ms = Some(mt_ms_now);
                            }
                            let ms_stab = mt_stab.update(&tr.translation);
                            println!(
                                "  [+{mt_ms_now}ms] LIVE MID-SPEECH MT ({:.0}ms): CONF={:?} | TENT={:?}",
                                tr.total_ms, ms_stab.confirmed, ms_stab.tentative
                            );
                        }
                    }
                }
                Ok(Some(GoogleStreamEvent::Final { text, detected_lang, latency_ms })) => {
                    mt_stab.reset();
                    let ms = t0.elapsed().as_millis();
                    let delta = ms as i64 - dur_ms as i64;
                    println!("  [+{ms}ms | {delta:+}ms vs speech_end] FINAL ({detected_lang}): {text}");
                    let entry = state
                        .translate_and_publish(
                            text.clone(),
                            Some(detected_lang.clone()),
                            Some(tgt_lang.to_string()),
                            Some("two-pass-hybrid".to_string()),
                            latency_ms,
                        )
                        .await
                        .expect("translate_and_publish");
                    let after_mt = t0.elapsed().as_millis() as i64 - dur_ms as i64;
                    println!("    PASS-1 ({:.0}ms | {after_mt:+}ms vs speech_end): {}", entry.mt_ms, entry.translation);
                    finals.push((ms, text, detected_lang));
                    last_tr_words = 0;
                    if ms as u64 >= dur_ms {
                        break;
                    }
                }
                Ok(Some(GoogleStreamEvent::Error(e))) => panic!("gRPC error: {e}"),
                Ok(None) | Err(_) => break,
            }
        }

        let _ = feeder.await;
        handle.stop().await;
        // Poll up to 14s for async Pass-2 refinement (first-ever test process compiles Metal shaders once)
        let wait_p2 = Instant::now();
        while wait_p2.elapsed() < Duration::from_millis(14000) {
            let done = state
                .history
                .read()
                .await
                .back()
                .map(|e| e.is_refined)
                .unwrap_or(false);
            if done {
                break;
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        println!("Summary: partials={partial_count}, first_word={first_partial_ms:?}ms, first_live_mt={first_mt_stream_ms:?}ms, finals={}", finals.len());
        let hist = state.history.read().await;
        for e in hist.iter().rev().take(finals.len().max(1)).rev() {
            println!("  HIST #{}: is_refined={} changed={} refine_ms={:.0}ms backend={}", e.id, e.is_refined, e.refine_changed, e.refine_ms, e.refine_backend);
            println!("    SRC  : {}", e.refined_source.as_deref().unwrap_or(&e.source_text));
            println!("    FINAL: {}", e.translation);
            println!("    TERMS: {:?} | NOTE: {}", e.applied_terms, e.refine_note);
        }
        assert!(first_partial_ms.is_some(), "Expected live streaming partial words!");
        assert!(!finals.is_empty(), "Expected at least 1 final transcript!");
    }

    #[tokio::test]
    #[ignore]
    async fn e2e_live_streaming_all_scenarios() {
        let state = AppState::new(18899, 0.3);

        // 1. Fast Vietnamese podcast (everyday speech -> MUST NOT hallucinate biology & MUST NOT degrade via Pass-2!)
        run_google_grpc_wav(
            &state,
            "1. FAST VIETNAMESE PODCAST (Google gRPC Streaming -> EN)",
            "/tmp/t1_podcast_vi.wav",
            "vie_Latn",
            "eng_Latn",
        )
        .await;
        {
            let hist = state.history.read().await;
            let last = hist.back().expect("podcast entry");
            assert!(!last.source_text.to_lowercase().contains("dị hợp"), "No biology hallucination!");
            assert!(!last.source_text.to_lowercase().contains("mặt phẳng"), "No architecture hallucination!");
            assert!(!last.refine_changed, "Everyday Google Translate sentence MUST NOT be overwritten by Pass-2!");
        }

        // 2. Academic Architecture VI -> EN (MUST activate Pass-2 Metal GPU & upgrade FAR/BCR/cross-ventilation!)
        run_google_grpc_wav(
            &state,
            "2. ACADEMIC ARCHITECTURE VI -> EN (Google gRPC Streaming)",
            "/tmp/t2_arch_vi.wav",
            "vie_Latn",
            "eng_Latn",
        )
        .await;
        {
            let hist = state.history.read().await;
            let last = hist.back().expect("arch entry");
            assert!(last.refine_changed, "Academic Architecture sentence MUST trigger Pass-2!");
            assert!(last.translation.contains("Floor Area Ratio") || last.translation.contains("FAR"));
            assert!(last.translation.to_lowercase().contains("cross-ventilation"));
        }

        // 3. Academic Structural EN -> VI (MUST activate Pass-2 Metal GPU & upgrade biến dạng dẻo / tổng quan tài liệu!)
        run_google_grpc_wav(
            &state,
            "3. ACADEMIC STRUCTURAL EN -> VI (Google gRPC Streaming)",
            "/tmp/t3_struct_en.wav",
            "eng_Latn",
            "vie_Latn",
        )
        .await;
        {
            let hist = state.history.read().await;
            let last = hist.back().expect("struct entry");
            assert!(last.refine_changed, "Academic Structural EN->VI MUST trigger Pass-2!");
            assert!(last.translation.to_lowercase().contains("biến dạng dẻo"));
            assert!(last.translation.to_lowercase().contains("tổng quan tài liệu"));
        }
    }
}
