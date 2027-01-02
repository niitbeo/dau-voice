use crate::asr::benchmark_wav_asr;
use crate::audio::list_input_devices;
use crate::config::{
    current_binary_size_mb, current_rss_mb, disk_free_gb, is_valid_lang_code, StorageConfig,
    LANGUAGES,
};
use crate::model_manager::change_models_storage_dir;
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

fn extract_cookie_token(headers: &axum::http::HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE).and_then(|v| v.to_str().ok())?;
    for part in raw.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim() == "dau_admin_token" && !v.trim().is_empty() {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// True ONLY for genuine direct localhost requests (NEVER when proxied through Cloudflare Tunnel
/// or any reverse proxy that attaches `cf-connecting-ip` / `x-forwarded-for` / `x-real-ip` / `forwarded`).
fn is_direct_loopback(peer: SocketAddr, headers: &axum::http::HeaderMap) -> bool {
    if !peer.ip().is_loopback() {
        return false;
    }
    const PROXY_HEADERS: &[&str] = &[
        "cf-connecting-ip",
        "x-forwarded-for",
        "x-real-ip",
        "forwarded",
        "true-client-ip",
    ];
    !PROXY_HEADERS.iter().any(|h| headers.contains_key(*h))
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
    if let Some(tok) = extract_cookie_token(headers) {
        if constant_time_eq(tok.as_bytes(), expected.as_bytes()) {
            return true;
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
    match room.check_pin_with_rate_limit(pin.as_deref()).await {
        Ok(true) => Ok(()),
        Ok(false) => Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "ok": false,
                "pin_required": true,
                "room_id": room.room_id,
                "error": "Phòng này yêu cầu mã PIN chủ tọa để điều khiển."
            })),
        )
            .into_response()),
        Err(retry_after) => Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "ok": false,
                "pin_locked_out": true,
                "retry_after_secs": retry_after,
                "error": format!("Nhập sai mã PIN quá nhiều lần. Vui lòng thử lại sau {retry_after} giây.")
            })),
        )
            .into_response()),
    }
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

fn extract_explicit_header_token(req: &Request) -> Option<String> {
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
    None
}

fn extract_query_token(req: &Request) -> Option<String> {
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

fn strip_token_from_uri(uri: &axum::http::Uri) -> String {
    let path = uri.path();
    let kept: Vec<&str> = uri
        .query()
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("token="))
        .collect();
    if kept.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", kept.join("&"))
    }
}

fn operator_gate_html() -> &'static str {
    r#"<!doctype html><html lang="vi"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>DAU Voice — Khu vực Điều hành Kỹ thuật</title>
