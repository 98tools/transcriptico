use crate::auth::{bearer, hash_password, hash_secret, random_token, verify_password};
use crate::config::ApiKeyRecord;
use crate::engine::{LiveEvent, LiveSession};
use crate::models::{self, language_name, LANGUAGES};
use crate::state::{models_ready, model_inventory, spawn_downloads, AppState, LiveInfo};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

const ADMIN_HTML: &str = include_str!("../admin/index.html");
const ADMIN_CSS: &str = include_str!("../admin/app.css");
const ADMIN_JS: &str = include_str!("../admin/app.js");
const LOGO: &str = include_str!("../admin/logo.svg");

pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/", get(admin_page))
        .route("/ms/transcriptico-server", get(admin_page))
        .route("/ms/transcriptico-server/", get(admin_page))
        .route("/ms/transcriptico-server/admin.css", get(admin_css))
        .route("/ms/transcriptico-server/admin.js", get(admin_js))
        .route("/ms/transcriptico-server/logo.svg", get(logo))
        .route("/ms/transcriptico-server/health", get(health))
        .route("/ms/transcriptico-server/v1/languages", get(languages))
        .route("/ms/transcriptico-server/v1/sessions", post(create_session))
        .route("/ms/transcriptico-server/v1/live", get(live_ws))
        .route("/ms/transcriptico-server/v1/transcribe", post(transcribe))
        .route("/ms/transcriptico-server/admin/status", get(admin_status))
        .route("/ms/transcriptico-server/admin/setup", post(admin_setup))
        .route("/ms/transcriptico-server/admin/login", post(admin_login))
        .route("/ms/transcriptico-server/admin/logout", post(admin_logout))
        .route("/ms/transcriptico-server/admin/keys", get(list_keys).post(create_key))
        .route("/ms/transcriptico-server/admin/keys/{id}", delete(revoke_key))
        .route("/ms/transcriptico-server/admin/access", post(save_access))
        .route("/ms/transcriptico-server/admin/models", post(save_models))
        .route("/ms/transcriptico-server/admin/sessions/{id}", delete(drop_session))
        .route("/ms/transcriptico-server/admin/try-token", post(try_token))
        .layer(cors)
        .with_state(state)
}

async fn admin_page() -> Html<&'static str> {
    Html(ADMIN_HTML)
}
async fn admin_css() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], ADMIN_CSS)
}
async fn admin_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        ADMIN_JS,
    )
}
async fn logo() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "image/svg+xml")], LOGO)
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    let cfg = state.config();
    Json(json!({
        "ok": true,
        "ready": models_ready(&cfg.enabled_languages),
        "uptime_seconds": state.inner.started.elapsed().as_secs(),
    }))
}

async fn languages(State(state): State<AppState>) -> Json<Value> {
    let cfg = state.config();
    let items: Vec<Value> = LANGUAGES
        .iter()
        .filter(|(code, _, pack)| {
            cfg.enabled_languages.iter().any(|l| l == code) && models::pack_ready(pack)
        })
        .map(|(code, name, pack)| json!({ "code": code, "name": name, "pack": pack }))
        .collect();
    Json(json!({ "languages": items }))
}

#[derive(Deserialize)]
struct SessionReq {
    language: Option<String>,
}

async fn create_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SessionReq>,
) -> Result<Json<Value>, ApiError> {
    require_api_key(&state, &headers)?;
    let (token, expires_at) = state.mint_token(body.language);
    Ok(Json(json!({ "token": token, "expires_at": expires_at })))
}

#[derive(Deserialize)]
struct LiveQuery {
    token: Option<String>,
}

async fn live_ws(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<LiveQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    if !browser_origin_ok(&state, &headers, origin.as_deref()) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "origin_denied", "origin is not allowed"));
    }
    Ok(ws.on_upgrade(move |socket| handle_live(socket, state, query.token)))
}

