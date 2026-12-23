use anyhow::{anyhow, Context, Result};
use bytes::{BufMut, Bytes, BytesMut};
use futures_util::future::poll_fn;
use rustls::pki_types::ServerName;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_rustls::TlsConnector;

const GOOGLE_STT_REST_URL: &str = "https://speech.googleapis.com/v1/speech:recognize";
const GOOGLE_STT_HOST: &str = "speech.googleapis.com";
const GOOGLE_STT_GRPC_PATH: &str = "/google.cloud.speech.v1.Speech/StreamingRecognize";

pub fn nllb_to_google_locale(code: &str) -> &'static str {
    match code {
        "vie_Latn" => "vi-VN",
        "eng_Latn" => "en-US",
        "kor_Hang" => "ko-KR",
        "jpn_Jpan" => "ja-JP",
        "zho_Hans" => "cmn-Hans-CN",
        "zho_Hant" => "cmn-Hant-TW",
        "tha_Thai" => "th-TH",
        "fra_Latn" => "fr-FR",
        "deu_Latn" => "de-DE",
        "spa_Latn" => "es-ES",
        "rus_Cyrl" => "ru-RU",
        "ind_Latn" => "id-ID",
        "zsm_Latn" => "ms-MY",
        "lao_Laoo" => "lo-LA",
        "khm_Khmr" => "km-KH",
        "ita_Latn" => "it-IT",
        "por_Latn" => "pt-BR",
        "arb_Arab" => "ar-SA",
        _ => "vi-VN",
    }
}

pub fn google_locale_to_nllb(locale: &str, fallback: &str) -> String {
    let low = locale.trim().to_lowercase();
    if low == "zh-tw" || low == "zh-hk" || low == "cmn-hant-tw" {
        return "zho_Hant".to_string();
    }
    match low.split('-').next().unwrap_or("") {
        "vi" => "vie_Latn",
        "en" => "eng_Latn",
        "ko" => "kor_Hang",
        "ja" => "jpn_Jpan",
        "zh" | "cmn" => "zho_Hans",
        "th" => "tha_Thai",
        "fr" => "fra_Latn",
        "de" => "deu_Latn",
        "es" => "spa_Latn",
        "ru" => "rus_Cyrl",
        "id" => "ind_Latn",
        "ms" => "zsm_Latn",
        "lo" => "lao_Laoo",
        "km" => "khm_Khmr",
        "it" => "ita_Latn",
        "pt" => "por_Latn",
        "ar" => "arb_Arab",
        _ => fallback,
    }
    .to_string()
}

fn samples_to_pcm16_bytes(samples: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let v = (s * 32767.0).clamp(-32768.0, 32767.0) as i16;
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

// ============================================================================
// Zero-dependency Protobuf wire codec for Google Cloud Speech v1 gRPC Streaming
// ============================================================================

fn push_varint(buf: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            buf.push(b | 0x80);
        } else {
            buf.push(b);
            break;
        }
    }
}

fn push_field_varint(buf: &mut Vec<u8>, field: u32, val: u64) {
    push_varint(buf, ((field as u64) << 3) | 0);
    push_varint(buf, val);
}

fn push_field_bytes(buf: &mut Vec<u8>, field: u32, data: &[u8]) {
    push_varint(buf, ((field as u64) << 3) | 2);
    push_varint(buf, data.len() as u64);
    buf.extend_from_slice(data);
}

fn push_field_f32(buf: &mut Vec<u8>, field: u32, val: f32) {
    push_varint(buf, ((field as u64) << 3) | 5);
    buf.extend_from_slice(&val.to_le_bytes());
}

fn wrap_grpc_frame(msg: &[u8]) -> Bytes {
    let mut out = BytesMut::with_capacity(5 + msg.len());
    out.put_u8(0); // compression flag = 0 (identity)
    out.put_u32(msg.len() as u32);
    out.put_slice(msg);
    out.freeze()
}