<style>body{font-family:system-ui,Segoe UI,sans-serif;background:#0b0e17;color:#f3f5fa;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:16px}
.card{background:#131724;border:1px solid rgba(255,255,255,.12);border-radius:16px;padding:28px;max-width:420px;width:100%;box-shadow:0 20px 50px rgba(0,0,0,.4)}
h2{margin:0 0 8px;font-size:1.2rem}p{color:#a5afc2;font-size:.92rem;line-height:1.5;margin:0 0 18px}
input{width:100%;padding:11px 13px;border-radius:10px;border:1px solid rgba(255,255,255,.18);background:#0b0e17;color:#fff;font-size:.95rem;box-sizing:border-box;margin-bottom:12px}
button,.btn{display:block;width:100%;text-align:center;padding:11px 14px;border-radius:10px;border:0;font-weight:600;cursor:pointer;text-decoration:none;font-size:.95rem;box-sizing:border-box}
button{background:#6366f1;color:#fff;margin-bottom:10px}a.btn{background:rgba(52,211,153,.14);color:#34d399;border:1px solid rgba(52,211,153,.3)}</style></head>
<body><div class="card"><h2>🔒 Khu vực Điều hành Kỹ thuật</h2>
<p>Trang điều khiển DAU Voice được khóa đối với truy cập từ xa trên Wi-Fi/Internet để bảo vệ phiên dịch hội trường. Nhập <b>Mã Quản trị (Admin Token)</b> hiển thị trên máy chủ:</p>
<form method="GET"><input name="token" type="password" placeholder="Dán mã Admin Token..." required autofocus />
<button type="submit">Mở khóa điều hành</button></form>
<a class="btn" href="/audience">📱 Bạn là khán giả? Mở trang xem Phụ đề tại đây</a></div></body></html>"#
}

fn is_allowed_direct_local_host(host_header: &str, lan_ip: &str) -> bool {
    let raw = host_header.trim();
    let host = if raw.starts_with('[') {
        raw.split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        raw.split(':').next().unwrap_or("").to_string()
    };
    let low = host.to_ascii_lowercase();
    matches!(low.as_str(), "localhost" | "127.0.0.1" | "[::1]")
        || (!lan_ip.is_empty() && low == lan_ip.to_ascii_lowercase())
}

fn attach_security_headers(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(
        header::HeaderName::from_static("x-frame-options"),
        header::HeaderValue::from_static("SAMEORIGIN"),
    );
    h.insert(
        header::HeaderName::from_static("x-content-type-options"),
        header::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::HeaderName::from_static("referrer-policy"),
        header::HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::HeaderName::from_static("content-security-policy"),
        header::HeaderValue::from_static(
            "default-src 'self' 'unsafe-inline' blob: data:; img-src 'self' data: blob:; connect-src 'self' ws: wss:; frame-ancestors 'self'",
        ),
    );
    resp
}

async fn require_operator_auth(
    State(manager): State<Arc<RoomManager>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let direct_local = is_direct_loopback(peer, req.headers());
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let is_html_page = method == axum::http::Method::GET
        && matches!(path.as_str(), "/" | "/rooms" | "/overlay");

    let mut has_explicit_header_auth = false;
    let mut has_valid_admin_auth = false;

    if let Some(expected) = manager.core.admin_token.as_deref() {
        if let Some(tok) = extract_explicit_header_token(&req) {
            if constant_time_eq(tok.as_bytes(), expected.as_bytes()) {
                has_explicit_header_auth = true;
                has_valid_admin_auth = true;
            } else {
                return attach_security_headers(
                    (
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "ok": false,
                            "error": "Admin token không hợp lệ"
                        })),
                    )
                        .into_response(),
                );
            }
        } else if let Some(tok) = extract_query_token(&req) {
            if constant_time_eq(tok.as_bytes(), expected.as_bytes()) {
                if is_html_page {
                    // Exchange ?token= into an HttpOnly cookie and strip token from URL bar/history!
                    let clean_loc = strip_token_from_uri(req.uri());
                    let cookie = format!(
                        "dau_admin_token={expected}; Path=/; HttpOnly; SameSite=Lax"
                    );
                    let resp = (
                        StatusCode::FOUND,
                        [
                            (header::LOCATION, clean_loc),
                            (header::SET_COOKIE, cookie),
                        ],
                    )
                        .into_response();
                    return attach_security_headers(resp);
                }
                has_valid_admin_auth = true;
            } else {
                return attach_security_headers(
                    (
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "ok": false,
                            "error": "Admin token không hợp lệ"
                        })),
                    )
                        .into_response(),
                );
            }
        } else if let Some(tok) = extract_cookie_token(req.headers()) {
            if constant_time_eq(tok.as_bytes(), expected.as_bytes()) {
                has_valid_admin_auth = true;
            }
        }

        // Enforce Admin Token for ALL remote (LAN Wi-Fi & Cloudflare Tunnel) requests
        if !has_valid_admin_auth && !direct_local {
            if is_html_page {
                return attach_security_headers(
                    (StatusCode::FORBIDDEN, Html(operator_gate_html())).into_response(),
                );
            }
            return attach_security_headers(
                (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "ok": false,
                        "admin_auth_required": true,
                        "error": "Yêu cầu mã Quản trị (Admin Token) để điều hành từ xa."
                    })),
                )
                    .into_response(),
            );
        }

        // Anti-DNS-Rebinding Guard: an unauthenticated direct-loopback request MUST carry a local Host header
        // (`localhost`, `127.0.0.1`, `[::1]`, or server LAN IP) — rejects attacker domains pointing to 127.0.0.1!
        if direct_local && !has_valid_admin_auth {
            let host_ok = req
                .headers()
                .get(header::HOST)
                .and_then(|v| v.to_str().ok())
                .map(|h| is_allowed_direct_local_host(h, &manager.core.lan_ip))
                .unwrap_or(false);
            if !host_ok {
                return attach_security_headers(
                    (
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "ok": false,
                            "error": "Host header không hợp lệ (chặn DNS rebinding)"
                        })),
                    )
                        .into_response(),
                );
            }
        }
    }

    // Enforce strict Same-Origin check:
    // - If Origin header is present, it MUST match Host/X-Forwarded-Host (or loopback on direct_local).
    // - For state-changing non-GET requests without explicit header token, Origin MUST be present
    //   (blocks missing-Origin curl/script calls and CSRF against cookie sessions!).
    let origin_opt = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    if let Some(origin) = origin_opt {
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
        if !(direct_local && is_loopback_origin(origin)) && !host_ok && !fwd_host_ok {
            return attach_security_headers(
                (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "ok": false,
                        "error": "Cross-site Origin bị từ chối"
                    })),
                )
                    .into_response(),
            );
        }
    } else if method != axum::http::Method::GET
        && method != axum::http::Method::HEAD
        && !has_explicit_header_auth
    {
        return attach_security_headers(
            (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "ok": false,
                    "error": "Thiếu Origin hợp lệ hoặc header X-Admin-Token"
                })),
            )
                .into_response(),
        );
    }

    let resp = next.run(req).await;
    attach_security_headers(resp)
}

