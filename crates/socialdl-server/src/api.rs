use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::HeaderMap;
use axum::middleware;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use futures_util::Stream;
use serde::{Deserialize, Serialize};
use socialdl_core::config::{AppConfig, PROTOCOL_VERSION, UpdateChannel};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{
    BridgeEvent, BulkDownloadRequest, CookiePolicy, CreateDownloadRequest, DependencySource,
    DownloadMode,
};
use socialdl_core::platforms::PlatformRegistry;
use socialdl_engines::deps::MANAGED_TOOLS;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::AppState;
use crate::security_mw::{error_to_response, extract_and_verify_bearer, security_guard_middleware};
use crate::system::{build_diagnostic_report, open_path_in_os, set_autostart_enabled};

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/health", get(get_health))
        .route("/api/v1/version", get(get_version))
        .route("/api/v1/pairing", post(post_pairing))
        .route("/api/v1/auth/rotate", post(post_rotate_token))
        .route("/api/v1/auth/revoke", post(post_revoke_token))
        .route("/api/v1/capabilities", get(get_capabilities))
        .route("/api/v1/platforms", get(get_platforms))
        .route("/api/v1/dependencies", get(get_dependencies))
        .route("/api/v1/dependencies/check", post(post_dependencies_check))
        .route(
            "/api/v1/dependencies/install",
            post(post_dependencies_install),
        )
        .route(
            "/api/v1/dependencies/update",
            post(post_dependencies_update),
        )
        .route("/api/v1/media/inspect", post(post_media_inspect))
        .route(
            "/api/v1/downloads",
            post(post_create_download).get(get_downloads),
        )
        .route("/api/v1/downloads/bulk", post(post_bulk_downloads))
        .route("/api/v1/downloads/cancel-all", post(post_cancel_all))
        .route("/api/v1/downloads/retry-failed", post(post_retry_failed))
        .route(
            "/api/v1/downloads/clear-completed",
            post(post_clear_completed),
        )
        .route("/api/v1/downloads/clear-failed", post(post_clear_failed))
        .route(
            "/api/v1/downloads/{id}",
            get(get_download_by_id).delete(delete_download_by_id),
        )
        .route("/api/v1/downloads/{id}/cancel", post(post_cancel_download))
        .route("/api/v1/downloads/{id}/retry", post(post_retry_download))
        .route(
            "/api/v1/downloads/{id}/priority",
            post(post_priority_download),
        )
        .route("/api/v1/downloads/{id}/open", post(post_open_download))
        .route("/api/v1/queue/pause", post(post_pause_queue))
        .route("/api/v1/queue/resume", post(post_resume_queue))
        .route("/api/v1/events", get(get_sse_events))
        .route("/api/v1/history", get(get_history).delete(delete_history))
        .route(
            "/api/v1/history/{id}",
            axum::routing::delete(delete_history_by_id),
        )
        .route("/api/v1/history/{id}/open", post(post_open_history_item))
        .route("/api/v1/settings", get(get_settings).patch(patch_settings))
        .route("/api/v1/settings/cookies", post(post_import_cookies_txt))
        .route("/api/v1/settings/export", get(get_export_settings))
        .route("/api/v1/settings/import", post(post_import_settings))
        .route("/api/v1/diagnostics", get(get_diagnostics))
        .route(
            "/api/v1/system/open-downloads",
            post(post_open_downloads_dir),
        )
        .route("/api/v1/system/autostart", post(post_set_autostart))
        .route("/api/v1/system/shutdown", post(post_shutdown))
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            security_guard_middleware,
        ))
        .with_state(state)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    bridge_version: &'static str,
    protocol_version: &'static str,
    pairing_required: bool,
}

async fn get_health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        bridge_version: env!("CARGO_PKG_VERSION"),
        protocol_version: PROTOCOL_VERSION,
        pairing_required: true,
    })
}

#[derive(Serialize)]
struct VersionResponse {
    name: &'static str,
    version: &'static str,
    protocol_version: &'static str,
    os: &'static str,
    arch: &'static str,
}

