use crate::config::DiscoveredModels;
use anyhow::{anyhow, Result};
use serde::Serialize;
use sherpa_onnx::{
    OfflineRecognizer, OfflineRecognizerConfig, OnlineRecognizer, OnlineRecognizerConfig,
    VoiceActivityDetector, VadModelConfig, Wave,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Built-in default Vietnamese conference hotwords for Da Nang University of Architecture (DAU)
/// and auditorium speaking contexts (encoded dynamically against Zipformer-70k `tokens.txt`).
pub const DEFAULT_VI_CONFERENCE_HOTWORDS: &[&str] = &[
    "Đại học Kiến trúc Đà Nẵng",
    "Đà Nẵng",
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
    "thuyết trình",
    "bài báo cáo",
    "cộng tác",
    "cắc cớ",
    "lỗ hổng",
    "phòng cháy chữa cháy",
    "PCCC",
    "thoát nạn",
    "chống cháy lan",
    "quy chuẩn",
    "room tín dụng",
];

/// SentencePiece BPE hotword encoder backed directly by the model's `tokens.txt`.
/// Guarantees 100% valid token IDs for `sherpa-onnx` `modified_beam_search` without requiring `bpe.vocab`.
#[derive(Debug, Clone, Default)]
pub struct BpeHotwordEncoder {
    vocab: HashSet<String>,
    max_piece_chars: usize,
}

impl BpeHotwordEncoder {
    pub fn from_tokens_file(path: &Path) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        Some(Self::from_tokens_str(&content))
    }

    pub fn from_tokens_str(content: &str) -> Self {
        let mut vocab = HashSet::new();
        let mut max_piece_chars = 1usize;
        for line in content.lines() {
            if let Some(piece) = line.split_whitespace().next() {
                if piece.is_empty()
                    || piece == "<blk>"
                    || piece == "<sos/eos>"
                    || piece == "<unk>"
                {
                    continue;
                }
                let n = piece.chars().count();
                if n > max_piece_chars {
                    max_piece_chars = n;
                }
                vocab.insert(piece.to_string());
            }
        }
        Self {
            vocab,
            max_piece_chars,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.vocab.is_empty()
    }

    /// Encode a single phrase into space-separated uppercase SentencePiece BPE pieces
    /// (e.g. `"Đà Nẵng"` -> `Some("▁ĐÀ ▁NẴNG")`). Returns `None` if any character cannot be matched.
    pub fn encode_phrase(&self, phrase: &str) -> Option<String> {
        if self.vocab.is_empty() {
            return None;
        }
        let cleaned: String = phrase
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect();
        let words: Vec<String> = cleaned
            .split_whitespace()
            .map(|w| w.to_uppercase())
            .filter(|w| !w.is_empty())
            .collect();
        if words.is_empty() || words.len() > 10 {
            return None;
        }

        let mut pieces: Vec<String> = Vec::with_capacity(words.len() * 2);
        for w in words {
            let mut chars: Vec<char> = Vec::with_capacity(w.chars().count() + 1);
            chars.push('\u{2581}');
            chars.extend(w.chars());
            let mut pos = 0usize;
            while pos < chars.len() {
                let max_end = (pos + self.max_piece_chars).min(chars.len());
                let mut matched: Option<(usize, String)> = None;
                for end in (pos + 1..=max_end).rev() {
                    let cand: String = chars[pos..end].iter().collect();
                    if self.vocab.contains(&cand) {
                        matched = Some((end, cand));
                        break;
                    }
                }
                if let Some((next_pos, piece)) = matched {
                    pieces.push(piece);
                    pos = next_pos;
                } else {
                    return None;
                }
            }
        }
        if pieces.is_empty() || pieces.len() > 18 {
            return None;
        }
        Some(pieces.join(" "))
    }

    /// Encode a list of hotword phrases into the newline-delimited string expected by
    /// `OfflineRecognizer::create_stream_with_hotwords`.
    pub fn encode_phrases(&self, phrases: &[String]) -> String {
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for p in phrases {
            if let Some(enc) = self.encode_phrase(p) {
                if seen.insert(enc.clone()) {
                    lines.push(enc);
                }
                if lines.len() >= 40 {
                    break;
                }
            }
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AsrEvent {
    pub is_final: bool,
    pub text: String,
    pub detected_lang: String,
    pub asr_ms: f64,
    pub engine_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WavBenchmarkResult {
    pub model: String,
    pub audio_sec: f64,
    pub decode_ms: f64,
    pub rtf: f64,
    pub transcript: String,
}

fn find_file_with_prefix(dir: &Path, prefix: &str, suffix: &str) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(prefix) && name.ends_with(suffix) {
            return Some(entry.path().to_string_lossy().to_string());
        }
    }
    None
}

pub enum RustAsrEngine {
    OnlineStreaming {
        name: String,
        lang: String,
        recognizer: OnlineRecognizer,
        stream: sherpa_onnx::OnlineStream,
        last_partial: String,
    },
    HybridViTwoPass {
        name: String,
        lang: String,
        online: OnlineRecognizer,
        stream: sherpa_onnx::OnlineStream,
        offline_70k: OfflineRecognizer,
        hotword_encoder: BpeHotwordEncoder,
        hotwords_encoded: String,
        utterance_pcm: Vec<f32>,
        speech_started: bool,
        last_partial: String,
    },
    OfflineVad {
        name: String,
        lang: String,
        recognizer: OfflineRecognizer,
        hotword_encoder: Option<BpeHotwordEncoder>,
        hotwords_encoded: String,
        vad: VoiceActivityDetector,
        pending: Vec<f32>,
    },
}

impl RustAsrEngine {
    pub fn load(asr_choice: &str, models: &DiscoveredModels) -> Result<Self> {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4) as i32)
            .unwrap_or(4);

        match asr_choice {
            "zipformer-vi" | "zipformer-vi-70k-2pass" => {
                let dir_30m = models
                    .zipformer_vi
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model zipformer-30m-streaming-vi"))?;
                // Default "zipformer-vi" tries BKAI-GipFormer 70M (CC BY-NC 4.0) FIRST, then falls back
                // cleanly to Zipformer-70k (Apache-2.0) if BKAI is missing OR corrupted, before falling
                // back to 30M single-pass. Explicit "zipformer-vi-70k-2pass" uses Zipformer-70k only.
                let mut candidates: Vec<(&PathBuf, &str, &str)> = Vec::new();
                if asr_choice == "zipformer-vi" {
                    if let Some(d) = models.bkai_gipformer_vi.as_ref() {
                        candidates.push((
                            d,
                            "Zipformer-VI 2-Pass (30M Live + BKAI GipFormer-70M)",
                            "Zipformer-VI 2-Pass (30M Live + BKAI GipFormer-70M + Hotwords)",
                        ));
                    }
                }
                if let Some(d) = models.zipformer_vi_70k.as_ref() {
                    candidates.push((
                        d,
                        "Zipformer-VI 2-Pass (30M Live + 68M 70,000h)",
                        "Zipformer-VI 2-Pass (30M Live + 68M 70,000h + Hotwords)",
                    ));
                }

                for (dir_pass2, live_label, full_label) in candidates {
                    match Self::load_offline_transducer_recognizer(dir_pass2, threads) {
                        Ok((offline_70k, hotword_encoder)) => {
                            if let Self::OnlineStreaming {
                                recognizer: online,
                                stream,
                                last_partial,
                                ..
                            } = Self::load_online_transducer(live_label, "vie_Latn", dir_30m, threads)?
                            {
                                let default_phrases: Vec<String> = DEFAULT_VI_CONFERENCE_HOTWORDS
                                    .iter()
                                    .map(|s| s.to_string())
                                    .collect();
                                let hotwords_encoded = hotword_encoder.encode_phrases(&default_phrases);
                                tracing::info!(
                                    "{full_label} BPE Hotwords active ({} phrases)",
                                    hotwords_encoded.lines().count()
                                );
                                return Ok(Self::HybridViTwoPass {
                                    name: full_label.to_string(),
                                    lang: "vie_Latn".to_string(),
                                    online,
                                    stream,
                                    offline_70k,
                                    hotword_encoder,
                                    hotwords_encoded,
                                    utterance_pcm: Vec::with_capacity(64_000),
                                    speech_started: false,
                                    last_partial,
                                });
                            }
                        }
                        Err(e) => {
                            tracing::warn!(
                                "Không nạp được Pass-2 ({}) tại {}: {e} — tự chuyển sang model dự phòng tiếp theo",
                                full_label,
                                dir_pass2.display()
                            );
                        }
                    }
                }
                Self::load_online_transducer("Zipformer-30M-VI (Rust Streaming)", "vie_Latn", dir_30m, threads)
            }
            "zipformer-vi-30m" => {
                let dir = models
                    .zipformer_vi
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model zipformer-30m-streaming-vi"))?;
                Self::load_online_transducer("Zipformer-30M-VI (Rust Streaming)", "vie_Latn", dir, threads)
            }
            "bkai-gipformer-vi" => {
                let dir_bkai = models
                    .bkai_gipformer_vi
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model bkai-gipformer-vi-int8"))?;
                let vad_path = models
                    .silero_vad
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy silero_vad_v5.onnx"))?;
                let (recognizer, hotword_encoder) =
                    Self::load_offline_transducer_recognizer(dir_bkai, threads)?;
                let default_phrases: Vec<String> = DEFAULT_VI_CONFERENCE_HOTWORDS
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                let hotwords_encoded = hotword_encoder.encode_phrases(&default_phrases);
                let vad = Self::load_silero_vad(vad_path)?;
                Ok(Self::OfflineVad {
                    name: "BKAI GipFormer-70M-VI + Hotwords + Silero VAD (Rust)".to_string(),
                    lang: "vie_Latn".to_string(),
                    recognizer,
                    hotword_encoder: Some(hotword_encoder),
                    hotwords_encoded,
                    vad,
                    pending: Vec::with_capacity(1024),
                })
            }
            "zipformer-vi-70k" => {
                let dir_70k = models
                    .zipformer_vi_70k
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model sherpa-onnx-zipformer-vi-70k"))?;
                let vad_path = models
                    .silero_vad
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy silero_vad_v5.onnx"))?;
                let (recognizer, hotword_encoder) =
                    Self::load_offline_transducer_recognizer(dir_70k, threads)?;
                let default_phrases: Vec<String> = DEFAULT_VI_CONFERENCE_HOTWORDS
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                let hotwords_encoded = hotword_encoder.encode_phrases(&default_phrases);
                let vad = Self::load_silero_vad(vad_path)?;
                Ok(Self::OfflineVad {
                    name: "Zipformer-68M-VI 70,000h + Hotwords + Silero VAD (Rust)".to_string(),
                    lang: "vie_Latn".to_string(),
                    recognizer,
                    hotword_encoder: Some(hotword_encoder),
                    hotwords_encoded,
                    vad,
                    pending: Vec::with_capacity(1024),
                })
            }
            "zipformer-multi" => {
                let dir = models
                    .zipformer_multi
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model zipformer-multi 8 NN"))?;
                Self::load_online_transducer("Zipformer-Multi-8NN (Rust Streaming)", "auto", dir, threads)
            }
            "zipformer-fr" => {
                let dir = models
                    .zipformer_fr
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model zipformer-fr tiếng Pháp"))?;
                Self::load_online_transducer("Zipformer-FR Streaming (Tiếng Pháp • Rust)", "fra_Latn", dir, threads)
            }
            "whisper-turbo" => {
                let dir = models
                    .whisper_turbo
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model sherpa-onnx-whisper-turbo"))?;
                let vad_path = models
                    .silero_vad
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy silero_vad_v5.onnx"))?;
                Self::load_whisper_vad(dir, vad_path, threads)
            }
            "moonshine-en" | "moonshine-zh" | "moonshine-ja" | "moonshine-ko" => {
                let (dir_opt, label, lang) = match asr_choice {
                    "moonshine-en" => (&models.moonshine_en, "Moonshine-Base-EN (Tiếng Anh • Rust)", "eng_Latn"),
                    "moonshine-zh" => (&models.moonshine_zh, "Moonshine-Base-ZH (Tiếng Trung • Rust)", "zho_Hans"),
                    "moonshine-ja" => (&models.moonshine_ja, "Moonshine-Base-JA (Tiếng Nhật • Rust)", "jpn_Jpan"),
                    _ => (&models.moonshine_ko, "Moonshine-Tiny-KO (Tiếng Hàn • Rust)", "kor_Hang"),
                };
                let dir = dir_opt
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model {asr_choice}"))?;
                let vad_path = models
                    .silero_vad
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy silero_vad_v5.onnx"))?;
                Self::load_moonshine_vad(label, lang, dir, vad_path, threads)
            }
            other => Err(anyhow!("ASR mode không hỗ trợ: {other}")),
        }
    }

    fn load_online_transducer(name: &str, lang: &str, dir: &Path, threads: i32) -> Result<Self> {
        let encoder = find_file_with_prefix(dir, "encoder", ".onnx")
            .ok_or_else(|| anyhow!("Thiếu encoder*.onnx trong {}", dir.display()))?;
        let decoder = find_file_with_prefix(dir, "decoder", ".onnx")
            .ok_or_else(|| anyhow!("Thiếu decoder*.onnx trong {}", dir.display()))?;
        let joiner = find_file_with_prefix(dir, "joiner", ".onnx")
            .ok_or_else(|| anyhow!("Thiếu joiner*.onnx trong {}", dir.display()))?;
        let tokens = dir.join("tokens.txt").to_string_lossy().to_string();

        let mut cfg = OnlineRecognizerConfig::default();
        cfg.model_config.transducer.encoder = Some(encoder);
        cfg.model_config.transducer.decoder = Some(decoder);
        cfg.model_config.transducer.joiner = Some(joiner);
        cfg.model_config.tokens = Some(tokens);
        cfg.model_config.num_threads = threads;
        cfg.model_config.provider = Some("cpu".to_string());
        cfg.decoding_method = Some("greedy_search".to_string());
        cfg.enable_endpoint = true;
        cfg.rule1_min_trailing_silence = 1.8;
        cfg.rule2_min_trailing_silence = 1.05;
        cfg.rule3_min_utterance_length = 16.0;

        let recognizer = OnlineRecognizer::create(&cfg)
            .ok_or_else(|| anyhow!("Khởi tạo sherpa-onnx OnlineRecognizer thất bại"))?;
        let stream = recognizer.create_stream();
        Ok(Self::OnlineStreaming {
            name: name.to_string(),
            lang: lang.to_string(),
            recognizer,
            stream,
            last_partial: String::new(),
        })
    }

    fn load_offline_transducer_recognizer(
        dir: &Path,
        threads: i32,
    ) -> Result<(OfflineRecognizer, BpeHotwordEncoder)> {
        let encoder = find_file_with_prefix(dir, "encoder", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "encoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer encoder*.onnx trong {}", dir.display()))?;
        let decoder = find_file_with_prefix(dir, "decoder", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "decoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer decoder*.onnx trong {}", dir.display()))?;
        let joiner = find_file_with_prefix(dir, "joiner", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "joiner", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer joiner*.onnx trong {}", dir.display()))?;
        let tokens_path = dir.join("tokens.txt");
        let tokens = tokens_path.to_string_lossy().to_string();
        let hw_encoder = BpeHotwordEncoder::from_tokens_file(&tokens_path).unwrap_or_default();

        let mut cfg = OfflineRecognizerConfig::default();
        cfg.model_config.transducer.encoder = Some(encoder);
        cfg.model_config.transducer.decoder = Some(decoder);
        cfg.model_config.transducer.joiner = Some(joiner);
        cfg.model_config.tokens = Some(tokens);
        cfg.model_config.num_threads = threads;
        cfg.model_config.provider = Some("cpu".to_string());
        if !hw_encoder.is_empty() {
            // Enable native sherpa-onnx contextual hotword biasing via modified_beam_search!
            cfg.decoding_method = Some("modified_beam_search".to_string());
            cfg.max_active_paths = 4;
            cfg.hotwords_score = 1.5;
        } else {
            cfg.decoding_method = Some("greedy_search".to_string());
        }

        let recognizer = OfflineRecognizer::create(&cfg)
            .ok_or_else(|| anyhow!("Khởi tạo sherpa-onnx OfflineRecognizer transducer thất bại"))?;
        Ok((recognizer, hw_encoder))
    }

    /// Dynamically update ASR contextual hotwords (e.g. when user adds custom terms or switches domain).
    pub fn set_hotwords(&mut self, extra_phrases: &[String]) {
        let mut combined: Vec<String> = Vec::with_capacity(extra_phrases.len() + DEFAULT_VI_CONFERENCE_HOTWORDS.len());
        for p in extra_phrases {
            if !p.trim().is_empty() {
                combined.push(p.trim().to_string());
            }
        }
        for &d in DEFAULT_VI_CONFERENCE_HOTWORDS {
            combined.push(d.to_string());
        }
        match self {
            Self::HybridViTwoPass {
                hotword_encoder,
                hotwords_encoded,
                ..
            } => {
                *hotwords_encoded = hotword_encoder.encode_phrases(&combined);
            }
            Self::OfflineVad {
                hotword_encoder: Some(enc),
                hotwords_encoded,
                ..
            } => {
                *hotwords_encoded = enc.encode_phrases(&combined);
            }
            _ => {}
        }
    }

    fn load_silero_vad(vad_path: &Path) -> Result<VoiceActivityDetector> {
        let mut vcfg = VadModelConfig::default();
        vcfg.silero_vad.model = Some(vad_path.to_string_lossy().to_string());
        vcfg.silero_vad.threshold = 0.45;
        vcfg.silero_vad.min_silence_duration = 0.45;
        vcfg.silero_vad.min_speech_duration = 0.25;
        vcfg.silero_vad.window_size = 512;
        vcfg.silero_vad.max_speech_duration = 12.0;
        vcfg.sample_rate = 16000;
        vcfg.num_threads = 1;
        vcfg.provider = Some("cpu".to_string());
        VoiceActivityDetector::create(&vcfg, 30.0)
            .ok_or_else(|| anyhow!("Không tạo được Silero VAD v5"))
    }

    fn load_whisper_vad(dir: &Path, vad_path: &Path, threads: i32) -> Result<Self> {
        let encoder = find_file_with_prefix(dir, "turbo-encoder", ".onnx")
            .or_else(|| find_file_with_prefix(dir, "encoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu whisper encoder"))?;
        let decoder = find_file_with_prefix(dir, "turbo-decoder", ".onnx")
            .or_else(|| find_file_with_prefix(dir, "decoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu whisper decoder"))?;
        let tokens = find_file_with_prefix(dir, "turbo-tokens", ".txt")
            .or_else(|| find_file_with_prefix(dir, "tokens", ".txt"))
            .ok_or_else(|| anyhow!("Thiếu whisper tokens"))?;

        let mut cfg = OfflineRecognizerConfig::default();
        cfg.model_config.whisper.encoder = Some(encoder);
        cfg.model_config.whisper.decoder = Some(decoder);
        cfg.model_config.whisper.language = Some(String::new()); // Auto-LID 99 languages!
        cfg.model_config.whisper.task = Some("transcribe".to_string());
        cfg.model_config.tokens = Some(tokens);
        cfg.model_config.num_threads = threads;
        cfg.model_config.provider = Some("cpu".to_string());

        let recognizer = OfflineRecognizer::create(&cfg)
            .ok_or_else(|| anyhow!("Không tạo được Whisper-Turbo OfflineRecognizer"))?;
        let vad = Self::load_silero_vad(vad_path)?;
        Ok(Self::OfflineVad {
            name: "Whisper-Turbo 99-NN + Silero VAD (Rust)".to_string(),
            lang: "auto".to_string(),
            recognizer,
            hotword_encoder: None,
            hotwords_encoded: String::new(),
            vad,
            pending: Vec::with_capacity(1024),
        })
    }

    fn load_moonshine_vad(name: &str, lang: &str, dir: &Path, vad_path: &Path, threads: i32) -> Result<Self> {
        let encoder = find_file_with_prefix(dir, "encoder_model", ".ort")
            .or_else(|| find_file_with_prefix(dir, "encode", ".onnx"));
        let merged = find_file_with_prefix(dir, "decoder_model_merged", ".ort")
            .or_else(|| find_file_with_prefix(dir, "decoder_model_merged", ".onnx"));
        let tokens = find_file_with_prefix(dir, "tokens", ".txt");
        if encoder.is_none() || tokens.is_none() {
            return Err(anyhow!(
                "Thiếu file encoder/tokens Moonshine trong {}",
                dir.display()
            ));
        }
        let mut cfg = OfflineRecognizerConfig::default();
        cfg.model_config.moonshine.preprocessor = find_file_with_prefix(dir, "preprocess", ".onnx");
        cfg.model_config.moonshine.encoder = encoder;
        cfg.model_config.moonshine.uncached_decoder = find_file_with_prefix(dir, "uncached_decode", ".onnx");
        cfg.model_config.moonshine.cached_decoder = find_file_with_prefix(dir, "cached_decode", ".onnx");
        cfg.model_config.moonshine.merged_decoder = merged;
        cfg.model_config.tokens = tokens;
        cfg.model_config.num_threads = threads;
        cfg.model_config.provider = Some("cpu".to_string());

        let recognizer = OfflineRecognizer::create(&cfg)
            .ok_or_else(|| anyhow!("Không tạo được Moonshine OfflineRecognizer ({name})"))?;
        let vad = Self::load_silero_vad(vad_path)?;
        Ok(Self::OfflineVad {
            name: name.to_string(),
            lang: lang.to_string(),
            recognizer,
            hotword_encoder: None,
            hotwords_encoded: String::new(),
            vad,
            pending: Vec::with_capacity(1024),
        })
    }

    /// Feed a 16kHz PCM chunk and return zero or more live ASR events (`partial` or `final`).
    pub fn push_audio(&mut self, samples_16k: &[f32]) -> Vec<AsrEvent> {
        let mut events = Vec::new();
        match self {
            Self::OnlineStreaming {
                name,
                lang,
                recognizer,
                stream,
                last_partial,
            } => {
                let t0 = Instant::now();
                stream.accept_waveform(16000, samples_16k);
                let mut decoded = false;
                while recognizer.is_ready(stream) {
                    recognizer.decode(stream);
                    decoded = true;
                }
                let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if decoded {
                    if let Some(res) = recognizer.get_result(stream) {
                        let txt = res.text.trim().to_string();
                        if !txt.is_empty() && txt != *last_partial {
                            *last_partial = txt.clone();
                            events.push(AsrEvent {
                                is_final: false,
                                text: txt,
                                detected_lang: lang.clone(),
                                asr_ms: (decode_ms * 10.0).round() / 10.0,
                                engine_name: name.clone(),
                            });
                        }
                    }
                }
                if recognizer.is_endpoint(stream) {
                    if let Some(res) = recognizer.get_result(stream) {
                        let raw_txt = res.text.replace('\u{2581}', " ").trim().to_string();
                        let txt = collapse_cjk_interchar_spaces(&raw_txt, lang);
                        if !txt.is_empty() && !is_spurious_asr_noise(&txt, lang) {
                            events.push(AsrEvent {
                                is_final: true,
                                text: txt,
                                detected_lang: lang.clone(),
                                asr_ms: (decode_ms * 10.0).round() / 10.0,
                                engine_name: name.clone(),
                            });
                        }
                    }
                    recognizer.reset(stream);
                    last_partial.clear();
                }
            }
            Self::HybridViTwoPass {
                name,
                lang,
                online,
                stream,
                offline_70k,
                hotword_encoder: _,
                hotwords_encoded,
                utterance_pcm,
                speech_started,
                last_partial,
            } => {
                let chunk_rms = if !samples_16k.is_empty() {
                    (samples_16k.iter().map(|&x| x * x).sum::<f32>() / samples_16k.len() as f32)
                        .sqrt()
                } else {
                    0.0
                };
                if !*speech_started {
                    if chunk_rms >= 0.004 || !last_partial.is_empty() {
                        *speech_started = true;
                        utterance_pcm.extend_from_slice(samples_16k);
                    } else {
                        // Keep at most 400ms (6400 samples) pre-roll silence instead of 15s+ leading silence
                        utterance_pcm.extend_from_slice(samples_16k);
                        if utterance_pcm.len() > 6400 {
                            let excess = utterance_pcm.len() - 6400;
                            utterance_pcm.drain(..excess);
                        }
                    }
                } else {
                    utterance_pcm.extend_from_slice(samples_16k);
                    const MAX_UTT_SAMPLES: usize = 400_000; // 25s @ 16kHz
                    if utterance_pcm.len() > MAX_UTT_SAMPLES {
                        let excess = utterance_pcm.len() - MAX_UTT_SAMPLES;
                        utterance_pcm.drain(..excess);
                    }
                }

                let t0 = Instant::now();
                stream.accept_waveform(16000, samples_16k);
                let mut decoded = false;
                while online.is_ready(stream) {
                    online.decode(stream);
                    decoded = true;
                }
                let live_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if decoded {
                    if let Some(res) = online.get_result(stream) {
                        let txt = res.text.trim().to_string();
                        if !txt.is_empty() && txt != *last_partial {
                            *speech_started = true;
                            *last_partial = txt.clone();
                            events.push(AsrEvent {
                                is_final: false,
                                text: txt,
                                detected_lang: lang.clone(),
                                asr_ms: (live_ms * 10.0).round() / 10.0,
                                engine_name: name.clone(),
                            });
                        }
                    }
                }
                if online.is_endpoint(stream) {
                    let online_txt = online
                        .get_result(stream)
                        .map(|r| r.text.trim().to_string())
                        .unwrap_or_default();
                    let mut final_txt = online_txt.clone();
                    let mut final_ms = live_ms;

                    // Peak 100ms-window RMS prevents leading/trailing silence from diluting RMS below threshold
                    let peak_rms = utterance_pcm
                        .chunks(1600)
                        .map(|c| {
                            (c.iter().map(|&x| x * x).sum::<f32>() / c.len().max(1) as f32).sqrt()
                        })
                        .fold(0.0f32, f32::max);

                    if !online_txt.is_empty() && utterance_pcm.len() >= 4800 && peak_rms >= 0.005 {
                        let t_off = Instant::now();
                        let off_stream = if !hotwords_encoded.is_empty() {
                            offline_70k.create_stream_with_hotwords(hotwords_encoded)
                        } else {
                            offline_70k.create_stream()
                        };
                        off_stream.accept_waveform(16000, utterance_pcm);
                        offline_70k.decode(&off_stream);
                        let off_ms = t_off.elapsed().as_secs_f64() * 1000.0;
                        if let Some(off_res) = off_stream.get_result() {
                            let off_txt = off_res.text.replace('\u{2581}', " ").trim().to_string();
                            if !off_txt.is_empty() {
                                final_txt = off_txt;
                                final_ms = off_ms;
                            }
                        }
                    }

                    let too_short_fragment =
                        utterance_pcm.len() < 4800 && final_txt.split_whitespace().count() <= 1;
                    if !final_txt.is_empty()
                        && !too_short_fragment
                        && !is_spurious_asr_noise(&final_txt, lang)
                    {
                        events.push(AsrEvent {
                            is_final: true,
                            text: final_txt,
                            detected_lang: lang.clone(),
                            asr_ms: (final_ms * 10.0).round() / 10.0,
                            engine_name: name.clone(),
                        });
                    }
                    online.reset(stream);
                    last_partial.clear();
                    utterance_pcm.clear();
                    *speech_started = false;
                }
            }
            Self::OfflineVad {
                name,
                lang,
                recognizer,
                hotword_encoder: _,
                hotwords_encoded,
                vad,
                pending,
            } => {
                pending.extend_from_slice(samples_16k);
                while pending.len() >= 512 {
                    let frame: Vec<f32> = pending.drain(..512).collect();
                    vad.accept_waveform(&frame);
                }
                while !vad.is_empty() {
                    if let Some(seg) = vad.front() {
                        let seg_samples = seg.samples().to_vec();
                        vad.pop();
                        if seg_samples.len() < 3200 {
                            continue;
                        }
                        let t0 = Instant::now();
                        let stream = if !hotwords_encoded.is_empty() {
                            recognizer.create_stream_with_hotwords(hotwords_encoded)
                        } else {
                            recognizer.create_stream()
                        };
                        stream.accept_waveform(16000, &seg_samples);
                        recognizer.decode(&stream);
                        let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
                        if let Some(res) = stream.get_result() {
                            let detected = if !res.lang.trim().is_empty() {
                                map_whisper_lang(&res.lang, lang)
                            } else {
                                lang.clone()
                            };
                            let raw_txt = res.text.replace('\u{2581}', " ").trim().to_string();
                            let txt = collapse_cjk_interchar_spaces(&raw_txt, &detected);
                            if !txt.is_empty() && !is_spurious_asr_noise(&txt, &detected) {
                                events.push(AsrEvent {
                                    is_final: true,
                                    text: txt,
                                    detected_lang: detected,
                                    asr_ms: (decode_ms * 10.0).round() / 10.0,
                                    engine_name: name.clone(),
                                });
                            }
                        }
                    } else {
                        break;
                    }
                }
            }
        }
        events
    }
}

