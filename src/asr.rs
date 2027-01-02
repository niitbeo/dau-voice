use crate::config::DiscoveredModels;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Built-in default conference hotwords for Da Nang University of Architecture (DAU),
/// passed directly to TinyASR's beam-search context biasing (`set_context_phrases`).
pub const DEFAULT_CONFERENCE_HOTWORDS: &[&str] = &[
    "Đại học Kiến trúc Đà Nẵng",
    "Đà Nẵng",
    "City Design",
    "quy hoạch đô thị",
    "kiến trúc bền vững",
    "mặt bằng công năng",
    "mật độ xây dựng",
    "hệ số sử dụng đất",
    "thông gió đối lưu chéo",
    "vi khí hậu",
    "bê tông cốt thép",
    "phần tử hữu hạn",
    "ứng suất cắt",
    "móng cọc khoan nhồi",
    "trí tuệ nhân tạo",
    "hội nghị khoa học",
    "phòng cháy chữa cháy",
    "PCCC",
    "room tín dụng",
    "BREEAM",
    "LEED",
    "Passivhaus",
    "Minergie",
    "HQE",
    "BIM",
    "Revit",
    "ChatGPT",
];

#[derive(Debug, Clone)]
pub struct AsrEvent {
    pub text: String,
    /// Separate confirmed/open vs tentative/tail text when streaming partials arrive.
    pub open_text: String,
    pub tail_text: String,
    pub is_final: bool,
    pub detected_lang: String,
    pub asr_ms: f64,
    pub engine_name: String,
    pub auto_switched: bool,
    pub lid_confidence: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct AsrBenchmarkResult {
    pub engine: String,
    pub audio_sec: f64,
    pub elapsed_ms: f64,
    pub rtf: f64,
    pub text: String,
}

/// Shared read-only pool of loaded TinyASR models (LRU capped at 3 languages in RAM ~120 MB each)
/// plus the 4.2 MB `tinylid` 78-language identifier, shared across all conference rooms.
pub struct TinyAsrPool {
    models: Mutex<Vec<(PathBuf, Arc<tinyasr::Models>)>>,
    lid: Mutex<Option<(PathBuf, Arc<tinyasr::lid::Model>)>>,
}

impl TinyAsrPool {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            models: Mutex::new(Vec::new()),
            lid: Mutex::new(None),
        })
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.models.lock() {
            g.clear();
        }
        if let Ok(mut g) = self.lid.lock() {
            *g = None;
        }
    }

    pub fn get_or_load(&self, tzf_path: &Path, vad_path: &Path) -> Result<Arc<tinyasr::Models>> {
        if let Ok(mut g) = self.models.lock() {
            if let Some(pos) = g.iter().position(|(p, _)| p == tzf_path) {
                let item = g.remove(pos);
                let arc = item.1.clone();
                g.push(item);
                return Ok(arc);
            }
        }

        let t0 = Instant::now();
        let mut loaded = tinyasr::Models::load_file(tzf_path, vad_path)
            .map_err(|e| anyhow!("Không thể nạp TinyASR {}: {e}", tzf_path.display()))?;
        loaded.set_threads(4);
        let ms = t0.elapsed().as_millis();
        tracing::info!(
            "Loaded TinyASR {} in {} ms (langs={:?}, chunk={}ms)",
            tzf_path.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
            ms,
            loaded.langs(),
            loaded.chunk_ms()
        );
        let arc = Arc::new(loaded);

        if let Ok(mut g) = self.models.lock() {
            g.retain(|(p, _)| p != tzf_path);
            while g.len() >= 3 {
                g.remove(0);
            }
            g.push((tzf_path.to_path_buf(), arc.clone()));
        }
        Ok(arc)
    }

    pub fn get_or_load_lid(
        &self,
        lid_path: &Path,
        vad_path: &Path,
    ) -> Result<Arc<tinyasr::lid::Model>> {
        if let Ok(g) = self.lid.lock() {
            if let Some((p, m)) = g.as_ref() {
                if p == lid_path {
                    return Ok(m.clone());
                }
            }
        }
        let t0 = Instant::now();
        let lid_bytes = std::fs::read(lid_path)
            .map_err(|e| anyhow!("Không đọc được {}: {e}", lid_path.display()))?;
        let vad_bytes = std::fs::read(vad_path)
            .map_err(|e| anyhow!("Không đọc được VAD {}: {e}", vad_path.display()))?;
        let mut model = tinyasr::lid::Model::from_bytes(&lid_bytes)
            .map_err(|e| anyhow!("Lỗi nạp tinylid: {e}"))?;
        model
            .set_vad(&vad_bytes)
            .map_err(|e| anyhow!("Lỗi gắn VAD vào tinylid: {e}"))?;
        model.set_threads(4);
        tracing::info!("Loaded TinyLID (78 langs) in {} ms", t0.elapsed().as_millis());
        let arc = Arc::new(model);
        if let Ok(mut g) = self.lid.lock() {
            *g = Some((lid_path.to_path_buf(), arc.clone()));
        }
        Ok(arc)
    }
}

