mod installer;
mod tray;

use clap::{Parser, Subcommand};
use socialdl_core::config::{AppConfig, AppDirectories, UpdateChannel};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::{DownloadMode, DownloadPreferences};
use socialdl_core::platforms::PlatformRegistry;
use socialdl_core::storage::Storage;
use socialdl_engines::EngineRouter;
use socialdl_engines::deps::{DependencyManager, MANAGED_TOOLS};
use socialdl_engines::traits::EngineDownloadContext;
use socialdl_server::run_bridge_server;
use socialdl_server::system::{
    SingleInstanceGuard, build_diagnostic_report, open_path_in_os, set_autostart_enabled,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "socialdl",
    version,
    about = "SocialDL - Universal local-first social media downloader bridge & CLI"
)]
struct Cli {
    /// Force portable mode (stores config, SQLite DB, and managed tools beside the executable)
    #[arg(long, global = true)]
    portable: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the local Bridge with a native System Tray icon (default when launched without arguments)
    Tray {
        /// Override loopback bind port
        #[arg(short, long)]
        port: Option<u16>,
    },
    /// Install SocialDL Bridge to user bin, enable System Tray login autostart, and launch in background
    Install,
    /// Stop SocialDL Bridge, disable OS login autostart, and remove user-installed binary
    Uninstall,
    /// Start the local loopback Rust Bridge service in foreground terminal / headless mode
    Serve {
        /// Override loopback bind port
        #[arg(short, long)]
        port: Option<u16>,
        /// Enable quiet headless logging without startup banner
        #[arg(long)]
        quiet: bool,
    },
    /// Stop a currently running local SocialDL Bridge instance
    Stop,
    /// Query status of the local SocialDL Bridge service
    Status,
    /// Generate a temporary single-use pairing code for Violentmonkey / Tampermonkey
    Pair {
        /// Validity window in seconds (default: 300)
        #[arg(long, default_value_t = 300)]
        ttl: i64,
    },
    /// List or revoke paired browser Userscript tokens
    Revoke {
        /// Client UUID to revoke, or "all" to revoke all paired clients
        #[arg(default_value = "all")]
        target: String,
    },
    /// Manage external dependencies (yt-dlp, ffmpeg, ffprobe, gallery-dl, deno)
    Deps {
        #[command(subcommand)]
        action: Option<DepsAction>,
    },
    /// Inspect a social media URL and print available formats & direct stream URLs
    Inspect {
        /// Authorized social media post URL
        url: String,
        /// Output raw JSON
        #[arg(long)]
        json: bool,
    },
    /// Download media from an authorized social media URL directly via CLI
    Download {
        /// Authorized social media post URL
        url: String,
        /// Download audio only
        #[arg(long)]
        audio: bool,
        /// Maximum video resolution tier (e.g. 2160, 1440, 1080, 720, 480)
        #[arg(long)]
        max_height: Option<u32>,
        /// Maximum video frame rate (e.g. 60, 30)
        #[arg(long)]
        max_fps: Option<u32>,
    },
    /// Configure local port, download folder, auto-update, or OS autostart
    Config {
        /// Set local loopback listen port
        #[arg(long)]
        port: Option<u16>,
        /// Set root downloads directory
        #[arg(long)]
        download_dir: Option<PathBuf>,
        /// Enable or disable automatic updates of SocialDL-managed tools
        #[arg(long)]
        auto_update_deps: Option<bool>,
        /// Enable or disable OS user login autostart
        #[arg(long)]
        autostart: Option<bool>,
    },
    /// Run comprehensive local diagnostics (dependencies, disk permissions, port, protocol)
    Doctor {
        /// Export sanitized JSON diagnostic report
        #[arg(long)]
        json: bool,
    },
    /// Open the configured SocialDL downloads folder in the OS file manager
    OpenDir,
    /// Display version and platform target metadata
    Version,
}