/// Collapse spurious spaces between adjacent CJK/Japanese Kana characters emitted by
/// character-tokenized ASR models like `Moonshine-JA` / `Moonshine-ZH` (`"仕 上 げ を し て"` -> `"仕上げをして"`).
/// Preserves spaces around Latin/ASCII words and leaves Korean (Hangul uses real word spacing) untouched!
pub fn collapse_cjk_interchar_spaces(text: &str, lang: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let is_cjk_lang = matches!(lang, "jpn_Jpan" | "zho_Hans" | "zho_Hant" | "auto");
    if !is_cjk_lang {
        return trimmed.to_string();
    }
    let is_cjk_char = |c: char| -> bool {
        ('\u{3040}'..='\u{30FF}').contains(&c) // Hiragana & Katakana
            || ('\u{4E00}'..='\u{9FFF}').contains(&c) // CJK Unified Ideographs
            || ('\u{3000}'..='\u{303F}').contains(&c) // CJK Symbols & Punctuation
            || ('\u{FF01}'..='\u{FF60}').contains(&c) // Fullwidth forms
            || c == 'ー'
    };
    let chars: Vec<char> = trimmed.chars().collect();
    let mut out = String::with_capacity(trimmed.len());
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            let prev_cjk = out.chars().next_back().map(is_cjk_char).unwrap_or(false);
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            let next_cjk = chars.get(j).copied().map(is_cjk_char).unwrap_or(false);
            if prev_cjk && next_cjk {
                i = j;
                continue;
            }
            out.push(' ');
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Filter out common single-token trailing-silence hallucinations (e.g., Zipformer-VI emitting
/// a lone `"FOR"` / `"THE"` / `"A"` on <300ms silence tails) so phantom noise never pollutes LED stage captions.
fn is_spurious_asr_noise(text: &str, lang: &str) -> bool {
    let clean = text.trim();
    if clean.is_empty() || !clean.chars().any(|c| c.is_alphanumeric()) {
        return true;
    }
    let words: Vec<&str> = clean.split_whitespace().collect();
    if words.len() == 1 {
        let w = words[0].trim_matches(|c: char| !c.is_alphanumeric());
        if w.is_empty() {
            return true;
        }
        let up = w.to_uppercase();
        if matches!(
            up.as_str(),
            "UH" | "UM" | "HM" | "HMM" | "MM" | "AH" | "ER" | "OH" | "A" | "I" | "E" | "O" | "U"
        ) {
            return true;
        }
        if lang == "vie_Latn" && w.is_ascii() {
            // Letters F, J, W, Z and English consonant clusters do not exist in native Vietnamese words;
            // when Zipformer-VI emits them as a lone 1-word trailing fragment (e.g. "FOR", "PRE", "PRO", "THE"),
            // it is always a trailing-silence subword artifact.
            let is_known_acronym = matches!(
                up.as_str(),
                "AI" | "BIM" | "LED" | "QR" | "GPU" | "CPU" | "API" | "LLM" | "FAR" | "BCR" | "TOD" | "ESG" | "DAU" | "VTV" | "OK" | "MOU"
            );
            if !is_known_acronym {
                let has_non_vi_letter = up.chars().any(|c| matches!(c, 'F' | 'J' | 'W' | 'Z'));
                let has_non_vi_cluster = [
                    "PR", "PL", "BR", "BL", "CR", "CL", "DR", "FL", "FR", "GL", "GR",
                    "KL", "KR", "SC", "SH", "SK", "SL", "SM", "SN", "SP", "ST", "SW", "TW", "WR",
                ]
                .iter()
                .any(|p| up.starts_with(p));
                if has_non_vi_letter
                    || has_non_vi_cluster
                    || matches!(
                        up.as_str(),
                        "FOR" | "THE" | "AND" | "OF" | "TO" | "IN" | "ON" | "AT" | "BY" | "OR" | "AS" | "IS" | "IT" | "SO" | "SUB" | "ING" | "TION"
                    )
                {
                    return true;
                }
            }
        }
    }
    false
}

fn map_whisper_lang(code: &str, fallback: &str) -> String {
    let low = code.trim().to_lowercase();
    let mapped = match low.as_str() {
        "vi" => "vie_Latn",
        "en" => "eng_Latn",
        "ko" => "kor_Hang",
        "ja" => "jpn_Jpan",
        "zh" | "zh-cn" => "zho_Hans",
        "zh-tw" | "zh-hk" => "zho_Hant",
        "th" => "tha_Thai",
        "fr" => "fra_Latn",
        "de" => "deu_Latn",
        "es" => "spa_Latn",
        "ru" => "rus_Cyrl",
        "id" => "ind_Latn",
        "km" => "khm_Khmr",
        "lo" => "lao_Laoo",
        "it" => "ita_Latn",
        "pt" => "por_Latn",
        "ar" => "arb_Arab",
        "hi" => "hin_Deva",
        _ => {
            if !fallback.is_empty() && fallback != "auto" {
                fallback
            } else {
                "vie_Latn"
            }
        }
    };
    mapped.to_string()
}

/// Real offline WAV benchmark using Pure Rust `sherpa-onnx` streaming Zipformer-30M or Whisper-Turbo.
pub fn benchmark_wav_asr(asr_choice: &str, models: &DiscoveredModels, wav_path: &PathBuf) -> Result<WavBenchmarkResult> {
    let wave = Wave::read(wav_path.to_string_lossy().as_ref())
        .ok_or_else(|| anyhow!("Không đọc được file WAV: {}", wav_path.display()))?;
    let sr = wave.sample_rate();
    let samples = wave.samples();
    let audio_sec = samples.len() as f64 / sr.max(1) as f64;

    let mut engine = RustAsrEngine::load(asr_choice, models)?;
    let t0 = Instant::now();
    let transcript = match &mut engine {
        RustAsrEngine::OnlineStreaming {
            recognizer,
            stream,
            ..
        } => {
            stream.accept_waveform(sr, samples);
            let tail = vec![0.0f32; (sr as usize) / 2];
            stream.accept_waveform(sr, &tail);
            stream.input_finished();
            while recognizer.is_ready(stream) {
                recognizer.decode(stream);
            }
            recognizer
                .get_result(stream)
                .map(|r| r.text.trim().to_string())
                .unwrap_or_default()
        }
        RustAsrEngine::HybridViTwoPass { offline_70k, .. } => {
            let stream = offline_70k.create_stream();
            stream.accept_waveform(sr, samples);
            offline_70k.decode(&stream);
            stream
                .get_result()
                .map(|r| r.text.trim().to_string())
                .unwrap_or_default()
        }
        RustAsrEngine::OfflineVad { recognizer, .. } => {
            let stream = recognizer.create_stream();
            stream.accept_waveform(sr, samples);
            recognizer.decode(&stream);
            stream
                .get_result()
                .map(|r| r.text.trim().to_string())
                .unwrap_or_default()
        }
    };
    let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let rtf = if audio_sec > 0.0 {
        (decode_ms / 1000.0) / audio_sec
    } else {
        0.0
    };

    Ok(WavBenchmarkResult {
        model: asr_choice.to_string(),
        audio_sec: (audio_sec * 100.0).round() / 100.0,
        decode_ms: (decode_ms * 10.0).round() / 10.0,
        rtf: (rtf * 1000.0).round() / 1000.0,
        transcript,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_one_wav(
        engine: &mut RustAsrEngine,
        model_label: &str,
        wav_path: &Path,
    ) -> Result<(f64, f64, f64, String, String, String)> {
        let wave = Wave::read(wav_path.to_string_lossy().as_ref())
            .ok_or_else(|| anyhow!("Failed reading WAV: {}", wav_path.display()))?;
        let sr = wave.sample_rate();
        let samples = wave.samples();
        let audio_sec = samples.len() as f64 / sr.max(1) as f64;
        let t0 = Instant::now();
        let (transcript, raw_lang, mapped_lang) = match engine {
            RustAsrEngine::OnlineStreaming {
                recognizer, stream, ..
            } => {
                *stream = recognizer.create_stream();
                stream.accept_waveform(sr, samples);
                let tail = vec![0.0f32; (sr as usize) / 2];
                stream.accept_waveform(sr, &tail);
                stream.input_finished();
                while recognizer.is_ready(stream) {
                    recognizer.decode(stream);
                }
                let txt = recognizer
                    .get_result(stream)
                    .map(|r| r.text.trim().to_string())
                    .unwrap_or_default();
                (txt, String::new(), "auto".to_string())
            }
            RustAsrEngine::HybridViTwoPass { offline_70k, .. } => {
                let s = offline_70k.create_stream();
                s.accept_waveform(sr, samples);
                offline_70k.decode(&s);
                let txt = s
                    .get_result()
                    .map(|r| r.text.trim().to_string())
                    .unwrap_or_default();
                (txt, "vi".to_string(), "vie_Latn".to_string())
            }
            RustAsrEngine::OfflineVad {
                recognizer, lang, ..
            } => {
                let s = recognizer.create_stream();
                s.accept_waveform(sr, samples);
                recognizer.decode(&s);
                if let Some(res) = s.get_result() {
                    let raw = res.lang.trim().to_string();
                    let mapped = if !raw.is_empty() {
                        map_whisper_lang(&raw, lang)
                    } else {
                        lang.clone()
                    };
                    (res.text.trim().to_string(), raw, mapped)
                } else {
                    (String::new(), String::new(), lang.clone())
                }
            }
        };
        let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let rtf = if audio_sec > 0.0 {
            (decode_ms / 1000.0) / audio_sec
        } else {
            0.0
        };
        let _ = model_label;
        Ok((
            (audio_sec * 100.0).round() / 100.0,
            (decode_ms * 10.0).round() / 10.0,
            (rtf * 1000.0).round() / 1000.0,
            transcript,
            raw_lang,
            mapped_lang,
        ))
    }

    #[test]
    fn test_map_whisper_lang_covers_all_supported_languages() {
        assert_eq!(map_whisper_lang("lo", "auto"), "lao_Laoo");
        assert_eq!(map_whisper_lang("km", "auto"), "khm_Khmr");
        assert_eq!(map_whisper_lang("id", "auto"), "ind_Latn");
        assert_eq!(map_whisper_lang("ar", "auto"), "arb_Arab");
        assert_eq!(map_whisper_lang("hi", "auto"), "hin_Deva");
        assert_eq!(map_whisper_lang("it", "auto"), "ita_Latn");
        assert_eq!(map_whisper_lang("pt", "auto"), "por_Latn");
        // Unknown code respects session fallback instead of misclassifying as English
        assert_eq!(map_whisper_lang("xx", "vie_Latn"), "vie_Latn");
    }

    #[test]
    fn test_spurious_asr_noise_filters_trailing_hallucinations() {
        assert!(is_spurious_asr_noise("FOR", "vie_Latn"));
        assert!(is_spurious_asr_noise("PRE", "vie_Latn"));
        assert!(is_spurious_asr_noise("  the ", "vie_Latn"));
        assert!(is_spurious_asr_noise("...", "vie_Latn"));
        assert!(!is_spurious_asr_noise("Cảm ơn", "vie_Latn"));
        assert!(!is_spurious_asr_noise("BIM", "vie_Latn"));
        assert!(!is_spurious_asr_noise("MOU", "vie_Latn"));
        assert!(!is_spurious_asr_noise("FOR", "eng_Latn"));
    }

    #[test]
    #[ignore]
    fn bench_goal_asr_and_lid() {
        let models = DiscoveredModels::discover();
        let dir = PathBuf::from("/tmp/av_goal_bench");

        let vi_files = ["vi_1_welcome", "vi_2_urban", "vi_3_coop"];
        for model_name in ["zipformer-vi-30m", "zipformer-vi-70k", "whisper-turbo"] {
            let mut engine = RustAsrEngine::load(model_name, &models)
                .unwrap_or_else(|e| panic!("load {model_name} failed: {e}"));
            for wf in vi_files {
                let path = dir.join(format!("{wf}.wav"));
                let (audio_sec, decode_ms, rtf, transcript, raw_lang, mapped_lang) =
                    decode_one_wav(&mut engine, model_name, &path).unwrap();
                println!(
                    "BENCH_JSON:{}",
                    serde_json::json!({
                        "kind": "vi_ab",
                        "wav": wf,
                        "model": model_name,
                        "audio_sec": audio_sec,
                        "decode_ms": decode_ms,
                        "rtf": rtf,
                        "raw_lang": raw_lang,
                        "detected_lang": mapped_lang,
                        "transcript": transcript,
                    })
                );
            }
        }

        // Hybrid 2-Pass Live Streaming Simulation
        for wf in ["vi_1_welcome", "vi_3_coop"] {
            let mut engine = RustAsrEngine::load("zipformer-vi", &models)
                .expect("load HybridViTwoPass");
            let path = dir.join(format!("{wf}.wav"));
            let wave = Wave::read(path.to_string_lossy().as_ref()).expect("read wav");
            let samples = wave.samples();
            let audio_sec = (samples.len() as f64 / wave.sample_rate().max(1) as f64 * 100.0).round() / 100.0;

            let mut first_partial_ms: Option<f64> = None;
            let mut first_partial_audio_ms: Option<f64> = None;
            let mut partial_count = 0usize;
            let mut last_partial_30m = String::new();
            let mut final_segments: Vec<String> = Vec::new();
            let mut final_ms_list: Vec<f64> = Vec::new();

            let t_start = Instant::now();
            let chunk_sz = 1600usize; // 100ms
            let total_audio_chunks = (samples.len() + chunk_sz - 1) / chunk_sz;
            for idx in 0..(total_audio_chunks + 24) {
                let chunk: Vec<f32> = if idx < total_audio_chunks {
                    let s = idx * chunk_sz;
                    let e = (s + chunk_sz).min(samples.len());
                    let mut v = samples[s..e].to_vec();
                    if v.len() < chunk_sz {
                        v.resize(chunk_sz, 0.0);
                    }
                    v
                } else {
                    vec![0.0f32; chunk_sz]
                };
                for ev in engine.push_audio(&chunk) {
                    if !ev.is_final {
                        partial_count += 1;
                        if first_partial_ms.is_none() {
                            first_partial_ms = Some((t_start.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0);
                            first_partial_audio_ms = Some(((idx + 1) * 100) as f64);
                        }
                        last_partial_30m = ev.text;
                    } else {
                        final_segments.push(ev.text);
                        final_ms_list.push(ev.asr_ms);
                    }
                }
            }
            println!(
                "BENCH_JSON:{}",
                serde_json::json!({
                    "kind": "hybrid_stream",
                    "wav": wf,
                    "audio_sec": audio_sec,
                    "first_partial_ms": first_partial_ms,
                    "first_partial_audio_ms": first_partial_audio_ms,
                    "partial_count": partial_count,
                    "last_partial_30m": last_partial_30m,
                    "final_ms": final_ms_list.last().copied(),
                    "final_ms_list": final_ms_list,
                    "final_70k_text": final_segments.join(" "),
                    "final_emitted": !final_segments.is_empty(),
                })
            );
        }

        // 6-Language Auto-LID (Whisper-Turbo)
        let lid_cases = [
            ("vi_1_welcome", "vie_Latn"),
            ("en_1", "eng_Latn"),
            ("ja_1", "jpn_Jpan"),
            ("ko_1", "kor_Hang"),
            ("th_1", "tha_Thai"),
            ("zh_1", "zho_Hans"),
        ];
        let mut wt = RustAsrEngine::load("whisper-turbo", &models).expect("load whisper-turbo");
        for (wf, expected) in lid_cases {
            let path = dir.join(format!("{wf}.wav"));
            let (audio_sec, decode_ms, rtf, transcript, raw_lang, mapped_lang) =
                decode_one_wav(&mut wt, "whisper-turbo", &path).unwrap();
            println!(
                "BENCH_JSON:{}",
                serde_json::json!({
                    "kind": "multilang_lid",
                    "model": "whisper-turbo",
                    "wav": wf,
                    "expected_lang": expected,
                    "raw_lang": raw_lang,
                    "mapped_lang": mapped_lang,
                    "lid_correct": mapped_lang == expected,
                    "audio_sec": audio_sec,
                    "decode_ms": decode_ms,
                    "rtf": rtf,
                    "transcript": transcript,
                })
            );
        }

        // Zipformer-Multi on VI, EN, JA, TH, ZH
        let mut zm = RustAsrEngine::load("zipformer-multi", &models).expect("load zipformer-multi");
        for (wf, expected) in [
            ("vi_1_welcome", "vie_Latn"),
            ("en_1", "eng_Latn"),
            ("ja_1", "jpn_Jpan"),
            ("th_1", "tha_Thai"),
            ("zh_1", "zho_Hans"),
        ] {
            let path = dir.join(format!("{wf}.wav"));
            let (audio_sec, decode_ms, rtf, transcript, _, _) =
                decode_one_wav(&mut zm, "zipformer-multi", &path).unwrap();
            println!(
                "BENCH_JSON:{}",
                serde_json::json!({
                    "kind": "multilang_asr",
                    "model": "zipformer-multi",
                    "wav": wf,
                    "expected_lang": expected,
                    "audio_sec": audio_sec,
                    "decode_ms": decode_ms,
                    "rtf": rtf,
                    "transcript": transcript,
                })
            );
        }

        // Moonshine EN, JA, KO
        for (model_name, wf, expected) in [
            ("moonshine-en", "en_1", "eng_Latn"),
            ("moonshine-ja", "ja_1", "jpn_Jpan"),
            ("moonshine-ko", "ko_1", "kor_Hang"),
        ] {
            let mut me = RustAsrEngine::load(model_name, &models)
                .unwrap_or_else(|e| panic!("load {model_name} failed: {e}"));
            let path = dir.join(format!("{wf}.wav"));
            let (audio_sec, decode_ms, rtf, transcript, _, _) =
                decode_one_wav(&mut me, model_name, &path).unwrap();
            println!(
                "BENCH_JSON:{}",
                serde_json::json!({
                    "kind": "multilang_asr",
                    "model": model_name,
                    "wav": wf,
                    "expected_lang": expected,
                    "audio_sec": audio_sec,
                    "decode_ms": decode_ms,
                    "rtf": rtf,
                    "transcript": transcript,
                })
            );
        }
    }

    #[test]
    #[ignore]
    fn verify_all_6_school_asr_models() {
        let models = DiscoveredModels::discover();
        let cases: Vec<(&str, Option<&PathBuf>)> = vec![
            ("zipformer-vi-70k", models.zipformer_vi_70k.as_ref()),
            ("moonshine-en", models.moonshine_en.as_ref()),
            ("moonshine-zh", models.moonshine_zh.as_ref()),
            ("zipformer-fr", models.zipformer_fr.as_ref()),
            ("moonshine-ja", models.moonshine_ja.as_ref()),
            ("moonshine-ko", models.moonshine_ko.as_ref()),
        ];
        for (mode, dir_opt) in cases {
            let dir = dir_opt.unwrap_or_else(|| panic!("Missing model dir for {mode}"));
            let wav = dir.join("test_wavs").join("0.wav");
            assert!(wav.is_file(), "Missing bundled test wav: {}", wav.display());
            let mut engine = RustAsrEngine::load(mode, &models)
                .unwrap_or_else(|e| panic!("Failed to load {mode}: {e}"));
            let (audio_sec, decode_ms, rtf, transcript, _, _) =
                decode_one_wav(&mut engine, mode, &wav)
                    .unwrap_or_else(|e| panic!("Failed to decode {mode}: {e}"));
            println!(
                "ASR6_OK | {:<16} | audio={:.2}s | decode={:.1}ms | rtf={:.3} | {}",
                mode, audio_sec, decode_ms, rtf, transcript
            );
            assert!(
                !transcript.trim().is_empty(),
                "{mode} returned empty transcript!"
            );
        }
        // Also verify HybridViTwoPass loads cleanly (30M streaming + 68M 70k offline)
        let _hybrid = RustAsrEngine::load("zipformer-vi", &models)
            .expect("Failed to load HybridViTwoPass zipformer-vi");
        println!("ASR6_OK | zipformer-vi     | Hybrid 2-Pass (30M Live + 68M 70k) loaded cleanly");
    }

    #[test]
    fn test_bpe_hotword_encoder_and_zipformer70k_tokens() {
        let sample_tokens = "<blk> 0\n<sos/eos> 1\n<unk> 2\n▁ĐẠI 10\n▁HỌC 11\n▁KIẾN 12\n▁TRÚC 13\n▁ĐÀ 14\n▁NẴNG 15\n▁CẮC 16\n▁CỚ 17\n";
        let enc = BpeHotwordEncoder::from_tokens_str(sample_tokens);
        assert_eq!(
            enc.encode_phrase("Đại học Kiến trúc Đà Nẵng").as_deref(),
            Some("▁ĐẠI ▁HỌC ▁KIẾN ▁TRÚC ▁ĐÀ ▁NẴNG")
        );
        assert_eq!(enc.encode_phrase("cắc cớ").as_deref(), Some("▁CẮC ▁CỚ"));
        // Phrase with characters not present in vocab returns None safely
        assert_eq!(enc.encode_phrase("XYZ123"), None);

        // If real local Zipformer-70k model exists on disk, verify live hotword loading & decoding!
        let models = DiscoveredModels::discover();
        if let Some(dir_70k) = models.zipformer_vi_70k.as_ref() {
            let real_enc = BpeHotwordEncoder::from_tokens_file(&dir_70k.join("tokens.txt"))
                .expect("read real tokens.txt");
            let defaults: Vec<String> = DEFAULT_VI_CONFERENCE_HOTWORDS
                .iter()
                .map(|s| s.to_string())
                .collect();
            let encoded = real_enc.encode_phrases(&defaults);
            assert!(
                encoded.lines().count() >= 15,
                "Expected >= 15 valid encoded Vietnamese conference hotwords, got {}",
                encoded.lines().count()
            );
            let wav = dir_70k.join("test_wavs").join("0.wav");
            if wav.is_file() {
                let mut eng = RustAsrEngine::load("zipformer-vi-70k", &models)
                    .expect("load zipformer-vi-70k with modified_beam_search + hotwords");
                let (_, decode_ms, rtf, transcript, _, _) =
                    decode_one_wav(&mut eng, "zipformer-vi-70k", &wav)
                        .expect("decode wav with hotwords");
                assert!(!transcript.trim().is_empty());
                assert!(rtf < 0.8, "Expected fast offline RTF < 0.8, got {rtf:.3} ({decode_ms:.1}ms)");
            }
        }

        // If BKAI-GipFormer 70M int8 is installed locally, verify native sherpa-onnx load + hotwords + 2-Pass priority!
        if let Some(dir_bkai) = models.bkai_gipformer_vi.as_ref() {
            let real_enc = BpeHotwordEncoder::from_tokens_file(&dir_bkai.join("tokens.txt"))
                .expect("read bkai tokens.txt");
            let defaults: Vec<String> = DEFAULT_VI_CONFERENCE_HOTWORDS
                .iter()
                .map(|s| s.to_string())
                .collect();
            let encoded = real_enc.encode_phrases(&defaults);
            assert!(
                encoded.lines().count() >= 15,
                "Expected >= 15 valid BKAI BPE hotwords, got {}",
                encoded.lines().count()
            );
            if let Some(dir_70k) = models.zipformer_vi_70k.as_ref() {
                let wav = dir_70k.join("test_wavs").join("0.wav");
                if wav.is_file() {
                    let mut eng = RustAsrEngine::load("bkai-gipformer-vi", &models)
                        .expect("load bkai-gipformer-vi with modified_beam_search + hotwords");
                    let (_, decode_ms, rtf, transcript, _, _) =
                        decode_one_wav(&mut eng, "bkai-gipformer-vi", &wav)
                            .expect("decode wav with BKAI GipFormer");
                    assert!(!transcript.trim().is_empty());
                    assert!(rtf < 0.8, "Expected fast BKAI offline RTF < 0.8, got {rtf:.3} ({decode_ms:.1}ms)");
                }
            }
            if models.zipformer_vi.is_some() {
                let hybrid = RustAsrEngine::load("zipformer-vi", &models)
                    .expect("load 2-Pass zipformer-vi preferring BKAI GipFormer");
                match hybrid {
                    RustAsrEngine::HybridViTwoPass { name, .. } => {
                        assert!(name.contains("BKAI GipFormer"), "Expected BKAI Pass-2 active, got {name}");
                    }
                    _ => panic!("Expected HybridViTwoPass"),
                }
            }
        }
    }

    #[test]
    fn test_collapse_cjk_interchar_spaces() {
        assert_eq!(
            collapse_cjk_interchar_spaces("仕 上 げ を し て そ れ で あ あ い う 石", "jpn_Jpan"),
            "仕上げをしてそれでああいう石"
        );
        assert_eq!(
            collapse_cjk_interchar_spaces("DAU AI 建 築 会 議", "jpn_Jpan"),
            "DAU AI 建築会議"
        );
        // Korean Hangul preserves natural word spacing
        assert_eq!(
            collapse_cjk_interchar_spaces("다낭 건축대학교 국제 학술 회의", "kor_Hang"),
            "다낭 건축대학교 국제 학술 회의"
        );
    }
}