async fn handle_live(mut socket: WebSocket, state: AppState, query_token: Option<String>) {
    let start = match wait_start(&mut socket, query_token).await {
        Ok(start) => start,
        Err(err) => {
            let _ = send_json(&mut socket, json!({"type":"error","code":"unauthorized","message": err})).await;
            return;
        }
    };
    let token = match state.take_token(&start.token) {
        Ok(token) => token,
        Err(err) => {
            let _ = send_json(&mut socket, json!({"type":"error","code":"unauthorized","message": err})).await;
            return;
        }
    };
    let cfg = state.config();
    if !models_ready(&cfg.enabled_languages) {
        let _ = send_json(&mut socket, json!({"type":"error","code":"not_ready","message":"models are still downloading"})).await;
        return;
    }
    if let Err(err) = state.inner.engine.load_shared() {
        let _ = send_json(&mut socket, json!({"type":"error","code":"engine","message": err})).await;
        return;
    }

    let requested = start
        .language
        .or(token.language)
        .unwrap_or_else(|| "auto".into());
    let session_id = Uuid::new_v4().to_string();
    state.inner.live.lock().insert(
        session_id.clone(),
        LiveInfo {
            id: session_id.clone(),
            language: requested.clone(),
            started_at: Utc::now().to_rfc3339(),
            kind: "live".into(),
        },
    );

    let result = run_live(&mut socket, &state, &requested, &cfg.enabled_languages, &session_id).await;
    state.inner.live.lock().remove(&session_id);
    if let Err(err) = result {
        let _ = send_json(&mut socket, json!({"type":"error","code":"engine","message": err})).await;
    }
}

struct StartMsg {
    token: String,
    language: Option<String>,
}

async fn wait_start(socket: &mut WebSocket, query_token: Option<String>) -> Result<StartMsg, String> {
    let msg = tokio::time::timeout(Duration::from_secs(10), socket.recv())
        .await
        .map_err(|_| "start timeout".to_string())?
        .ok_or_else(|| "connection closed".to_string())?
        .map_err(|e| e.to_string())?;
    match msg {
        Message::Text(text) => {
            let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if value.get("type").and_then(|v| v.as_str()) != Some("start") {
                return Err("first message must be start".into());
            }
            let token = value
                .get("token")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or(query_token)
                .ok_or_else(|| "missing token".to_string())?;
            Ok(StartMsg {
                token,
                language: value
                    .get("language")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            })
        }
        _ => Err("first message must be start".into()),
    }
}

enum LiveCmd {
    Audio(Vec<f32>),
    Finish,
    Cancel,
}

async fn run_live(
    socket: &mut WebSocket,
    state: &AppState,
    requested: &str,
    enabled: &[String],
    session_id: &str,
) -> Result<(), String> {
    send_json(socket, json!({"type":"ready"})).await?;
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<LiveCmd>();
    let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let worker_state = state.clone();
    let worker_requested = requested.to_string();
    let worker_enabled = enabled.to_vec();
    let worker_session = session_id.to_string();
    std::thread::spawn(move || {
        live_worker(
            worker_state,
            worker_requested,
            worker_enabled,
            worker_session,
            cmd_rx,
            evt_tx,
        );
    });

    loop {
        tokio::select! {
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Binary(bytes))) => {
                        let pcm = crate::audio::pcm16le_to_f32(&bytes);
                        if cmd_tx.send(LiveCmd::Audio(pcm)).is_err() { break; }
                    }
                    Some(Ok(Message::Text(text))) => {
                        let value: Value = serde_json::from_str(&text).unwrap_or(json!({}));
                        match value.get("type").and_then(|v| v.as_str()) {
                            Some("finish") => { let _ = cmd_tx.send(LiveCmd::Finish); }
                            Some("cancel") => { let _ = cmd_tx.send(LiveCmd::Cancel); }
                            _ => {}
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => {
                        let _ = cmd_tx.send(LiveCmd::Cancel);
                        break;
                    }
                    _ => {}
                }
            }
            evt = evt_rx.recv() => {
                match evt {
                    Some(value) => {
                        let done = value.get("type").and_then(|v| v.as_str()) == Some("end")
                            || value.get("type").and_then(|v| v.as_str()) == Some("error");
                        if let Some(code) = value.get("code").and_then(|v| v.as_str()) {
                            if value.get("type").and_then(|v| v.as_str()) == Some("language") {
                                if let Some(info) = state.inner.live.lock().get_mut(session_id) {
                                    info.language = code.to_string();
                                }
                            }
                        }
                        send_json(socket, value).await?;
                        if done { break; }
                    }
                    None => break,
                }
            }
        }
    }
    Ok(())
}