#[derive(Subcommand)]
enum DepsAction {
    /// Discover installed tools and check versions
    List,
    /// Check official GitHub releases for available dependency updates
    Check,
    /// Download, verify SHA-256 checksum, and install a portable dependency (or "all")
    Install {
        /// Tool name: yt-dlp, ffmpeg, gallery-dl, deno, or all
        #[arg(default_value = "all")]
        tool: String,
        /// Use nightly channel when supported (e.g. yt-dlp)
        #[arg(long)]
        nightly: bool,
    },
    /// Update SocialDL-managed dependencies with SHA-256 verification and atomic rollback
    Update {
        /// Tool name or "all"
        #[arg(default_value = "all")]
        tool: String,
    },
}

fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();

    let cli = Cli::parse();
    if let Err(err) = dispatch_entry(cli) {
        let exp = err.explain();
        eprintln!("Error [{}]: {}", exp.code, exp.message);
        eprintln!("  Component   : {}", exp.component);
        eprintln!("  Cause       : {}", exp.possible_cause);
        eprintln!("  How to fix  : {}", exp.remediation);
        std::process::exit(1);
    }
}

fn dispatch_entry(cli: Cli) -> Result<(), SocialDlError> {
    let dirs = AppDirectories::resolve(cli.portable)?;
    let mut config = AppConfig::load_or_create(&dirs)?;
    let storage = Arc::new(Storage::open(&dirs.database_file())?);

    let explicit_tray = matches!(cli.command, Some(Commands::Tray { .. }));
    let cmd = cli.command.unwrap_or(Commands::Tray { port: None });

    match cmd {
        Commands::Tray { port } => {
            if let Some(p) = port {
                config.network.port = p;
                config.validate()?;
            }
            if !explicit_tray {
                println!(
                    "Starting SocialDL Local Bridge v{} with System Tray on http://{}:{} ...",
                    env!("CARGO_PKG_VERSION"),
                    config.network.host,
                    config.network.port
                );
                println!(
                    "(Tip: Run `socialdl install` once to install permanently in System Tray at login.)"
                );
            }
            tray::run_tray_daemon(dirs, config, storage, explicit_tray)
        }
        Commands::Install => {
            let installed_path = installer::install_user_tray_service(&dirs, &config, &storage)?;
            println!("============================================================");
            println!(
                "  SocialDL Bridge v{} Installed & Running in System Tray!",
                env!("CARGO_PKG_VERSION")
            );
            println!("============================================================");
            println!("  Installed Binary : {}", installed_path.display());
            println!(
                "  Loopback API     : http://{}:{}",
                config.network.host, config.network.port
            );
            println!("  Login Autostart  : Enabled (System Tray)");
            let paired = storage
                .list_paired_clients()
                .map(|c| c.into_iter().filter(|x| !x.revoked).count())
                .unwrap_or(0);
            if paired == 0
                && let Ok(code) = storage.issue_pairing_code(600)
            {
                println!("------------------------------------------------------------");
                println!("  FIRST-TIME PAIRING CODE (valid for 10 minutes):");
                println!("  >>>  {}  <<<", code.code);
                println!("  (Or right-click the SocialDL System Tray icon anytime!)");
            }
            println!("============================================================");
            Ok(())
        }
        Commands::Uninstall => {
            installer::uninstall_user_tray_service(&dirs, &config, &storage)?;
            println!(
                "SocialDL Bridge has been stopped, removed from login autostart, and uninstalled."
            );
            println!(
                "(Your downloaded media files in '{}' were preserved.)",
                config.paths.download_dir.display()
            );
            Ok(())
        }
        other => {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            rt.block_on(run_async_cli(other, dirs, config, storage))
        }
    }
}