pub fn encode_streaming_config_request(
    source_lang: &str,
    target_lang: &str,
    boost_phrases: &[String],
) -> Vec<u8> {
    let mut rec_cfg = Vec::with_capacity(256);
    push_field_varint(&mut rec_cfg, 1, 1); // encoding = LINEAR16 (1)
    push_field_varint(&mut rec_cfg, 2, 16000); // sample_rate_hertz = 16000

    if source_lang == "auto" {
        let primary = if target_lang == "vie_Latn" {
            "en-US"
        } else {
            "vi-VN"
        };
        push_field_bytes(&mut rec_cfg, 3, primary.as_bytes());
        let mut alt_count = 0;
        for loc in ["vi-VN", "en-US", "ko-KR", "ja-JP"] {
            if loc != primary && alt_count < 3 {
                push_field_bytes(&mut rec_cfg, 18, loc.as_bytes());
                alt_count += 1;
            }
        }
    } else {
        let loc = nllb_to_google_locale(source_lang);
        push_field_bytes(&mut rec_cfg, 3, loc.as_bytes());
    }

    // Gentle phrase boosting ONLY when user added custom terms or domain is firmly locked
    if !boost_phrases.is_empty() {
        let mut sc = Vec::with_capacity(256);
        for p in boost_phrases.iter().take(25) {
            let clean = p.trim();
            if !clean.is_empty() {
                push_field_bytes(&mut sc, 1, clean.as_bytes());
            }
        }
        push_field_f32(&mut sc, 4, 5.0); // gentle boost=5.0 prevents hallucinations
        push_field_bytes(&mut rec_cfg, 6, &sc);
    }

    push_field_varint(&mut rec_cfg, 11, 1); // enable_automatic_punctuation = true

    let mut stream_cfg = Vec::with_capacity(rec_cfg.len() + 16);
    push_field_bytes(&mut stream_cfg, 1, &rec_cfg); // config
    push_field_varint(&mut stream_cfg, 3, 1); // interim_results = true

    let mut req = Vec::with_capacity(stream_cfg.len() + 8);
    push_field_bytes(&mut req, 1, &stream_cfg); // StreamingRecognizeRequest.streaming_config
    req
}

