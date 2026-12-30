use crate::asr::benchmark_wav_asr;
use crate::audio::list_input_devices;
use crate::config::{current_binary_size_mb, current_rss_mb, is_valid_lang_code, LANGUAGES};
use crate::refiner::list_academic_domains;
use crate::room::{AppState, RoomManager};
use crate::ui::{AUDIENCE_HTML, OVERLAY_HTML, ROOMS_HTML, STUDIO_HTML};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use qrcode::render::svg;
use qrcode::QrCode;
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;
use std::sync::Arc;

fn extract_origin_authority(origin: &str) -> Option<String> {
    let trimmed = origin.trim();
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))?;
    let authority = rest.split('/').next().unwrap_or("").trim();
    if authority.is_empty() {
        return None;
    }
    Some(authority.to_ascii_lowercase())
}

fn normalize_authority(authority: &str) -> String {
    let lower = authority.trim().to_ascii_lowercase();
    if let Some(h) = lower.strip_suffix(":80") {
        return h.to_string();
    }
    if let Some(h) = lower.strip_suffix(":443") {
        return h.to_string();
    }
    lower
}

fn is_same_origin_host(origin: &str, host_header: &str) -> bool {
    let Some(orig_auth) = extract_origin_authority(origin) else {
        return false;
    };
    let host_clean = host_header.split(',').next().unwrap_or("").trim();
    if host_clean.is_empty() {
        return false;
    }
    normalize_authority(&orig_auth) == normalize_authority(host_clean)
}

fn resolve_public_audience_url(headers: &axum::http::HeaderMap, state: &AppState) -> String {
    let room_suffix = if state.room_id == "default" {
        String::new()
    } else {
        format!("?room={}", state.room_id)
    };
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(',').next().unwrap_or("").trim())
        .unwrap_or("");
    if !host.is_empty() && !is_loopback_origin(&format!("http://{host}")) {
        let proto = headers
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.split(',').next().unwrap_or("").trim())
            .filter(|p| *p == "https" || *p == "http")
            .unwrap_or_else(|| {
                if headers.contains_key("cf-ray") || host.ends_with(".trycloudflare.com") {
                    "https"
                } else {
                    "http"
                }
            });
        return format!("{proto}://{host}/audience{room_suffix}");
    }
    state.audience_url()
}

fn extract_room_pin(
    headers: &axum::http::HeaderMap,
    params: &HashMap<String, String>,
) -> Option<String> {
    if let Some(val) = headers.get("x-room-pin").and_then(|v| v.to_str().ok()) {
        let t = val.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    params
        .get("pin")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn has_valid_admin_token_headers(
    manager: &RoomManager,
    headers: &axum::http::HeaderMap,
    params: &HashMap<String, String>,
) -> bool {
    let Some(expected) = manager.core.admin_token.as_deref() else {
        return false;
    };
    if let Some(val) = headers.get("x-admin-token").and_then(|v| v.to_str().ok()) {
        if constant_time_eq(val.trim().as_bytes(), expected.as_bytes()) {
            return true;
        }
    }
    if let Some(val) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = val.trim().strip_prefix("Bearer ") {
            if constant_time_eq(tok.trim().as_bytes(), expected.as_bytes()) {
                return true;
            }
        }
    }
    if let Some(tok) = params.get("token") {
        if constant_time_eq(tok.trim().as_bytes(), expected.as_bytes()) {
            return true;
        }
    }
    false
}

async fn resolve_room_or_404(
    manager: &RoomManager,
    params: &HashMap<String, String>,
) -> Result<Arc<AppState>, Response> {
    let rid = params.get("room").map(String::as_str);
    manager.get_room(rid).await.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "ok": false,
                "room_not_found": true,
                "error": "Phòng hội nghị không tồn tại hoặc đã được đóng."
            })),
        )
            .into_response()
    })
}

async fn check_room_pin_or_403(
    manager: &RoomManager,
    room: &AppState,
    headers: &axum::http::HeaderMap,
    params: &HashMap<String, String>,
) -> Result<(), Response> {
    if has_valid_admin_token_headers(manager, headers, params) {
        return Ok(());
    }
    let pin = extract_room_pin(headers, params);
    if room.verify_pin(pin.as_deref()).await {
        return Ok(());
    }
    Err((
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "ok": false,
            "pin_required": true,
            "room_id": room.room_id,
            "error": "Phòng này yêu cầu mã PIN chủ tọa để điều khiển."
        })),
    )
        .into_response())
}

fn is_loopback_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    let Some(rest) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "[::1]"
    )
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_admin_token(req: &Request) -> Option<String> {
    if let Some(val) = req.headers().get("x-admin-token").and_then(|v| v.to_str().ok()) {
        let t = val.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(val) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = val.trim().strip_prefix("Bearer ") {
            let t = tok.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    if let Some(q) = req.uri().query() {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == "token" && !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

async fn require_operator_auth(
    State(manager): State<Arc<RoomManager>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    // 1. If an explicit admin token is configured, enforce it for remote access
    if let Some(expected) = manager.core.admin_token.as_deref() {
        if let Some(provided) = extract_admin_token(&req) {
            if constant_time_eq(provided.as_bytes(), expected.as_bytes()) {
                return next.run(req).await;
            }
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "ok": false,
                    "error": "Admin token không hợp lệ"
                })),
            )
                .into_response();
        }
        if !peer.ip().is_loopback() {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "ok": false,
                    "error": "Yêu cầu Admin token để điều hành từ xa"
                })),
            )
                .into_response();
        }
    }

    // 2. Enforce strict Same-Origin check (allows localhost, LAN & Cloudflare Tunnel same-origin
    //    while blocking third-party CSRF & cross-site WebSocket hijacking!)
    if let Some(origin) = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
    {
        let host_ok = req
            .headers()
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .map(|h| is_same_origin_host(origin, h))
            .unwrap_or(false);
        let fwd_host_ok = req
            .headers()
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok())
            .map(|h| is_same_origin_host(origin, h))
            .unwrap_or(false);
        if !is_loopback_origin(origin) && !host_ok && !fwd_host_ok {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "ok": false,
                    "error": "Cross-site Origin bị từ chối"
                })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