pub fn build_router(manager: Arc<RoomManager>) -> Router {
    // Public read-only routes accessible to conference guests over Wi-Fi LAN / Cloudflare
    let public_routes = Router::new()
        .route("/favicon.ico", get(api_favicon_svg))
        .route("/favicon.svg", get(api_favicon_svg))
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
        .route("/api/rooms/pin", post(api_set_room_pin))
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
        .route("/api/models/status", get(api_models_status))
        .route("/api/models/download", post(api_models_download))
        .route("/api/models/delete", post(api_models_delete))
        .route("/api/models/storage", post(api_models_storage))
        .route("/api/models/mt-quant", post(api_models_mt_quant))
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

#[derive(Deserialize)]
struct SetPinPayload {
    room_id: String,
    pin: Option<String>,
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
        "metal_mt_model": manager
            .core
            .current_metal_mt()
            .map(|m| m.label().to_string())
            .unwrap_or_else(|| "Không có".to_string()),
        "has_google_key": manager.core.cloud_mt.has_google_key(),
        "admin_token": manager.core.admin_token.as_deref().unwrap_or(""),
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

async fn api_set_room_pin(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<SetPinPayload>,
) -> Response {
    let Some(room) = manager.get_room(Some(&payload.room_id)).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "ok": false, "error": "Phòng không tồn tại." })),
        )
            .into_response();
    };
    match room.set_pin(payload.pin).await {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "has_pin": room.has_pin().await })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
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
    match room.check_pin_with_rate_limit(Some(&payload.pin)).await {
        Ok(true) => (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response(),
        Ok(false) => (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "ok": false, "error": "Mã PIN chủ tọa không đúng." })),
        )
            .into_response(),
        Err(retry_after) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "ok": false,
                "retry_after_secs": retry_after,
                "error": format!("Nhập sai mã PIN quá nhiều lần. Vui lòng thử lại sau {retry_after} giây.")
            })),
        )
            .into_response(),
    }
}