pub fn encode_audio_chunk_request(pcm16_bytes: &[u8]) -> Vec<u8> {
    let mut req = Vec::with_capacity(pcm16_bytes.len() + 10);
    push_field_bytes(&mut req, 2, pcm16_bytes); // StreamingRecognizeRequest.audio_content
    req
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() {
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Some(val);
        }
        shift += 7;
        if shift >= 64 {
            return None;
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedStreamResult {
    pub transcript: String,
    pub is_final: bool,
    pub stability: f32,
    pub language_code: String,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedStreamResponse {
    pub error_code: i32,
    pub error_message: String,
    pub results: Vec<ParsedStreamResult>,
}

pub fn decode_streaming_response(buf: &[u8]) -> ParsedStreamResponse {
    let mut out = ParsedStreamResponse::default();
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some(tag) = read_varint(buf, &mut pos) else {
            break;
        };
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        match wire {
            0 => {
                let _ = read_varint(buf, &mut pos);
            }
            1 => {
                if pos + 8 > buf.len() {
                    break;
                }
                pos += 8;
            }
            2 => {
                let Some(len) = read_varint(buf, &mut pos) else {
                    break;
                };
                let len = len as usize;
                if pos + len > buf.len() {
                    break;
                }
                let slice = &buf[pos..pos + len];
                pos += len;
                if field == 1 {
                    decode_rpc_status(slice, &mut out.error_code, &mut out.error_message);
                } else if field == 2 {
                    if let Some(res) = decode_streaming_result(slice) {
                        out.results.push(res);
                    }
                }
            }
            5 => {
                if pos + 4 > buf.len() {
                    break;
                }
                pos += 4;
            }
            _ => break,
        }
    }
    out
}

fn decode_rpc_status(buf: &[u8], code: &mut i32, msg: &mut String) {
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some(tag) = read_varint(buf, &mut pos) else {
            break;
        };
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        match wire {
            0 => {
                if let Some(v) = read_varint(buf, &mut pos) {
                    if field == 1 {
                        *code = v as i32;
                    }
                }
            }
            2 => {
                let Some(len) = read_varint(buf, &mut pos) else {
                    break;
                };
                let len = len as usize;
                if pos + len > buf.len() {
                    break;
                }
                if field == 2 {
                    *msg = String::from_utf8_lossy(&buf[pos..pos + len]).to_string();
                }
                pos += len;
            }
            1 => pos = (pos + 8).min(buf.len()),
            5 => pos = (pos + 4).min(buf.len()),
            _ => break,
        }
    }
}

fn decode_streaming_result(buf: &[u8]) -> Option<ParsedStreamResult> {
    let mut transcript = String::new();
    let mut is_final = false;
    let mut stability = 0.0f32;
    let mut language_code = String::new();
    let mut pos = 0usize;

    while pos < buf.len() {
        let Some(tag) = read_varint(buf, &mut pos) else {
            break;
        };
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        match wire {
            0 => {
                if let Some(v) = read_varint(buf, &mut pos) {
                    if field == 2 {
                        is_final = v != 0;
                    }
                }
            }
            2 => {
                let Some(len) = read_varint(buf, &mut pos) else {
                    break;
                };
                let len = len as usize;
                if pos + len > buf.len() {
                    break;
                }
                let slice = &buf[pos..pos + len];
                pos += len;
                if field == 1 && transcript.is_empty() {
                    transcript = decode_alternative_transcript(slice);
                } else if field == 6 && language_code.is_empty() {
                    language_code = String::from_utf8_lossy(slice).to_string();
                }
            }
            5 => {
                if pos + 4 > buf.len() {
                    break;
                }
                if field == 3 {
                    let b: [u8; 4] = buf[pos..pos + 4].try_into().ok()?;
                    stability = f32::from_le_bytes(b);
                }
                pos += 4;
            }
            1 => pos = (pos + 8).min(buf.len()),
            _ => break,
        }
    }
    if transcript.trim().is_empty() {
        return None;
    }
    Some(ParsedStreamResult {
        transcript,
        is_final,
        stability,
        language_code,
    })
}

fn decode_alternative_transcript(buf: &[u8]) -> String {
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some(tag) = read_varint(buf, &mut pos) else {
            break;
        };
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        match wire {
            2 => {
                let Some(len) = read_varint(buf, &mut pos) else {
                    break;
                };
                let len = len as usize;
                if pos + len > buf.len() {
                    break;
                }
                if field == 1 {
                    return String::from_utf8_lossy(&buf[pos..pos + len]).to_string();
                }
                pos += len;
            }
            0 => {
                let _ = read_varint(buf, &mut pos);
            }
            1 => pos = (pos + 8).min(buf.len()),
            5 => pos = (pos + 4).min(buf.len()),
            _ => break,
        }
    }
    String::new()
}

// ============================================================================
// High-Level Bi-Directional Google Cloud STT gRPC Streaming Client
// ============================================================================

#[derive(Debug, Clone)]
pub enum GoogleStreamEvent {
    Partial {
        confirmed: String,
        tentative: String,
        full: String,
        detected_lang: String,
        latency_ms: f64,
    },
    Final {
        text: String,
        detected_lang: String,
        latency_ms: f64,
    },
    Error(String),
}

pub struct GoogleGrpcHandle {
    stop_flag: Arc<AtomicBool>,
    task: JoinHandle<()>,
}

impl GoogleGrpcHandle {
    pub async fn stop(self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.task.abort();
        let _ = self.task.await;
    }
}

