use crate::asr::RustAsrEngine;
use crate::audio::{
    start_mic_capture, MicCaptureHandle, BROWSER_MIC_DEVICE_INDEX, BROWSER_TAB_DEVICE_INDEX,
};
use crate::config::{detect_lan_ip, DiscoveredModels, SharedCloudConfig, SharedGlossary};
use crate::google_stt::{start_google_grpc_stream, GoogleGrpcHandle, GoogleStreamEvent};
use crate::mt_cloud::CloudTranslator;
use crate::mt_local::{infer_flavor_from_path, MetalMtEngine, MetalMtFlavor, MtPriority};
use crate::refiner::{
    clean_spoken_for_mt_with_ctx, normalize_vi_caps, ScientificRefiner, SessionBrain,
};
use crate::soniox_asr::{start_soniox_stream, SonioxEvent, SonioxHandle};
use crate::stabilizer::{ends_with_dangling_tail, ClauseCommitter, PrefixStabilizer};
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
    pub elapsed_ms: u64,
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
    pub tx: mpsc::Sender<String>,
}

pub struct ActivePipeline {
    mic: Option<MicCaptureHandle>,
    browser_pcm_tx: Option<std::sync::mpsc::SyncSender<Vec<f32>>>,
    asr_thread: Option<std::thread::JoinHandle<()>>,
    soniox: Option<SonioxHandle>,
    google_grpc: Option<GoogleGrpcHandle>,
    soniox_ev_task: Option<tokio::task::JoinHandle<()>>,
}

impl ActivePipeline {
    pub async fn stop_async(mut self) {
        // Drop browser audio sender first so pcm_rx disconnects immediately
        let _ = self.browser_pcm_tx.take();
        if let Some(sx) = self.soniox.take() {
            sx.stop().await;
        }
        if let Some(gg) = self.google_grpc.take() {
            gg.stop().await;
        }
        if let Some(ev) = self.soniox_ev_task.take() {
            ev.abort();
        }
        let mic = self.mic.take();
        let th = self.asr_thread.take();
        tokio::task::spawn_blocking(move || {
            if let Some(m) = mic {
                m.stop();
            }
            if let Some(h) = th {
                let _ = h.join();
            }
        })
        .await
        .ok();
    }
}

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn fold_vi_ascii_char(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
        | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'đ' => 'd',
        'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
        | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        other => other,
    }
}