/// Maps a TinyASR / TinyLID ISO code (`"vi"`, `"en"`, `"zh-Hans"`, `"ja"`, `"ko"`, `"fr"`, ...)
/// into DAU Voice's NLLB language code (`"vie_Latn"`, `"eng_Latn"`, ...).
pub fn map_tinyasr_to_nllb(code: &str) -> String {
    let low = code.trim().to_ascii_lowercase();
    let base = low.split(['-', '_']).next().unwrap_or("");
    match low.as_str() {
        "zh-hant" | "zh_hant" | "zh-tw" => "zho_Hant".to_string(),
        _ => match base {
            "vi" => "vie_Latn".to_string(),
            "en" => "eng_Latn".to_string(),
            "zh" => "zho_Hans".to_string(),
            "ja" => "jpn_Jpan".to_string(),
            "ko" => "kor_Hang".to_string(),
            "fr" => "fra_Latn".to_string(),
            "de" => "deu_Latn".to_string(),
            "es" => "spa_Latn".to_string(),
            "it" => "ita_Latn".to_string(),
            "pt" => "por_Latn".to_string(),
            "ru" => "rus_Cyrl".to_string(),
            "th" => "tha_Thai".to_string(),
            "id" => "ind_Latn".to_string(),
            "km" => "khm_Khmr".to_string(),
            "lo" => "lao_Laoo".to_string(),
            "ar" => "arb_Arab".to_string(),
            "hi" => "hin_Deva".to_string(),
            _ => "eng_Latn".to_string(),
        },
    }
}

/// Formats a slice of TinyASR `Word`s into clean display text, honoring `word.join` for CJK/Khmer.
pub fn words_to_string(words: &[tinyasr::Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !s.is_empty() && !w.join {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    let collapsed = collapse_cjk_interchar_spaces(s.trim());
    collapsed
        .replace("。.", "。")
        .replace("？.", "？")
        .replace("！.", "！")
}

/// Collapses stray single spaces inserted between consecutive CJK characters (Han/Hiragana/Katakana)
/// while preserving normal spaces around Latin words and digits.
pub fn collapse_cjk_interchar_spaces(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 3 {
        return s.to_string();
    }
    let is_cjk = |c: char| -> bool {
        matches!(c as u32,
            0x3040..=0x30FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3000..=0x303F
            | 0xFF00..=0xFFEF
        )
    };
    let mut out = String::with_capacity(s.len());
    for i in 0..chars.len() {
        if chars[i] == ' ' && i > 0 && i + 1 < chars.len() && is_cjk(chars[i - 1]) && is_cjk(chars[i + 1]) {
            continue;
        }
        out.push(chars[i]);
    }
    out
}

/// Filters common ASR silence hallucinations (music/applause tags, bare punctuation, lone fillers).
pub fn is_spurious_asr_noise(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    if !trimmed.chars().any(|c| c.is_alphanumeric()) {
        return true;
    }
    let low = trimmed
        .to_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .to_string();
    matches!(
        low.as_str(),
        "thank you"
            | "thanks for watching"
            | "thank you for watching"
            | "music"
            | "applause"
            | "laughter"
            | "silence"
            | "you"
            | "uh"
            | "um"
            | "ờ"
            | "à"
            | "ừ"
            | "ừm"
            | "ơ"
            | "hả"
            | "subscribe"
            | "subtitles by"
    )
}

/// Pure-Rust 16 kHz mono 16-bit PCM WAV reader (zero external C/ONNX dependency).
pub fn read_wav_16k_mono(path: &Path) -> Result<Vec<f32>> {
    let data = std::fs::read(path).map_err(|e| anyhow!("read {}: {e}", path.display()))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(anyhow!("File không đúng định dạng WAV: {}", path.display()));
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sample_rate = 16000u32;
    let mut bits = 16u16;
    let mut pcm_bytes: &[u8] = &[];
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let sz =
            u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                as usize;
        pos += 8;
        if pos + sz > data.len() {
            break;
        }
        if id == b"fmt " && sz >= 16 {
            channels = u16::from_le_bytes([data[pos + 2], data[pos + 3]]);
            sample_rate = u32::from_le_bytes([
                data[pos + 4],
                data[pos + 5],
                data[pos + 6],
                data[pos + 7],
            ]);
            bits = u16::from_le_bytes([data[pos + 14], data[pos + 15]]);
        } else if id == b"data" {
            pcm_bytes = &data[pos..pos + sz];
            break;
        }
        pos += sz + (sz & 1);
    }
    if sample_rate != 16000 || bits != 16 {
        return Err(anyhow!(
            "Yêu cầu file WAV 16 kHz 16-bit PCM (nhận {sample_rate} Hz {bits}-bit)"
        ));
    }
    let ch = channels.max(1) as usize;
    let frames = pcm_bytes.len() / (2 * ch);
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut acc = 0.0f32;
        for c in 0..ch {
            let off = (i * ch + c) * 2;
            let s = i16::from_le_bytes([pcm_bytes[off], pcm_bytes[off + 1]]);
            acc += s as f32 / 32768.0;
        }
        out.push(acc / ch as f32);
    }
    Ok(out)
}