pub async fn probe_google_stt_key(api_key: &str) -> Result<()> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err(anyhow!(
            "Chưa có Google Cloud API Key trong ~/.cache/voicerecore/cloud_config.json"
        ));
    }
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let silence = vec![0.0f32; 3200];
    let body = serde_json::json!({
        "config": {
            "encoding": "LINEAR16",
            "sampleRateHertz": 16000,
            "languageCode": "vi-VN",
            "enableAutomaticPunctuation": true
        },
        "audio": { "content": b64_encode(&samples_to_pcm16_bytes(&silence)) }
    });
    let resp = http
        .post(GOOGLE_STT_REST_URL)
        .header("x-goog-api-key", key)
        .json(&body)
        .send()
        .await
        .context("Không kết nối được Google Cloud Speech-to-Text API")?;

    if resp.status().is_success() {
        Ok(())
    } else {
        let status = resp.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(anyhow!(
                "Google Key chưa bật quyền Cloud Speech-to-Text API (HTTP {status}). Hãy bật 'Cloud Speech-to-Text API' trong Google Cloud Console hoặc chọn Model Nghe Offline (Zipformer-30M-VI)."
            ));
        }
        let msg = resp.text().await.unwrap_or_default();
        let preview: String = msg.chars().take(200).collect();
        Err(anyhow!("Google Cloud STT HTTP {status}: {preview}"))
    }
}

async fn send_h2_frame(send_stream: &mut h2::SendStream<Bytes>, mut data: Bytes) -> Result<()> {
    while !data.is_empty() {
        send_stream.reserve_capacity(data.len());
        let cap = poll_fn(|cx| send_stream.poll_capacity(cx))
            .await
            .ok_or_else(|| anyhow!("gRPC send stream closed"))??;
        let to_send = data.split_to(cap.min(data.len()));
        send_stream.send_data(to_send, false)?;
    }
    Ok(())
}

fn build_tls_connector() -> Result<TlsConnector> {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| anyhow!("TLS protocol config error: {e}"))?
    .with_root_certificates(root_store)
    .with_no_client_auth();
    cfg.alpn_protocols = vec![b"h2".to_vec()];
    Ok(TlsConnector::from(Arc::new(cfg)))
}

async fn open_grpc_stream(
    api_key: &str,
    source_lang: &str,
    target_lang: &str,
    boost_phrases: &[String],
) -> Result<(
    h2::SendStream<Bytes>,
    h2::client::ResponseFuture,
    JoinHandle<()>,
)> {
    let tcp = TcpStream::connect((GOOGLE_STT_HOST, 443))
        .await
        .context("TCP connect speech.googleapis.com:443 failed")?;
    let _ = tcp.set_nodelay(true);
    let connector = build_tls_connector()?;
    let server_name = ServerName::try_from(GOOGLE_STT_HOST.to_string())
        .map_err(|_| anyhow!("Invalid TLS server name"))?;
    let tls = connector
        .connect(server_name, tcp)
        .await
        .context("TLS handshake speech.googleapis.com failed")?;

    let (h2_client, h2_conn) = h2::client::handshake(tls)
        .await
        .context("HTTP/2 handshake speech.googleapis.com failed")?;

    let conn_task = tokio::spawn(async move {
        if let Err(e) = h2_conn.await {
            tracing::debug!("Google STT HTTP/2 connection ended: {e}");
        }
    });

    let mut ready_client = h2_client
        .ready()
        .await
        .context("HTTP/2 client ready failed")?;

    let req = http::Request::builder()
        .method(http::Method::POST)
        .uri(format!("https://{GOOGLE_STT_HOST}{GOOGLE_STT_GRPC_PATH}"))
        .header("content-type", "application/grpc")
        .header("te", "trailers")
        .header("x-goog-api-key", api_key.trim())
        .body(())
        .context("Build gRPC HTTP/2 request failed")?;

    let (resp_fut, mut send_stream) = ready_client
        .send_request(req, false)
        .context("Send gRPC StreamingRecognize request failed")?;

    let cfg_req = encode_streaming_config_request(source_lang, target_lang, boost_phrases);
    send_h2_frame(&mut send_stream, wrap_grpc_frame(&cfg_req)).await?;

    Ok((send_stream, resp_fut, conn_task))
}