async fn get_version() -> Json<VersionResponse> {
    Json(VersionResponse {
        name: "SocialDL Bridge",
        version: env!("CARGO_PKG_VERSION"),
        protocol_version: PROTOCOL_VERSION,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
    })
}

#[derive(Deserialize)]
struct PairingRequest {
    code: String,
    client_name: Option<String>,
    browser_hint: Option<String>,
}

#[derive(Serialize)]
struct PairingResponse {
    token: String,
    client_id: String,
    client_name: String,
    protocol_version: &'static str,
}

async fn post_pairing(
    State(state): State<Arc<AppState>>,
    Json(body): Json<PairingRequest>,
) -> Response {
    if let Err(err) = state.rate_limiter.check_pairing().await {
        return error_to_response(err);
    }

    let name = body.client_name.as_deref().unwrap_or("SocialDL Userscript");
    match state
        .storage
        .redeem_pairing_code(&body.code, name, body.browser_hint.as_deref())
    {
        Ok((token, client)) => Json(PairingResponse {
            token,
            client_id: client.id,
            client_name: client.client_name,
            protocol_version: PROTOCOL_VERSION,
        })
        .into_response(),
        Err(err) => error_to_response(err),
    }
}

async fn post_rotate_token(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let client = match extract_and_verify_bearer(&state, &headers) {
        Ok(c) => c,
        Err(e) => return error_to_response(e),
    };
    match state.storage.rotate_api_token(&client.id) {
        Ok(new_token) => Json(serde_json::json!({
            "token": new_token,
            "client_id": client.id,
        }))
        .into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_revoke_token(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let client = match extract_and_verify_bearer(&state, &headers) {
        Ok(c) => c,
        Err(e) => return error_to_response(e),
    };
    match state.storage.revoke_client(&client.id) {
        Ok(_) => Json(serde_json::json!({ "revoked": true })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn get_capabilities(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    let deps = state.deps.discover_all(&cfg).await;
    let cached_updates = state.cached_updates.read().await.clone();
    let (active, queued) = state.queue.counts().await;

    Json(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_version": PROTOCOL_VERSION,
        "portable_mode": state.dirs.portable,
        "queue_paused": state.queue.is_paused().await,
        "active_tasks": active,
        "queued_tasks": queued,
        "sse_supported": true,
        "bulk_supported": true,
        "direct_url_inspection": true,
        "auto_update_managed": cfg.dependencies.auto_update_managed,
        "dependencies": deps,
        "updates": cached_updates,
    }))
    .into_response()
}

async fn get_platforms(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    Json(PlatformRegistry::all()).into_response()
}

async fn get_dependencies(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    let mut deps = state.deps.discover_all(&cfg).await;
    let cached = state.cached_updates.read().await;
    for dep in &mut deps {
        if let Some(u) = cached
            .iter()
            .find(|u| u.tool == dep.name && u.update_available)
        {
            dep.update_available = u.latest_version.clone();
        }
    }
    Json(deps).into_response()
}

async fn post_dependencies_check(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    let updates = state.deps.check_for_updates(&cfg).await;
    *state.cached_updates.write().await = updates.clone();
    let deps = state.deps.discover_with_updates(&cfg).await;
    Json(serde_json::json!({
        "dependencies": deps,
        "updates": updates,
        "checked_at": Utc::now(),
    }))
    .into_response()
}

#[derive(Deserialize)]
struct ToolInstallBody {
    tool: String,
    channel: Option<UpdateChannel>,
}

async fn post_dependencies_install(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ToolInstallBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let channel = {
        let cfg = state.config.read().await;
        body.channel.unwrap_or(cfg.dependencies.update_channel)
    };
    let tool_name = body.tool.trim().to_string();
    let queue_ref = Arc::clone(&state.queue);
    let t_for_cb = tool_name.clone();

    let res = state
        .deps
        .install_or_update(&tool_name, channel, move |stage, pct| {
            queue_ref.emit_event(BridgeEvent::DependencyProgress {
                name: t_for_cb.clone(),
                stage: stage.to_string(),
                percent: pct,
            });
        })
        .await;

    match res {
        Ok(installed) => {
            // Clear stale update flag for this tool
            let mut cached = state.cached_updates.write().await;
            for item in cached.iter_mut() {
                if item.tool == installed.tool
                    || (installed.tool == "ffmpeg" && item.tool == "ffprobe")
                {
                    item.update_available = false;
                    item.installed_version = Some(installed.version.clone());
                }
            }
            Json(installed).into_response()
        }
        Err(e) => error_to_response(e),
    }
}

#[derive(Deserialize)]
struct ToolUpdateBody {
    /// Specific registered tool name, or `"all"` to update all outdated portable/managed tools.
    tool: Option<String>,
    channel: Option<UpdateChannel>,
}

async fn post_dependencies_update(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ToolUpdateBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    let channel = body.channel.unwrap_or(cfg.dependencies.update_channel);
    let target = body.tool.unwrap_or_else(|| "all".into());

    if target != "all" {
        if !MANAGED_TOOLS.contains(&target.as_str()) {
            return error_to_response(SocialDlError::Validation(format!(
                "Unregistered dependency '{target}'"
            )));
        }
        let queue_ref = Arc::clone(&state.queue);
        let t_name = target.clone();
        return match state
            .deps
            .install_or_update(&target, channel, move |stage, pct| {
                queue_ref.emit_event(BridgeEvent::DependencyProgress {
                    name: t_name.clone(),
                    stage: stage.to_string(),
                    percent: pct,
                });
            })
            .await
        {
            Ok(r) => Json(serde_json::json!({ "updated": [r] })).into_response(),
            Err(e) => error_to_response(e),
        };
    }

    // Update all outdated or managed tools
    let updates = state.deps.check_for_updates(&cfg).await;
    let mut results = Vec::new();
    let mut errors = Vec::new();

    for u in &updates {
        if u.tool == "ffprobe" {
            continue; // bundled with ffmpeg archive
        }
        if u.update_available && u.can_auto_install {
            let queue_ref = Arc::clone(&state.queue);
            let t_name = u.tool.clone();
            match state
                .deps
                .install_or_update(&u.tool, channel, move |stage, pct| {
                    queue_ref.emit_event(BridgeEvent::DependencyProgress {
                        name: t_name.clone(),
                        stage: stage.to_string(),
                        percent: pct,
                    });
                })
                .await
            {
                Ok(r) => results.push(r),
                Err(e) => {
                    errors.push(serde_json::json!({ "tool": u.tool, "error": e.to_string() }))
                }
            }
        }
    }

    *state.cached_updates.write().await = state.deps.check_for_updates(&cfg).await;
    Json(serde_json::json!({
        "updated": results,
        "errors": errors,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct InspectRequest {
    url: String,
    mode: Option<DownloadMode>,
}

async fn post_media_inspect(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<InspectRequest>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let validated = match PlatformRegistry::validate_url(&body.url) {
        Ok(v) => v,
        Err(e) => return error_to_response(e),
    };

    const INSPECT_TTL: Duration = Duration::from_secs(300);
    let mode = body.mode.unwrap_or(DownloadMode::Auto);
    let cache_key = format!("{mode:?}|{}", validated.canonical);

    // Fast path: serve fresh cached inspection immediately (<1ms)
    if let Some((ts, cached)) = state.inspect_cache.read().await.get(&cache_key)
        && ts.elapsed() < INSPECT_TTL
    {
        return Json(cached.clone()).into_response();
    }

    // Per-URL mutex deduplicates concurrent dropdown + modal inspection calls for the same post
    let url_lock = {
        let mut locks = state.inspect_locks.write().await;
        if locks.len() > 64 {
            locks.retain(|_, v| Arc::strong_count(v) > 1);
        }
        Arc::clone(
            locks
                .entry(cache_key.clone())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
        )
    };
    let _guard = url_lock.lock().await;

    // Re-check cache after acquiring per-URL lock in case an in-flight call just populated it
    if let Some((ts, cached)) = state.inspect_cache.read().await.get(&cache_key)
        && ts.elapsed() < INSPECT_TTL
    {
        return Json(cached.clone()).into_response();
    }

    let cfg = state.config.read().await.clone();
    match state.router.inspect_with_mode(&validated, &cfg, mode).await {
        Ok(inspection) => {
            let mut cache = state.inspect_cache.write().await;
            if cache.len() >= 64 {
                cache.retain(|_, (ts, _)| ts.elapsed() < INSPECT_TTL);
                if cache.len() >= 64
                    && let Some(oldest) = cache
                        .iter()
                        .min_by_key(|(_, (ts, _))| *ts)
                        .map(|(k, _)| k.clone())
                {
                    cache.remove(&oldest);
                }
            }
            cache.insert(cache_key, (std::time::Instant::now(), inspection.clone()));
            Json(inspection).into_response()
        }
        Err(e) => error_to_response(e),
    }
}

async fn post_create_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<CreateDownloadRequest>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.submit_download(body).await {
        Ok(task) => (axum::http::StatusCode::CREATED, Json(task)).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_bulk_downloads(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<BulkDownloadRequest>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.submit_bulk(body).await {
        Ok(summary) => Json(summary).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn get_downloads(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    Json(state.queue.list_tasks().await).into_response()
}

async fn get_download_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.get_task(&id).await {
        Ok(task) => Json(task).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn delete_download_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.remove_task(&id).await {
        Ok(deleted) => Json(serde_json::json!({ "deleted": deleted })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_cancel_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.cancel_task(&id).await {
        Ok(task) => Json(task).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_retry_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.retry_task(&id).await {
        Ok(task) => Json(task).into_response(),
        Err(e) => error_to_response(e),
    }
}

#[derive(Deserialize)]
struct PriorityBody {
    priority: i32,
}

async fn post_priority_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<PriorityBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.set_priority(&id, body.priority).await {
        Ok(task) => Json(task).into_response(),
        Err(e) => error_to_response(e),
    }
}

#[derive(Deserialize)]
struct OpenDownloadBody {
    #[serde(default)]
    reveal_in_folder: bool,
}

async fn post_open_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<OpenDownloadBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let task = match state.queue.get_task(&id).await {
        Ok(t) => t,
        Err(e) => return error_to_response(e),
    };
    let Some(first_file) = task.output_files.first() else {
        return error_to_response(SocialDlError::Validation(
            "Task has no completed output file to open".into(),
        ));
    };
    let base_dir = state.config.read().await.paths.download_dir.clone();
    match open_path_in_os(
        &base_dir,
        std::path::Path::new(first_file),
        body.reveal_in_folder,
    ) {
        Ok(()) => Json(serde_json::json!({ "opened": true })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_cancel_all(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.cancel_all().await {
        Ok(count) => Json(serde_json::json!({ "cancelled": count })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_retry_failed(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.retry_failed().await {
        Ok(count) => Json(serde_json::json!({ "retried": count })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_clear_completed(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.clear_completed().await {
        Ok(count) => Json(serde_json::json!({ "cleared": count })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_clear_failed(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.queue.clear_failed().await {
        Ok(count) => Json(serde_json::json!({ "cleared": count })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_pause_queue(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    state.queue.pause_queue().await;
    Json(serde_json::json!({ "paused": true })).into_response()
}

async fn post_resume_queue(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    state.queue.resume_queue().await;
    Json(serde_json::json!({ "paused": false })).into_response()
}

async fn get_sse_events(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }

    let rx = state.queue.subscribe_events();
    let paused = state.queue.is_paused().await;
    let (active_tasks, _) = state.queue.counts().await;

    let initial = BridgeEvent::Connected {
        version: env!("CARGO_PKG_VERSION").to_string(),
        queue_paused: paused,
        active_tasks,
    };

    let init_stream = tokio_stream::once(Ok::<Event, Infallible>(
        Event::default()
            .event("bridge")
            .data(serde_json::to_string(&initial).unwrap_or_default()),
    ));

    let live_stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(evt) => serde_json::to_string(&evt)
            .ok()
            .map(|payload| Ok(Event::default().event("bridge").data(payload))),
        Err(_) => None,
    });

    let combined: std::pin::Pin<Box<dyn Stream<Item = Result<Event, Infallible>> + Send>> =
        Box::pin(init_stream.chain(live_stream));

    Sse::new(combined)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(25))
                .text("keep-alive"),
        )
        .into_response()
}

#[derive(Deserialize)]
struct HistoryQuery {
    limit: Option<usize>,
    platform: Option<String>,
}

async fn get_history(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let limit = query.limit.unwrap_or(100).clamp(1, 1000);
    match state.storage.list_history(limit) {
        Ok(mut items) => {
            if let Some(ref plat) = query.platform {
                items.retain(|h| &h.platform_id == plat);
            }
            Json(items).into_response()
        }
        Err(e) => error_to_response(e),
    }
}

async fn delete_history_by_id(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.storage.delete_history_item(&id) {
        Ok(deleted) => Json(serde_json::json!({ "deleted": deleted })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_open_history_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<OpenDownloadBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let rec = match state.storage.get_history_item(&id) {
        Ok(Some(r)) => r,
        Ok(None) => return error_to_response(SocialDlError::TaskNotFound(id.to_string())),
        Err(e) => return error_to_response(e),
    };
    let Some(first_file) = rec.output_files.first() else {
        return error_to_response(SocialDlError::Validation(
            "History record has no recorded output file".into(),
        ));
    };
    let base_dir = state.config.read().await.paths.download_dir.clone();
    match open_path_in_os(
        &base_dir,
        std::path::Path::new(first_file),
        body.reveal_in_folder,
    ) {
        Ok(()) => Json(serde_json::json!({ "opened": true })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn delete_history(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HistoryQuery>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match state.storage.clear_history(query.platform.as_deref()) {
        Ok(deleted) => Json(serde_json::json!({ "deleted": deleted })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn get_settings(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    Json(cfg).into_response()
}

async fn patch_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(mut updated): Json<AppConfig>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    if let Err(e) = updated.validate() {
        return error_to_response(e);
    }
    if let Err(e) = updated.save_atomic(&state.dirs.config_file()) {
        return error_to_response(e);
    }
    *state.config.write().await = updated.clone();
    state.inspect_cache.write().await.clear();
    state.deps.invalidate_discovery_cache();
    Json(updated).into_response()
}

#[derive(Deserialize)]
struct ImportCookiesTxtBody {
    cookies_txt: String,
}

async fn post_import_cookies_txt(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<ImportCookiesTxtBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }

    let trimmed = body.cookies_txt.trim();
    if trimmed.is_empty() {
        return error_to_response(SocialDlError::Validation(
            "cookies.txt content cannot be empty".into(),
        ));
    }

    // Verify at least one tab-separated Netscape cookie entry exists
    let valid_lines = trimmed
        .lines()
        .filter(|l| {
            let s = l.trim();
            !s.is_empty() && (!s.starts_with('#') || s.starts_with("#HttpOnly_"))
        })
        .filter(|l| l.split('\t').count() >= 7)
        .count();

    if valid_lines == 0 {
        return error_to_response(SocialDlError::Validation(
            "Invalid cookies.txt format: expected Netscape HTTP Cookie File with 7 tab-separated columns.".into(),
        ));
    }

    let _ = std::fs::create_dir_all(&state.dirs.config_dir);
    let cookie_path = state.dirs.config_dir.join("cookies.txt");

    let mut normalized = String::from("# Netscape HTTP Cookie File\n");
    for line in trimmed.lines() {
        if line
            .trim()
            .eq_ignore_ascii_case("# Netscape HTTP Cookie File")
            || line.trim().eq_ignore_ascii_case("# HTTP Cookie File")
        {
            continue;
        }
        normalized.push_str(line);
        normalized.push('\n');
    }

    if let Err(e) = std::fs::write(&cookie_path, normalized.as_bytes()) {
        return error_to_response(SocialDlError::Io(e));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&cookie_path, std::fs::Permissions::from_mode(0o600));
    }

    let mut cfg = state.config.read().await.clone();
    cfg.auth.cookie_policy = CookiePolicy::CookieFile;
    cfg.auth.cookie_file_path = Some(cookie_path.to_string_lossy().to_string());
    if let Err(e) = cfg.save_atomic(&state.dirs.config_file()) {
        return error_to_response(e);
    }
    *state.config.write().await = cfg.clone();
    state.inspect_cache.write().await.clear();

    Json(serde_json::json!({
        "saved": true,
        "entries": valid_lines,
        "cookie_file_path": cookie_path.to_string_lossy(),
        "settings": cfg,
    }))
    .into_response()
}

async fn get_export_settings(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    Json(cfg).into_response()
}

async fn post_import_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(mut imported): Json<AppConfig>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    if let Err(e) = imported.validate() {
        return error_to_response(e);
    }
    if let Err(e) = imported.save_atomic(&state.dirs.config_file()) {
        return error_to_response(e);
    }
    *state.config.write().await = imported.clone();
    Json(imported).into_response()
}

async fn get_diagnostics(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let cfg = state.config.read().await.clone();
    let deps = state.deps.discover_all(&cfg).await;
    let paused = state.queue.is_paused().await;
    let (active, queued) = state.queue.counts().await;
    let paired_count = state
        .storage
        .list_paired_clients()
        .map(|v| v.into_iter().filter(|c| !c.revoked).count())
        .unwrap_or(0);

    let report = build_diagnostic_report(
        &state.dirs,
        &cfg,
        paused,
        active,
        queued,
        paired_count,
        deps,
    );
    Json(report).into_response()
}

async fn post_open_downloads_dir(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let dl_dir = state.config.read().await.paths.download_dir.clone();
    let _ = std::fs::create_dir_all(&dl_dir);
    match open_path_in_os(&dl_dir, &dl_dir, false) {
        Ok(()) => Json(serde_json::json!({ "opened": true })).into_response(),
        Err(e) => error_to_response(e),
    }
}

#[derive(Deserialize)]
struct AutostartBody {
    enabled: bool,
}

async fn post_set_autostart(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<AutostartBody>,
) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    match set_autostart_enabled(body.enabled) {
        Ok(()) => Json(serde_json::json!({ "autostart_enabled": body.enabled })).into_response(),
        Err(e) => error_to_response(e),
    }
}

async fn post_shutdown(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(e) = extract_and_verify_bearer(&state, &headers) {
        return error_to_response(e);
    }
    let _ = state.queue.cancel_all().await;
    let _ = state.shutdown_tx.send(true);
    Json(serde_json::json!({ "shutting_down": true })).into_response()
}

/// Spawns a calm background task that checks for dependency updates when idle and optionally
/// auto-updates SocialDL-managed tools (`auto_update_managed = true`) without disturbing user installs.
pub fn spawn_background_update_monitor(state: Arc<AppState>) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(6)).await;
        let mut interval = tokio::time::interval(Duration::from_secs(12 * 3600));

        loop {
            interval.tick().await;
            let cfg = state.config.read().await.clone();
            if !cfg.dependencies.auto_check_updates {
                continue;
            }

            // Only check when idle (zero active downloads)
            let (active, _) = state.queue.counts().await;
            if active > 0 {
                continue;
            }

            let updates = state.deps.check_for_updates(&cfg).await;
            *state.cached_updates.write().await = updates.clone();

            if cfg.dependencies.auto_update_managed {
                let discovered = state.deps.discover_all(&cfg).await;
                for upd in &updates {
                    if upd.tool == "ffprobe" || !upd.update_available || !upd.can_auto_install {
                        continue;
                    }
                    let is_managed = discovered
                        .iter()
                        .find(|d| d.name == upd.tool)
                        .and_then(|d| d.source)
                        .map(|s| {
                            matches!(
                                s,
                                DependencySource::ManagedBySocialDl | DependencySource::PortableDir
                            )
                        })
                        .unwrap_or(false);

                    if is_managed {
                        let q = Arc::clone(&state.queue);
                        let t_name = upd.tool.clone();
                        let _ = state
                            .deps
                            .install_or_update(
                                &upd.tool,
                                cfg.dependencies.update_channel,
                                move |stage, pct| {
                                    q.emit_event(BridgeEvent::DependencyProgress {
                                        name: t_name.clone(),
                                        stage: stage.to_string(),
                                        percent: pct,
                                    });
                                },
                            )
                            .await;
                    }
                }
                *state.cached_updates.write().await = state.deps.check_for_updates(&cfg).await;
            }
        }
    });
}