/// Convert a Vietnamese/Unicode conference room name into a clean URL-safe ASCII slug.
pub fn sanitize_room_id(raw: &str) -> String {
    let mut out = String::with_capacity(32);
    let mut last_dash = true;
    for ch in raw.chars() {
        let f = fold_vi_ascii_char(ch);
        if f.is_ascii_alphanumeric() {
            out.push(f.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    out.trim_matches('-').to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct RoomSummary {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub has_pin: bool,
    pub running: bool,
    pub source_lang: String,
    pub target_lang: String,
    pub mt_mode: String,
    pub active_asr_name: String,
    pub audience_total: usize,
    pub history_count: usize,
    pub created_at: String,
    pub idle_secs: u64,
}

/// Heavy server-wide resources initialized ONCE and shared across all conference rooms
/// (zero VRAM duplication for Vulkan GPU Hy-MT3 and shared HTTP/2 connection pool for Cloud MT).
pub struct SharedCore {
    pub port: u16,
    pub lan_ip: String,
    #[allow(dead_code)]
    pub admin_token: Option<String>,
    pub cold_start_ms: f64,
    pub models: DiscoveredModels,
    pub cloud_cfg: SharedCloudConfig,
    pub glossary: SharedGlossary,
    pub metal_mt: Option<MetalMtEngine>,
    pub metal_gemmax2: Option<MetalMtEngine>,
    pub metal_hymt7b: Option<MetalMtEngine>,
    pub cloud_mt: CloudTranslator,
    pub gemini_key_runtime: Arc<RwLock<String>>,
}

impl SharedCore {
    pub fn new_with_options(
        port: u16,
        cold_start_ms: f64,
        lan_ip_override: Option<String>,
        admin_token: Option<String>,
        spawn_gpu_workers: bool,
    ) -> Arc<Self> {
        let models = DiscoveredModels::discover();
        let cloud_cfg = SharedCloudConfig::load_readonly(&models.cache_root);
        let glossary = SharedGlossary::load_readonly(&models.cache_root);
        let (metal_mt, metal_gemmax2, metal_hymt7b) = if spawn_gpu_workers {
            let metal_hymt2 = models.hy_mt2_gguf.clone().map(|p| {
                let fl = infer_flavor_from_path(&p);
                MetalMtEngine::spawn_with_flavor(p, fl)
            });
            let metal_gemmax2 = models
                .gemmax2_2b_gguf
                .clone()
                .map(|p| MetalMtEngine::spawn_with_flavor(p, MetalMtFlavor::GemmaX2));
            let metal_hymt7b = models
                .hy_mt15_7b_gguf
                .clone()
                .map(|p| MetalMtEngine::spawn_with_flavor(p, MetalMtFlavor::HyMt7B));
            let metal_mt = metal_hymt2.clone().or_else(|| metal_gemmax2.clone());
            (metal_mt, metal_gemmax2, metal_hymt7b)
        } else {
            (None, None, None)
        };
        let root_usage = Arc::new(ApiUsageTracker::new());
        let cloud_mt = CloudTranslator::new(cloud_cfg.google_api_key.clone(), root_usage);
        let init_gemini = cloud_cfg.gemini_api_key.clone();
        let lan_ip = lan_ip_override.unwrap_or_else(detect_lan_ip);

        Arc::new(Self {
            port,
            lan_ip,
            admin_token,
            cold_start_ms,
            models,
            cloud_cfg,
            glossary,
            metal_mt,
            metal_gemmax2,
            metal_hymt7b,
            cloud_mt,
            gemini_key_runtime: Arc::new(RwLock::new(init_gemini)),
        })
    }

    pub fn default_mt_mode(&self) -> &'static str {
        if self.metal_mt.is_some() {
            "offline-metal"
        } else if self.cloud_mt.has_google_key() {
            "two-pass-hybrid"
        } else {
            "cloud-google"
        }
    }

    pub fn default_asr_model(&self) -> &'static str {
        if self.models.zipformer_vi.is_some() {
            "zipformer-vi"
        } else if self.models.whisper_turbo.is_some() {
            "whisper-turbo"
        } else if !self.cloud_cfg.google_api_key.trim().is_empty() {
            "google-cloud-stt"
        } else {
            "zipformer-vi"
        }
    }
}

pub struct AppState {
    pub room_id: String,
    pub room_name: RwLock<String>,
    pub room_pin: RwLock<Option<String>>,
    pub created_at: String,
    pub last_activity_epoch_ms: AtomicU64,

    pub port: u16,
    pub lan_ip: String,
    #[allow(dead_code)]
    pub admin_token: Option<String>,
    pub cold_start_ms: f64,
    pub session_start: std::time::Instant,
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
    pub asr_hotwords: Arc<std::sync::RwLock<Vec<String>>>,
    pub asr_hotwords_ver: Arc<AtomicU64>,
    pub gemini_key_runtime: Arc<RwLock<String>>,
    pub usage: Arc<ApiUsageTracker>,
    pub settings: RwLock<EngineSettings>,
    pub history: RwLock<VecDeque<HistoryEntry>>,
    pub audience_cache: RwLock<HashMap<(u64, String), String>>,
    pub audience_clients: RwLock<HashMap<u64, AudienceClient>>,
    pub studio_tx: broadcast::Sender<String>,
    pub rms_tx: broadcast::Sender<f32>,
    pub pipeline: Mutex<Option<ActivePipeline>>,
    lifecycle_lock: Mutex<()>,
    backfill_inflight: Mutex<HashMap<(u64, String), Arc<tokio::sync::Notify>>>,
    pass2_sem: Arc<tokio::sync::Semaphore>,
    pin_guard: Mutex<(u32, Option<std::time::Instant>)>,

    next_entry_id: AtomicU64,
    next_client_id: AtomicU64,
}

impl AppState {
    #[allow(dead_code)]
    pub fn new(port: u16, cold_start_ms: f64) -> Arc<Self> {
        Self::new_with_options(port, cold_start_ms, None, None)
    }

    pub fn new_with_options(
        port: u16,
        cold_start_ms: f64,
        lan_ip_override: Option<String>,
        admin_token: Option<String>,
    ) -> Arc<Self> {
        let core = SharedCore::new_with_options(port, cold_start_ms, lan_ip_override, admin_token, true);
        Self::from_shared_core(
            &core,
            "default".to_string(),
            "Hội trường chính (Mặc định)".to_string(),
            None,
            None,
            None,
            None,
        )
    }

    pub fn from_shared_core(
        core: &SharedCore,
        room_id: String,
        room_name: String,
        room_pin: Option<String>,
        source_lang: Option<String>,
        target_lang: Option<String>,
        mt_mode: Option<String>,
    ) -> Arc<Self> {
        let usage = Arc::new(ApiUsageTracker::new());
        let cloud_mt = core.cloud_mt.clone_with_usage(usage.clone());
        let (studio_tx, _) = broadcast::channel(256);
        let (rms_tx, _) = broadcast::channel(64);
        let sl = source_lang
            .filter(|s| crate::config::LANGUAGES.iter().any(|l| l.code == s))
            .unwrap_or_else(|| "vie_Latn".to_string());
        let tl = target_lang
            .filter(|s| crate::config::LANGUAGES.iter().any(|l| l.code == s))
            .unwrap_or_else(|| "eng_Latn".to_string());
        let mt = mt_mode
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| core.default_mt_mode().to_string());
        let default_asr = match sl.as_str() {
            "eng_Latn" if core.models.moonshine_en.is_some() => "moonshine-en",
            "zho_Hans" | "zho_Hant" if core.models.moonshine_zh.is_some() => "moonshine-zh",
            "jpn_Jpan" if core.models.moonshine_ja.is_some() => "moonshine-ja",
            "kor_Hang" if core.models.moonshine_ko.is_some() => "moonshine-ko",
            "fra_Latn" if core.models.zipformer_fr.is_some() => "zipformer-fr",
            _ => core.default_asr_model(),
        };
        let clean_pin = room_pin
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());

        Arc::new(Self {
            room_id,
            room_name: RwLock::new(room_name),
            room_pin: RwLock::new(clean_pin),
            created_at: chrono::Local::now().format("%H:%M · %d/%m").to_string(),
            last_activity_epoch_ms: AtomicU64::new(now_epoch_ms()),
            port: core.port,
            lan_ip: core.lan_ip.clone(),
            admin_token: core.admin_token.clone(),
            cold_start_ms: core.cold_start_ms,
            session_start: std::time::Instant::now(),
            models: core.models.clone(),
            cloud_cfg: core.cloud_cfg.clone(),
            glossary: core.glossary.clone(),
            metal_mt: core.metal_mt.clone(),
            metal_gemmax2: core.metal_gemmax2.clone(),
            metal_hymt7b: core.metal_hymt7b.clone(),
            cloud_mt,
            refiner: ScientificRefiner::new(),
            brain: Mutex::new(SessionBrain::default()),
            asr_hotwords: Arc::new(std::sync::RwLock::new(Vec::new())),
            asr_hotwords_ver: Arc::new(AtomicU64::new(0)),
            gemini_key_runtime: core.gemini_key_runtime.clone(),
            usage,
            settings: RwLock::new(EngineSettings {
                running: false,
                mt_mode: mt,
                asr_model: default_asr.to_string(),
                source_lang: sl,
                target_lang: tl,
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
            lifecycle_lock: Mutex::new(()),
            backfill_inflight: Mutex::new(HashMap::new()),
            pass2_sem: Arc::new(tokio::sync::Semaphore::new(2)),
            pin_guard: Mutex::new((0, None)),
            next_entry_id: AtomicU64::new(1),
            next_client_id: AtomicU64::new(1),
        })
    }

    pub fn touch_activity(&self) {
        self.last_activity_epoch_ms
            .store(now_epoch_ms(), Ordering::Relaxed);
    }

    pub fn idle_secs(&self) -> u64 {
        let last = self.last_activity_epoch_ms.load(Ordering::Relaxed);
        now_epoch_ms().saturating_sub(last) / 1000
    }

    pub async fn has_pin(&self) -> bool {
        self.room_pin
            .read()
            .await
            .as_deref()
            .map(|p| !p.is_empty())
            .unwrap_or(false)
    }

    pub async fn verify_pin(&self, provided: Option<&str>) -> bool {
        let guard = self.room_pin.read().await;
        match guard.as_deref() {
            None | Some("") => true,
            Some(expected) => provided
                .map(|p| constant_time_str_eq(p.trim(), expected))
                .unwrap_or(false),
        }
    }

    /// Brute-force resistant PIN check: locks PIN attempts for 60s after 5 consecutive failures.
    /// Returns `Ok(true)` on match, `Ok(false)` on mismatch, or `Err(retry_after_secs)` when locked out.
    pub async fn check_pin_with_rate_limit(
        &self,
        provided: Option<&str>,
    ) -> std::result::Result<bool, u64> {
        if !self.has_pin().await {
            return Ok(true);
        }
        let now = std::time::Instant::now();
        {
            let guard = self.pin_guard.lock().await;
            if let Some(until) = guard.1 {
                if now < until {
                    return Err((until - now).as_secs().max(1));
                }
            }
        }
        if self.verify_pin(provided).await {
            let mut guard = self.pin_guard.lock().await;
            guard.0 = 0;
            guard.1 = None;
            return Ok(true);
        }
        let mut guard = self.pin_guard.lock().await;
        guard.0 = guard.0.saturating_add(1);
        if guard.0 >= 5 {
            guard.0 = 0;
            guard.1 = Some(now + std::time::Duration::from_secs(60));
        }
        Ok(false)
    }

    pub async fn set_pin(&self, new_pin: Option<String>) -> Result<()> {
        let cleaned = new_pin
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref p) = cleaned {
            if p.chars().count() < 4 || p.chars().count() > 24 {
                return Err(anyhow!("Mã PIN chủ tọa phải dài từ 4 đến 24 ký tự."));
            }
        }
        *self.room_pin.write().await = cleaned;
        let mut guard = self.pin_guard.lock().await;
        guard.0 = 0;
        guard.1 = None;
        Ok(())
    }

    pub async fn summary(&self) -> RoomSummary {
        let settings = self.settings.read().await.clone();
        let name = self.room_name.read().await.clone();
        let has_pin = self.has_pin().await;
        let audience_total = self.audience_clients.read().await.len();
        let history_count = self.history.read().await.len();
        RoomSummary {
            id: self.room_id.clone(),
            name,
            is_default: self.room_id == "default",
            has_pin,
            running: settings.running,
            source_lang: settings.source_lang,
            target_lang: settings.target_lang,
            mt_mode: settings.mt_mode,
            active_asr_name: settings.active_asr_name,
            audience_total,
            history_count,
            created_at: self.created_at.clone(),
            idle_secs: self.idle_secs(),
        }
    }

    pub async fn notify_room_closed(&self) {
        let payload = serde_json::json!({
            "type": "room_closed",
            "room_id": self.room_id,
            "message": "Phiên dịch phòng này đã được đóng bởi chủ tọa."
        })
        .to_string();
        let _ = self.studio_tx.send(payload.clone());
        let clients: Vec<mpsc::Sender<String>> = {
            self.audience_clients
                .read()
                .await
                .values()
                .map(|c| c.tx.clone())
                .collect()
        };
        for tx in clients {
            let _ = tx.try_send(payload.clone());
        }
    }

    pub fn audience_url(&self) -> String {
        if self.room_id == "default" {
            format!("http://{}:{}/audience", self.lan_ip, self.port)
        } else {
            format!(
                "http://{}:{}/audience?room={}",
                self.lan_ip, self.port, self.room_id
            )
        }
    }

    /// Synchronize SessionBrain custom/domain terms into the live offline ASR hotword buffer.
    pub async fn sync_asr_hotwords(&self) {
        let phrases = {
            let b = self.brain.lock().await;
            b.stt_boost_phrases("vie_Latn")
        };
        if let Ok(mut w) = self.asr_hotwords.write() {
            *w = phrases;
        }
        self.asr_hotwords_ver.fetch_add(1, Ordering::Relaxed);
    }

    pub fn select_metal_for(
        &self,
        mt_mode: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> Option<&MetalMtEngine> {
        let ok = |m: &&MetalMtEngine| m.is_healthy() && m.supports_pair(src_lang, tgt_lang);
        if mt_mode == "offline-gemmax2" {
            self.metal_gemmax2
                .as_ref()
                .filter(ok)
                .or_else(|| self.metal_mt.as_ref().filter(ok))
        } else if mt_mode == "offline-hymt7b" {
            self.metal_hymt7b
                .as_ref()
                .filter(ok)
                .or_else(|| self.metal_mt.as_ref().filter(ok))
                .or_else(|| self.metal_gemmax2.as_ref().filter(ok))
        } else {
            // Method B Smart Offline ("offline-metal" / "offline-hymt2"):
            // Hy-MT2-1.8B for EN/JA/TH/KO/ZH + auto GemmaX2-2B for Lao/Khmer
            self.metal_mt
                .as_ref()
                .filter(ok)
                .or_else(|| self.metal_gemmax2.as_ref().filter(ok))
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
        self.sync_asr_hotwords().await;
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
    ) -> (u64, mpsc::Receiver<String>) {
        let id = self.next_client_id.fetch_add(1, Ordering::Relaxed);
        // Bounded channel prevents slow/stalled guest phones from growing server RAM unbounded
        let (tx, rx) = mpsc::channel(128);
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

        // Grab last 4 source sentences for discourse context + last 2 bilingual (src => mt) pairs for Pass-1
        let (ctx_prev, pass1_ctx): (Vec<String>, Vec<String>) = {
            let hist = self.history.read().await;
            let src_only = hist
                .iter()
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
                .collect();
            let bilingual = hist
                .iter()
                .rev()
                .take(2)
                .map(|h| {
                    let prev_s = h
                        .refined_source
                        .as_deref()
                        .unwrap_or(&h.source_text)
                        .trim();
                    let prev_m = h.translation.trim();
                    if h.target_lang == tgt_lang && !prev_m.is_empty() && prev_m != prev_s {
                        format!("{prev_s} => {prev_m}")
                    } else {
                        prev_s.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            (src_only, bilingual)
        };

        // Detect whether this conference session is currently discussing AI/CS
        let ai_domain_active = {
            let b = self.brain.lock().await;
            b.domain_id == "ai_computing"
                || b.detected_domain.contains("Trí tuệ Nhân tạo")
                || ctx_prev.iter().any(|s| {
                    let low = s.to_lowercase();
                    low.contains("trí tuệ nhân tạo")
                        || s.split_whitespace()
                            .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == "AI")
                })
        };

        // Normalize ALL-CAPS Zipformer output + remove spoken stutters/fillers/AI-homophone/voice-over typos
        let norm_src = normalize_vi_caps(&raw_clean);
        let cleaned_spoken = clean_spoken_for_mt_with_ctx(&norm_src, &src_lang, ai_domain_active);
        let clean = if cleaned_spoken.trim().is_empty() {
            norm_src
        } else {
            cleaned_spoken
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

        let mt_result: Result<(String, f64, f64, f64, String)> = if src_lang == tgt_lang {
            Ok((
                clean.clone(),
                0.0,
                0.0,
                0.0,
                "Cùng ngôn ngữ (Hiển thị trực tiếp)".to_string(),
            ))
        } else if !use_cloud_pass1 && metal_ok {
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
                    let targets: Vec<mpsc::Sender<String>> = {
                        let clients = state_stream.audience_clients.read().await;
                        clients
                            .values()
                            .filter(|c| c.lang == "main" || c.lang == tgt_stream)
                            .map(|c| c.tx.clone())
                            .collect()
                    };
                    for tx in targets {
                        let _ = tx.try_send(ev.clone());
                    }
                }
            });

            // Inject exact 6-language conference glossary + context-gated auditorium idioms + domain hint
            // + bilingual sliding context window directly into Pass-1 offline MT!
            let (pass1_glossary, pass1_domain) = {
                let brain = self.brain.lock().await;
                let pairs = brain.match_pass1_glossary(&clean, &src_lang, &tgt_lang);
                let dom = if brain.domain_id != "general" {
                    brain.domain_prompt_hint(&src_lang, &tgt_lang)
                } else {
                    String::new()
                };
                (pairs, dom)
            };

            let cancel_mt = Arc::new(AtomicU64::new(0));
            let res_opt = match tokio::time::timeout(
                std::time::Duration::from_secs(20),
                metal.translate_with_priority(
                    clean.clone(),
                    src_lang.clone(),
                    tgt_lang.clone(),
                    pass1_glossary,
                    pass1_ctx,
                    pass1_domain,
                    Some(tok_tx),
                    MtPriority::Pass1,
                    Some((cancel_mt.clone(), 0)),
                ),
            )
            .await
            {
                Ok(r) => r,
                Err(_) => {
                    // Signal worker thread to abort decoding immediately so GPU/CPU queue frees up!
                    cancel_mt.store(1, Ordering::SeqCst);
                    Err(anyhow!("Dịch ngoại tuyến vượt thời gian chờ 20s (CPU/GPU đang quá tải)"))
                }
            };
            let _ = forwarder.await;
            match res_opt {
                Ok(res) => {
                    self.usage
                        .add_local_translate_chars(clean.chars().count() as u64);
                    if res.tokens > 0 {
                        self.usage.add_local_metal_tokens(res.tokens as u64);
                    }
                    self.broadcast_usage();
                    Ok((
                        res.translation,
                        res.total_ms,
                        res.first_token_ms,
                        res.tok_per_sec,
                        format!("Tầng 1 • {} (0đ Offline)", res.backend),
                    ))
                }
                Err(e) => {
                    // Resilience fallback ONLY when NOT in strict offline-* mode (preserves Strict Offline Guarantee!)
                    if !is_offline_mode && self.cloud_mt.has_google_key() {
                        tracing::warn!(
                            "Local MT failed/timed out ({e}) — auto-recovering via Google Cloud Translate"
                        );
                        match self.cloud_mt.translate(&clean, &src_lang, &tgt_lang).await {
                            Ok(cr) => Ok((
                                cr.translation,
                                cr.total_ms,
                                cr.total_ms,
                                0.0,
                                format!("Tầng 1 • {} (Dự phòng tự động)", cr.backend),
                            )),
                            Err(_) => Err(e),
                        }
                    } else {
                        Err(e)
                    }
                }
            }
        } else if is_offline_mode {
            // Strict Offline Guarantee: never silently leak text over HTTP GET when user selected offline mode!
            Err(anyhow!(
                "Chế độ Offline không có model GGUF cục bộ hỗ trợ cặp ngôn ngữ {src_lang} → {tgt_lang}. Hãy nạp GemmaX2-2B (Lào/Khmer) hoặc chuyển sang chế độ Cloud."
            ))
        } else {
            let cloud_res = self.cloud_mt.translate(&clean, &src_lang, &tgt_lang).await;
            match cloud_res {
                Ok(res) => {
                    // Immediate Pass-1 Foreign-Script Leak Guard (e.g. Google Translate leaking Russian Cyrillic
                    // "консоль" into Vietnamese): seamlessly repair on local GPU BEFORE publishing to LED!
                    if crate::refiner::has_foreign_script_leak(&res.translation, &tgt_lang) {
                        if let Some(metal) = selected_metal.as_ref() {
                            let (guard_glossary, guard_domain) = {
                                let brain = self.brain.lock().await;
                                let pairs = brain.match_pass1_glossary(&clean, &src_lang, &tgt_lang);
                                let dom = brain.domain_prompt_hint(&src_lang, &tgt_lang);
                                (pairs, dom)
                            };
                            if let Ok(repaired) = metal
                                .translate_with_priority(
                                    clean.clone(),
                                    src_lang.clone(),
                                    tgt_lang.clone(),
                                    guard_glossary,
                                    pass1_ctx.clone(),
                                    guard_domain,
                                    None,
                                    MtPriority::Pass1,
                                    None,
                                )
                                .await
                            {
                                if !repaired.translation.trim().is_empty()
                                    && !crate::refiner::has_foreign_script_leak(&repaired.translation, &tgt_lang)
                                {
                                    if repaired.tokens > 0 {
                                        self.usage.add_local_metal_tokens(repaired.tokens as u64);
                                    }
                                    self.broadcast_usage();
                                    tracing::warn!(
                                        "Pass-1 Foreign-Script Leak Guard intercepted cloud leak ({} -> {}) and repaired via local GPU",
                                        src_lang,
                                        tgt_lang
                                    );
                                    Ok((
                                        repaired.translation,
                                        ((res.total_ms + repaired.total_ms) * 10.0).round() / 10.0,
                                        repaired.first_token_ms,
                                        repaired.tok_per_sec,
                                        format!("Tầng 1 • {} (Đã chặn lỗi rò chữ Cloud)", repaired.backend),
                                    ))
                                } else {
                                    Ok((
                                        res.translation,
                                        res.total_ms,
                                        res.total_ms,
                                        0.0,
                                        format!("Tầng 1 • {}", res.backend),
                                    ))
                                }
                            } else {
                                Ok((
                                    res.translation,
                                    res.total_ms,
                                    res.total_ms,
                                    0.0,
                                    format!("Tầng 1 • {}", res.backend),
                                ))
                            }
                        } else {
                            Ok((
                                res.translation,
                                res.total_ms,
                                res.total_ms,
                                0.0,
                                format!("Tầng 1 • {}", res.backend),
                            ))
                        }
                    } else {
                        Ok((
                            res.translation,
                            res.total_ms,
                            res.total_ms,
                            0.0,
                            format!("Tầng 1 • {}", res.backend),
                        ))
                    }
                }
                Err(e) => {
                    // Resilience failover: if auditorium Wi-Fi / Google Cloud fails mid-conference
                    // and a local offline GPU/CPU Hy-MT3 model is available, seamlessly keep translating offline!
                    if let Some(metal) = selected_metal.as_ref() {
                        tracing::warn!(
                            "Cloud MT failed ({e}) — auto-failing over to local offline MT so live subtitles never drop"
                        );
                        let (fb_glossary, fb_domain) = {
                            let brain = self.brain.lock().await;
                            let pairs = brain.match_pass1_glossary(&clean, &src_lang, &tgt_lang);
                            let dom = brain.domain_prompt_hint(&src_lang, &tgt_lang);
                            (pairs, dom)
                        };
                        let cancel_fb = Arc::new(AtomicU64::new(0));
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(20),
                            metal.translate_with_priority(
                                clean.clone(),
                                src_lang.clone(),
                                tgt_lang.clone(),
                                fb_glossary,
                                pass1_ctx.clone(),
                                fb_domain,
                                None,
                                MtPriority::Pass1,
                                Some((cancel_fb.clone(), 0)),
                            ),
                        )
                        .await
                        {
                            Ok(Ok(res)) => {
                                self.usage
                                    .add_local_translate_chars(clean.chars().count() as u64);
                                if res.tokens > 0 {
                                    self.usage.add_local_metal_tokens(res.tokens as u64);
                                }
                                self.broadcast_usage();
                                Ok((
                                    res.translation,
                                    res.total_ms,
                                    res.first_token_ms,
                                    res.tok_per_sec,
                                    format!("Tầng 1 • {} (Dự phòng mất mạng 0đ)", res.backend),
                                ))
                            }
                            _ => {
                                cancel_fb.store(1, Ordering::SeqCst);
                                Err(e)
                            }
                        }
                    } else {
                        Err(e)
                    }
                }
            }
        };

        let (translation, mt_ms, first_token_ms, tok_per_sec, backend) = match mt_result {
            Ok(v) => v,
            Err(e) => {
                let err_ev = serde_json::json!({
                    "type": "mt_error",
                    "id": entry_id,
                    "source_text": clean,
                    "error": e.to_string(),
                })
                .to_string();
                let _ = self.studio_tx.send(err_ev);
                return Err(e);
            }
        };

        let entry = HistoryEntry {
            id: entry_id,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            elapsed_ms: self.session_start.elapsed().as_millis() as u64,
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

        const MAX_HISTORY_ENTRIES: usize = 5000;
        const AUDIENCE_CACHE_WINDOW: u64 = 120;
        {
            let mut hist = self.history.write().await;
            if hist.len() >= MAX_HISTORY_ENTRIES {
                hist.pop_front();
            }
            hist.push_back(entry.clone());
        }
        {
            let mut cache = self.audience_cache.write().await;
            cache.retain(|(eid, _), _| eid.saturating_add(AUDIENCE_CACHE_WINDOW) >= entry_id);
            cache.insert((entry_id, tgt_lang.clone()), translation.clone());
        }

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

        // Spawn non-blocking Pass-2 Zero-Slide Scientific Refiner in background (capped at 2 concurrent per room)!
        let word_count = clean.split_whitespace().count();
        if settings.pass2_scientific && word_count >= 3 && src_lang != tgt_lang {
            if let Ok(permit) = self.pass2_sem.clone().try_acquire_owned() {
                let state_bg = self.clone();
                let entry_bg = entry.clone();
                let ctx_bg = ctx_prev;
                let pass2_backend = settings.pass2_backend.clone();
                let update_led = settings.refine_update_led;
                tokio::spawn(async move {
                    let _permit = permit;
                    state_bg
                        .run_pass2_refinement(entry_bg, ctx_bg, pass2_backend, update_led)
                        .await;
                });
            }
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
            elapsed_ms: self.session_start.elapsed().as_millis() as u64,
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

        const MAX_HISTORY_ENTRIES: usize = 5000;
        const AUDIENCE_CACHE_WINDOW: u64 = 120;
        {
            let mut hist = self.history.write().await;
            if hist.len() >= MAX_HISTORY_ENTRIES {
                hist.pop_front();
            }
            hist.push_back(entry.clone());
        }
        {
            let mut cache = self.audience_cache.write().await;
            cache.retain(|(eid, _), _| eid.saturating_add(AUDIENCE_CACHE_WINDOW) >= entry_id);
            cache.insert((entry_id, tgt_lang.clone()), trans);
        }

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

        // Snapshot SessionBrain and RELEASE the lock BEFORE awaiting Gemini/LLM (prevents blocking /api/health, /api/export, /api/settings!)
        let mut working_brain = {
            let brain = self.brain.lock().await;
            brain.clone()
        };
        let outcome_res = self
            .refiner
            .refine(
                &entry.source_text,
                &entry.draft_translation,
                &entry.source_lang,
                &entry.target_lang,
                &recent_context,
                &mut working_brain,
                &pass2_backend,
                &gemini_key,
                active_metal,
            )
            .await;

        let Ok(outcome) = outcome_res else {
            tracing::warn!("Pass-2 refinement error: {:?}", outcome_res.err());
            return;
        };

        let brain_snap = {
            let mut brain = self.brain.lock().await;
            brain.merge_refine_outcome(&outcome, &entry.source_text);
            brain.clone()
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
            if let Some(slot) = hist.iter_mut().rev().find(|h| h.id == entry.id) {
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
            let matching_txs: Vec<mpsc::Sender<String>> = {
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
                let _ = tx.try_send(qr_patch.clone());
            }

            if source_repaired {
                let mut repaired_entry = updated_entry.clone();
                repaired_entry.source_text = updated_entry
                    .refined_source
                    .clone()
                    .unwrap_or_else(|| updated_entry.source_text.clone());
                // Only inject terms actually matching THIS sentence (never dump all 50 auto_terms into prompt!)
                let (matched_terms, _) = brain_snap.match_academic_terms(
                    &repaired_entry.source_text,
                    &repaired_entry.source_lang,
                    &repaired_entry.target_lang,
                );
                self.fanout_to_audience(repaired_entry, matched_terms, recent_context, true)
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
        let mut by_lang: HashMap<String, Vec<mpsc::Sender<String>>> = HashMap::new();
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
                        let _ = tx.try_send(payload.clone());
                    }
                }
                continue;
            }

            // Same-language 0ms / 0đ short-circuit (e.g. guest selected speaker's own language!)
            if lang == entry.source_lang {
                self.audience_cache
                    .write()
                    .await
                    .insert((entry.id, lang.clone()), entry.source_text.clone());
                let msg_type = if is_refine_patch { "refined" } else { "final" };
                let payload = serde_json::json!({
                    "type": msg_type,
                    "id": entry.id,
                    "timestamp": entry.timestamp,
                    "source_text": entry.source_text,
                    "translation": entry.source_text,
                    "source_lang": entry.source_lang,
                    "target_lang": lang,
                    "mt_ms": 0.0,
                    "backend": "Ngôn ngữ gốc (0ms • 0đ)",
                })
                .to_string();
                for tx in senders {
                    let _ = tx.try_send(payload.clone());
                }
                continue;
            }

            let state = self.clone();
            let entry_c = entry.clone();
            let glossary_c = glossary.clone();
            let ctx_c = ctx_prev.clone();
            tokio::spawn(async move {
                // Reuse cached translation if already computed for this (entry_id, lang)
                if !is_refine_patch {
                    if let Some(cached) = state
                        .audience_cache
                        .read()
                        .await
                        .get(&(entry_c.id, lang.clone()))
                        .cloned()
                    {
                        let payload = serde_json::json!({
                            "type": "final",
                            "id": entry_c.id,
                            "timestamp": entry_c.timestamp,
                            "source_text": entry_c.source_text,
                            "translation": cached,
                            "source_lang": entry_c.source_lang,
                            "target_lang": lang,
                            "mt_ms": 0.0,
                            "backend": "Cache (0đ)",
                        })
                        .to_string();
                        for tx in senders {
                            let _ = tx.try_send(payload.clone());
                        }
                        return;
                    }
                }

                let cur_mt = state.settings.read().await.mt_mode.clone();
                let is_offline_mode = AppState::is_offline_mt_mode(&cur_mt);
                // Match 6-language conference terms specifically for THIS guest language!
                let lang_glossary = {
                    let brain = state.brain.lock().await;
                    let (mut pairs, _) = brain.match_academic_terms(
                        &entry_c.source_text,
                        &entry_c.source_lang,
                        &lang,
                    );
                    if pairs.is_empty() {
                        pairs = glossary_c;
                    }
                    pairs
                };
                let fanout_ctx: Vec<String> = ctx_c.iter().rev().take(2).cloned().collect::<Vec<_>>().into_iter().rev().collect();
                let result: Result<(String, f64, String)> = if is_offline_mode {
                    if let Some(metal) = state.select_metal_for(&cur_mt, &entry_c.source_lang, &lang) {
                        metal
                            .translate_with_priority(
                                entry_c.source_text.clone(),
                                entry_c.source_lang.clone(),
                                lang.clone(),
                                lang_glossary,
                                fanout_ctx,
                                String::new(),
                                None,
                                MtPriority::Fanout,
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
                        tracing::warn!(
                            "Strict Offline mode: skipping fan-out for unsupported pair {} -> {}",
                            entry_c.source_lang,
                            lang
                        );
                        Err(anyhow!("Offline model does not support {lang}"))
                    }
                } else if !is_refine_patch && state.cloud_mt.has_google_key() {
                    let cloud_res = state
                        .cloud_mt
                        .translate(&entry_c.source_text, &entry_c.source_lang, &lang)
                        .await;
                    match cloud_res {
                        Ok(r) => {
                            // Guard guest languages too against Cloud Cyrillic/foreign-script leaks!
                            if crate::refiner::has_foreign_script_leak(&r.translation, &lang) {
                                if let Some(metal) =
                                    state.select_metal_for(&cur_mt, &entry_c.source_lang, &lang)
                                {
                                    if let Ok(rep) = metal
                                        .translate_with_priority(
                                            entry_c.source_text.clone(),
                                            entry_c.source_lang.clone(),
                                            lang.clone(),
                                            lang_glossary,
                                            fanout_ctx,
                                            String::new(),
                                            None,
                                            MtPriority::Fanout,
                                            None,
                                        )
                                        .await
                                    {
                                        if !rep.translation.trim().is_empty()
                                            && !crate::refiner::has_foreign_script_leak(
                                                &rep.translation,
                                                &lang,
                                            )
                                        {
                                            if rep.tokens > 0 {
                                                state.usage.add_local_metal_tokens(rep.tokens as u64);
                                            }
                                            Ok((
                                                rep.translation,
                                                ((r.total_ms + rep.total_ms) * 10.0).round() / 10.0,
                                                format!("{} (Đã chặn lỗi rò chữ Cloud)", rep.backend),
                                            ))
                                        } else {
                                            Ok((r.translation, r.total_ms, r.backend))
                                        }
                                    } else {
                                        Ok((r.translation, r.total_ms, r.backend))
                                    }
                                } else {
                                    Ok((r.translation, r.total_ms, r.backend))
                                }
                            } else {
                                Ok((r.translation, r.total_ms, r.backend))
                            }
                        }
                        Err(e) => Err(e),
                    }
                } else if let Some(metal) = state.select_metal_for(&cur_mt, &entry_c.source_lang, &lang) {
                    metal
                        .translate_with_priority(
                            entry_c.source_text.clone(),
                            entry_c.source_lang.clone(),
                            lang.clone(),
                            lang_glossary,
                            fanout_ctx,
                            String::new(),
                            None,
                            MtPriority::Fanout,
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
                        let _ = tx.try_send(payload.clone());
                    }
                    state.broadcast_usage();
                }
            });
        }
    }

    /// Single-flight cached translation for audience backfill: if 100 guests connect simultaneously
    /// requesting the same `(entry_id, lang)`, only ONE translation runs and the other 99 await it.
    async fn backfill_translate_singleflight(
        self: &Arc<Self>,
        entry: &HistoryEntry,
        effective_src: &str,
        eff_lang: &str,
        cur_mt: &str,
        is_offline_mode: bool,
        allow_offline_local: bool,
    ) -> Option<String> {
        if eff_lang == entry.source_lang {
            return Some(effective_src.to_string());
        }
        let key = (entry.id, eff_lang.to_string());
        if let Some(cached) = self.audience_cache.read().await.get(&key).cloned() {
            return Some(cached);
        }

        let (notify, is_leader) = {
            let mut inflight = self.backfill_inflight.lock().await;
            if let Some(existing) = inflight.get(&key) {
                (existing.clone(), false)
            } else {
                let n = Arc::new(tokio::sync::Notify::new());
                inflight.insert(key.clone(), n.clone());
                (n, true)
            }
        };

        if !is_leader {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(15), notify.notified()).await;
            return self.audience_cache.read().await.get(&key).cloned();
        }

        let computed: Option<String> = if is_offline_mode {
            if !allow_offline_local {
                None
            } else if let Some(metal) = self.select_metal_for(cur_mt, &entry.source_lang, eff_lang) {
                metal
                    .translate_with_priority(
                        effective_src.to_string(),
                        entry.source_lang.clone(),
                        eff_lang.to_string(),
                        vec![],
                        vec![],
                        String::new(),
                        None,
                        MtPriority::Backfill,
                        None,
                    )
                    .await
                    .ok()
                    .map(|r| r.translation)
            } else {
                // Strict Offline mode: do NOT leak to external free endpoint
                None
            }
        } else if self.cloud_mt.has_google_key() {
            self.cloud_mt
                .translate(effective_src, &entry.source_lang, eff_lang)
                .await
                .ok()
                .map(|r| r.translation)
        } else if !allow_offline_local {
            None
        } else if let Some(metal) = self.select_metal_for(cur_mt, &entry.source_lang, eff_lang) {
            metal
                .translate_with_priority(
                    effective_src.to_string(),
                    entry.source_lang.clone(),
                    eff_lang.to_string(),
                    vec![],
                    vec![],
                    String::new(),
                    None,
                    MtPriority::Backfill,
                    None,
                )
                .await
                .ok()
                .map(|r| r.translation)
        } else {
            None
        };

        if let Some(ref tr) = computed {
            self.audience_cache
                .write()
                .await
                .insert(key.clone(), tr.clone());
        }
        {
            let mut inflight = self.backfill_inflight.lock().await;
            inflight.remove(&key);
        }
        notify.notify_waiters();
        computed
    }

    pub async fn backfill_client(self: &Arc<Self>, tx: &mpsc::Sender<String>, lang: &str) {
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
        let cur_mt = self.settings.read().await.mt_mode.clone();
        let is_offline_mode = Self::is_offline_mt_mode(&cur_mt);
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

            let tr = if eff_lang == e.target_lang {
                e.translation.clone()
            } else {
                let allow_local = idx >= allow_offline_from && offline_translated < 2;
                let had_cached = self
                    .audience_cache
                    .read()
                    .await
                    .contains_key(&(e.id, eff_lang.clone()));
                let res = self
                    .backfill_translate_singleflight(
                        &e,
                        &effective_src,
                        &eff_lang,
                        &cur_mt,
                        is_offline_mode,
                        allow_local,
                    )
                    .await;
                if !had_cached && allow_local && res.is_some() {
                    offline_translated += 1;
                }
                res.unwrap_or_else(|| e.translation.clone())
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
        let _ = tx.try_send(msg);
    }

    pub async fn start_live_capture(
        self: &Arc<Self>,
        device_index: Option<usize>,
        asr_model: String,
        mt_mode: String,
        source_lang: String,
        target_lang: String,
    ) -> Result<EngineSettings> {
        // Serialize start/stop transitions to prevent concurrent pipeline races
        let _lifecycle = self.lifecycle_lock.lock().await;
        self.stop_live_capture_unlocked().await;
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

        let (pcm_tx, pcm_rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(128);
        let is_browser_source = matches!(
            device_index,
            Some(BROWSER_MIC_DEVICE_INDEX) | Some(BROWSER_TAB_DEVICE_INDEX)
        );
        let (mic, browser_pcm_tx, dev_info) = if is_browser_source {
            let label = if device_index == Some(BROWSER_TAB_DEVICE_INDEX) {
                "Âm thanh Tab / YouTube (Trình duyệt từ xa)".to_string()
            } else {
                "Micro trình duyệt (Laptop từ xa)".to_string()
            };
            (None, Some(pcm_tx), label)
        } else {
            let rms_tx_mic = self.rms_tx.clone();
            let (m, info) = tokio::task::spawn_blocking(move || {
                start_mic_capture(device_index, pcm_tx, rms_tx_mic)
            })
            .await
            .map_err(|e| anyhow!("Audio capture spawn error: {e}"))??;
            (Some(m), None, info)
        };

        if asr_model == "google-cloud-stt" {
            let api_key = self.cloud_mt.google_key();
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
                    if let Some(m) = mic {
                        tokio::task::spawn_blocking(move || m.stop()).await.ok();
                    }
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
                                let aud_txs: Vec<mpsc::Sender<String>> = {
                                    let clients = state_bg.audience_clients.read().await;
                                    clients.values().map(|c| c.tx.clone()).collect()
                                };
                                for tx in aud_txs {
                                    let _ = tx.try_send(partial_msg.clone());
                                }
                            }

                            // Disable mid-sentence local LLM preview on CPU-only builds to prevent queue backlog/latency drift!
                            #[cfg(any(
                                target_os = "macos",
                                feature = "windows-vulkan",
                                feature = "windows-cuda"
                            ))]
                            let allow_local_preview = true;
                            #[cfg(not(any(
                                target_os = "macos",
                                feature = "windows-vulkan",
                                feature = "windows-cuda"
                            )))]
                            let allow_local_preview = false;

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
                            if allow_local_preview
                                && grew_enough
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
                                        let targets: Vec<mpsc::Sender<String>> = {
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
                                    let mut extra_by_lang: HashMap<String, Vec<mpsc::Sender<String>>> = HashMap::new();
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
                                                let _ = tx.try_send(st_ev.clone());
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
                browser_pcm_tx,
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
                    if let Some(m) = mic {
                        tokio::task::spawn_blocking(move || m.stop()).await.ok();
                    }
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
                // FIFO commit worker preserves strict chronological order for Soniox finals
                let (commit_tx, mut commit_rx) =
                    mpsc::unbounded_channel::<(String, String, String, f64)>();
                let st_commit = state_bg.clone();
                let commit_worker = tokio::spawn(async move {
                    while let Some((orig, trans, det, lat)) = commit_rx.recv().await {
                        if let Err(e) = st_commit
                            .publish_soniox_final(orig, trans, det, lat)
                            .await
                        {
                            tracing::warn!("Soniox commit error: {e}");
                        }
                    }
                });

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
                                    let targets: Vec<mpsc::Sender<String>> = {
                                        let clients = state_bg.audience_clients.read().await;
                                        clients
                                            .values()
                                            .filter(|c| c.lang == "main" || c.lang == tgt_for_partial)
                                            .map(|c| c.tx.clone())
                                            .collect()
                                    };
                                    for tx in targets {
                                        let _ = tx.try_send(st_ev.clone());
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
                            let _ = commit_tx.send((orig, trans, detected_lang, latency_ms));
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
            s.active_asr_name = "Soniox Cloud Pro (60 NN • WebSocket Rust)".to_string();
            let snap = s.clone();
            drop(s);

            *self.pipeline.lock().await = Some(ActivePipeline {
                mic,
                browser_pcm_tx,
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

        // Offline Pure Rust `sherpa-onnx` path (load ONNX models off the Tokio worker threads!)
        let asr_model_load = asr_model.clone();
        let models_load = self.models.clone();
        let mut engine = match tokio::task::spawn_blocking(move || {
            RustAsrEngine::load(&asr_model_load, &models_load)
        })
        .await
        .map_err(|e| anyhow!("ASR load join error: {e}"))
        .and_then(|r| r)
        {
            Ok(e) => e,
            Err(e) => {
                if let Some(m) = mic {
                    tokio::task::spawn_blocking(move || m.stop()).await.ok();
                }
                return Err(e);
            }
        };
        let active_asr_name = match &engine {
            RustAsrEngine::OnlineStreaming { name, .. } => name.clone(),
            RustAsrEngine::HybridViTwoPass { name, .. } => name.clone(),
            RustAsrEngine::OfflineVad { name, .. } => name.clone(),
        };

        // Bounded FIFO commit worker preserves chronological order while preventing unbounded latency pileup on CPU-only PCs
        let (off_commit_tx, mut off_commit_rx) =
            mpsc::channel::<(String, String, String, f64)>(48);
        let st_off_commit = self.clone();
        let mt_stab = Arc::new(Mutex::new(PrefixStabilizer::new(100)));
        let extra_mt_stabs = Arc::new(Mutex::new(
            HashMap::<String, Arc<Mutex<PrefixStabilizer>>>::new(),
        ));
        let mt_stab_commit = mt_stab.clone();
        let extra_stabs_commit = extra_mt_stabs.clone();
        let off_commit_task = tokio::spawn(async move {
            let mut pending: Option<(String, String, String, f64)> = None;
            loop {
                let next_item = if let Some((ref p_txt, _, _, _)) = pending {
                    let wait_ms = if p_txt.split_whitespace().count() <= 2 {
                        3000
                    } else {
                        1600
                    };
                    match tokio::time::timeout(
                        std::time::Duration::from_millis(wait_ms),
                        off_commit_rx.recv(),
                    )
                    .await
                    {
                        Ok(Some(item)) => Some(item),
                        Ok(None) => None,
                        Err(_) => {
                            if let Some((txt, det, tl, asr_ms)) = pending.take() {
                                // Drop lone 1-word dangling hesitation ("ĐỂ", "THÌ", "VÀ") if speaker stopped
                                if txt.split_whitespace().count() == 1 && ends_with_dangling_tail(&txt) {
                                    continue;
                                }
                                mt_stab_commit.lock().await.reset();
                                extra_stabs_commit.lock().await.clear();
                                if let Err(e) = st_off_commit
                                    .translate_and_publish(txt, Some(det), Some(tl), None, asr_ms)
                                    .await
                                {
                                    tracing::warn!("Offline ASR commit translate error: {e}");
                                }
                            }
                            continue;
                        }
                    }
                } else {
                    off_commit_rx.recv().await
                };

                let Some((txt, det, tl, asr_ms)) = next_item else {
                    if let Some((p_txt, p_det, p_tl, p_asr)) = pending.take() {
                        let _ = st_off_commit
                            .translate_and_publish(p_txt, Some(p_det), Some(p_tl), None, p_asr)
                            .await;
                    }
                    break;
                };

                let (merged_txt, merged_det, merged_tl, merged_asr) =
                    if let Some((p_txt, p_det, p_tl, p_asr)) = pending.take() {
                        if p_det == det && p_tl == tl {
                            (format!("{p_txt} {txt}"), det, tl, p_asr.max(asr_ms))
                        } else {
                            let _ = st_off_commit
                                .translate_and_publish(p_txt, Some(p_det), Some(p_tl), None, p_asr)
                                .await;
                            (txt, det, tl, asr_ms)
                        }
                    } else {
                        (txt, det, tl, asr_ms)
                    };

                // If speaker briefly paused on a dangling preposition/classifier ("...hướng dẫn của"),
                // wait up to 1.6s to merge the immediately following noun phrase into one intact sentence!
                if merged_txt.split_whitespace().count() <= 34 && ends_with_dangling_tail(&merged_txt) {
                    pending = Some((merged_txt, merged_det, merged_tl, merged_asr));
                    continue;
                }

                mt_stab_commit.lock().await.reset();
                extra_stabs_commit.lock().await.clear();
                if let Err(e) = st_off_commit
                    .translate_and_publish(
                        merged_txt,
                        Some(merged_det),
                        Some(merged_tl),
                        None,
                        merged_asr,
                    )
                    .await
                {
                    tracing::warn!("Offline ASR commit translate error: {e}");
                }
            }
        });

        let state_bg = self.clone();
        let rt_handle = tokio::runtime::Handle::current();
        let tgt_l_off = target_lang.clone();
        let hw_shared = self.asr_hotwords.clone();
        let hw_ver_shared = self.asr_hotwords_ver.clone();
        // Seed initial dynamic hotwords from SessionBrain right at capture start
        self.sync_asr_hotwords().await;

        let asr_thread = std::thread::Builder::new()
            .name("auravoice-asr".into())
            .spawn(move || {
                let mut applied_hw_ver = u64::MAX;
                let mut asr_stab = PrefixStabilizer::new(120);
                let mut clause_committer = ClauseCommitter::new_offline_fast();
                let turn_gen = Arc::new(AtomicU64::new(1));
                let partial_inflight = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let mut last_tr_words = 0usize;
                let mut last_tr_at = std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(5))
                    .unwrap_or_else(std::time::Instant::now);
                let silence_pad = vec![0.0f32; 4800]; // 0.30s silence padding when Loopback/ScreenCaptureKit pauses
                let mut idle_ticks = 0u32;

                // Wordly / Interprefy no-flicker standard: emit calm monotonic source words while speaking,
                // and commit grammatically stable translated clauses (15–25 words via ClauseCommitter)
                // without mid-sentence English rewrites competing for GPU & eye focus!
                let allow_local_preview = false;

                loop {
                    let chunk = match pcm_rx.recv_timeout(std::time::Duration::from_millis(300)) {
                        Ok(c) => {
                            idle_ticks = 0;
                            let rms = (c.iter().map(|&x| x * x).sum::<f32>() / c.len().max(1) as f32).sqrt();
                            if rms >= 0.004 {
                                state_bg.usage.add_local_stt_ms(100);
                            }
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
                    let cur_hw_ver = hw_ver_shared.load(Ordering::Relaxed);
                    if cur_hw_ver != applied_hw_ver {
                        applied_hw_ver = cur_hw_ver;
                        if let Ok(phrases) = hw_shared.read() {
                            engine.set_hotwords(&phrases);
                        }
                    }
                    let events = engine.push_audio(&chunk);
                    for ev in events {
                        if !ev.is_final {
                            let norm = normalize_vi_caps(&ev.text);
                            let stab = asr_stab.update(&norm);
                            if !stab.should_emit {
                                continue;
                            }
                            let step = clause_committer.on_partial(&stab.confirmed, &stab.tentative);
                            if !step.to_commit.is_empty() {
                                turn_gen.fetch_add(1, Ordering::SeqCst);
                                last_tr_words = 0;
                                for clause in step.to_commit {
                                    if off_commit_tx
                                        .try_send((
                                            clause,
                                            ev.detected_lang.clone(),
                                            tgt_l_off.clone(),
                                            ev.asr_ms,
                                        ))
                                        .is_err()
                                    {
                                        tracing::warn!("Offline ASR commit queue saturated (48) — skipped stale clause");
                                    }
                                }
                            }
                            if !step.rem_full.is_empty() {
                                let partial_msg = serde_json::json!({
                                    "type": "asr_partial",
                                    "text": step.rem_full,
                                    "confirmed": step.rem_confirmed,
                                    "tentative": step.rem_tentative,
                                    "detected_lang": ev.detected_lang,
                                    "asr_ms": ev.asr_ms,
                                    "engine_name": ev.engine_name,
                                })
                                .to_string();
                                let _ = state_bg.studio_tx.send(partial_msg.clone());
                                let aud_txs: Vec<mpsc::Sender<String>> = {
                                    let guard = state_bg.audience_clients.blocking_read();
                                    guard.values().map(|c| c.tx.clone()).collect()
                                };
                                for tx in aud_txs {
                                    let _ = tx.try_send(partial_msg.clone());
                                }
                            }

                            // Mid-sentence local LLM preview (disabled by default in Calm Conference mode)
                            let wc = step.rem_full.split_whitespace().count();
                            let elapsed_ms = last_tr_at.elapsed().as_millis();
                            if allow_local_preview
                                && wc >= 4
                                && wc >= last_tr_words + 3
                                && elapsed_ms >= 650
                                && state_bg.metal_mt.is_some()
                                && !partial_inflight.swap(true, Ordering::SeqCst)
                            {
                                last_tr_words = wc;
                                last_tr_at = std::time::Instant::now();
                                let st = state_bg.clone();
                                let snap_src = step.rem_full.clone();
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
                                        let targets: Vec<mpsc::Sender<String>> = {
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

                                    let mut extra_by_lang: HashMap<String, Vec<mpsc::Sender<String>>> = HashMap::new();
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
                                                let _ = tx.try_send(st_ev.clone());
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
                            let norm_final = normalize_vi_caps(&ev.text);
                            let tails = clause_committer.on_final(&norm_final);
                            for tail in tails {
                                if off_commit_tx
                                    .try_send((
                                        tail,
                                        ev.detected_lang.clone(),
                                        tgt_l_off.clone(),
                                        ev.asr_ms,
                                    ))
                                    .is_err()
                                {
                                    tracing::warn!("Offline ASR commit queue saturated (48) — skipped stale final");
                                }
                            }
                        }
                    }
                }
                drop(off_commit_tx);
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
            browser_pcm_tx,
            asr_thread: Some(asr_thread),
            soniox: None,
            google_grpc: None,
            soniox_ev_task: Some(off_commit_task),
        });

        let _ = self.studio_tx.send(
            serde_json::json!({ "type": "status", "settings": snap }).to_string(),
        );
        Ok(snap)
    }

    pub async fn get_browser_pcm_sender(&self) -> Option<std::sync::mpsc::SyncSender<Vec<f32>>> {
        self.pipeline
            .lock()
            .await
            .as_ref()
            .and_then(|p| p.browser_pcm_tx.clone())
    }

    pub async fn stop_live_capture(&self) {
        let _lifecycle = self.lifecycle_lock.lock().await;
        self.stop_live_capture_unlocked().await;
    }

    async fn stop_live_capture_unlocked(&self) {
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
            let _ = c.tx.try_send(stop_msg.clone());
        }
    }
}

/// Emits one calm Wait-k stabilized phrase preview on GPU-accelerated local MT with pre-execution
/// and per-token cancellation via `gen_ref` / `gen_now`.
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
    targets: Vec<mpsc::Sender<String>>,
) {
    if !metal.supports_pair(det, tgt_lang) || gen_ref.load(Ordering::SeqCst) != gen_now {
        return;
    }
    if let Ok(res) = metal
        .translate_with_priority(
            snap_src.to_string(),
            det.to_string(),
            tgt_lang.to_string(),
            vec![],
            vec![],
            String::new(),
            None,
            MtPriority::Preview,
            Some((gen_ref.clone(), gen_now)),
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
            let _ = tx.try_send(st_ev.clone());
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

    #[test]
    fn test_sanitize_room_id_vietnamese_slugs() {
        assert_eq!(
            sanitize_room_id("Hội thảo Kiến trúc Bền vững 2026"),
            "hoi-thao-kien-truc-ben-vung-2026"
        );
        assert_eq!(sanitize_room_id("Phòng B201 — ĐH Nhật Bản"), "phong-b201-dh-nhat-ban");
        assert_eq!(sanitize_room_id("   Hội trường   A!!!  "), "hoi-truong-a");
        assert_eq!(sanitize_room_id("!!!"), "");
    }

    #[tokio::test]
    async fn test_room_manager_multi_room_isolation_and_pin() {
        let mgr = RoomManager::new_for_unit_test(18899);
        assert_eq!(mgr.list_rooms().await.len(), 1);

        let room_a = mgr
            .create_room(
                "Hội trường A".to_string(),
                None,
                Some("2026".to_string()),
                Some("vie_Latn".to_string()),
                Some("eng_Latn".to_string()),
                Some("cloud-google".to_string()),
            )
            .await
            .expect("create room A");
        let room_b = mgr
            .create_room(
                "Phòng B201 — Nhật Bản".to_string(),
                None,
                None,
                Some("vie_Latn".to_string()),
                Some("jpn_Jpan".to_string()),
                Some("cloud-google".to_string()),
            )
            .await
            .expect("create room B");

        assert_eq!(room_a.room_id, "hoi-truong-a");
        assert_eq!(room_b.room_id, "phong-b201-nhat-ban");
        assert!(room_a.has_pin().await);
        assert!(!room_a.verify_pin(None).await);
        assert!(!room_a.verify_pin(Some("0000")).await);
        assert!(room_a.verify_pin(Some("2026")).await);
        assert!(!room_b.has_pin().await);
        assert!(room_b.verify_pin(None).await);

        // Settings & audience must be 100% isolated between rooms
        assert_eq!(room_a.settings.read().await.target_lang, "eng_Latn");
        assert_eq!(room_b.settings.read().await.target_lang, "jpn_Jpan");
        let (_cid_a, mut rx_a) = room_a.register_audience("eng_Latn".to_string()).await;
        let (_cid_b, mut rx_b) = room_b.register_audience("jpn_Jpan".to_string()).await;
        assert_eq!(room_a.audience_clients.read().await.len(), 1);
        assert_eq!(room_b.audience_clients.read().await.len(), 1);
        assert_eq!(mgr.total_audience().await, 2);

        // Shared Google API key update must propagate to all rooms immediately
        mgr.core.cloud_mt.set_google_key("TEST_SHARED_KEY_999");
        assert_eq!(room_a.cloud_mt.google_key(), "TEST_SHARED_KEY_999");
        assert_eq!(room_b.cloud_mt.google_key(), "TEST_SHARED_KEY_999");

        // Deleting default room must fail; wrong PIN must fail; correct PIN deletes & notifies
        assert!(mgr.delete_room("default", None, false).await.is_err());
        assert!(mgr.delete_room("hoi-truong-a", Some("wrong"), false).await.is_err());
        mgr.delete_room("hoi-truong-a", Some("2026"), false)
            .await
            .expect("delete room A with right PIN");
        assert!(mgr.get_room(Some("hoi-truong-a")).await.is_none());
        assert!(mgr.get_room(Some("phong-b201-nhat-ban")).await.is_some());

        // Audience in deleted room A receives room_closed while room B stays untouched
        let mut msgs_a = Vec::new();
        while let Ok(m) = rx_a.try_recv() {
            msgs_a.push(m);
        }
        assert!(
            msgs_a.iter().any(|m| m.contains("room_closed")),
            "expected room_closed in {msgs_a:?}"
        );
        assert!(rx_b.try_recv().is_err());
    }

    #[tokio::test]
    async fn test_conference_history_retains_over_60_for_full_export() {
        let mgr = RoomManager::new_for_unit_test(18898);
        let room = mgr.default_room().await;
        // Disable Pass-2 so test runs deterministically with 0 external calls
        {
            let mut s = room.settings.write().await;
            s.pass2_scientific = false;
        }
        for i in 1..=140u64 {
            room.translate_and_publish(
                format!("Câu phát biểu hội nghị số {i}"),
                Some("vie_Latn".to_string()),
                Some("vie_Latn".to_string()),
                Some("offline-metal".to_string()),
                10.0,
            )
            .await
            .expect("publish same-lang entry");
        }
        // Full conference history MUST NOT truncate at 60!
        let hist_len = room.history.read().await.len();
        assert_eq!(hist_len, 140, "expected all 140 conference utterances retained");
        // Audience cache MUST stay bounded to ~121 recent entries!
        let cache_len = room.audience_cache.read().await.len();
        assert!(
            cache_len <= 125,
            "audience_cache should remain bounded, got {cache_len}"
        );
    }
}

/// Multi-Room Conference Coordinator sharing one GPU/Cloud core across isolated rooms.
pub struct RoomManager {
    pub core: Arc<SharedCore>,
    rooms: RwLock<BTreeMap<String, Arc<AppState>>>,
    next_auto_id: AtomicU64,
}

impl RoomManager {
    pub const MAX_ROOMS: usize = 24;

    pub fn new_with_options(
        port: u16,
        cold_start_ms: f64,
        lan_ip_override: Option<String>,
        admin_token: Option<String>,
    ) -> Arc<Self> {
        let core =
            SharedCore::new_with_options(port, cold_start_ms, lan_ip_override, admin_token, true);
        let default_room = AppState::from_shared_core(
            &core,
            "default".to_string(),
            "Hội trường chính".to_string(),
            None,
            None,
            None,
            None,
        );
        let mut map = BTreeMap::new();
        map.insert("default".to_string(), default_room);
        Arc::new(Self {
            core,
            rooms: RwLock::new(map),
            next_auto_id: AtomicU64::new(1),
        })
    }

    #[cfg(test)]
    pub fn new_for_unit_test(port: u16) -> Arc<Self> {
        let core = SharedCore::new_with_options(port, 0.5, Some("127.0.0.1".to_string()), None, false);
        let default_room = AppState::from_shared_core(
            &core,
            "default".to_string(),
            "Hội trường chính".to_string(),
            None,
            None,
            None,
            None,
        );
        let mut map = BTreeMap::new();
        map.insert("default".to_string(), default_room);
        Arc::new(Self {
            core,
            rooms: RwLock::new(map),
            next_auto_id: AtomicU64::new(1),
        })
    }

    /// Spawn background idle-room reaper (cleans up unused non-default rooms idle > 4 hours).
    pub fn spawn_idle_reaper(self: &Arc<Self>) {
        let mgr = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(600));
            interval.tick().await;
            loop {
                interval.tick().await;
                mgr.prune_idle_rooms(4 * 3600).await;
            }
        });
    }

    pub async fn prune_idle_rooms(&self, max_idle_secs: u64) {
        let candidates: Vec<(String, Arc<AppState>)> = {
            let guard = self.rooms.read().await;
            guard
                .iter()
                .filter(|(k, _)| k.as_str() != "default")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        let mut to_remove = Vec::new();
        for (id, room) in candidates {
            let running = room.settings.read().await.running;
            let audience = room.audience_clients.read().await.len();
            if !running && audience == 0 && room.idle_secs() >= max_idle_secs {
                to_remove.push(id);
            }
        }
        if !to_remove.is_empty() {
            let mut guard = self.rooms.write().await;
            for id in to_remove {
                if let Some(r) = guard.remove(&id) {
                    tracing::info!("Auto-pruned idle conference room '{id}'");
                    r.notify_room_closed().await;
                }
            }
        }
    }

    pub async fn default_room(&self) -> Arc<AppState> {
        self.rooms
            .read()
            .await
            .get("default")
            .cloned()
            .expect("default room always exists")
    }

    pub async fn get_room(&self, room_id: Option<&str>) -> Option<Arc<AppState>> {
        let key = room_id
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "default".to_string());
        let room = self.rooms.read().await.get(&key).cloned()?;
        room.touch_activity();
        Some(room)
    }

    pub async fn create_room(
        &self,
        name: String,
        custom_slug: Option<String>,
        pin: Option<String>,
        source_lang: Option<String>,
        target_lang: Option<String>,
        mt_mode: Option<String>,
    ) -> Result<Arc<AppState>> {
        let clean_name = name.trim();
        let display_name = if clean_name.is_empty() {
            format!("Phiên họp #{}", self.next_auto_id.load(Ordering::Relaxed))
        } else {
            clean_name.chars().take(80).collect()
        };

        let base_slug = custom_slug
            .as_deref()
            .map(sanitize_room_id)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let s = sanitize_room_id(&display_name);
                if s.is_empty() { None } else { Some(s) }
            })
            .unwrap_or_else(|| {
                let n = self.next_auto_id.fetch_add(1, Ordering::Relaxed);
                format!("phong-{n}")
            });

        let mut guard = self.rooms.write().await;
        if guard.len() >= Self::MAX_ROOMS {
            return Err(anyhow!(
                "Đã đạt giới hạn tối đa {} phòng mở song song. Vui lòng đóng bớt phòng không còn sử dụng.",
                Self::MAX_ROOMS
            ));
        }

        let mut slug = if base_slug == "default" {
            "phong-2".to_string()
        } else {
            base_slug.clone()
        };
        if guard.contains_key(&slug) {
            let mut suffix = 2u32;
            loop {
                let cand = format!("{slug}-{suffix}");
                if !guard.contains_key(&cand) {
                    slug = cand;
                    break;
                }
                suffix += 1;
            }
        }

        let clean_pin = pin
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref p) = clean_pin {
            if p.chars().count() < 4 || p.chars().count() > 24 {
                return Err(anyhow!("Mã PIN chủ tọa phải dài từ 4 đến 24 ký tự."));
            }
        }

        let room = AppState::from_shared_core(
            &self.core,
            slug.clone(),
            display_name,
            clean_pin,
            source_lang,
            target_lang,
            mt_mode,
        );
        guard.insert(slug.clone(), room.clone());
        tracing::info!("Created conference room '{slug}' (total rooms: {})", guard.len());
        Ok(room)
    }

    pub async fn delete_room(
        &self,
        room_id: &str,
        provided_pin: Option<&str>,
        bypass_pin: bool,
    ) -> Result<()> {
        let key = room_id.trim().to_ascii_lowercase();
        if key.is_empty() || key == "default" {
            return Err(anyhow!("Không thể xóa phòng mặc định của hệ thống."));
        }
        let target = {
            let guard = self.rooms.read().await;
            guard
                .get(&key)
                .cloned()
                .ok_or_else(|| anyhow!("Không tìm thấy phòng '{key}'."))?
        };
        if !bypass_pin && !target.verify_pin(provided_pin).await {
            return Err(anyhow!("Sai mã PIN chủ tọa của phòng này."));
        }
        {
            let mut guard = self.rooms.write().await;
            guard.remove(&key);
        }
        target.stop_live_capture().await;
        target.notify_room_closed().await;
        tracing::info!("Closed and removed conference room '{key}'");
        Ok(())
    }

    pub async fn list_rooms(&self) -> Vec<RoomSummary> {
        let rooms: Vec<Arc<AppState>> = {
            let guard = self.rooms.read().await;
            let mut list = Vec::with_capacity(guard.len());
            if let Some(def) = guard.get("default") {
                list.push(def.clone());
            }
            for (k, v) in guard.iter() {
                if k != "default" {
                    list.push(v.clone());
                }
            }
            list
        };
        let mut out = Vec::with_capacity(rooms.len());
        for r in rooms {
            out.push(r.summary().await);
        }
        out
    }

    pub async fn any_room_running(&self) -> bool {
        let rooms: Vec<Arc<AppState>> = self.rooms.read().await.values().cloned().collect();
        for r in rooms {
            if r.settings.read().await.running {
                return true;
            }
        }
        false
    }

    #[allow(dead_code)]
    pub async fn total_audience(&self) -> usize {
        let rooms: Vec<Arc<AppState>> = self.rooms.read().await.values().cloned().collect();
        let mut total = 0usize;
        for r in rooms {
            total += r.audience_clients.read().await.len();
        }
        total
    }
}