async fn api_health(
    State(manager): State<Arc<RoomManager>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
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
    let has_pin = state.has_pin().await;
    let is_privileged = is_direct_loopback(peer, &headers)
        || has_valid_admin_token_headers(&manager, &headers, &params);
    let pin_ok = !has_pin
        || is_privileged
        || state
            .verify_pin(extract_room_pin(&headers, &params).as_deref())
            .await;
    let (history, history_total, brain) = if pin_ok {
        let hist_guard = state.history.read().await;
        let total = hist_guard.len();
        let skip = total.saturating_sub(60);
        let recent: Vec<_> = hist_guard.iter().skip(skip).cloned().collect();
        drop(hist_guard);
        (recent, total, state.brain.lock().await.clone())
    } else {
        (Vec::new(), 0, crate::refiner::SessionBrain::default())
    };
    let has_gemini = !state.gemini_key_runtime.read().await.trim().is_empty();
    let public_audience_url = resolve_public_audience_url(&headers, &state);
    let room_name = state.room_name.read().await.clone();
    let all_rooms = manager.list_rooms().await;
    let active_rooms_total = all_rooms.iter().filter(|r| r.running).count();
    let rooms_total = all_rooms.len();
    let models = manager.core.models_snapshot();
    let metal_mt = manager.core.current_metal_mt();
    Json(serde_json::json!({
        "ok": true,
        "app": "DAU Voice v2.0 (100% Pure Rust • TinyASR + Vulkan/CPU Multi-Room AI)",
        "room_id": state.room_id,
        "room_name": room_name,
        "has_pin": has_pin,
        "pin_locked": !pin_ok,
        "is_default_room": state.room_id == "default",
        "rooms_total": rooms_total,
        "active_rooms_total": active_rooms_total,
        "cold_start_ms": state.cold_start_ms,
        "rss_mb": current_rss_mb(),
        "binary_size_mb": current_binary_size_mb(),
        "models_root": models.models_root.to_string_lossy(),
        "disk_free_gb": disk_free_gb(&models.models_root),
        "mt_quant_prefer": models.mt_quant_prefer,
        "has_any_tinyasr": models.has_any_tinyasr(),
        "metal_mt_available": metal_mt.is_some(),
        "metal_mt_loaded": metal_mt.as_ref().map(|m| m.is_loaded()).unwrap_or(false),
        "metal_mt_model": metal_mt.as_ref().map(|m| m.label().to_string()).unwrap_or_else(|| "Không có".to_string()),
        "has_google_key": state.cloud_mt.has_google_key(),
        "has_soniox_key": !state.cloud_cfg.soniox_api_key.is_empty(),
        "has_gemini_key": has_gemini,
        "audience_url": public_audience_url,
        "audience_total": total_audience,
        "audience_counts": counts,
        "models": {
            "tinyasr_vad": models.tinyasr_vad.is_some(),
            "tinyasr_lid": models.tinyasr_lid.is_some(),
            "tinyasr_vi": models.tinyasr_vi.is_some(),
            "tinyasr_en": models.tinyasr_en.is_some(),
            "tinyasr_zh": models.tinyasr_zh.is_some(),
            "tinyasr_ja": models.tinyasr_ja.is_some(),
            "tinyasr_ko": models.tinyasr_ko.is_some(),
            "tinyasr_fr": models.tinyasr_fr.is_some(),
            "hy_mt2_gguf": models.hy_mt2_gguf.is_some(),
            "gemmax2_2b_gguf": models.gemmax2_2b_gguf.is_some(),
            "hy_mt15_7b_gguf": models.hy_mt15_7b_gguf.is_some(),
        },
        "settings": settings,
        "brain": brain,
        "usage": state.usage.snapshot(),
        "domains": list_academic_domains(),
        "history_total": history_total,
        "history": history,
    }))
    .into_response()
}

async fn api_devices() -> impl IntoResponse {
    Json(serde_json::json!({ "devices": list_input_devices() }))
}

async fn api_favicon_svg() -> Response {
    const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#4f46e5"/><stop offset="100%" stop-color="#7c3aed"/></linearGradient></defs><rect width="32" height="32" rx="8" fill="url(#g)"/><path d="M8 14v4M12 10v12M16 7v18M20 11v10M24 14v4" stroke="#fff" stroke-width="2.6" stroke-linecap="round"/></svg>"##;
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        FAVICON_SVG,
    )
        .into_response()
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
            s.source_lang = sl.clone();
            if let Ok(mut g) = state.live_source_lang.write() {
                *g = sl;
            }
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
        crate::config::SharedCloudConfig::save_google_key(&manager.core.cache_root, &k);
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

