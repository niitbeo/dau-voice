use crate::config::find_lang;
use anyhow::{anyhow, Result};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

const SONIOX_WS_URL: &str = "wss://stt-rt.soniox.com/transcribe-websocket";
const SONIOX_MODEL: &str = "stt-rt-v6";

#[derive(Debug, Clone, Serialize)]
pub enum SonioxEvent {
    Partial {
        orig: String,
        trans: String,
        detected_lang: String,
        latency_ms: f64,
    },
    Final {
        orig: String,
        trans: String,
        detected_lang: String,
        latency_ms: f64,
    },
    Error(String),
}

pub struct SonioxHandle {
    stop_flag: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<()>,
}

impl SonioxHandle {
    pub async fn stop(self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.task.abort();
        let _ = self.task.await;
    }
}

pub fn nllb_to_soniox_iso(code: &str) -> Option<&'static str> {
    if code.is_empty() || code == "auto" {
        return None;
    }
    let short = find_lang(code).short;
    match short {
        "zh-CN" | "zh-TW" => Some("zh"),
        "vi" => Some("vi"),
        "en" => Some("en"),
        "ko" => Some("ko"),
        "ja" => Some("ja"),
        "th" => Some("th"),
        "fr" => Some("fr"),
        "de" => Some("de"),
        "es" => Some("es"),
        "ru" => Some("ru"),
        "id" => Some("id"),
        "it" => Some("it"),
        "pt" => Some("pt"),
        "ar" => Some("ar"),
        "hi" => Some("hi"),
        _ => None,
    }
}

pub fn soniox_iso_to_nllb(iso: &str, fallback: &str) -> String {
    match iso.trim().to_lowercase().as_str() {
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
        "id" => "ind_Latn",
        "it" => "ita_Latn",
        "pt" => "por_Latn",
        "ar" => "arb_Arab",
        "hi" => "hin_Deva",
        _ => fallback,
    }
    .to_string()
}

pub fn build_start_config(
    api_key: &str,
    source_lang: &str,
    target_lang: &str,
) -> serde_json::Value {
    let src_iso = nllb_to_soniox_iso(source_lang);
    let tgt_iso = nllb_to_soniox_iso(target_lang);

    let mut cfg = serde_json::json!({
        "api_key": api_key,
        "model": SONIOX_MODEL,
        "audio_format": "pcm_s16le",
        "sample_rate": 16000,
        "num_channels": 1,
        "enable_language_identification": true,
        "enable_endpoint_detection": true,
        "max_endpoint_delay_ms": 1600,
    });

    if let Some(s) = src_iso {
        cfg["language_hints"] = serde_json::json!([s]);
        if source_lang != "auto" {
            cfg["language_hints_strict"] = serde_json::json!(true);
        }
    } else {
        // 60-language Auto-LID with balanced conference hints (non-strict)
        let mut hints: Vec<&str> = Vec::new();
        if let Some(t) = tgt_iso {
            hints.push(t);
        }
        for h in ["vi", "en", "ko", "ja", "zh", "th", "fr", "de"] {
            if !hints.contains(&h) && hints.len() < 8 {
                hints.push(h);
            }
        }
        cfg["language_hints"] = serde_json::json!(hints);
    }

    if let Some(t) = tgt_iso {
        if source_lang == "auto" || src_iso != Some(t) {
            cfg["translation"] = serde_json::json!({
                "type": "one_way",
                "target_language": t,
            });
        }
    }
    cfg
}

fn f32_to_pcm16le(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let clamped = (s * 32767.0).clamp(-32768.0, 32767.0) as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    out
}