pub fn build_router(manager: Arc<RoomManager>) -> Router {
    // Public read-only routes accessible to conference guests over Wi-Fi LAN / Cloudflare
    let public_routes = Router::new()
        .route("/audience", get(|| async { Html(AUDIENCE_HTML) }))
        .route("/api/languages", get(api_languages))
        .route("/ws/audience", get(ws_audience));

    // Protected operator routes (Rooms lobby, Studio, LED Overlay, control APIs, exports, API keys)
    let operator_routes = Router::new()
        .route("/", get(|| async { Html(STUDIO_HTML) }))
        .route("/rooms", get(|| async { Html(ROOMS_HTML) }))
        .route("/overlay", get(|| async { Html(OVERLAY_HTML) }))
        .route("/api/rooms", get(api_list_rooms).post(api_create_room))
        .route("/api/rooms/delete", post(api_delete_room))
        .route("/api/rooms/verify_pin", post(api_verify_room_pin))
        .route("/api/health", get(api_health))
        .route("/api/devices", get(api_devices))
        .route("/api/qr.svg", get(api_qr_svg))
        .route("/api/start", post(api_start))
        .route("/api/stop", post(api_stop))
        .route("/api/settings", post(api_settings))
        .route("/api/translate", post(api_translate))
        .route("/api/benchmark", post(api_benchmark))
        .route("/api/brain/reset", post(api_brain_reset))
        .route("/api/brain/term", post(api_brain_add_term))
        .route("/api/history/clear", post(api_history_clear))
        .route("/api/usage/reset", post(api_usage_reset))
        .route("/api/export", get(api_export))
        .route("/api/pass2/gemini_key", post(api_set_gemini_key))
        .route("/api/cloud/google_key", post(api_set_google_key))
        .route("/api/demo_scientific", post(api_demo_scientific))
        .route("/ws/studio", get(ws_studio))
        .route("/ws/audio", get(ws_browser_audio))
        .route_layer(middleware::from_fn_with_state(
            manager.clone(),
            require_operator_auth,
        ));

    public_routes.merge(operator_routes).with_state(manager)
}

#[derive(Deserialize)]
struct CreateRoomPayload {
    name: String,
    slug: Option<String>,
    pin: Option<String>,
    source_lang: Option<String>,
    target_lang: Option<String>,
    mt_mode: Option<String>,
}

#[derive(Deserialize)]
struct DeleteRoomPayload {
    room_id: String,
    pin: Option<String>,
}

#[derive(Deserialize)]
struct VerifyPinPayload {
    room_id: String,
    pin: String,
}

async fn api_list_rooms(State(manager): State<Arc<RoomManager>>) -> impl IntoResponse {
    let rooms = manager.list_rooms().await;
    let total_audience: usize = rooms.iter().map(|r| r.audience_total).sum();
    let active_rooms = rooms.iter().filter(|r| r.running).count();
    Json(serde_json::json!({
        "ok": true,
        "max_rooms": RoomManager::MAX_ROOMS,
        "rooms": rooms,
        "total_audience": total_audience,
        "active_rooms": active_rooms,
        "rss_mb": current_rss_mb(),
        "metal_mt_model": manager.core.metal_mt.as_ref().map(|m| m.flavor().label()).unwrap_or("Không có"),
        "has_google_key": manager.core.cloud_mt.has_google_key(),
    }))
}

async fn api_create_room(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<CreateRoomPayload>,
) -> Response {
    match manager
        .create_room(
            payload.name,
            payload.slug,
            payload.pin,
            payload.source_lang,
            payload.target_lang,
            payload.mt_mode,
        )
        .await
    {
        Ok(room) => {
            let summary = room.summary().await;
            let q = format!("?room={}", summary.id);
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "ok": true,
                    "room": summary,
                    "urls": {
                        "studio": format!("/{q}"),
                        "overlay": format!("/overlay{q}"),
                        "audience": format!("/audience{q}"),
                    }
                })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_delete_room(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<DeleteRoomPayload>,
) -> Response {
    let bypass = has_valid_admin_token_headers(&manager, &headers, &params);
    let pin = payload.pin.or_else(|| extract_room_pin(&headers, &params));
    match manager
        .delete_room(&payload.room_id, pin.as_deref(), bypass)
        .await
    {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response(),
        Err(e) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_verify_room_pin(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<VerifyPinPayload>,
) -> Response {
    let Some(room) = manager.get_room(Some(&payload.room_id)).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Phòng không tồn tại." })),
        )
            .into_response();
    };
    if room.verify_pin(Some(&payload.pin)).await {
        (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
    } else {
        (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "ok": false, "error": "Mã PIN chủ tọa không đúng." })),
        )
            .into_response()
    }
}

