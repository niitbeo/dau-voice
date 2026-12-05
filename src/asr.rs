use crate::config::DiscoveredModels;
use anyhow::{anyhow, Result};
use serde::Serialize;
use sherpa_onnx::{
    OfflineRecognizer, OfflineRecognizerConfig, OnlineRecognizer, OnlineRecognizerConfig,
    VoiceActivityDetector, VadModelConfig, Wave,
};
use std::path::{Path, PathBuf};
use std::time::Instant;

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
        utterance_pcm: Vec<f32>,
        last_partial: String,
    },
    OfflineVad {
        name: String,
        lang: String,
        recognizer: OfflineRecognizer,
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
            "zipformer-vi" => {
                let dir_30m = models
                    .zipformer_vi
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model zipformer-30m-streaming-vi"))?;
                if let Some(dir_70k) = models.zipformer_vi_70k.as_ref() {
                    if let Ok(offline_70k) = Self::load_offline_transducer_recognizer(dir_70k, threads) {
                        if let Self::OnlineStreaming {
                            recognizer: online,
                            stream,
                            last_partial,
                            ..
                        } = Self::load_online_transducer(
                            "Zipformer-VI 2-Pass (30M Live + 68M 70,000h)",
                            "vie_Latn",
                            dir_30m,
                            threads,
                        )? {
                            return Ok(Self::HybridViTwoPass {
                                name: "Zipformer-VI 2-Pass (30M Live + 68M 70,000h)".to_string(),
                                lang: "vie_Latn".to_string(),
                                online,
                                stream,
                                offline_70k,
                                utterance_pcm: Vec::with_capacity(64_000),
                                last_partial,
                            });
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
            "zipformer-vi-70k" => {
                let dir_70k = models
                    .zipformer_vi_70k
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy model sherpa-onnx-zipformer-vi-70k"))?;
                let vad_path = models
                    .silero_vad
                    .as_ref()
                    .ok_or_else(|| anyhow!("Không tìm thấy silero_vad_v5.onnx"))?;
                let recognizer = Self::load_offline_transducer_recognizer(dir_70k, threads)?;
                let vad = Self::load_silero_vad(vad_path)?;
                Ok(Self::OfflineVad {
                    name: "Zipformer-68M-VI 70,000h + Silero VAD (Rust)".to_string(),
                    lang: "vie_Latn".to_string(),
                    recognizer,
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
            "moonshine-en" | "moonshine-ja" | "moonshine-ko" => {
                let (dir_opt, label, lang) = match asr_choice {
                    "moonshine-en" => (&models.moonshine_en, "Moonshine-Base-EN (Rust)", "eng_Latn"),
                    "moonshine-ja" => (&models.moonshine_ja, "Moonshine-Base-JA (Rust)", "jpn_Jpan"),
                    _ => (&models.moonshine_ko, "Moonshine-Tiny-KO (Rust)", "kor_Hang"),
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
        cfg.rule1_min_trailing_silence = 1.3;
        cfg.rule2_min_trailing_silence = 0.65;
        cfg.rule3_min_utterance_length = 8.5;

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

    fn load_offline_transducer_recognizer(dir: &Path, threads: i32) -> Result<OfflineRecognizer> {
        let encoder = find_file_with_prefix(dir, "encoder", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "encoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer encoder*.onnx trong {}", dir.display()))?;
        let decoder = find_file_with_prefix(dir, "decoder", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "decoder", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer decoder*.onnx trong {}", dir.display()))?;
        let joiner = find_file_with_prefix(dir, "joiner", ".int8.onnx")
            .or_else(|| find_file_with_prefix(dir, "joiner", ".onnx"))
            .ok_or_else(|| anyhow!("Thiếu offline transducer joiner*.onnx trong {}", dir.display()))?;
        let tokens = dir.join("tokens.txt").to_string_lossy().to_string();

        let mut cfg = OfflineRecognizerConfig::default();
        cfg.model_config.transducer.encoder = Some(encoder);
        cfg.model_config.transducer.decoder = Some(decoder);
        cfg.model_config.transducer.joiner = Some(joiner);
        cfg.model_config.tokens = Some(tokens);
        cfg.model_config.num_threads = threads;
        cfg.model_config.provider = Some("cpu".to_string());
        cfg.decoding_method = Some("greedy_search".to_string());

        OfflineRecognizer::create(&cfg)
            .ok_or_else(|| anyhow!("Khởi tạo sherpa-onnx OfflineRecognizer transducer thất bại"))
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
                        let txt = res.text.trim().to_string();
                        if !txt.is_empty() {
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
                utterance_pcm,
                last_partial,
            } => {
                utterance_pcm.extend_from_slice(samples_16k);
                const MAX_UTT_SAMPLES: usize = 400_000; // 25s @ 16kHz
                if utterance_pcm.len() > MAX_UTT_SAMPLES {
                    let excess = utterance_pcm.len() - MAX_UTT_SAMPLES;
                    utterance_pcm.drain(..excess);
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

                    let rms = if !utterance_pcm.is_empty() {
                        (utterance_pcm.iter().map(|&x| x * x).sum::<f32>()
                            / utterance_pcm.len() as f32)
                            .sqrt()
                    } else {
                        0.0
                    };

                    if !online_txt.is_empty() && utterance_pcm.len() >= 3200 && rms >= 0.004 {
                        let t_off = Instant::now();
                        let off_stream = offline_70k.create_stream();
                        off_stream.accept_waveform(16000, utterance_pcm);
                        offline_70k.decode(&off_stream);
                        let off_ms = t_off.elapsed().as_secs_f64() * 1000.0;
                        if let Some(off_res) = off_stream.get_result() {
                            let off_txt = off_res.text.trim().to_string();
                            if !off_txt.is_empty() {
                                final_txt = off_txt;
                                final_ms = off_ms;
                            }
                        }
                    }

                    if !final_txt.is_empty() {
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
                }
            }
            Self::OfflineVad {
                name,
                lang,
                recognizer,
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
                        let stream = recognizer.create_stream();
                        stream.accept_waveform(16000, &seg_samples);
                        recognizer.decode(&stream);
                        let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
                        if let Some(res) = stream.get_result() {
                            let txt = res.text.trim().to_string();
                            if !txt.is_empty() {
                                let detected = if !res.lang.trim().is_empty() {
                                    map_whisper_lang(&res.lang)
                                } else {
                                    lang.clone()
                                };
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

fn map_whisper_lang(code: &str) -> String {
    match code.trim().to_lowercase().as_str() {
        "vi" => "vie_Latn",
        "en" => "eng_Latn",
        "ko" => "kor_Hang",
        "ja" => "jpn_Jpan",
        "zh" => "zho_Hans",
        "th" => "tha_Thai",
        "fr" => "fra_Latn",
        "de" => "deu_Latn",
        "es" => "spa_Latn",
        "ru" => "rus_Cyrl",
        _ => "eng_Latn",
    }
    .to_string()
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
                        map_whisper_lang(&raw)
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
}