pub fn tinyasr_display_name(nllb_lang: &str, auto_lid: bool) -> String {
    let tag = match nllb_lang {
        "vie_Latn" => "Tiếng Việt",
        "eng_Latn" => "Tiếng Anh",
        "zho_Hans" | "zho_Hant" => "Tiếng Trung",
        "jpn_Jpan" => "Tiếng Nhật",
        "kor_Hang" => "Tiếng Hàn",
        "fra_Latn" => "Tiếng Pháp",
        "deu_Latn" => "Tiếng Đức",
        "spa_Latn" => "Tiếng Tây Ban Nha",
        "ita_Latn" => "Tiếng Ý",
        "por_Latn" => "Tiếng Bồ Đào Nha",
        _ => nllb_lang,
    };
    if auto_lid {
        format!("TinyASR Tự động • {tag} (Rust INT4)")
    } else {
        format!("TinyASR {tag} (Rust INT4)")
    }
}

/// Validates and pre-warms the starting TinyASR model (and optional `tinylid`) before starting
/// audio capture so the user receives an immediate clear error if models have not been downloaded yet.
pub fn preflight_tinyasr(
    pool: &TinyAsrPool,
    models: &DiscoveredModels,
    source_lang: &str,
) -> Result<(String, String)> {
    let vad_path = models.tinyasr_vad.as_ref().ok_or_else(|| {
        anyhow!(
            "Chưa cài bộ nghe Offline TinyASR (thiếu silero_vad.onnx). Vào Cài đặt -> Kho Model AI -> bấm 'Tải trọn bộ Nghe 6 ngôn ngữ (211 MB)'."
        )
    })?;

    let is_auto = source_lang == "auto";
    let start_nllb = if is_auto {
        if models.tinyasr_vi.is_some() {
            "vie_Latn".to_string()
        } else if let Some(first) = models.installed_lid_codes().first() {
            map_tinyasr_to_nllb(first)
        } else {
            return Err(anyhow!(
                "Chưa có gói ngôn ngữ TinyASR nào. Vào Cài đặt -> Kho Model AI để tải 1-click (211 MB cho cả 6 ngôn ngữ)."
            ));
        }
    } else {
        source_lang.to_string()
    };

    let (tzf_path, _) = models.tinyasr_for_lang(&start_nllb).ok_or_else(|| {
        anyhow!(
            "Chưa cài gói nghe TinyASR cho ngôn ngữ '{}'. Vào Cài đặt -> Kho Model AI để tải 1-click.",
            crate::config::find_lang(&start_nllb).label_vi
        )
    })?;

    // Warm up starting ASR model (and TinyLID if auto mode is requested and file exists)
    let _ = pool.get_or_load(&tzf_path, vad_path)?;
    if is_auto {
        if let Some(lid_path) = &models.tinyasr_lid {
            let _ = pool.get_or_load_lid(lid_path, vad_path)?;
        }
    }
    let name = tinyasr_display_name(&start_nllb, is_auto);
    Ok((start_nllb, name))
}