async fn run_async_cli(
    cmd: Commands,
    dirs: AppDirectories,
    mut config: AppConfig,
    storage: Arc<Storage>,
) -> Result<(), SocialDlError> {
    match cmd {
        Commands::Tray { .. } | Commands::Install | Commands::Uninstall => unreachable!(),
        Commands::Serve { port, quiet } => {
            if let Some(p) = port {
                config.network.port = p;
                config.validate()?;
            }
            run_bridge_server(dirs, config, storage, !quiet).await?;
        }
        Commands::Status => {
            let host = if config.network.host == "localhost" {
                "127.0.0.1"
            } else {
                &config.network.host
            };
            let url = format!("http://{}:{}/api/v1/health", host, config.network.port);
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(2))
                .build()
                .unwrap();
            match client.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    let body: serde_json::Value = resp.json().await.unwrap_or_default();
                    println!(
                        "SocialDL Bridge is RUNNING on http://{}:{} (v{}, protocol {})",
                        host,
                        config.network.port,
                        body["bridge_version"].as_str().unwrap_or("unknown"),
                        body["protocol_version"].as_str().unwrap_or("1.0")
                    );
                }
                _ => {
                    println!(
                        "SocialDL Bridge is STOPPED (configured endpoint: http://{}:{})",
                        host, config.network.port
                    );
                }
            }
        }
        Commands::Stop => {
            let lock = SingleInstanceGuard::read_existing(&dirs);
            let (host, port) = lock
                .as_ref()
                .map(|l| (l.host.clone(), l.port))
                .unwrap_or_else(|| ("127.0.0.1".into(), config.network.port));

            // Mint temporary internal CLI token to trigger clean authenticated shutdown, then revoke immediately
            let pairing = storage.issue_pairing_code(60)?;
            let (temp_token, client_rec) =
                storage.redeem_pairing_code(&pairing.code, "SocialDL Local CLI Stop", None)?;

            let http = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(3))
                .build()
                .unwrap();
            let res = http
                .post(format!("http://{host}:{port}/api/v1/system/shutdown"))
                .header("Authorization", format!("Bearer {temp_token}"))
                .send()
                .await;

            let _ = storage.revoke_client(&client_rec.id);

            match res {
                Ok(r) if r.status().is_success() => {
                    println!("Sent graceful shutdown signal to SocialDL Bridge on {host}:{port}.");
                }
                _ => {
                    println!("No active SocialDL Bridge responded on {host}:{port}.");
                }
            }
        }
        Commands::Pair { ttl } => {
            let issued = storage.issue_pairing_code(ttl)?;
            println!("====================================================");
            println!("  SocialDL One-Time Pairing Code:  {}", issued.code);
            println!(
                "  Expires at (UTC)              :  {}",
                issued.expires_at.format("%Y-%m-%d %H:%M:%S UTC")
            );
            println!("====================================================");
            println!(
                "Open any supported social platform in your browser, click the SocialDL icon, and enter this code."
            );
        }
        Commands::Revoke { target } => {
            if target == "list" {
                let clients = storage.list_paired_clients()?;
                if clients.is_empty() {
                    println!("No paired browser clients registered.");
                } else {
                    for c in clients {
                        println!(
                            "{} | {:<24} | {:<10} | created {}",
                            c.id,
                            c.client_name,
                            if c.revoked { "REVOKED" } else { "ACTIVE" },
                            c.created_at.format("%Y-%m-%d %H:%M")
                        );
                    }
                }
            } else {
                let count = storage.revoke_client(&target)?;
                println!("Revoked {count} paired client token(s).");
            }
        }
        Commands::Deps { action } => {
            let deps_mgr = DependencyManager::new(dirs.clone())?;
            match action.unwrap_or(DepsAction::List) {
                DepsAction::List => {
                    let list = deps_mgr.discover_all(&config).await;
                    for d in list {
                        println!(
                            "{:<12} | {:<10} | {:<18} | {}",
                            d.name,
                            if d.available { "INSTALLED" } else { "MISSING" },
                            d.version.as_deref().unwrap_or("-"),
                            d.selected_path
                                .as_deref()
                                .or(d.notes.as_deref())
                                .unwrap_or("-")
                        );
                    }
                }
                DepsAction::Check => {
                    println!("Checking official releases for updates...");
                    let updates = deps_mgr.check_for_updates(&config).await;
                    for u in updates {
                        let status = if u.update_available {
                            "UPDATE AVAILABLE"
                        } else if u.installed_version.is_some() {
                            "UP TO DATE"
                        } else {
                            "NOT INSTALLED"
                        };
                        println!(
                            "{:<12} | {:<16} | installed: {:<14} | latest: {}",
                            u.tool,
                            status,
                            u.installed_version.as_deref().unwrap_or("-"),
                            u.latest_version.as_deref().unwrap_or("-")
                        );
                    }
                }
                DepsAction::Install { tool, nightly } => {
                    let channel = if nightly {
                        UpdateChannel::Nightly
                    } else {
                        config.dependencies.update_channel
                    };
                    let targets: Vec<&str> = if tool == "all" {
                        vec!["yt-dlp", "ffmpeg", "gallery-dl", "deno"]
                    } else {
                        vec![tool.as_str()]
                    };
                    for t in targets {
                        if !MANAGED_TOOLS.contains(&t) {
                            return Err(SocialDlError::Validation(format!("Unknown tool '{t}'")));
                        }
                        println!("Installing/verifying {t}...");
                        match deps_mgr
                            .install_or_update(t, channel, |stage, pct| {
                                if let Some(p) = pct {
                                    println!("  [{t}] {stage} ({p:.0}%)");
                                } else {
                                    println!("  [{t}] {stage}");
                                }
                            })
                            .await
                        {
                            Ok(res) => println!(
                                "Installed {} v{} -> {} (SHA-256 verified)",
                                res.tool, res.version, res.installed_path
                            ),
                            Err(e) => eprintln!("Skipped/Failed {t}: {e}"),
                        }
                    }
                }
                DepsAction::Update { tool } => {
                    let targets: Vec<String> = if tool == "all" {
                        deps_mgr
                            .check_for_updates(&config)
                            .await
                            .into_iter()
                            .filter(|u| {
                                u.update_available && u.can_auto_install && u.tool != "ffprobe"
                            })
                            .map(|u| u.tool)
                            .collect()
                    } else {
                        vec![tool]
                    };

                    if targets.is_empty() {
                        println!("All installed dependencies are already up to date.");
                    } else {
                        for t in targets {
                            let res = deps_mgr
                                .install_or_update(
                                    &t,
                                    config.dependencies.update_channel,
                                    |stage, _| println!("  [{t}] {stage}"),
                                )
                                .await?;
                            println!("Updated {} -> v{}", res.tool, res.version);
                        }
                    }
                }
            }
        }
        Commands::Inspect { url, json } => {
            let validated = PlatformRegistry::validate_url(&url)?;
            let deps = Arc::new(DependencyManager::new(dirs)?);
            let router = EngineRouter::new(deps)?;
            let info = router.inspect(&validated, &config).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&info).unwrap());
            } else {
                println!("Title        : {}", info.title);
                println!("Platform     : {}", info.platform_name);
                println!(
                    "Author       : {}",
                    info.author.as_deref().unwrap_or("unknown")
                );
                println!("Canonical URL: {}", info.canonical_url);
                println!("Engine       : {}", info.engine_used.as_str());
                println!("Formats      : {}", info.formats.len());
                if !info.quality_options.is_empty() {
                    let labels: Vec<String> = info
                        .quality_options
                        .iter()
                        .map(|q| match &q.badge {
                            Some(b) => format!("{} ({b})", q.label),
                            None => q.label.clone(),
                        })
                        .collect();
                    println!("Qualities    : {}", labels.join(", "));
                }
                println!("Direct URLs  : {}", info.direct_urls.len());
                for d in info.direct_urls.iter().take(5) {
                    println!("  - [{}] {} -> {}", d.id, d.label, d.url);
                }
            }
        }
        Commands::Download {
            url,
            audio,
            max_height,
            max_fps,
        } => {
            let validated = PlatformRegistry::validate_url(&url)?;
            let deps = Arc::new(DependencyManager::new(dirs.clone())?);
            let router = EngineRouter::new(deps)?;
            let prefs = DownloadPreferences {
                mode: if audio {
                    DownloadMode::Audio
                } else {
                    DownloadMode::Auto
                },
                max_height,
                max_fps,
                ..config.defaults.clone()
            };
            let (_tx, rx) = watch::channel(false);
            let ctx = EngineDownloadContext {
                task_id: uuid::Uuid::new_v4().to_string(),
                url: validated,
                preferences: prefs,
                fallback_media_url: None,
                title_hint: None,
                author_hint: None,
                staging_dir: dirs.temp_dir.join("cli-download"),
                final_base_dir: config.paths.download_dir.clone(),
                subdir_template: config
                    .paths
                    .organization
                    .subdir_template(&config.paths.custom_subdir_template),
                filename_template: config.paths.filename_template.clone(),
                timeout_seconds: config.queue.task_timeout_seconds,
                cancel_rx: rx,
                on_progress: Arc::new(|state, prog| {
                    println!(
                        "[{:<11}] {:>5.1}% - {}",
                        state.as_str(),
                        prog.percent,
                        prog.stage_label
                    );
                }),
            };
            let out = router.download(ctx, &config).await?;
            println!("Download finished ({}):", out.engine_used.as_str());
            for f in out.output_files {
                println!("  -> {}", f.display());
            }
        }
        Commands::Config {
            port,
            download_dir,
            auto_update_deps,
            autostart,
        } => {
            let mut changed = false;
            if let Some(p) = port {
                config.network.port = p;
                changed = true;
            }
            if let Some(dir) = download_dir {
                config.paths.download_dir = dir;
                changed = true;
            }
            if let Some(auto_up) = auto_update_deps {
                config.dependencies.auto_update_managed = auto_up;
                changed = true;
            }
            if let Some(auto_start) = autostart {
                set_autostart_enabled(auto_start)?;
                println!("OS autostart set to: {auto_start}");
            }
            if changed {
                config.validate()?;
                config.save_atomic(&dirs.config_file())?;
                println!("Saved configuration to {}", dirs.config_file().display());
            } else if autostart.is_none() {
                println!("Config file : {}", dirs.config_file().display());
                println!(
                    "Listen      : {}:{}",
                    config.network.host, config.network.port
                );
                println!("Downloads   : {}", config.paths.download_dir.display());
                println!("Auto-Update : {}", config.dependencies.auto_update_managed);
            }
        }
        Commands::Doctor { json } => {
            let deps = DependencyManager::new(dirs.clone())?
                .discover_all(&config)
                .await;
            let paired = storage
                .list_paired_clients()
                .map(|c| c.into_iter().filter(|x| !x.revoked).count())
                .unwrap_or(0);
            let report = build_diagnostic_report(&dirs, &config, false, 0, 0, paired, deps);
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!("SocialDL Diagnostics Report");
                println!("  Bridge Version : {}", report.bridge_version);
                println!("  Protocol       : {}", report.protocol_version);
                println!("  OS / Arch      : {} / {}", report.os, report.arch);
                println!("  Portable Mode  : {}", report.portable_mode);
                println!("  Listen Address : {}", report.listen_address);
                println!(
                    "  Download Dir   : {} (writable: {})",
                    report.download_dir, report.download_dir_writable
                );
                println!("  Autostart      : {}", report.autostart_enabled);
                println!("  Paired Clients : {}", report.paired_clients_count);
                for d in report.dependencies {
                    println!(
                        "  Dependency {:<11}: {} ({})",
                        d.name,
                        if d.available { "OK" } else { "MISSING" },
                        d.version.as_deref().unwrap_or("n/a")
                    );
                }
            }
        }
        Commands::OpenDir => {
            std::fs::create_dir_all(&config.paths.download_dir)?;
            open_path_in_os(
                &config.paths.download_dir,
                &config.paths.download_dir,
                false,
            )?;
            println!("Opened {}", config.paths.download_dir.display());
        }
        Commands::Version => {
            println!(
                "socialdl {} ({}/{})",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            );
        }
    }

    Ok(())
}