fn live_worker(
    state: AppState,
    requested: String,
    enabled: Vec<String>,
    session_id: String,
    cmd_rx: std::sync::mpsc::Receiver<LiveCmd>,
    evt_tx: tokio::sync::mpsc::UnboundedSender<Value>,
) {
    let send = |value: Value| {
        let _ = evt_tx.send(value);
    };
    let mut live: Option<LiveSession> = None;
    let mut pending = Vec::new();
    let mut language = requested.clone();
    let auto = requested == "auto" || requested.is_empty();

    let start_session = |lang: &str, live: &mut Option<LiveSession>, language: &mut String| -> Result<(), String> {
        *language = lang.to_string();
        *live = Some(LiveSession::start(&state.inner.engine, lang)?);
        if let Some(info) = state.inner.live.lock().get_mut(&session_id) {
            info.language = lang.to_string();
        }
        send(json!({"type":"language","code": lang, "name": language_name(lang)}));
        Ok(())
    };

    if !auto {
        match state.inner.engine.resolve_language(&requested, &enabled, None) {
            Ok(lang) => {
                if let Err(err) = start_session(&lang, &mut live, &mut language) {
                    send(json!({"type":"error","code":"engine","message": err}));
                    return;
                }
            }
            Err(err) => {
                send(json!({"type":"error","code":"engine","message": err}));
                return;
            }
        }
    }

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            LiveCmd::Audio(pcm) => {
                if live.is_none() {
                    pending.extend_from_slice(&pcm);
                    if pending.len() >= 16_000 {
                        match state.inner.engine.resolve_language("auto", &enabled, Some(&pending)) {
                            Ok(lang) => {
                                if let Err(err) = start_session(&lang, &mut live, &mut language) {
                                    send(json!({"type":"error","code":"engine","message": err}));
                                    return;
                                }
                                if let Some(session) = live.as_mut() {
                                    for event in session.push(&pending) {
                                        send(live_event_json(event));
                                    }
                                }
                                pending.clear();
                            }
                            Err(err) => {
                                send(json!({"type":"error","code":"engine","message": err}));
                                return;
                            }
                        }
                    }
                } else if let Some(session) = live.as_mut() {
                    for event in session.push(&pcm) {
                        send(live_event_json(event));
                    }
                }
            }
            LiveCmd::Finish => {
                if live.is_none() && !pending.is_empty() {
                    if let Ok(lang) = state.inner.engine.resolve_language("auto", &enabled, Some(&pending)) {
                        let _ = start_session(&lang, &mut live, &mut language);
                        if let Some(session) = live.as_mut() {
                            for event in session.push(&pending) {
                                send(live_event_json(event));
                            }
                        }
                    }
                }
                let text = if let Some(session) = live.as_mut() {
                    let (events, text) = session.finish();
                    for event in events {
                        send(live_event_json(event));
                    }
                    state.inner.engine.checkin(session.pack(), session.models());
                    text
                } else {
                    String::new()
                };
                send(json!({"type":"end","text": text, "language": language}));
                return;
            }
            LiveCmd::Cancel => {
                if let Some(session) = live.as_ref() {
                    state.inner.engine.checkin(session.pack(), session.models());
                }
                send(json!({"type":"end","text":"","cancelled": true}));
                return;
            }
        }
    }

    if let Some(session) = live.as_ref() {
        state.inner.engine.checkin(session.pack(), session.models());
    }
}

fn live_event_json(event: LiveEvent) -> Value {
    match event {
        LiveEvent::Partial(text) => json!({"type":"partial","text": text}),
        LiveEvent::Commit(text) => json!({"type":"commit","text": text}),
        LiveEvent::Replace(text) => json!({"type":"replace","text": text}),
        LiveEvent::Language { code, name } => json!({"type":"language","code": code, "name": name}),
    }
}

async fn send_json(socket: &mut WebSocket, value: Value) -> Result<(), String> {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .map_err(|e| e.to_string())
}