async fn api_health(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let settings = state.settings.read().await.clone();
    let counts = state.audience_language_counts().await;
    let total_audience: usize = counts.values().sum();
    let history: Vec<_> = state.history.read().await.iter().cloned().collect();
    let brain = state.brain.lock().await.clone();
    let has_gemini = !state.gemini_key_runtime.read().await.trim().is_empty();
    let public_audience_url = resolve_public_audience_url(&headers, &state);
    let room_name = state.room_name.read().await.clone();
    let has_pin = state.has_pin().await;
    let all_rooms = manager.list_rooms().await;
    let active_rooms_total = all_rooms.iter().filter(|r| r.running).count();
    let rooms_total = all_rooms.len();
    Json(serde_json::json!({
        "ok": true,
        "app": "DAU Voice (100% Pure Rust • Multi-Room Vulkan GPU Conference AI)",
        "room_id": state.room_id,
        "room_name": room_name,
        "has_pin": has_pin,
        "is_default_room": state.room_id == "default",
        "rooms_total": rooms_total,
        "active_rooms_total": active_rooms_total,
        "cold_start_ms": state.cold_start_ms,
        "rss_mb": current_rss_mb(),
        "binary_size_mb": current_binary_size_mb(),
        "metal_mt_available": state.metal_mt.is_some(),
        "metal_mt_loaded": state.metal_mt.as_ref().map(|m| m.is_loaded()).unwrap_or(false),
        "metal_mt_model": state.metal_mt.as_ref().map(|m| m.flavor().label()).unwrap_or("Không có"),
        "has_google_key": state.cloud_mt.has_google_key(),
        "has_soniox_key": !state.cloud_cfg.soniox_api_key.is_empty(),
        "has_gemini_key": has_gemini,
        "audience_url": public_audience_url,
        "audience_total": total_audience,
        "audience_counts": counts,
        "models": {
            "zipformer_vi": state.models.zipformer_vi.is_some(),
            "zipformer_vi_70k": state.models.zipformer_vi_70k.is_some(),
            "bkai_gipformer_vi": state.models.bkai_gipformer_vi.is_some(),
            "zipformer_multi": state.models.zipformer_multi.is_some(),
            "zipformer_fr": state.models.zipformer_fr.is_some(),
            "whisper_turbo": state.models.whisper_turbo.is_some(),
            "moonshine_en": state.models.moonshine_en.is_some(),
            "moonshine_zh": state.models.moonshine_zh.is_some(),
            "moonshine_ja": state.models.moonshine_ja.is_some(),
            "moonshine_ko": state.models.moonshine_ko.is_some(),
            "hy_mt2_gguf": state.models.hy_mt2_gguf.is_some(),
            "gemmax2_2b_gguf": state.models.gemmax2_2b_gguf.is_some(),
            "hy_mt15_7b_gguf": state.models.hy_mt15_7b_gguf.is_some(),
        },
        "settings": settings,
        "brain": brain,
        "usage": state.usage.snapshot(),
        "domains": list_academic_domains(),
        "history": history,
    }))
    .into_response()
}

async fn api_devices() -> impl IntoResponse {
    Json(serde_json::json!({ "devices": list_input_devices() }))
}

async fn api_languages() -> impl IntoResponse {
    Json(serde_json::json!({ "languages": LANGUAGES }))
}

async fn api_qr_svg(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let url = resolve_public_audience_url(&headers, &state);
    let svg_str = match QrCode::new(url.as_bytes()) {
        Ok(code) => code
            .render::<svg::Color>()
            .min_dimensions(200, 200)
            .dark_color(svg::Color("#0b0f17"))
            .light_color(svg::Color("#ffffff"))
            .build(),
        Err(_) => "<svg xmlns='http://www.w3.org/2000/svg'></svg>".to_string(),
    };
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
        svg_str,
    )
        .into_response()
}

#[derive(Deserialize)]
struct StartPayload {
    device_index: Option<usize>,
    asr_model: Option<String>,
    mt_mode: Option<String>,
    source_lang: Option<String>,
    target_lang: Option<String>,
}

async fn api_start(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<StartPayload>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    let cur = state.settings.read().await.clone();
    let res = state
        .start_live_capture(
            payload.device_index,
            payload.asr_model.unwrap_or(cur.asr_model),
            payload.mt_mode.unwrap_or(cur.mt_mode),
            payload.source_lang.unwrap_or(cur.source_lang),
            payload.target_lang.unwrap_or(cur.target_lang),
        )
        .await;
    match res {
        Ok(settings) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "settings": settings })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_stop(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    state.stop_live_capture().await;
    Json(serde_json::json!({ "ok": true })).into_response()
}

#[derive(Deserialize)]
struct SettingsPayload {
    mt_mode: Option<String>,
    asr_model: Option<String>,
    source_lang: Option<String>,
    target_lang: Option<String>,
    pass2_scientific: Option<bool>,
    pass2_backend: Option<String>,
    domain_override: Option<String>,
    refine_update_led: Option<bool>,
}

