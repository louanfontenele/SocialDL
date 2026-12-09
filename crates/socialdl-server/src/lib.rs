pub mod api;
pub mod queue;
pub mod security_mw;
pub mod system;

use crate::api::{build_router, spawn_background_update_monitor};
use crate::queue::QueueManager;
use crate::security_mw::SlidingRateLimiter;
use crate::system::SingleInstanceGuard;
use socialdl_core::config::{AppConfig, AppDirectories};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{BridgeEvent, MediaInspection};
use socialdl_core::security::ensure_loopback_bind;
use socialdl_core::storage::Storage;
use socialdl_engines::EngineRouter;
use socialdl_engines::deps::{DependencyManager, UpdateCheckSummary};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpListener;
use tokio::sync::{RwLock, broadcast, watch};

pub struct AppState {
    pub dirs: AppDirectories,
    pub config: Arc<RwLock<AppConfig>>,
    pub storage: Arc<Storage>,
    pub deps: Arc<DependencyManager>,
    pub router: Arc<EngineRouter>,
    pub queue: Arc<QueueManager>,
    pub rate_limiter: SlidingRateLimiter,
    pub cached_updates: RwLock<Vec<UpdateCheckSummary>>,
    pub inspect_cache: RwLock<HashMap<String, (Instant, MediaInspection)>>,
    pub inspect_locks: RwLock<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub listen_port: u16,
    pub shutdown_tx: watch::Sender<bool>,
}

impl AppState {
    pub fn new(
        dirs: AppDirectories,
        config: AppConfig,
        storage: Arc<Storage>,
        deps: Arc<DependencyManager>,
        router: Arc<EngineRouter>,
        listen_port: u16,
    ) -> Result<(Arc<Self>, watch::Receiver<bool>), SocialDlError> {
        let (event_tx, _) = broadcast::channel::<BridgeEvent>(256);
        let config_lock = Arc::new(RwLock::new(config));
        let queue = QueueManager::new(
            dirs.clone(),
            Arc::clone(&config_lock),
            Arc::clone(&storage),
            Arc::clone(&router),
            event_tx,
        )?;
        queue.start_retry_watchdog();

        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let state = Arc::new(Self {
            dirs,
            config: config_lock,
            storage,
            deps,
            router,
            queue,
            rate_limiter: SlidingRateLimiter::new(),
            cached_updates: RwLock::new(Vec::new()),
            inspect_cache: RwLock::new(HashMap::new()),
            inspect_locks: RwLock::new(HashMap::new()),
            listen_port,
            shutdown_tx,
        });

        Ok((state, shutdown_rx))
    }
}

pub struct RunningBridge {
    pub state: Arc<AppState>,
    pub bound_addr: SocketAddr,
}