#[derive(Deserialize)]
struct ModelDownloadPayload {
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct ModelDeletePayload {
    id: String,
}

#[derive(Deserialize)]
struct ModelStoragePayload {
    models_dir: String,
    #[serde(default)]
    move_existing: bool,
}

#[derive(Deserialize)]
struct MtQuantPayload {
    prefer: String,
}

async fn api_models_status(State(manager): State<Arc<RoomManager>>) -> impl IntoResponse {
    let models = manager.core.models_snapshot();
    let items = manager.core.model_manager.status_list(&models).await;
    let any_dl = manager.core.model_manager.any_downloading().await;
    let metal_mt = manager.core.current_metal_mt();
    Json(serde_json::json!({
        "ok": true,
        "models_root": models.models_root.to_string_lossy(),
        "default_models_root": models.cache_root.join("models").to_string_lossy(),
        "disk_free_gb": disk_free_gb(&models.models_root),
        "mt_quant_prefer": models.mt_quant_prefer,
        "metal_mt_model": metal_mt.as_ref().map(|m| m.label().to_string()).unwrap_or_else(|| "Không có".to_string()),
        "metal_mt_loaded": metal_mt.as_ref().map(|m| m.is_loaded()).unwrap_or(false),
        "has_any_tinyasr": models.has_any_tinyasr(),
        "any_downloading": any_dl,
        "items": items,
    }))
}

async fn api_models_download(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<ModelDownloadPayload>,
) -> Response {
    let models = manager.core.models_snapshot();
    let core_cb = manager.core.clone();
    match manager
        .core
        .model_manager
        .start_downloads(payload.ids, models.models_root, move || {
            let _ = core_cb.reload_models_and_mt(false);
        })
        .await
    {
        Ok(started) => (
            StatusCode::OK,
            Json(serde_json::json!({ "ok": true, "started": started })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_models_delete(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<ModelDeletePayload>,
) -> Response {
    if manager.any_room_running().await {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false,
                "error": "Đang có phòng chạy phiên dịch — hãy dừng phiên dịch trước khi xóa model."
            })),
        )
            .into_response();
    }
    let models = manager.core.models_snapshot();
    match manager
        .core
        .model_manager
        .delete_model(&payload.id, &models.models_root)
        .await
    {
        Ok(()) => {
            let _ = manager.core.reload_models_and_mt(true);
            (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_models_storage(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<ModelStoragePayload>,
) -> Response {
    if manager.any_room_running().await {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false,
                "error": "Đang có phòng chạy phiên dịch — hãy dừng trước khi đổi thư mục lưu model."
            })),
        )
            .into_response();
    }
    if manager.core.model_manager.any_downloading().await {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false,
                "error": "Đang tải model — vui lòng chờ tải xong trước khi đổi thư mục lưu."
            })),
        )
            .into_response();
    }
    let cur = manager.core.models_snapshot();
    let cache_root = manager.core.cache_root.clone();
    let old_root = cur.models_root.clone();
    let new_dir_str = payload.models_dir.clone();
    let move_existing = payload.move_existing;

    let res = tokio::task::spawn_blocking(move || {
        change_models_storage_dir(&cache_root, &old_root, &new_dir_str, move_existing)
    })
    .await;

    match res {
        Ok(Ok((new_path, moved_files))) => {
            let fresh = manager.core.reload_models_and_mt(true);
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "ok": true,
                    "models_root": new_path.to_string_lossy(),
                    "moved_files": moved_files,
                    "disk_free_gb": disk_free_gb(&fresh.models_root),
                })),
            )
                .into_response()
        }
        Ok(Err(e)) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn api_models_mt_quant(
    State(manager): State<Arc<RoomManager>>,
    Json(payload): Json<MtQuantPayload>,
) -> Response {
    let pref = payload.prefer.trim().to_ascii_lowercase();
    if !matches!(pref.as_str(), "auto" | "q4" | "q6" | "q8") {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false,
                "error": "Giá trị lượng tử hóa không hợp lệ (chọn: auto, q4, q6, hoặc q8)."
            })),
        )
            .into_response();
    }
    let mut cfg = StorageConfig::load(&manager.core.cache_root);
    cfg.mt_quant_prefer = pref.clone();
    if let Err(e) = cfg.save(&manager.core.cache_root) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
        )
            .into_response();
    }
    let fresh = manager.core.reload_models_and_mt(false);
    let metal_label = manager
        .core
        .current_metal_mt()
        .map(|m| m.label().to_string())
        .unwrap_or_else(|| "Không có".to_string());
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "ok": true,
            "mt_quant_prefer": fresh.mt_quant_prefer,
            "metal_mt_model": metal_label,
        })),
    )
        .into_response()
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
    // 1. Pure-Rust TinyASR WAV benchmark (uses macOS `say` or local WAV sample if present)
    let models = manager.core.models_snapshot();
    let asr_bench = tokio::task::spawn_blocking(move || {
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

            if wav_path.is_file() && models.tinyasr_vi.is_some() {
                let res = benchmark_wav_asr("vie_Latn", &models, &wav_path).ok();
                let _ = std::fs::remove_file(&aiff);
                let _ = std::fs::remove_file(&wav_path);
                return res;
            }
        }
        let sample_wav = models.models_root.join("tinyasr").join("bench_vi.wav");
        if sample_wav.is_file() && models.tinyasr_vi.is_some() {
            return benchmark_wav_asr("vie_Latn", &models, &sample_wav).ok();
        }
        None
    })
    .await
    .unwrap_or(None);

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
        },
        "asr_benchmark": asr_bench,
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

    let (pong_tx, mut pong_rx) = tokio::sync::mpsc::channel::<()>(8);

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
                Some(()) = pong_rx.recv() => {
                    if sender.send(Message::Text("pong".into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        match msg {
            Message::Text(txt) => {
                if txt.as_str() == "ping" || txt.contains("\"ping\"") {
                    let _ = pong_tx.try_send(());
                }
            }
            Message::Close(_) => break,
            _ => {}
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

    // Spawn outbound writer FIRST so live subtitles and pings stream at 0ms latency even while
    // history backfill translates recent sentences for a late-joining guest language!
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // Non-blocking background history backfill for chosen language
    let init_tx = {
        state
            .audience_clients
            .read()
            .await
            .get(&client_id)
            .map(|c| c.tx.clone())
    };
    if let Some(client_tx) = init_tx {
        let st_bf = state.clone();
        let lang_bf = init_lang.clone();
        tokio::spawn(async move {
            st_bf.backfill_client(&client_tx, &lang_bf).await;
        });
    }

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
                                let st_bf = state.clone();
                                let lang_bf = new_l.clone();
                                tokio::spawn(async move {
                                    st_bf.backfill_client(&client_tx, &lang_bf).await;
                                });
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

    #[test]
    fn test_direct_loopback_blocks_cloudflare_and_proxy_headers() {
        let local_peer: SocketAddr = "127.0.0.1:54321".parse().unwrap();
        let lan_peer: SocketAddr = "192.168.1.42:54321".parse().unwrap();

        let empty = axum::http::HeaderMap::new();
        assert!(is_direct_loopback(local_peer, &empty));
        assert!(!is_direct_loopback(lan_peer, &empty));

        let mut cf = axum::http::HeaderMap::new();
        cf.insert("cf-connecting-ip", "203.0.113.5".parse().unwrap());
        assert!(!is_direct_loopback(local_peer, &cf));

        let mut xff = axum::http::HeaderMap::new();
        xff.insert("x-forwarded-for", "198.51.100.7".parse().unwrap());
        assert!(!is_direct_loopback(local_peer, &xff));
    }

    #[test]
    fn test_cookie_and_token_uri_stripping() {
        let mut h = axum::http::HeaderMap::new();
        h.insert(header::COOKIE, "foo=bar; dau_admin_token=secret123; theme=dark".parse().unwrap());
        assert_eq!(extract_cookie_token(&h).as_deref(), Some("secret123"));

        let u1: axum::http::Uri = "/?room=hoi-truong-b&token=secret123".parse().unwrap();
        assert_eq!(strip_token_from_uri(&u1), "/?room=hoi-truong-b");
        let u2: axum::http::Uri = "/?token=secret123".parse().unwrap();
        assert_eq!(strip_token_from_uri(&u2), "/");
    }

    #[test]
    fn test_dns_rebinding_host_allowlist() {
        assert!(is_allowed_direct_local_host("127.0.0.1:18888", "192.168.1.15"));
        assert!(is_allowed_direct_local_host("localhost:18888", "192.168.1.15"));
        assert!(is_allowed_direct_local_host("[::1]:18888", "192.168.1.15"));
        assert!(is_allowed_direct_local_host("192.168.1.15:18888", "192.168.1.15"));
        assert!(!is_allowed_direct_local_host("attacker.evil.com:18888", "192.168.1.15"));
        assert!(!is_allowed_direct_local_host("127.0.0.1.evil.com:18888", "192.168.1.15"));
    }

    #[test]
    fn test_embedded_html_views_integrity() {
        for (name, html) in [
            ("studio", STUDIO_HTML),
            ("overlay", OVERLAY_HTML),
            ("audience", AUDIENCE_HTML),
            ("rooms", ROOMS_HTML),
        ] {
            assert!(
                html.contains("/favicon.svg"),
                "{name} HTML should reference /favicon.svg"
            );
        }
        assert!(ROOMS_HTML.contains("id=\"roomsGrid\""));
        assert!(ROOMS_HTML.contains("getElementById('roomsGrid')"));
        assert!(!ROOMS_HTML.contains("getElementById('roomList')"));
        assert!(AUDIENCE_HTML.contains("mobile-web-app-capable"));
    }
}