async fn transcribe(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<Value>, ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    if !browser_origin_ok(&state, &headers, origin) {
        return Err(ApiError::new(StatusCode::FORBIDDEN, "origin_denied", "origin is not allowed"));
    }
    let secret = bearer(headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()))
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string())
        })
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "missing token or api key"))?;

    let api_ok = state.find_api_key(&secret).is_some();
    if !api_ok {
        state
            .take_token(&secret)
            .map_err(|e| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", e))?;
    }

    let cfg = state.config();
    if !models_ready(&cfg.enabled_languages) {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "not_ready",
            "models are still downloading",
        ));
    }

    let mut file_bytes = None;
    let mut filename = None;
    let mut language = "auto".to_string();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "bad_request", e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "language" {
            language = field
                .text()
                .await
                .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "bad_request", e.to_string()))?;
        } else if name == "file" {
            filename = field.file_name().map(|s| s.to_string());
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "bad_request", e.to_string()))?,
            );
        }
    }
    let bytes = file_bytes.ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "bad_request", "missing file"))?;
    let pcm = crate::audio::decode_to_16k_mono(&bytes, filename.as_deref())
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, "bad_audio", e))?;

    let session_id = Uuid::new_v4().to_string();
    state.inner.live.lock().insert(
        session_id.clone(),
        LiveInfo {
            id: session_id.clone(),
            language: language.clone(),
            started_at: Utc::now().to_rfc3339(),
            kind: "file".into(),
        },
    );
    let engine_state = state.clone();
    let enabled = cfg.enabled_languages.clone();
    let lang_req = language.clone();
    let result = tokio::task::spawn_blocking(move || {
        engine_state
            .inner
            .engine
            .transcribe_file(&pcm, &lang_req, &enabled)
    })
    .await
    .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e.to_string()))?;
    state.inner.live.lock().remove(&session_id);
    let (text, lang, duration) =
        result.map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    Ok(Json(json!({
        "text": text,
        "language": lang,
        "duration": duration,
    })))
}