/// Starts the local loopback SocialDL Bridge service and runs until Ctrl+C or `/api/v1/system/shutdown`.
pub async fn run_bridge_server(
    dirs: AppDirectories,
    config: AppConfig,
    storage: Arc<Storage>,
    print_banner: bool,
) -> Result<(), SocialDlError> {
    let host_ip = if config.network.host == "localhost" {
        "127.0.0.1"
    } else {
        config.network.host.as_str()
    };
    let sock_addr: SocketAddr = format!("{}:{}", host_ip, config.network.port)
        .parse()
        .map_err(|e| SocialDlError::Config(format!("Invalid bind socket address: {e}")))?;

    ensure_loopback_bind(&sock_addr)?;

    let _instance_guard = SingleInstanceGuard::acquire(&dirs, host_ip, config.network.port).await?;

    let listener = TcpListener::bind(sock_addr).await.map_err(|e| {
        SocialDlError::Config(format!(
            "Port {} on {} is already occupied or unavailable ({e}). Run `socialdl config --port <PORT>` to pick another port.",
            config.network.port, host_ip
        ))
    })?;
    let bound_addr = listener.local_addr()?;

    let deps = Arc::new(DependencyManager::new(dirs.clone())?);
    let router = Arc::new(EngineRouter::new(Arc::clone(&deps))?);
    let enable_ipv6 = config.network.enable_ipv6_loopback && bound_addr.is_ipv4();

    let (state, mut shutdown_rx) = AppState::new(
        dirs.clone(),
        config.clone(),
        Arc::clone(&storage),
        Arc::clone(&deps),
        Arc::clone(&router),
        bound_addr.port(),
    )?;

    spawn_background_update_monitor(Arc::clone(&state));

    if print_banner {
        let active_clients = storage
            .list_paired_clients()
            .map(|c| c.into_iter().filter(|x| !x.revoked).count())
            .unwrap_or(0);

        println!("============================================================");
        println!(
            "  SocialDL Local Bridge v{} ({}/{})",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        println!("============================================================");
        println!("  Listen Address : http://{bound_addr}");
        println!(
            "  Mode           : {}",
            if dirs.portable {
                "Portable"
            } else {
                "Standard User"
            }
        );
        println!("  Downloads Dir  : {}", config.paths.download_dir.display());
        println!("  Paired Clients : {active_clients}");

        let discovered = deps.discover_all(&config).await;
        println!("  Dependencies   :");
        for d in &discovered {
            match (&d.version, d.available) {
                (Some(v), true) => println!("    [OK] {:<11} v{}", d.name, v),
                (_, false) => println!(
                    "    [--] {:<11} missing (install via UI or `socialdl deps install {}`)",
                    d.name, d.name
                ),
                _ => println!("    [OK] {:<11} available", d.name),
            }
        }

        if active_clients == 0
            && let Ok(code) = storage.issue_pairing_code(600)
        {
            println!("------------------------------------------------------------");
            println!("  FIRST-TIME PAIRING CODE (valid for 10 minutes):");
            println!("  >>>  {}  <<<", code.code);
            println!("  Enter this code in the SocialDL browser panel to pair.");
            println!("  (Run `socialdl pair` anytime to generate a new code.)");
        }
        println!("============================================================");
    }

    let app = build_router(Arc::clone(&state));

    // Optional IPv6 `[::1]` companion listener when requested
    if enable_ipv6 {
        let v6_addr: SocketAddr = format!("[::1]:{}", bound_addr.port()).parse().unwrap();
        if let Ok(v6_listener) = TcpListener::bind(v6_addr).await {
            let app_v6 = app.clone();
            let mut rx_v6 = shutdown_rx.clone();
            tokio::spawn(async move {
                let _ = axum::serve(v6_listener, app_v6)
                    .with_graceful_shutdown(async move {
                        let _ = rx_v6.changed().await;
                    })
                    .await;
            });
        }
    }

    let state_cleanup = Arc::clone(&state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = shutdown_rx.changed() => {}
            }
            let _ = state_cleanup.queue.cancel_all().await;
        })
        .await
        .map_err(SocialDlError::Io)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use socialdl_core::models::{CreateDownloadRequest, DownloadPreferences, TaskState};
    use socialdl_engines::mock::MockEngine;
    use std::time::Duration;

    async fn spawn_test_server() -> (SocketAddr, Arc<AppState>, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = AppDirectories {
            portable: true,
            config_dir: tmp.path().join("config"),
            data_dir: tmp.path().join("data"),
            temp_dir: tmp.path().join("temp"),
            managed_tools_dir: tmp.path().join("tools"),
            portable_tools_dir: tmp.path().join("ptools"),
        };
        std::fs::create_dir_all(&dirs.config_dir).unwrap();
        std::fs::create_dir_all(&dirs.data_dir).unwrap();
        std::fs::create_dir_all(&dirs.temp_dir).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let mut cfg = AppConfig::default_for_dirs(&dirs);
        cfg.network.port = addr.port();
        cfg.paths.download_dir = tmp.path().join("downloads");
        cfg.dependencies.auto_check_updates = false;

        let storage = Arc::new(Storage::open_in_memory().unwrap());
        let deps = Arc::new(DependencyManager::new(dirs.clone()).unwrap());
        let mock_engine = Arc::new(MockEngine::new(15, false));
        let router =
            Arc::new(EngineRouter::with_test_engine(Arc::clone(&deps), mock_engine).unwrap());

        let (state, _rx) = AppState::new(dirs, cfg, storage, deps, router, addr.port()).unwrap();

        let app = build_router(Arc::clone(&state));
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        (addr, state, tmp)
    }

    #[tokio::test]
    async fn test_api_security_dns_rebinding_cors_csrf_and_auth() {
        let (addr, state, _tmp) = spawn_test_server().await;
        let client = reqwest::Client::new();
        let base = format!("http://{addr}");

        // 1. Health endpoint works with valid loopback Host
        let health = client
            .get(format!("{base}/api/v1/health"))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), 200);

        // 2. DNS Rebinding attack (forged Host header) MUST be blocked with 403
        let rebind = client
            .get(format!("{base}/api/v1/health"))
            .header("Host", "attacker-rebind.evil.com")
            .send()
            .await
            .unwrap();
        assert_eq!(rebind.status(), 403);

        // 3. Unauthorized cross-origin request MUST be blocked with 403
        let evil_origin = client
            .get(format!("{base}/api/v1/health"))
            .header("Origin", "https://evil-phishing.example")
            .send()
            .await
            .unwrap();
        assert_eq!(evil_origin.status(), 403);

        // 4. Authorized social media origin AND Userscript extension origins get exact CORS reflection (never '*')
        for allowed_origin in [
            "https://www.youtube.com",
            "chrome-extension://jinjaccalgkegednnccohejagnlnfdag",
            "moz-extension://12345678-1234-1234-1234-1234567890ab",
        ] {
            let ok_origin = client
                .get(format!("{base}/api/v1/health"))
                .header("Origin", allowed_origin)
                .send()
                .await
                .unwrap();
            assert_eq!(ok_origin.status(), 200);
            assert_eq!(
                ok_origin
                    .headers()
                    .get("access-control-allow-origin")
                    .unwrap()
                    .to_str()
                    .unwrap(),
                allowed_origin
            );
        }

        // 5. CSRF defense: POST with browser Origin but no X-SocialDL-Client or Authorization is rejected 403
        let csrf_post = client
            .post(format!("{base}/api/v1/pairing"))
            .header("Origin", "https://www.youtube.com")
            .json(&serde_json::json!({ "code": "ABCD-2345" }))
            .send()
            .await
            .unwrap();
        assert_eq!(csrf_post.status(), 403);

        // 6. Unauthenticated protected endpoint returns 401
        let unauth = client
            .get(format!("{base}/api/v1/downloads"))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status(), 401);

        // 7. Issue local pairing code, redeem via API, and access protected endpoints
        let code = state.storage.issue_pairing_code(300).unwrap();
        let pair_resp = client
            .post(format!("{base}/api/v1/pairing"))
            .header("Origin", "https://www.youtube.com")
            .header("X-SocialDL-Client", "violentmonkey")
            .json(&serde_json::json!({
                "code": code.code,
                "client_name": "Integration Test",
                "browser_hint": "Firefox"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(pair_resp.status(), 200);
        let pair_json: serde_json::Value = pair_resp.json().await.unwrap();
        let token = pair_json["token"].as_str().unwrap().to_string();

        // 8. Submit download and wait for completion + history persistence
        let dl_resp = client
            .post(format!("{base}/api/v1/downloads"))
            .header("Authorization", format!("Bearer {token}"))
            .json(&CreateDownloadRequest {
                url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ&si=stripme".into(),
                preferences: DownloadPreferences::default(),
                priority: 10,
                allow_duplicate: false,
                title_hint: Some("Test Video".into()),
                author_hint: None,
                fallback_media_url: None,
            })
            .send()
            .await
            .unwrap();
        assert_eq!(dl_resp.status(), 201);
        let created_task: socialdl_core::models::DownloadTask = dl_resp.json().await.unwrap();

        // Wait up to 2s for MockEngine completion
        let mut final_state = created_task.state;
        for _ in 0..30 {
            tokio::time::sleep(Duration::from_millis(40)).await;
            let check = client
                .get(format!("{base}/api/v1/downloads/{}", created_task.id))
                .header("Authorization", format!("Bearer {token}"))
                .send()
                .await
                .unwrap()
                .json::<socialdl_core::models::DownloadTask>()
                .await
                .unwrap();
            final_state = check.state;
            if final_state == TaskState::Completed {
                assert!(!check.output_files.is_empty());
                assert!(std::path::Path::new(&check.output_files[0]).exists());
                break;
            }
        }
        assert_eq!(final_state, TaskState::Completed);

        // 9. Duplicate submission of same canonical URL must be blocked when prevent_duplicates=true
        let dup_resp = client
            .post(format!("{base}/api/v1/downloads"))
            .header("Authorization", format!("Bearer {token}"))
            .json(&CreateDownloadRequest {
                url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into(),
                preferences: DownloadPreferences::default(),
                priority: 0,
                allow_duplicate: false,
                title_hint: None,
                author_hint: None,
                fallback_media_url: None,
            })
            .send()
            .await
            .unwrap();
        assert_eq!(dup_resp.status(), 400);
    }
}