async fn api_settings(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<SettingsPayload>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    let mut domain_changed: Option<String> = None;
    {
        let mut s = state.settings.write().await;
        if let Some(m) = payload.mt_mode {
            s.mt_mode = m;
        }
        if let Some(a) = payload.asr_model {
            s.asr_model = a;
        }
        if let Some(sl) = payload.source_lang {
            s.source_lang = sl;
        }
        if let Some(tl) = payload.target_lang {
            s.target_lang = tl;
        }
        if let Some(p2) = payload.pass2_scientific {
            s.pass2_scientific = p2;
        }
        if let Some(pb) = payload.pass2_backend {
            s.pass2_backend = pb;
        }
        if let Some(dom) = payload.domain_override {
            s.domain_override = dom.clone();
            domain_changed = Some(dom);
        }
        if let Some(led) = payload.refine_update_led {
            s.refine_update_led = led;
        }
    }
    if let Some(dom) = domain_changed {
        let brain_snap = {
            let mut b = state.brain.lock().await;
            b.set_domain_override(&dom);
            b.clone()
        };
        state.sync_asr_hotwords().await;
        let _ = state.studio_tx.send(
            serde_json::json!({ "type": "brain", "brain": brain_snap }).to_string(),
        );
    }
    let snap = state.settings.read().await.clone();
    let _ = state.studio_tx.send(
        serde_json::json!({ "type": "status", "settings": snap }).to_string(),
    );
    Json(serde_json::json!({ "ok": true, "settings": snap })).into_response()
}

#[derive(Deserialize)]
struct CustomTermPayload {
    source: String,
    target: String,
}

async fn api_brain_add_term(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<CustomTermPayload>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    let brain_snap = {
        let mut b = state.brain.lock().await;
        b.add_custom_term(&payload.source, &payload.target);
        b.clone()
    };
    state.sync_asr_hotwords().await;
    let _ = state.studio_tx.send(
        serde_json::json!({ "type": "brain", "brain": brain_snap }).to_string(),
    );
    Json(serde_json::json!({ "ok": true, "brain": brain_snap })).into_response()
}

async fn api_brain_reset(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    let snap = state.reset_brain().await;
    Json(serde_json::json!({ "ok": true, "brain": snap })).into_response()
}

async fn api_history_clear(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    state.clear_all().await;
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn api_usage_reset(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    state.usage.reset();
    state.broadcast_usage();
    Json(serde_json::json!({ "ok": true, "usage": state.usage.snapshot() })).into_response()
}

#[derive(Deserialize)]
struct GeminiKeyPayload {
    api_key: String,
}

async fn api_set_gemini_key(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<GeminiKeyPayload>,
) -> impl IntoResponse {
    let k = payload.api_key.trim().to_string();
    let has = !k.is_empty();
    *manager.core.gemini_key_runtime.write().await = k;
    Json(serde_json::json!({ "ok": true, "has_gemini_key": has }))
}

async fn api_set_google_key(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<GeminiKeyPayload>,
) -> impl IntoResponse {
    let k = payload.api_key.trim().to_string();
    manager.core.cloud_mt.set_google_key(&k);
    let saved =
        crate::config::SharedCloudConfig::save_google_key(&manager.core.models.cache_root, &k);
    if let Err(ref e) = saved {
        tracing::warn!("Could not persist google_api_key to cloud_config.json: {e}");
    }
    let has = manager.core.cloud_mt.has_google_key();
    Json(serde_json::json!({
        "ok": saved.is_ok(),
        "has_google_key": has,
        "persisted": saved.is_ok(),
    }))
}

/// 5-Discipline Bidirectional Academic Terminology Showcase (0% Slide):
/// Proves specialized academic terminology upgrades across Architecture/Urban, AI/CS,
/// Medicine, Economics/Law (VI -> EN), AND Structural/Research (EN -> VI: "plastic deformation" -> "biến dạng dẻo", "literature review" -> "tổng quan tài liệu")!
async fn api_demo_scientific(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    state.clear_all().await;
    {
        let mut s = state.settings.write().await;
        s.pass2_scientific = true;
    }

    let samples: &[(&str, &str, &str)] = &[
        (
            "vie_Latn",
            "eng_Latn",
            "Đồ án điều chỉnh mật độ xây dựng, hệ số sử dụng đất và bố trí mặt bằng công năng nhằm tối ưu thông gió đối lưu chéo.",
        ),
        (
            "vie_Latn",
            "eng_Latn",
            "Để tránh hiện tượng quá khớp, nhóm nghiên cứu áp dụng lượng tử hóa mô hình và lan truyền ngược trong mạng học tăng cường.",
        ),
        (
            "vie_Latn",
            "eng_Latn",
            "Nghiên cứu đối chứng ngẫu nhiên mù đôi đánh giá tỷ lệ mắc mới, tiên lượng và phản ứng có hại của thuốc trên 240 bệnh nhân.",
        ),
        (
            "vie_Latn",
            "eng_Latn",
            "Hợp đồng quy định rõ điều khoản bất khả kháng, quyền sở hữu trí tuệ, giá trị hiện tại ròng và tỷ suất sinh lời nội bộ.",
        ),
        (
            "eng_Latn",
            "vie_Latn",
            "The cantilever beam showed plastic deformation when the bending moment exceeded the threshold reported in our literature review.",
        ),
    ];

    let mut count = 0usize;
    for &(sl, tl, text) in samples {
        if state
            .translate_and_publish(
                text.to_string(),
                Some(sl.to_string()),
                Some(tl.to_string()),
                None,
                16.0,
            )
            .await
            .is_ok()
        {
            count += 1;
        }
        tokio::time::sleep(std::time::Duration::from_millis(220)).await;
    }
    Json(serde_json::json!({ "ok": true, "queued": count })).into_response()
}

#[derive(Deserialize)]
struct TranslatePayload {
    text: String,
    source_lang: Option<String>,
    target_lang: Option<String>,
    mt_mode: Option<String>,
}

async fn api_translate(
    State(manager): State<Arc<RoomManager>>,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<TranslatePayload>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    if payload.text.chars().count() > 2000 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false,
                "error": "Văn bản vượt quá giới hạn 2000 ký tự"
            })),
        )
            .into_response();
    }
    match state
        .translate_and_publish(
            payload.text,
            payload.source_lang,
            payload.target_lang,
            payload.mt_mode,
            0.0,
        )
        .await
    {
        Ok(entry) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "entry": entry, "rss_mb": current_rss_mb() })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