fn join_clean(parts: &[String]) -> String {
    let raw: String = parts.iter().map(|s| s.as_str()).collect();
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Connects to Soniox Real-Time Pro WebSocket (`stt-rt-v6`, 60 languages) in Pure Rust,
/// verifies immediate auth/balance handshake, and streams 16 kHz PCM audio chunks while
/// emitting live `Partial` and `Final` events (with inline Pass-1 translation!).
pub async fn start_soniox_stream(
    api_key: String,
    source_lang: String,
    target_lang: String,
    mut audio_rx: mpsc::Receiver<Vec<f32>>,
    event_tx: mpsc::UnboundedSender<SonioxEvent>,
) -> Result<SonioxHandle> {
    let key = api_key.trim().to_string();
    if key.is_empty() {
        return Err(anyhow!("Chưa có API Key Soniox trong ~/.cache/voicerecore/cloud_config.json"));
    }

    let mut req = SONIOX_WS_URL.into_client_request()?;
    req.headers_mut().insert(
        "Authorization",
        HeaderValue::from_str(&format!("Bearer {key}"))?,
    );

    let (mut ws_stream, _) = tokio::time::timeout(Duration::from_secs(10), connect_async(req))
        .await
        .map_err(|_| anyhow!("Kết nối máy chủ Soniox quá thời gian chờ (10s)"))??;

    let start_cfg = build_start_config(&key, &source_lang, &target_lang);
    ws_stream
        .send(Message::Text(start_cfg.to_string().into()))
        .await?;

    // Quick 300ms handshake probe to catch immediate 401/402 balance errors upfront
    if let Ok(Some(Ok(Message::Text(txt)))) =
        tokio::time::timeout(Duration::from_millis(300), ws_stream.next()).await
    {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
            if let Some(code) = v.get("error_code").and_then(|c| c.as_i64()) {
                if code == 402 {
                    return Err(anyhow!(
                        "Tài khoản Soniox đang có số dư $0 (HTTP 402). Hãy nạp thêm tại console.soniox.com hoặc chọn Model Nghe Offline (Zipformer / Moonshine / Whisper-Turbo)."
                    ));
                }
                let msg = v
                    .get("error_message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("Lỗi Soniox API");
                return Err(anyhow!("Soniox lỗi ({code}): {msg}"));
            }
        }
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();
    let fallback_src = if source_lang == "auto" {
        "vie_Latn".to_string()
    } else {
        source_lang.clone()
    };

    let task = tokio::spawn(async move {
        let silence_200ms = vec![0u8; 6400]; // 200ms @ 16kHz PCM16LE for WASAPI Loopback / ScreenCaptureKit idle flush
        let mut cur_ws = Some(ws_stream);
        let mut consecutive_errs = 0u32;

        loop {
            if stop_clone.load(Ordering::Relaxed) {
                break;
            }
            let ws_conn = match cur_ws.take() {
                Some(ws) => ws,
                None => {
                    consecutive_errs += 1;
                    if consecutive_errs > 5 {
                        let _ = event_tx.send(SonioxEvent::Error(
                            "Soniox mất kết nối sau 5 lần thử kết nối lại".to_string(),
                        ));
                        break;
                    }
                    let backoff_ms = (800u64 << (consecutive_errs - 1).min(4)).min(6000);
                    tracing::warn!("Soniox reconnecting (#{consecutive_errs}) in {backoff_ms}ms...");
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    if stop_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(mut req) = SONIOX_WS_URL.into_client_request() else {
                        break;
                    };
                    if let Ok(hv) = HeaderValue::from_str(&format!("Bearer {key}")) {
                        req.headers_mut().insert("Authorization", hv);
                    }
                    match tokio::time::timeout(Duration::from_secs(10), connect_async(req)).await {
                        Ok(Ok((mut ws, _))) => {
                            let cfg = build_start_config(&key, &source_lang, &target_lang);
                            if ws.send(Message::Text(cfg.to_string().into())).await.is_err() {
                                continue;
                            }
                            ws
                        }
                        _ => continue,
                    }
                }
            };

            let (mut ws_tx, mut ws_rx) = ws_conn.split();
            let mut final_orig: Vec<String> = Vec::new();
            let mut final_trans: Vec<String> = Vec::new();
            let mut last_src_iso = String::new();
            let mut last_send = Instant::now();
            let mut keepalive_tick = tokio::time::interval(Duration::from_secs(10));
            keepalive_tick.tick().await;
            let mut active_speech = false;
            let mut idle_silence_sent = 0u32;
            let mut channel_closed = false;
            let mut fatal_auth_error = false;
            let session_start = Instant::now();

            loop {
                if stop_clone.load(Ordering::Relaxed) {
                    let _ = ws_tx.send(Message::Text("".into())).await;
                    break;
                }
                tokio::select! {
                    maybe_pcm = tokio::time::timeout(Duration::from_millis(200), audio_rx.recv()) => {
                        match maybe_pcm {
                            Ok(Some(samples)) => {
                                let rms = (samples.iter().map(|s| s * s).sum::<f32>()
                                    / samples.len().max(1) as f32)
                                    .sqrt();
                                if rms > 0.008 {
                                    active_speech = true;
                                    idle_silence_sent = 0;
                                }
                                let bytes = f32_to_pcm16le(&samples);
                                if ws_tx.send(Message::Binary(bytes.into())).await.is_err() {
                                    tracing::warn!("Soniox WebSocket send failed — will reconnect");
                                    break;
                                }
                                last_send = Instant::now();
                            }
                            Ok(None) => {
                                let _ = ws_tx.send(Message::Text("".into())).await;
                                channel_closed = true;
                                break;
                            }
                            Err(_) => {
                                // Windows WASAPI Loopback / macOS ScreenCaptureKit emit nothing on silence:
                                // send 200ms zero PCM up to 2.0s so Soniox endpointing flushes the final utterance!
                                if active_speech && idle_silence_sent < 10 {
                                    idle_silence_sent += 1;
                                    if ws_tx.send(Message::Binary(silence_200ms.clone().into())).await.is_err() {
                                        break;
                                    }
                                    last_send = Instant::now();
                                }
                            }
                        }
                    }
                    _ = keepalive_tick.tick() => {
                        if last_send.elapsed() >= Duration::from_secs(9) {
                            let _ = ws_tx.send(Message::Text(r#"{"type":"keepalive"}"#.into())).await;
                            last_send = Instant::now();
                        }
                    }
                    maybe_msg = ws_rx.next() => {
                        match maybe_msg {
                            Some(Ok(Message::Text(txt))) => {
                                let Ok(data) = serde_json::from_str::<serde_json::Value>(&txt) else {
                                    continue;
                                };
                                if let Some(code) = data.get("error_code").and_then(|c| c.as_i64()) {
                                    let msg = data
                                        .get("error_message")
                                        .and_then(|m| m.as_str())
                                        .unwrap_or("Lỗi Soniox");
                                    let _ = event_tx.send(SonioxEvent::Error(format!("Soniox ({code}): {msg}")));
                                    if matches!(code, 401 | 402 | 403) {
                                        fatal_auth_error = true;
                                    }
                                    break;
                                }
                                if session_start.elapsed() >= Duration::from_secs(5) {
                                    consecutive_errs = 0;
                                }

                                let lat_ms = (last_send.elapsed().as_secs_f64() * 1000.0).clamp(25.0, 2500.0);
                                let mut nonfinal_orig: Vec<String> = Vec::new();
                                let mut nonfinal_trans: Vec<String> = Vec::new();
                                let mut saw_endpoint = false;

                                if let Some(tokens) = data.get("tokens").and_then(|t| t.as_array()) {
                                    for tok in tokens {
                                        let text = tok.get("text").and_then(|x| x.as_str()).unwrap_or("");
                                        if text.is_empty() {
                                            continue;
                                        }
                                        if text == "<end>" {
                                            saw_endpoint = true;
                                            continue;
                                        }
                                        if text == "<fin>" {
                                            continue;
                                        }
                                        let is_final = tok.get("is_final").and_then(|b| b.as_bool()).unwrap_or(false);
                                        let t_status = tok
                                            .get("translation_status")
                                            .and_then(|s| s.as_str())
                                            .unwrap_or("none")
                                            .to_lowercase();

                                        if t_status == "translation" {
                                            if let Some(sl) = tok.get("source_language").and_then(|s| s.as_str()) {
                                                if !sl.trim().is_empty() {
                                                    last_src_iso = sl.trim().to_lowercase();
                                                }
                                            }
                                            if is_final {
                                                final_trans.push(text.to_string());
                                            } else {
                                                nonfinal_trans.push(text.to_string());
                                            }
                                        } else {
                                            if let Some(lang) = tok.get("language").and_then(|s| s.as_str()) {
                                                if !lang.trim().is_empty() {
                                                    last_src_iso = lang.trim().to_lowercase();
                                                }
                                            }
                                            if is_final {
                                                final_orig.push(text.to_string());
                                            } else {
                                                nonfinal_orig.push(text.to_string());
                                            }
                                        }
                                    }
                                }

                                let detected = if source_lang != "auto" {
                                    source_lang.clone()
                                } else if !last_src_iso.is_empty() {
                                    soniox_iso_to_nllb(&last_src_iso, &fallback_src)
                                } else {
                                    fallback_src.clone()
                                };

                                if saw_endpoint || data.get("finished").and_then(|b| b.as_bool()).unwrap_or(false) {
                                    let orig = join_clean(&final_orig);
                                    let trans = join_clean(&final_trans);
                                    final_orig.clear();
                                    final_trans.clear();
                                    active_speech = false;
                                    idle_silence_sent = 0;
                                    if !orig.is_empty() || !trans.is_empty() {
                                        let _ = event_tx.send(SonioxEvent::Final {
                                            orig: if orig.is_empty() { trans.clone() } else { orig },
                                            trans,
                                            detected_lang: detected,
                                            latency_ms: (lat_ms * 10.0).round() / 10.0,
                                        });
                                    }
                                    if data.get("finished").and_then(|b| b.as_bool()).unwrap_or(false) {
                                        break;
                                    }
                                } else {
                                    let mut all_o = final_orig.clone();
                                    all_o.extend(nonfinal_orig);
                                    let mut all_t = final_trans.clone();
                                    all_t.extend(nonfinal_trans);
                                    let orig = join_clean(&all_o);
                                    let trans = join_clean(&all_t);
                                    if !orig.is_empty() || !trans.is_empty() {
                                        let _ = event_tx.send(SonioxEvent::Partial {
                                            orig,
                                            trans,
                                            detected_lang: detected,
                                            latency_ms: (lat_ms * 10.0).round() / 10.0,
                                        });
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                tracing::warn!("Soniox WebSocket closed — will reconnect if active");
                                break;
                            }
                            Some(Err(e)) => {
                                tracing::warn!("Soniox WS error (reconnecting): {e}");
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }

            if channel_closed || fatal_auth_error || stop_clone.load(Ordering::Relaxed) {
                break;
            }
        }
    });

    Ok(SonioxHandle { stop_flag, task })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soniox_config_auto_and_fixed() {
        let auto_cfg = build_start_config("test-key", "auto", "eng_Latn");
        assert_eq!(auto_cfg["model"], "stt-rt-v6");
        assert!(auto_cfg.get("language_hints_strict").is_none());
        let hints = auto_cfg["language_hints"].as_array().unwrap();
        assert!(hints.iter().any(|v| v == "en"));
        assert!(hints.iter().any(|v| v == "vi"));
        assert_eq!(auto_cfg["translation"]["target_language"], "en");

        let fixed_cfg = build_start_config("test-key", "vie_Latn", "eng_Latn");
        assert_eq!(fixed_cfg["language_hints_strict"], true);
        assert_eq!(fixed_cfg["language_hints"][0], "vi");
    }
}