/// Starts a true full-duplex HTTP/2 gRPC `StreamingRecognize` session with Google Cloud STT v1.
/// Streams 100ms PCM frames continuously, receives sub-300ms interim updates with native
/// Google stability scores, and automatically rolls over before Google's 305s limit.
pub async fn start_google_grpc_stream(
    api_key: String,
    source_lang: String,
    target_lang: String,
    boost_phrases: Vec<String>,
    mut audio_rx: mpsc::Receiver<Vec<f32>>,
    ev_tx: mpsc::UnboundedSender<GoogleStreamEvent>,
) -> Result<GoogleGrpcHandle> {
    probe_google_stt_key(&api_key).await?;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_bg = stop_flag.clone();

    let task = tokio::spawn(async move {
        // Match real-time wall-clock duration of the 200ms idle timeout (200ms @ 16kHz * 2B = 6400 bytes)
        // so Google's server-side endpointing fires `is_final` naturally after ~1.2-1.6s silence!
        let silence_200ms = vec![0u8; 6400];
        let mut consecutive_errs = 0u32;

        while !stop_bg.load(Ordering::Relaxed) {
            let session_start = Instant::now();
            let opened = open_grpc_stream(&api_key, &source_lang, &target_lang, &boost_phrases).await;
            let (mut send_stream, resp_fut, conn_task) = match opened {
                Ok(v) => v,
                Err(e) => {
                    consecutive_errs += 1;
                    tracing::warn!("Google gRPC connect failed (#{consecutive_errs}): {e}");
                    if consecutive_errs >= 5 {
                        let _ = ev_tx.send(GoogleStreamEvent::Error(format!(
                            "Mất kết nối Google STT Streaming sau 5 lần thử: {e}"
                        )));
                        break;
                    }
                    let backoff_ms = (600u64 << (consecutive_errs - 1).min(4)).min(5000);
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    continue;
                }
            };

            let ev_rx_tx = ev_tx.clone();
            let sl_rx = source_lang.clone();
            let stop_rx = stop_bg.clone();
            let recv_healthy = Arc::new(AtomicBool::new(false));
            let recv_healthy_rx = recv_healthy.clone();
            let recv_errored = Arc::new(AtomicBool::new(false));
            let recv_errored_rx = recv_errored.clone();
            // Track actual last-audio-packet-sent timestamp so `asr_ms` reports true gRPC roundtrip
            // latency (~120–350ms) instead of total utterance age (which previously clamped at 9999ms!)
            let last_audio_sent = Arc::new(std::sync::Mutex::new(Instant::now()));
            let last_audio_sent_rx = last_audio_sent.clone();
            let active_speech_rx = Arc::new(AtomicBool::new(false));
            let active_speech_tx = active_speech_rx.clone();

            // Receiver task: reads streaming gRPC frames continuously
            let recv_task = tokio::spawn(async move {
                let resp = match resp_fut.await {
                    Ok(r) => r,
                    Err(e) => {
                        tracing::debug!("Google gRPC response future ended: {e}");
                        recv_errored_rx.store(true, Ordering::Relaxed);
                        return;
                    }
                };
                if resp.status() != http::StatusCode::OK {
                    recv_errored_rx.store(true, Ordering::Relaxed);
                    let _ = ev_rx_tx.send(GoogleStreamEvent::Error(format!(
                        "Google STT gRPC HTTP {}",
                        resp.status()
                    )));
                    return;
                }
                let mut body = resp.into_body();
                let mut buf: Vec<u8> = Vec::with_capacity(8192);
                let mut last_partial_key = String::new();

                while let Some(chunk_res) = body.data().await {
                    if stop_rx.load(Ordering::Relaxed) {
                        break;
                    }
                    let chunk = match chunk_res {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::debug!("Google gRPC body chunk err: {e}");
                            recv_errored_rx.store(true, Ordering::Relaxed);
                            break;
                        }
                    };
                    let _ = body.flow_control().release_capacity(chunk.len());
                    buf.extend_from_slice(&chunk);

                    while buf.len() >= 5 {
                        let msg_len =
                            u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]) as usize;
                        if buf.len() < 5 + msg_len {
                            break;
                        }
                        let msg_bytes = buf[5..5 + msg_len].to_vec();
                        buf.drain(..5 + msg_len);

                        let parsed = decode_streaming_response(&msg_bytes);
                        if parsed.error_code != 0 {
                            // Code 11 = OutOfRange (305s stream limit) -> normal reconnect!
                            if parsed.error_code != 11 {
                                recv_errored_rx.store(true, Ordering::Relaxed);
                                tracing::warn!(
                                    "Google gRPC status {}: {}",
                                    parsed.error_code,
                                    parsed.error_message
                                );
                            }
                            return;
                        }
                        recv_healthy_rx.store(true, Ordering::Relaxed);
                        if parsed.results.is_empty() {
                            continue;
                        }

                        let fallback = if sl_rx == "auto" {
                            "vie_Latn"
                        } else {
                            sl_rx.as_str()
                        };
                        let latency_ms = last_audio_sent_rx
                            .lock()
                            .map(|t| (t.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0)
                            .unwrap_or(150.0)
                            .clamp(40.0, 2500.0);

                        // 1. Emit any final results immediately
                        let mut any_final = false;
                        for r in &parsed.results {
                            if r.is_final {
                                any_final = true;
                                let txt = r.transcript.trim().to_string();
                                if !txt.is_empty() {
                                    let det = if sl_rx != "auto" {
                                        sl_rx.clone()
                                    } else if !r.language_code.is_empty() {
                                        google_locale_to_nllb(&r.language_code, fallback)
                                    } else {
                                        fallback.to_string()
                                    };
                                    last_partial_key.clear();
                                    active_speech_rx.store(false, Ordering::Relaxed);
                                    let _ = ev_rx_tx.send(GoogleStreamEvent::Final {
                                        text: txt,
                                        detected_lang: det,
                                        latency_ms,
                                    });
                                }
                            }
                        }
                        if any_final {
                            continue;
                        }

                        // 2. Interim results: Google splits high-stability (>=0.80) confirmed prefix
                        //    and low-stability (<0.80) tentative tail!
                        let mut conf_parts: Vec<&str> = Vec::new();
                        let mut tent_parts: Vec<&str> = Vec::new();
                        let mut det_locale = "";
                        for r in &parsed.results {
                            if det_locale.is_empty() && !r.language_code.is_empty() {
                                det_locale = r.language_code.as_str();
                            }
                            let t = r.transcript.trim();
                            if t.is_empty() {
                                continue;
                            }
                            if r.stability >= 0.78 && tent_parts.is_empty() {
                                conf_parts.push(t);
                            } else {
                                tent_parts.push(t);
                            }
                        }
                        let confirmed = conf_parts.join(" ");
                        let tentative = tent_parts.join(" ");
                        let full = if confirmed.is_empty() {
                            tentative.clone()
                        } else if tentative.is_empty() {
                            confirmed.clone()
                        } else {
                            format!("{confirmed} {tentative}")
                        };
                        if full.is_empty() {
                            continue;
                        }
                        let key = format!("{confirmed}|{tentative}");
                        if key == last_partial_key {
                            continue;
                        }
                        last_partial_key = key;

                        let det = if sl_rx != "auto" {
                            sl_rx.clone()
                        } else if !det_locale.is_empty() {
                            google_locale_to_nllb(det_locale, fallback)
                        } else {
                            fallback.to_string()
                        };
                        let _ = ev_rx_tx.send(GoogleStreamEvent::Partial {
                            confirmed,
                            tentative,
                            full,
                            detected_lang: det,
                            latency_ms,
                        });
                    }
                }
            });

            // Audio sender loop: streams 100ms PCM frames + ScreenCaptureKit idle silence heartbeat
            let mut idle_silence_sent = 0u32;
            let mut channel_closed = false;

            loop {
                if stop_bg.load(Ordering::Relaxed) || recv_task.is_finished() {
                    break;
                }
                // Rollover cleanly before Google's 305-second streaming limit
                if session_start.elapsed() >= Duration::from_secs(255) {
                    tracing::info!("Google STT gRPC seamless stream rollover (255s)");
                    break;
                }

                match tokio::time::timeout(Duration::from_millis(200), audio_rx.recv()).await {
                    Ok(Some(chunk)) => {
                        let rms = (chunk.iter().map(|s| s * s).sum::<f32>()
                            / chunk.len().max(1) as f32)
                            .sqrt();
                        if rms > 0.008 {
                            active_speech_tx.store(true, Ordering::Relaxed);
                            idle_silence_sent = 0;
                        }
                        if let Ok(mut guard) = last_audio_sent.lock() {
                            *guard = Instant::now();
                        }
                        let pcm = samples_to_pcm16_bytes(&chunk);
                        let frame = wrap_grpc_frame(&encode_audio_chunk_request(&pcm));
                        if send_h2_frame(&mut send_stream, frame).await.is_err() {
                            break;
                        }
                    }
                    Ok(None) => {
                        channel_closed = true;
                        break;
                    }
                    Err(_) => {
                        // ScreenCaptureKit stops emitting PCM on silence — send real-time 200ms silence
                        // up to 2.0s so Google's server-side neural endpointing emits is_final cleanly!
                        if active_speech_tx.load(Ordering::Relaxed) && idle_silence_sent < 10 {
                            idle_silence_sent += 1;
                            let frame =
                                wrap_grpc_frame(&encode_audio_chunk_request(&silence_200ms));
                            if send_h2_frame(&mut send_stream, frame).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            }

            // Close send side cleanly & allow last final frame to arrive briefly
            let _ = send_stream.send_data(Bytes::new(), true);
            let _ = tokio::time::timeout(Duration::from_millis(900), recv_task).await;
            conn_task.abort();

            if channel_closed || stop_bg.load(Ordering::Relaxed) {
                break;
            }
            if recv_healthy.load(Ordering::Relaxed) || session_start.elapsed() >= Duration::from_secs(5) {
                consecutive_errs = 0;
            } else if recv_errored.load(Ordering::Relaxed) {
                consecutive_errs += 1;
                if consecutive_errs >= 5 {
                    let _ = ev_tx.send(GoogleStreamEvent::Error(
                        "Google STT dừng kết nối lại sau 5 lỗi liên tiếp".to_string(),
                    ));
                    break;
                }
                let backoff_ms = (600u64 << (consecutive_errs - 1).min(4)).min(5000);
                tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
            }
        }
    });

    Ok(GoogleGrpcHandle { stop_flag, task })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grpc_config_and_response_protobuf_codec() {
        let cfg = encode_streaming_config_request(
            "auto",
            "eng_Latn",
            &["dầm công-xôn".to_string(), "mật độ xây dựng".to_string()],
        );
        assert!(cfg.len() > 20);
        let audio = encode_audio_chunk_request(&[1, 2, 3, 4]);
        assert_eq!(audio, vec![0x12, 0x04, 1, 2, 3, 4]);

        // Synthetic StreamingRecognizeResponse with 1 final result ("Xin chào", vi-vn)
        let mut alt = Vec::new();
        push_field_bytes(&mut alt, 1, "Xin chào".as_bytes());
        let mut res = Vec::new();
        push_field_bytes(&mut res, 1, &alt);
        push_field_varint(&mut res, 2, 1); // is_final = true
        push_field_f32(&mut res, 3, 0.92);
        push_field_bytes(&mut res, 6, b"vi-vn");
        let mut resp = Vec::new();
        push_field_bytes(&mut resp, 2, &res);

        let decoded = decode_streaming_response(&resp);
        assert_eq!(decoded.error_code, 0);
        assert_eq!(decoded.results.len(), 1);
        assert_eq!(decoded.results[0].transcript, "Xin chào");
        assert!(decoded.results[0].is_final);
        assert!((decoded.results[0].stability - 0.92).abs() < 0.001);
        assert_eq!(decoded.results[0].language_code, "vi-vn");
    }
}