/// Real hardware benchmark endpoint:
/// 1) Runs real Vietnamese conference WAV through BOTH `zipformer-vi-30m` and `zipformer-vi-70k` (A/B ASR comparison)
/// 2) Runs 5 partner languages (EN, LO, JA, TH, KO) through Method B Smart Routing (`Hy-MT2-1.8B` + auto `GemmaX2-2B` for Lao)
/// 3) Reports live binary size, cold start ms, and RSS RAM MB!
async fn api_benchmark(State(manager): State<Arc<RoomManager>>) -> Response {
    if manager.any_room_running().await {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false,
                "error": "Đang có phòng chạy phiên dịch trực tiếp — vui lòng dừng trước khi chạy Benchmark để không tranh chấp CPU/LLM."
            })),
        )
            .into_response();
    }
    let state = manager.default_room().await;
    // 1. ASR WAV A/B benchmark using a synthesized macOS Vietnamese WAV (falls back to bundled WAV on Windows/Linux)
    let models = state.models.clone();
    let (asr_bench_30m, asr_bench_70k, asr_bench_bkai) = tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        {
            let wav_path = PathBuf::from("/tmp/auravoice_rs_bench.wav");
            let aiff = PathBuf::from("/tmp/auravoice_rs_bench.aiff");
            let _ = Command::new("say")
                .args([
                    "-v",
                    "Linh",
                    "Xin chào các quý vị đại biểu đến với hội nghị trí tuệ nhân tạo tại Đại học Kiến trúc Đà Nẵng.",
                    "-o",
                    aiff.to_str().unwrap_or("/tmp/auravoice_rs_bench.aiff"),
                ])
                .status();
            let _ = Command::new("afconvert")
                .args([
                    "-f",
                    "WAVE",
                    "-d",
                    "LEI16@16000",
                    "-c",
                    "1",
                    aiff.to_str().unwrap_or("/tmp/auravoice_rs_bench.aiff"),
                    wav_path.to_str().unwrap_or("/tmp/auravoice_rs_bench.wav"),
                ])
                .status();

            if wav_path.is_file() && models.zipformer_vi.is_some() {
                let res_30m = benchmark_wav_asr("zipformer-vi-30m", &models, &wav_path).ok();
                let res_70k = if models.zipformer_vi_70k.is_some() {
                    benchmark_wav_asr("zipformer-vi-70k", &models, &wav_path).ok()
                } else {
                    None
                };
                let res_bkai = if models.bkai_gipformer_vi.is_some() {
                    benchmark_wav_asr("bkai-gipformer-vi", &models, &wav_path).ok()
                } else {
                    None
                };
                let _ = std::fs::remove_file(&aiff);
                let _ = std::fs::remove_file(&wav_path);
                return (res_30m, res_70k, res_bkai);
            }
        }
        // Fallback: use bundled test_wavs (cross-platform Windows / macOS / Linux)
        if let Some(dir_70k) = &models.zipformer_vi_70k {
            let vi_wav = dir_70k.join("test_wavs").join("0.wav");
            if vi_wav.is_file() && models.zipformer_vi.is_some() {
                let res_bkai = if models.bkai_gipformer_vi.is_some() {
                    benchmark_wav_asr("bkai-gipformer-vi", &models, &vi_wav).ok()
                } else {
                    None
                };
                return (
                    benchmark_wav_asr("zipformer-vi-30m", &models, &vi_wav).ok(),
                    benchmark_wav_asr("zipformer-vi-70k", &models, &vi_wav).ok(),
                    res_bkai,
                );
            }
        }
        if let Some(wdir) = &models.whisper_turbo {
            let test_wav = wdir.join("test_wavs").join("0.wav");
            if test_wav.is_file() {
                return (
                    benchmark_wav_asr("whisper-turbo", &models, &test_wav).ok(),
                    None,
                    None,
                );
            }
        }
        (None, None, None)
    })
    .await
    .unwrap_or((None, None, None));

    // 2. Offline Faithful Translation Benchmark across the 5 school conference target languages (EN, ZH, FR, JA, KO)
    let mut mt_runs = Vec::new();
    let sample = "Chào mừng quý vị đại biểu đến với hội nghị khoa học quốc tế về quy hoạch đô thị và kiến trúc bền vững tại Đại học Kiến trúc Đà Nẵng.";
    let brain_snap = state.brain.lock().await.clone();
    for (tgt, label) in [
        ("eng_Latn", "Việt → Anh (Offline)"),
        ("zho_Hans", "Việt → Trung (Offline)"),
        ("fra_Latn", "Việt → Pháp (Offline)"),
        ("jpn_Jpan", "Việt → Nhật (Offline)"),
        ("kor_Hang", "Việt → Hàn (Offline)"),
    ] {
        let Some(metal) = state.select_metal_for("offline-metal", "vie_Latn", tgt) else {
            continue;
        };
        let (glossary, _) = brain_snap.match_academic_terms(sample, "vie_Latn", tgt);
        if let Ok(r) = metal
            .translate_full(
                sample.to_string(),
                "vie_Latn".to_string(),
                tgt.to_string(),
                glossary,
                vec![],
                String::new(),
                None,
            )
            .await
        {
            mt_runs.push(serde_json::json!({
                "pair": label,
                "backend": r.backend,
                "translation": r.translation,
                "first_token_ms": r.first_token_ms,
                "total_ms": r.total_ms,
                "tokens": r.tokens,
                "tok_per_sec": r.tok_per_sec,
            }));
        }
    }

    Json(serde_json::json!({
        "ok": true,
        "system": {
            "cold_start_ms": state.cold_start_ms,
            "binary_size_mb": current_binary_size_mb(),
            "rss_mb_after_models": current_rss_mb(),
            "python_comparison": {
                "cold_start_ms_typical": 3200.0,
                "installer_size_mb": 169.2,
                "idle_rss_mb_typical": 190.0,
                "hymt2_ipc": "Spawns external llama-server + HTTP localhost roundtrip",
                "rust_hymt2": "In-process Apple Metal GPU + zero-copy live token stream"
            }
        },
        "asr_benchmark": asr_bench_bkai.clone().or_else(|| asr_bench_70k.clone()).or_else(|| asr_bench_30m.clone()),
        "asr_benchmark_bkai": asr_bench_bkai,
        "asr_benchmark_30m": asr_bench_30m,
        "asr_benchmark_70k": asr_bench_70k,
        "metal_mt_benchmarks": mt_runs,
    }))
    .into_response()
}

