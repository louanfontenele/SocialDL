use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use socialdl_core::error::{ErrorExplanation, SocialDlError};
use socialdl_core::platforms::PlatformRegistry;
use socialdl_core::security::validate_host_header;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

use crate::AppState;

#[derive(Debug, Serialize)]
pub struct ApiErrorEnvelope {
    pub error: ErrorExplanation,
}

pub fn error_to_response(err: SocialDlError) -> Response {
    let status = match &err {
        SocialDlError::Unauthorized => StatusCode::UNAUTHORIZED,
        SocialDlError::InvalidPairingCode => StatusCode::UNAUTHORIZED,
        SocialDlError::SecurityViolation(_) => StatusCode::FORBIDDEN,
        SocialDlError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
        SocialDlError::TaskNotFound(_) => StatusCode::NOT_FOUND,
        SocialDlError::UnauthorizedUrl(_)
        | SocialDlError::UnsupportedPlatform(_)
        | SocialDlError::Validation(_) => StatusCode::BAD_REQUEST,
        SocialDlError::MissingDependency { .. } | SocialDlError::PlatformAuthRequired { .. } => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        SocialDlError::Timeout { .. } => StatusCode::GATEWAY_TIMEOUT,
        SocialDlError::EngineExecution { .. }
        | SocialDlError::Config(_)
        | SocialDlError::Storage(_)
        | SocialDlError::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };

    (
        status,
        Json(ApiErrorEnvelope {
            error: err.explain(),
        }),
    )
        .into_response()
}

pub struct SlidingRateLimiter {
    window: Duration,
    general_timestamps: Mutex<VecDeque<Instant>>,
    pairing_timestamps: Mutex<VecDeque<Instant>>,
}

impl SlidingRateLimiter {
    pub fn new() -> Self {
        Self {
            window: Duration::from_secs(60),
            general_timestamps: Mutex::new(VecDeque::with_capacity(256)),
            pairing_timestamps: Mutex::new(VecDeque::with_capacity(16)),
        }
    }

    pub async fn check_general(&self, max_per_minute: u32) -> Result<(), SocialDlError> {
        let mut q = self.general_timestamps.lock().await;
        let now = Instant::now();
        while let Some(&front) = q.front() {
            if now.duration_since(front) > self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= max_per_minute.max(600) as usize {
            return Err(SocialDlError::RateLimited);
        }
        q.push_back(now);
        Ok(())
    }

    /// Strict 6-attempts-per-minute anti-brute-force limit on `/api/v1/pairing`.
    pub async fn check_pairing(&self) -> Result<(), SocialDlError> {
        let mut q = self.pairing_timestamps.lock().await;
        let now = Instant::now();
        while let Some(&front) = q.front() {
            if now.duration_since(front) > self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= 6 {
            return Err(SocialDlError::RateLimited);
        }
        q.push_back(now);
        Ok(())
    }
}

impl Default for SlidingRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

/// Hardened outer security middleware enforcing:
/// 1. DNS rebinding protection (`Host` header validation against loopback + configured port)
/// 2. Strict CORS origin allowlist (only registered HTTPS social media origins or local loopback; never `*`)
/// 3. CSRF protection on state-mutating requests when `Origin` is present
/// 4. Global sliding-window rate limiting
/// 5. Security response headers (`X-Content-Type-Options: nosniff`, `Cache-Control: no-store`)
pub async fn security_guard_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let port = state.listen_port;
    let headers = req.headers();

    // 1. Validate Host header (DNS rebinding defense)
    let Some(host_val) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        return error_to_response(SocialDlError::SecurityViolation(
            "Missing HTTP Host header".into(),
        ));
    };
    if let Err(err) = validate_host_header(host_val, port) {
        return error_to_response(err);
    }

    // 2. Validate Origin header if present (Userscript `GM_xmlhttpRequest` or browser fetch/SSE)
    let origin_opt = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let mut approved_cors_origin: Option<HeaderValue> = None;
    if let Some(ref origin) = origin_opt
        && origin != "null"
    {
        let is_loopback_origin = *origin == format!("http://127.0.0.1:{port}")
            || *origin == format!("http://localhost:{port}")
            || *origin == format!("http://[::1]:{port}");

        // Violentmonkey, Tampermonkey, and Greasemonkey execute GM_xmlhttpRequest from their
        // privileged browser extension background context, which attaches an unspoofable
        // `chrome-extension://`, `moz-extension://`, or `safari-web-extension://` Origin header.
        let is_browser_extension_origin = origin.starts_with("chrome-extension://")
            || origin.starts_with("moz-extension://")
            || origin.starts_with("safari-web-extension://")
            || origin.starts_with("edge-extension://");

        if PlatformRegistry::is_authorized_origin(origin)
            || is_loopback_origin
            || is_browser_extension_origin
        {
            approved_cors_origin = HeaderValue::from_str(origin).ok();
        } else {
            return error_to_response(SocialDlError::SecurityViolation(format!(
                "Origin '{origin}' is not an authorized SocialDL platform"
            )));
        }
    }

    // Handle CORS preflight OPTIONS immediately without leaking internal state
    if req.method() == Method::OPTIONS {
        let mut resp = StatusCode::NO_CONTENT.into_response();
        apply_cors_and_security_headers(resp.headers_mut(), approved_cors_origin);
        return resp;
    }

    // 3. CSRF defense on mutating requests originating from a browser context:
    // Require explicit `X-SocialDL-Client` or `Authorization` header (impossible in cross-site HTML form POSTs).
    if matches!(
        *req.method(),
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    ) && origin_opt.is_some()
        && !headers.contains_key("x-socialdl-client")
        && !headers.contains_key(header::AUTHORIZATION)
    {
        return error_to_response(SocialDlError::SecurityViolation(
            "Missing X-SocialDL-Client or Authorization header (CSRF protection)".into(),
        ));
    }

    // 4. Sliding window rate limit (exempt lightweight read-only `/api/v1/health` and authenticated GET status polls)
    let is_health = req.method() == Method::GET && req.uri().path() == "/api/v1/health";
    let is_auth_get =
        req.method() == Method::GET && extract_and_verify_bearer(&state, headers).is_ok();
    if !is_health && !is_auth_get {
        let rpm = state.config.read().await.network.requests_per_minute;
        if let Err(err) = state.rate_limiter.check_general(rpm).await {
            let mut resp = error_to_response(err);
            apply_cors_and_security_headers(resp.headers_mut(), approved_cors_origin);
            return resp;
        }
    }

    let mut resp = next.run(req).await;
    apply_cors_and_security_headers(resp.headers_mut(), approved_cors_origin);
    resp
}

fn apply_cors_and_security_headers(headers: &mut HeaderMap, approved_origin: Option<HeaderValue>) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));

    if let Some(origin) = approved_origin {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST, PATCH, DELETE, OPTIONS"),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("Authorization, Content-Type, X-SocialDL-Client"),
        );
        headers.insert(
            HeaderName::from_static("access-control-allow-private-network"),
            HeaderValue::from_static("true"),
        );
    }
}

use axum::http::HeaderName;

/// Extracts and verifies the `Authorization: Bearer sdl_...` token on protected routes.
pub fn extract_and_verify_bearer(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<socialdl_core::storage::PairedClientRecord, SocialDlError> {
    let raw_auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(SocialDlError::Unauthorized)?;

    let token = raw_auth
        .strip_prefix("Bearer ")
        .or_else(|| raw_auth.strip_prefix("bearer "))
        .ok_or(SocialDlError::Unauthorized)?;

    state.storage.validate_api_token(token)
}