/// Runs the pure-Rust TinyASR live streaming loop (with optional `tinylid` auto-language switching,
/// CPU-friendly `low_cpu=true` 2-pass decoding, built-in punctuation/capitalization, and dynamic
/// conference hotword biasing). Runs synchronously on the dedicated `auravoice-asr` OS thread.
#[allow(clippy::too_many_arguments)]
pub fn run_tinyasr_live_loop<F>(
    pool: Arc<TinyAsrPool>,
    models: DiscoveredModels,
    start_nllb_lang: String,
    auto_lid: bool,
    live_source_lang: Arc<std::sync::RwLock<String>>,
    pcm_rx: std::sync::mpsc::Receiver<Vec<f32>>,
    hw_shared: Arc<std::sync::RwLock<Vec<String>>>,
    hw_ver_shared: Arc<std::sync::atomic::AtomicU64>,
    on_rms_speech: impl Fn(),
    mut on_event: F,
) where
    F: FnMut(AsrEvent),
{
    let Some(vad_path) = models.tinyasr_vad.clone() else {
        return;
    };
    let mut cur_auto_lid = auto_lid;
    let mut lid_model = if cur_auto_lid {
        models
            .tinyasr_lid
            .as_ref()
            .and_then(|p| pool.get_or_load_lid(p, &vad_path).ok())
    } else {
        None
    };
    let installed_lid_codes: Vec<&'static str> = models.installed_lid_codes();

    let mut cur_nllb = start_nllb_lang;
    let mut lid_buf: Vec<f32> = Vec::with_capacity(16000 * 5);
    let mut lid_voiced_samples: usize = 0;
    let mut silent_samples: usize = 0;
    let mut reset_lid_on_next_voice = false;
    let mut lid_candidate: Option<String> = None;
    let mut last_lid_check = Instant::now();
    let silence_pad = vec![0.0f32; 4800]; // 0.30s silence padding when audio stream pauses
    let mut idle_ticks = 0u32;
    let mut pending_replay: Vec<f32> = Vec::new();

    // Phase 0: When Auto-LID is enabled with >= 2 installed languages, buffer the opening ~1.6s of
    // voiced speech first so TinyLID (~55 ms) picks the exact right language from Word #1 (zero
    // wrong-language hallucination on the very first speaker!).
    if let Some(ref lid) = lid_model {
        if installed_lid_codes.len() >= 2 {
            let mut probe_buf: Vec<f32> = Vec::with_capacity(16000 * 3);
            let mut probe_voiced: usize = 0;
            let mut probe_start: Option<Instant> = None;
            loop {
                match pcm_rx.recv_timeout(std::time::Duration::from_millis(250)) {
                    Ok(c) => {
                        let rms =
                            (c.iter().map(|&x| x * x).sum::<f32>() / c.len().max(1) as f32).sqrt();
                        if rms >= 0.004 {
                            on_rms_speech();
                            if probe_start.is_none() {
                                probe_start = Some(Instant::now());
                            }
                            probe_voiced += c.len();
                        }
                        if probe_start.is_some() {
                            probe_buf.extend_from_slice(&c);
                            let elapsed_ms =
                                probe_start.map(|t| t.elapsed().as_millis()).unwrap_or(0);
                            if probe_voiced >= 24_000
                                || (probe_voiced >= 12_800 && elapsed_ms >= 2200)
                                || probe_buf.len() >= 16000 * 4
                            {
                                if let Some((det_short, prob)) =
                                    lid.detect(&probe_buf, &installed_lid_codes)
                                {
                                    let det_nllb = map_tinyasr_to_nllb(&det_short);
                                    if models.tinyasr_for_lang(&det_nllb).is_some() && prob >= 0.45
                                    {
                                        tracing::info!(
                                            "TinyLID initial spoken language: {} (p={:.3})",
                                            det_nllb,
                                            prob
                                        );
                                        cur_nllb = det_nllb;
                                        let new_name = tinyasr_display_name(&cur_nllb, true);
                                        on_event(AsrEvent {
                                            text: String::new(),
                                            open_text: String::new(),
                                            tail_text: String::new(),
                                            is_final: false,
                                            detected_lang: cur_nllb.clone(),
                                            asr_ms: 0.0,
                                            engine_name: new_name,
                                            auto_switched: true,
                                            lid_confidence: prob,
                                        });
                                    }
                                }
                                pending_replay = probe_buf;
                                last_lid_check = Instant::now();
                                break;
                            }
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(t0) = probe_start {
                            if probe_voiced >= 8_000 && t0.elapsed().as_millis() >= 1600 {
                                if let Some((det_short, _prob)) =
                                    lid.detect(&probe_buf, &installed_lid_codes)
                                {
                                    let det_nllb = map_tinyasr_to_nllb(&det_short);
                                    if models.tinyasr_for_lang(&det_nllb).is_some() {
                                        cur_nllb = det_nllb;
                                    }
                                }
                                pending_replay = probe_buf;
                                break;
                            }
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    'lang_switch: loop {
        let Some((tzf_path, tiny_code)) = models.tinyasr_for_lang(&cur_nllb) else {
            tracing::warn!("TinyASR missing model for {cur_nllb}, stopping ASR loop");
            break;
        };
        let active_models = match pool.get_or_load(&tzf_path, &vad_path) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!("TinyASR load error for {cur_nllb}: {e}");
                break;
            }
        };
        // low_cpu=true keeps mid-sentence live refreshes lightweight (beam=1 greedy),
        // while beam=4 runs full-accuracy beam search on every sentence-end commit!
        let opts = tinyasr::Options {
            clock: None,
            decode_rtf: 0.08,
            beam: 4,
            low_cpu: true,
        };
        let mut session = match tinyasr::Session::new(&active_models, tiny_code, opts) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("TinyASR Session::new({tiny_code}) error: {e}");
                break;
            }
        };

        let mut engine_name = tinyasr_display_name(&cur_nllb, cur_auto_lid);
        let mut applied_hw_ver = u64::MAX;

        // Apply conference hotwords immediately BEFORE replaying any buffered audio!
        let apply_hotwords = |sess: &mut tinyasr::Session<'_>, applied: &mut u64| {
            let cur_hw_ver = hw_ver_shared.load(std::sync::atomic::Ordering::Relaxed);
            if cur_hw_ver != *applied {
                *applied = cur_hw_ver;
                let mut merged: Vec<String> = DEFAULT_CONFERENCE_HOTWORDS
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                if let Ok(extra) = hw_shared.read() {
                    for p in extra.iter() {
                        if !merged.iter().any(|m| m.eq_ignore_ascii_case(p)) {
                            merged.push(p.clone());
                        }
                    }
                }
                let refs: Vec<&str> = merged.iter().map(|s| s.as_str()).collect();
                sess.set_context_phrases(&refs, 0.0);
            }
        };
        apply_hotwords(&mut session, &mut applied_hw_ver);

        // Replay opening/switch buffered audio into the newly loaded language session so ZERO words are lost!
        if !pending_replay.is_empty() {
            let replay = std::mem::take(&mut pending_replay);
            let t_rep = Instant::now();
            let evs = session.push(&replay);
            emit_tinyasr_events(
                evs,
                t_rep.elapsed().as_secs_f64() * 1000.0,
                &cur_nllb,
                &engine_name,
                &mut on_event,
            );
        }

        loop {
            let chunk = match pcm_rx.recv_timeout(std::time::Duration::from_millis(300)) {
                Ok(c) => {
                    idle_ticks = 0;
                    let rms = (c.iter().map(|&x| x * x).sum::<f32>() / c.len().max(1) as f32).sqrt();
                    if rms >= 0.004 {
                        on_rms_speech();
                        silent_samples = 0;
                        if lid_model.is_some() && installed_lid_codes.len() >= 2 {
                            if reset_lid_on_next_voice {
                                lid_buf.clear();
                                lid_voiced_samples = 0;
                                lid_candidate = None;
                                reset_lid_on_next_voice = false;
                            }
                            lid_buf.extend_from_slice(&c);
                            lid_voiced_samples += c.len();
                            if lid_buf.len() > 16000 * 4 {
                                let drop_n = lid_buf.len() - 16000 * 3;
                                lid_buf.drain(..drop_n);
                            }
                        }
                    } else {
                        silent_samples += c.len();
                        if silent_samples >= 11_200 {
                            // >= 0.7s silence marks a clean pause / speaker handoff boundary
                            reset_lid_on_next_voice = true;
                        } else if !lid_buf.is_empty() && lid_buf.len() < 16000 * 4 {
                            // Keep short inter-word pauses inside replay buffer for natural VAD/ASR phrasing
                            lid_buf.extend_from_slice(&c);
                        }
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
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    // Flush trailing spoken sentence cleanly before exiting
                    let t_fin = Instant::now();
                    let evs = session.finish();
                    emit_tinyasr_events(
                        evs,
                        t_fin.elapsed().as_secs_f64() * 1000.0,
                        &cur_nllb,
                        &engine_name,
                        &mut on_event,
                    );
                    break 'lang_switch;
                }
            };

            apply_hotwords(&mut session, &mut applied_hw_ver);

            // Support mid-session hot-switching of Ngôn ngữ nói (auto <-> specific language or ⇄ swap)
            if let Some(desired) = live_source_lang.read().ok().map(|g| g.clone()) {
                if desired == "auto" {
                    if !cur_auto_lid {
                        cur_auto_lid = true;
                        if lid_model.is_none() {
                            lid_model = models
                                .tinyasr_lid
                                .as_ref()
                                .and_then(|p| pool.get_or_load_lid(p, &vad_path).ok());
                        }
                        lid_buf.clear();
                        lid_voiced_samples = 0;
                        lid_candidate = None;
                        engine_name = tinyasr_display_name(&cur_nllb, true);
                    }
                } else {
                    if cur_auto_lid {
                        cur_auto_lid = false;
                        lid_buf.clear();
                        lid_voiced_samples = 0;
                        lid_candidate = None;
                        engine_name = tinyasr_display_name(&cur_nllb, false);
                    }
                    if desired != cur_nllb && models.tinyasr_for_lang(&desired).is_some() {
                        tracing::info!(
                            "TinyASR hot-switched spoken language by user: {} -> {}",
                            cur_nllb,
                            desired
                        );
                        let t_fin = Instant::now();
                        let evs = session.finish();
                        emit_tinyasr_events(
                            evs,
                            t_fin.elapsed().as_secs_f64() * 1000.0,
                            &cur_nllb,
                            &engine_name,
                            &mut on_event,
                        );
                        cur_nllb = desired;
                        pending_replay.clear();
                        let new_name = tinyasr_display_name(&cur_nllb, false);
                        on_event(AsrEvent {
                            text: String::new(),
                            open_text: String::new(),
                            tail_text: String::new(),
                            is_final: false,
                            detected_lang: cur_nllb.clone(),
                            asr_ms: 0.0,
                            engine_name: new_name,
                            auto_switched: true,
                            lid_confidence: 1.0,
                        });
                        continue 'lang_switch;
                    }
                }
            }

            // Optional 78-language auto-LID check after ~1.6s of voiced speech
            if cur_auto_lid {
                if let Some(ref lid) = lid_model {
                    if lid_voiced_samples >= 24_000
                        && lid_buf.len() >= 24_000
                        && last_lid_check.elapsed().as_millis() >= 1400
                    {
                        last_lid_check = Instant::now();
                        lid_voiced_samples = 0;
                        if let Some((det_short, prob)) = lid.detect(&lid_buf, &installed_lid_codes)
                        {
                            let det_nllb = map_tinyasr_to_nllb(&det_short);
                            if det_nllb != cur_nllb && models.tinyasr_for_lang(&det_nllb).is_some()
                            {
                                // Require >= 0.86 for instant single-window flip (prevents noisy TV
                                // intro jingles from triggering a 1-frame Chinese draft flicker),
                                // or >= 0.62 confirmed on two consecutive windows (~2.8s).
                                let confirmed = prob >= 0.86
                                    || (prob >= 0.62
                                        && lid_candidate.as_deref() == Some(det_nllb.as_str()));
                                if confirmed {
                                    tracing::info!(
                                        "TinyLID auto-switched spoken language: {} -> {} (p={:.3}, replay={:.2}s)",
                                        cur_nllb,
                                        det_nllb,
                                        prob,
                                        lid_buf.len() as f32 / 16000.0
                                    );
                                    // Discard uncommitted wrong-language partial (do NOT call session.finish()
                                    // which would emit cross-language gibberish!) and replay lid_buf into the
                                    // newly loaded language session so opening words are captured cleanly!
                                    pending_replay = std::mem::take(&mut lid_buf);
                                    cur_nllb = det_nllb;
                                    lid_candidate = None;
                                    reset_lid_on_next_voice = false;
                                    let new_name = tinyasr_display_name(&cur_nllb, true);
                                    on_event(AsrEvent {
                                        text: String::new(),
                                        open_text: String::new(),
                                        tail_text: String::new(),
                                        is_final: false,
                                        detected_lang: cur_nllb.clone(),
                                        asr_ms: 0.0,
                                        engine_name: new_name,
                                        auto_switched: true,
                                        lid_confidence: prob,
                                    });
                                    continue 'lang_switch;
                                } else if prob >= 0.62 {
                                    lid_candidate = Some(det_nllb);
                                }
                            } else {
                                lid_candidate = None;
                            }
                        }
                    }
                }
            }

            let t0 = Instant::now();
            let evs = session.push(&chunk);
            emit_tinyasr_events(
                evs,
                t0.elapsed().as_secs_f64() * 1000.0,
                &cur_nllb,
                &engine_name,
                &mut on_event,
            );
        }
    }
}

fn emit_tinyasr_events<F: FnMut(AsrEvent)>(
    evs: Vec<tinyasr::Event>,
    push_ms: f64,
    cur_nllb: &str,
    engine_name: &str,
    on_event: &mut F,
) {
    for ev in evs {
        match ev {
            tinyasr::Event::Partial { open, tail } => {
                let open_s = words_to_string(&open);
                let tail_s = words_to_string(&tail);
                let full = match (open_s.is_empty(), tail_s.is_empty()) {
                    (true, true) => String::new(),
                    (false, true) => open_s.clone(),
                    (true, false) => tail_s.clone(),
                    (false, false) => format!("{open_s} {tail_s}"),
                };
                if !full.is_empty() && !is_spurious_asr_noise(&full) {
                    on_event(AsrEvent {
                        text: full,
                        open_text: open_s,
                        tail_text: tail_s,
                        is_final: false,
                        detected_lang: cur_nllb.to_string(),
                        asr_ms: push_ms,
                        engine_name: engine_name.to_string(),
                        auto_switched: false,
                        lid_confidence: 1.0,
                    });
                }
            }
            tinyasr::Event::Commit(ws) | tinyasr::Event::Replace(ws) => {
                let txt = words_to_string(&ws);
                if !is_spurious_asr_noise(&txt) {
                    on_event(AsrEvent {
                        text: txt,
                        open_text: String::new(),
                        tail_text: String::new(),
                        is_final: true,
                        detected_lang: cur_nllb.to_string(),
                        asr_ms: push_ms,
                        engine_name: engine_name.to_string(),
                        auto_switched: false,
                        lid_confidence: 1.0,
                    });
                }
            }
            tinyasr::Event::Eou { .. } => {}
        }
    }
}

/// Offline full-context WAV benchmark helper (`beam=4`, 4 threads) for `/api/benchmark`.
pub fn benchmark_wav_asr(
    nllb_lang: &str,
    models: &DiscoveredModels,
    wav_path: &Path,
) -> Result<AsrBenchmarkResult> {
    let vad_path = models
        .tinyasr_vad
        .as_ref()
        .ok_or_else(|| anyhow!("Thiếu silero_vad.onnx"))?;
    let (tzf_path, tiny_code) = models
        .tinyasr_for_lang(nllb_lang)
        .ok_or_else(|| anyhow!("Chưa cài gói TinyASR cho {nllb_lang}"))?;

    let pcm = read_wav_16k_mono(wav_path)?;
    let audio_sec = pcm.len() as f64 / 16000.0;

    let mut m = tinyasr::Models::load_file(&tzf_path, vad_path)
        .map_err(|e| anyhow!("load tinyasr failed: {e}"))?;
    m.set_threads(4);

    let t0 = Instant::now();
    let mut tr = tinyasr::Transcription::new(&m, tiny_code, tinyasr::DEFAULT_BEAM)
        .map_err(|e| anyhow!("Transcription::new failed: {e}"))?;
    tr.set_context_phrases(DEFAULT_CONFERENCE_HOTWORDS, 0.0);
    tr.push(&pcm);
    tr.finish();
    let mut parts = Vec::new();
    for piece in tr {
        let s = words_to_string(&piece);
        if !s.is_empty() {
            parts.push(s);
        }
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let rtf = if audio_sec > 0.0 {
        (elapsed_ms / 1000.0) / audio_sec
    } else {
        0.0
    };
    Ok(AsrBenchmarkResult {
        engine: tinyasr_display_name(nllb_lang, false),
        audio_sec,
        elapsed_ms,
        rtf,
        text: parts.join(" "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_tinyasr_to_nllb_covers_all_school_langs() {
        assert_eq!(map_tinyasr_to_nllb("vi"), "vie_Latn");
        assert_eq!(map_tinyasr_to_nllb("en"), "eng_Latn");
        assert_eq!(map_tinyasr_to_nllb("zh"), "zho_Hans");
        assert_eq!(map_tinyasr_to_nllb("zh-Hans"), "zho_Hans");
        assert_eq!(map_tinyasr_to_nllb("zh-Hant"), "zho_Hant");
        assert_eq!(map_tinyasr_to_nllb("ja"), "jpn_Jpan");
        assert_eq!(map_tinyasr_to_nllb("ko"), "kor_Hang");
        assert_eq!(map_tinyasr_to_nllb("fr"), "fra_Latn");
        assert_eq!(map_tinyasr_to_nllb("de"), "deu_Latn");
        assert_eq!(map_tinyasr_to_nllb("es"), "spa_Latn");
    }

    #[test]
    fn test_collapse_cjk_interchar_spaces() {
        assert_eq!(collapse_cjk_interchar_spaces("你 好 世 界"), "你好世界");
        assert_eq!(
            collapse_cjk_interchar_spaces("Cooper Union 建 筑 学"),
            "Cooper Union 建筑学"
        );
        assert_eq!(
            collapse_cjk_interchar_spaces("Hello world 2026"),
            "Hello world 2026"
        );
    }

    #[test]
    fn test_spurious_asr_noise_filters_trailing_hallucinations() {
        assert!(is_spurious_asr_noise(""));
        assert!(is_spurious_asr_noise("..."));
        assert!(is_spurious_asr_noise("Thank you."));
        assert!(is_spurious_asr_noise("ờ"));
        assert!(!is_spurious_asr_noise("Chào mừng quý vị đại biểu."));
        assert!(!is_spurious_asr_noise("City Design"));
    }

    #[test]
    fn test_words_to_string_handles_cjk_join_and_latin_spaces() {
        let ws = vec![
            tinyasr::Word { text: "City".into(), start: 0.0, end: 0.3, join: false },
            tinyasr::Word { text: "Design.".into(), start: 0.3, end: 0.7, join: false },
        ];
        assert_eq!(words_to_string(&ws), "City Design.");
        let zh = vec![
            tinyasr::Word { text: "建".into(), start: 0.0, end: 0.2, join: true },
            tinyasr::Word { text: "筑。.".into(), start: 0.2, end: 0.4, join: true },
        ];
        assert_eq!(words_to_string(&zh), "建筑。");
    }

    #[test]
    fn test_tinyasr_and_tinylid_smoke_if_installed() {
        let models = DiscoveredModels::discover();
        if !models.has_any_tinyasr() {
            return; // Skip gracefully on fresh CI runners without downloaded weights
        }
        let pool = TinyAsrPool::new();
        let (lang, name) = preflight_tinyasr(&pool, &models, "auto").expect("preflight auto");
        assert!(!lang.is_empty());
        assert!(name.contains("TinyASR"));
    }
}