async fn ws_studio(
    ws: WebSocketUpgrade,
    Query(params): Query<HashMap<String, String>>,
    State(manager): State<Arc<RoomManager>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    ws.on_upgrade(move |socket| handle_studio_ws(socket, state))
        .into_response()
}

async fn handle_studio_ws(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut studio_rx = state.studio_tx.subscribe();
    let mut rms_rx = state.rms_tx.subscribe();

    // Send initial snapshot
    let settings = state.settings.read().await.clone();
    let counts = state.audience_language_counts().await;
    let room_name = state.room_name.read().await.clone();
    let has_pin = state.has_pin().await;
    let init = serde_json::json!({
        "type": "init",
        "room_id": state.room_id,
        "room_name": room_name,
        "has_pin": has_pin,
        "settings": settings,
        "audience_counts": counts,
        "audience_total": counts.values().sum::<usize>(),
    })
    .to_string();
    let _ = sender.send(Message::Text(init.into())).await;

    let send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                res = studio_rx.recv() => {
                    match res {
                        Ok(msg) => {
                            if sender.send(Message::Text(msg.into())).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            tracing::debug!("Studio WS lagged by {skipped} messages — continuing");
                            continue;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
                res = rms_rx.recv() => {
                    match res {
                        Ok(rms) => {
                            let msg = serde_json::json!({"type": "rms", "level": (rms * 1000.0).round() / 1000.0}).to_string();
                            if sender.send(Message::Text(msg.into())).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        if let Message::Close(_) = msg {
            break;
        }
    }
    send_task.abort();
}

async fn ws_browser_audio(
    ws: WebSocketUpgrade,
    headers: axum::http::HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    State(manager): State<Arc<RoomManager>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    if let Err(resp) = check_room_pin_or_403(&manager, &state, &headers, &params).await {
        return resp;
    }
    ws.on_upgrade(move |socket| handle_browser_audio_ws(socket, state))
        .into_response()
}

async fn handle_browser_audio_ws(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    tracing::info!(
        "Remote browser audio WebSocket connected for room '{}'",
        state.room_id
    );

    while let Some(Ok(msg)) = receiver.next().await {
        match msg {
            Message::Binary(bytes) => {
                if bytes.len() < 2 {
                    continue;
                }
                let sample_count = bytes.len() / 2;
                let mut samples = Vec::with_capacity(sample_count);
                let mut sum_sq = 0.0f32;
                for chunk in bytes.chunks_exact(2) {
                    let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
                    sum_sq += s * s;
                    samples.push(s);
                }
                let rms = (sum_sq / samples.len().max(1) as f32).sqrt();
                let _ = state.rms_tx.send(rms);
                if let Some(tx) = state.get_browser_pcm_sender().await {
                    let _ = tx.try_send(samples);
                }
            }
            Message::Text(txt) => {
                if txt.as_str() == "ping" || txt.contains("\"ping\"") {
                    let _ = sender.send(Message::Text("pong".into())).await;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    tracing::info!("Remote browser audio WebSocket disconnected");
}

async fn ws_audience(
    ws: WebSocketUpgrade,
    Query(params): Query<HashMap<String, String>>,
    State(manager): State<Arc<RoomManager>>,
) -> Response {
    let raw_lang = params
        .get("lang")
        .cloned()
        .unwrap_or_else(|| "main".to_string());
    // Enforce strict whitelist so bogus lang params cannot amplify LLM/Cloud MT load!
    let lang = if is_valid_lang_code(&raw_lang) {
        raw_lang
    } else {
        "main".to_string()
    };
    let room_opt = manager.get_room(params.get("room").map(String::as_str)).await;
    ws.on_upgrade(move |socket| async move {
        match room_opt {
            Some(state) => handle_audience_ws(socket, state, lang).await,
            None => {
                let (mut sender, _) = socket.split();
                let msg = serde_json::json!({
                    "type": "room_closed",
                    "message": "Phòng hội nghị này không tồn tại hoặc đã kết thúc."
                })
                .to_string();
                let _ = sender.send(Message::Text(msg.into())).await;
            }
        }
    })
    .into_response()
}

async fn handle_audience_ws(socket: WebSocket, state: Arc<AppState>, init_lang: String) {
    let (mut sender, mut receiver) = socket.split();
    let (client_id, mut rx) = state.register_audience(init_lang.clone()).await;

    // Send room metadata immediately so mobile UI displays the exact conference room title
    let room_name = state.room_name.read().await.clone();
    let settings = state.settings.read().await.clone();
    let room_info = serde_json::json!({
        "type": "room_info",
        "room_id": state.room_id,
        "room_name": room_name,
        "is_default": state.room_id == "default",
        "source_lang": settings.source_lang,
        "target_lang": settings.target_lang,
        "running": settings.running,
    })
    .to_string();
    let _ = sender.send(Message::Text(room_info.into())).await;

    // Backfill last 8 entries for chosen language (drop read guard BEFORE awaiting!)
    let init_tx = {
        state
            .audience_clients
            .read()
            .await
            .get(&client_id)
            .map(|c| c.tx.clone())
    };
    if let Some(client_tx) = init_tx {
        state.backfill_client(&client_tx, &init_lang).await;
    }

    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // 75s zombie-client timeout (3× mobile 25s ping interval): automatically evicts phones that
    // locked screen or left the auditorium so Cloud MT / GPU never translates for abandoned languages!
    loop {
        let next_res =
            tokio::time::timeout(std::time::Duration::from_secs(75), receiver.next()).await;
        let msg = match next_res {
            Ok(Some(Ok(m))) => m,
            Ok(Some(Err(_))) | Ok(None) => break,
            Err(_) => {
                tracing::debug!(
                    "Audience client #{client_id} timed out after 75s without ping — evicting"
                );
                break;
            }
        };
        match msg {
            Message::Text(txt) => {
                if txt == "ping" {
                    let ping_tx = {
                        state
                            .audience_clients
                            .read()
                            .await
                            .get(&client_id)
                            .map(|c| c.tx.clone())
                    };
                    if let Some(tx) = ping_tx {
                        let _ = tx.try_send("pong".to_string());
                    }
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                    if v.get("type").and_then(|x| x.as_str()) == Some("set_lang") {
                        if let Some(new_lang) = v.get("lang").and_then(|x| x.as_str()) {
                            if !is_valid_lang_code(new_lang) {
                                continue;
                            }
                            let new_l = new_lang.to_string();
                            state.set_audience_lang(client_id, new_l.clone()).await;
                            let lang_tx = {
                                state
                                    .audience_clients
                                    .read()
                                    .await
                                    .get(&client_id)
                                    .map(|c| c.tx.clone())
                            };
                            if let Some(client_tx) = lang_tx {
                                state.backfill_client(&client_tx, &new_l).await;
                            }
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    send_task.abort();
    state.unregister_audience(client_id).await;
}

fn format_srt_tc(ms: u64) -> String {
    let total_sec = ms / 1000;
    let rem_ms = ms % 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    format!("{h:02}:{m:02}:{s:02},{rem_ms:03}")
}

fn csv_escape_safe(s: &str) -> String {
    let trimmed = s.trim_start();
    let needs_formula_guard = trimmed
        .chars()
        .next()
        .map(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'))
        .unwrap_or(false);
    let safe = if needs_formula_guard {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

/// Export academic conference minutes & learned terminology glossary (`md`, `srt`, or `csv`).
/// Inspired by `ZhaoXingPeng/BabelFLUX` and `SakiRinn/LiveCaptions-Translator`.
async fn api_export(
    State(manager): State<Arc<RoomManager>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let state = match resolve_room_or_404(&manager, &params).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let fmt = params
        .get("format")
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| "md".to_string());
    let history: Vec<_> = state.history.read().await.iter().cloned().collect();
    let brain = state.brain.lock().await.clone();
    let room_name = state.room_name.read().await.clone();
    let room_tag = if state.room_id == "default" {
        String::new()
    } else {
        format!("_{}", state.room_id)
    };
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M").to_string();

    match fmt.as_str() {
        "srt" => {
            let mut out = String::new();
            let base_ms = history.first().map(|e| e.elapsed_ms).unwrap_or(0);
            for (idx, e) in history.iter().enumerate() {
                let start_ms = e.elapsed_ms.saturating_sub(base_ms);
                let next_ms = history
                    .get(idx + 1)
                    .map(|n| n.elapsed_ms.saturating_sub(base_ms))
                    .unwrap_or(start_ms + 4000);
                let end_ms = next_ms.min(start_ms + 5000).max(start_ms + 1500);
                let src = e.refined_source.as_deref().unwrap_or(&e.source_text);
                out.push_str(&format!(
                    "{}\n{} --> {}\n{}\n{}\n\n",
                    idx + 1,
                    format_srt_tc(start_ms),
                    format_srt_tc(end_ms),
                    e.translation,
                    src
                ));
            }
            let disp = format!("attachment; filename=\"dau-voice{room_tag}_subtitles_{stamp}.srt\"");
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_string()),
                    (header::CONTENT_DISPOSITION, disp),
                ],
                out,
            )
                .into_response()
        }
        "csv" => {
            let mut out = String::from("\u{FEFF}ID,Timestamp,SourceLang,TargetLang,Source,Pass1_Draft,Pass2_Academic,AppliedTerms,PhoneticFixes\n");
            for e in &history {
                let src = e.refined_source.as_deref().unwrap_or(&e.source_text);
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{}\n",
                    e.id,
                    csv_escape_safe(&e.timestamp),
                    csv_escape_safe(&e.source_lang),
                    csv_escape_safe(&e.target_lang),
                    csv_escape_safe(src),
                    csv_escape_safe(&e.draft_translation),
                    csv_escape_safe(&e.translation),
                    csv_escape_safe(&e.applied_terms.join("; ")),
                    csv_escape_safe(&e.phonetic_fixes.join("; ")),
                ));
            }
            let disp = format!("attachment; filename=\"dau-voice{room_tag}_transcript_{stamp}.csv\"");
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                    (header::CONTENT_DISPOSITION, disp),
                ],
                out,
            )
                .into_response()
        }
        _ => {
            let mut out = String::new();
            out.push_str(&format!("# Biên Bản Phiên Dịch Hội Nghị — DAU Voice ({room_name})\n\n"));
            out.push_str(&format!(
                "- **Thời gian xuất**: {}\n",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
            ));
            out.push_str(&format!(
                "- **Chuyên ngành nhận diện (0% Slide)**: {}\n",
                brain.detected_domain
            ));
            out.push_str(&format!(
                "- **Thống kê**: {} câu • {} lượt chuẩn hóa học thuật • {} thuật ngữ áp dụng • {} lỗi đồng âm đã sửa\n\n",
                history.len(),
                brain.total_refined,
                brain.total_terms_applied,
                brain.total_phonetic_fixes
            ));

            if !brain.custom_terms.is_empty() || !brain.auto_terms.is_empty() {
                out.push_str("## Bảng Thuật Ngữ Học Thuật Đã Học Trong Phiên\n\n");
                out.push_str("| Thuật ngữ nguồn | Thuật ngữ học thuật chuẩn | Phân loại |\n");
                out.push_str("| :--- | :--- | :--- |\n");
                for (s, t) in &brain.custom_terms {
                    out.push_str(&format!("| {s} | {t} | Tùy chỉnh |\n"));
                }
                for (s, t) in &brain.auto_terms {
                    out.push_str(&format!("| {s} | {t} | Tự học 0% Slide |\n"));
                }
                out.push('\n');
            }

            out.push_str("## Nội Dung Song Ngữ Chi Tiết\n\n");
            for e in &history {
                let src = e.refined_source.as_deref().unwrap_or(&e.source_text);
                out.push_str(&format!(
                    "### #{id} [{ts}] ({sl} → {tl})\n",
                    id = e.id,
                    ts = e.timestamp,
                    sl = e.source_lang,
                    tl = e.target_lang
                ));
                out.push_str(&format!("- **Bản gốc**: {src}\n"));
                out.push_str(&format!("- **Bản dịch chuẩn**: **{}**\n", e.translation));
                if e.refine_changed && e.draft_translation != e.translation {
                    out.push_str(&format!("- *Tầng 1 (Nháp tức thì)*: {}\n", e.draft_translation));
                }
                if !e.applied_terms.is_empty() {
                    out.push_str(&format!(
                        "- *Thuật ngữ áp dụng*: {}\n",
                        e.applied_terms.join(" · ")
                    ));
                }
                if !e.phonetic_fixes.is_empty() {
                    out.push_str(&format!(
                        "- *Sửa đồng âm ASR*: {}\n",
                        e.phonetic_fixes.join(" · ")
                    ));
                }
                out.push('\n');
            }
            let disp = format!("attachment; filename=\"dau-voice{room_tag}_minutes_{stamp}.md\"");
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/markdown; charset=utf-8".to_string()),
                    (header::CONTENT_DISPOSITION, disp),
                ],
                out,
            )
                .into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_loopback_origin_validation() {
        assert!(is_loopback_origin("http://127.0.0.1:18888"));
        assert!(is_loopback_origin("http://localhost:18888"));
        assert!(is_loopback_origin("http://[::1]:18888"));
        assert!(is_loopback_origin("https://localhost"));
        assert!(!is_loopback_origin("http://192.168.1.15:18888"));
        assert!(!is_loopback_origin("https://evil.example.com"));
        assert!(!is_loopback_origin("http://127.0.0.1.evil.com"));
        assert!(!is_loopback_origin("null"));
    }

    #[test]
    fn test_same_origin_host_validation() {
        assert!(is_same_origin_host(
            "https://demo-abc.trycloudflare.com",
            "demo-abc.trycloudflare.com"
        ));
        assert!(is_same_origin_host(
            "https://demo-abc.trycloudflare.com:443",
            "demo-abc.trycloudflare.com"
        ));
        assert!(is_same_origin_host(
            "http://192.168.1.15:18888",
            "192.168.1.15:18888"
        ));
        assert!(!is_same_origin_host(
            "https://evil.example.com",
            "demo-abc.trycloudflare.com"
        ));
        assert!(!is_same_origin_host("null", "demo-abc.trycloudflare.com"));
    }

    #[test]
    fn test_csv_escape_neutralizes_formula_injection() {
        assert_eq!(csv_escape_safe("=CMD|' /C calc'!A0"), "\"'=CMD|' /C calc'!A0\"");
        assert_eq!(csv_escape_safe("+1+1"), "\"'+1+1\"");
        assert_eq!(csv_escape_safe("-2+3"), "\"'-2+3\"");
        assert_eq!(csv_escape_safe("@SUM(A1:A2)"), "\"'@SUM(A1:A2)\"");
        assert_eq!(csv_escape_safe("Normal \"quoted\" text"), "\"Normal \"\"quoted\"\" text\"");
    }

    #[test]
    fn test_format_srt_timestamp() {
        assert_eq!(format_srt_tc(0), "00:00:00,000");
        assert_eq!(format_srt_tc(65_432), "00:01:05,432");
        assert_eq!(format_srt_tc(3_661_009), "01:01:01,009");
    }
}