async fn admin_status(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let cfg = state.config();
    if cfg.setup_needed() {
        return Ok(Json(json!({
            "setup_needed": true,
            "ready": false,
        })));
    }
    require_admin(&state, &headers)?;
    let live: Vec<LiveInfo> = state.inner.live.lock().values().cloned().collect();
    Ok(Json(json!({
        "setup_needed": false,
        "ready": models_ready(&cfg.enabled_languages),
        "uptime_seconds": state.inner.started.elapsed().as_secs(),
        "enabled_languages": cfg.enabled_languages,
        "allowed_origins": cfg.allowed_origins,
        "token_ttl_seconds": cfg.token_ttl_seconds,
        "keys": cfg.api_keys.iter().map(|k| json!({
            "id": k.id,
            "name": k.name,
            "prefix": k.prefix,
            "created_at": k.created_at,
        })).collect::<Vec<_>>(),
        "sessions": live,
        "download": state.inner.download.lock().clone(),
        "models": model_inventory(),
        "languages": LANGUAGES.iter().map(|(code, name, pack)| json!({
            "code": code,
            "name": name,
            "pack": pack,
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct PasswordReq {
    password: String,
}

async fn admin_setup(
    State(state): State<AppState>,
    Json(body): Json<PasswordReq>,
) -> Result<Response, ApiError> {
    let mut cfg = state.config();
    if !cfg.setup_needed() {
        return Err(ApiError::new(StatusCode::CONFLICT, "already_setup", "admin password already set"));
    }
    if body.password.len() < 8 {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "bad_request", "password must be at least 8 characters"));
    }
    cfg.admin_password_hash = Some(hash_password(&body.password).map_err(|e| {
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e)
    })?);
    state
        .save_config(cfg)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    spawn_downloads(state.clone());
    let cookie = state.create_admin_session();
    Ok(with_cookie(Json(json!({"ok": true})).into_response(), &cookie))
}

async fn admin_login(
    State(state): State<AppState>,
    Json(body): Json<PasswordReq>,
) -> Result<Response, ApiError> {
    let cfg = state.config();
    let Some(hash) = cfg.admin_password_hash else {
        return Err(ApiError::new(StatusCode::CONFLICT, "setup_needed", "set the admin password first"));
    };
    if !verify_password(&body.password, &hash) {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "wrong password"));
    }
    spawn_downloads(state.clone());
    let cookie = state.create_admin_session();
    Ok(with_cookie(Json(json!({"ok": true})).into_response(), &cookie))
}

async fn admin_logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    state.drop_admin_session(admin_cookie(&headers).as_deref());
    let mut res = Json(json!({"ok": true})).into_response();
    res.headers_mut().insert(
        header::SET_COOKIE,
        "ts_admin=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0".parse().unwrap(),
    );
    res
}

async fn list_keys(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let cfg = state.config();
    Ok(Json(json!({
        "keys": cfg.api_keys.iter().map(|k| json!({
            "id": k.id,
            "name": k.name,
            "prefix": k.prefix,
            "created_at": k.created_at,
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
struct KeyReq {
    name: String,
}

async fn create_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<KeyReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let secret = random_token("tsk_");
    let record = ApiKeyRecord {
        id: Uuid::new_v4().to_string(),
        name: if body.name.trim().is_empty() {
            "Default".into()
        } else {
            body.name.trim().to_string()
        },
        prefix: secret.chars().take(12).collect(),
        hash: hash_secret(&secret),
        created_at: Utc::now().to_rfc3339(),
    };
    let mut cfg = state.config();
    cfg.api_keys.push(record.clone());
    state
        .save_config(cfg)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    Ok(Json(json!({
        "id": record.id,
        "name": record.name,
        "prefix": record.prefix,
        "created_at": record.created_at,
        "secret": secret,
    })))
}

async fn revoke_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let mut cfg = state.config();
    cfg.api_keys.retain(|k| k.id != id);
    state
        .save_config(cfg)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct AccessReq {
    allowed_origins: Vec<String>,
    token_ttl_seconds: u64,
}

async fn save_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AccessReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let mut cfg = state.config();
    cfg.allowed_origins = body
        .allowed_origins
        .into_iter()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    cfg.token_ttl_seconds = body.token_ttl_seconds.clamp(30, 3600);
    state
        .save_config(cfg)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct ModelsReq {
    enabled_languages: Vec<String>,
}

async fn save_models(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ModelsReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let mut langs: Vec<String> = body
        .enabled_languages
        .into_iter()
        .map(|s| models::normalize_lang(&s))
        .filter(|s| models::pack_for_lang(s).is_some())
        .collect();
    langs.sort();
    langs.dedup();
    if langs.is_empty() {
        langs.push("en".into());
    }
    let mut cfg = state.config();
    cfg.enabled_languages = langs;
    state
        .save_config(cfg)
        .map_err(|e| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "engine", e))?;
    spawn_downloads(state.clone());
    Ok(Json(json!({"ok": true})))
}

async fn drop_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    state.inner.live.lock().remove(&id);
    Ok(Json(json!({"ok": true})))
}

async fn try_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SessionReq>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers)?;
    let (token, expires_at) = state.mint_token(body.language);
    Ok(Json(json!({ "token": token, "expires_at": expires_at })))
}

fn browser_origin_ok(state: &AppState, headers: &HeaderMap, origin: Option<&str>) -> bool {
    if origin_matches_request_host(origin, headers) {
        return true;
    }
    state.origin_allowed(origin)
}

fn origin_matches_request_host(origin: Option<&str>, headers: &HeaderMap) -> bool {
    let Some(origin) = origin.filter(|value| !value.is_empty()) else {
        return false;
    };
    let Some(authority) = origin.split("://").nth(1).map(|value| value.trim_end_matches('/')) else {
        return false;
    };
    request_hosts(headers)
        .into_iter()
        .any(|host| hosts_equal(authority, &host))
}

fn request_hosts(headers: &HeaderMap) -> Vec<String> {
    let mut hosts = Vec::new();
    for key in ["x-forwarded-host", "host"] {
        if let Some(value) = headers.get(key).and_then(|v| v.to_str().ok()) {
            for part in value.split(',') {
                let host = part.trim();
                if !host.is_empty() && !hosts.iter().any(|seen| seen == host) {
                    hosts.push(host.to_string());
                }
            }
        }
    }
    hosts
}

fn hosts_equal(origin_host: &str, request_host: &str) -> bool {
    let origin_host = origin_host.trim().trim_end_matches('.').to_ascii_lowercase();
    let request_host = request_host.trim().trim_end_matches('.').to_ascii_lowercase();
    origin_host == request_host
        || origin_host == format!("{request_host}:80")
        || origin_host == format!("{request_host}:443")
        || request_host == format!("{origin_host}:80")
        || request_host == format!("{origin_host}:443")
}

fn require_api_key(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    let secret = bearer(headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()))
        .or_else(|| {
            headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string())
        })
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "missing api key"))?;
    state
        .find_api_key(&secret)
        .map(|_| ())
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "invalid api key"))
}

fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    if state.admin_ok(admin_cookie(headers).as_deref()) {
        Ok(())
    } else {
        Err(ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "admin login required"))
    }
}

fn admin_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie.split(';').find_map(|part| {
        let part = part.trim();
        part.strip_prefix("ts_admin=").map(|s| s.to_string())
    })
}

fn with_cookie(mut res: Response, cookie: &str) -> Response {
    res.headers_mut().insert(
        header::SET_COOKIE,
        format!("ts_admin={cookie}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200")
            .parse()
            .unwrap(),
    );
    res
}

struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"error": self.message, "code": self.code})),
        )
            .into_response()
    }
}

#[allow(dead_code)]
fn _keep_bytes(_: Bytes) {}
