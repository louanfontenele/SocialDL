use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use socialdl_core::config::{AppConfig, AppDirectories, PROTOCOL_VERSION};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::DependencyInfo;
use socialdl_core::security::ensure_path_within_base;
use std::path::Path;
use std::process::Stdio;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeLockInfo {
    pub pid: u32,
    pub host: String,
    pub port: u16,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanitizedDiagnosticReport {
    pub generated_at: DateTime<Utc>,
    pub bridge_version: String,
    pub protocol_version: String,
    pub os: String,
    pub arch: String,
    pub portable_mode: bool,
    pub listen_address: String,
    pub ipv6_enabled: bool,
    pub download_dir: String,
    pub download_dir_writable: bool,
    pub autostart_enabled: bool,
    pub private_mode: bool,
    pub queue_paused: bool,
    pub active_tasks: usize,
    pub queued_tasks: usize,
    pub paired_clients_count: usize,
    pub cookie_policy: String,
    pub dependencies: Vec<DependencyInfo>,
}

pub struct SingleInstanceGuard {
    lock_path: std::path::PathBuf,
}

impl SingleInstanceGuard {
    pub async fn acquire(
        dirs: &AppDirectories,
        host: &str,
        port: u16,
    ) -> Result<Self, SocialDlError> {
        let lock_path = dirs.lock_file();
        if lock_path.exists()
            && let Ok(raw) = std::fs::read_to_string(&lock_path)
            && let Ok(existing) = serde_json::from_str::<BridgeLockInfo>(&raw)
        {
            // Probe whether the existing bridge process is actively listening on loopback
            let probe_addr = format!("{}:{}", existing.host, existing.port);
            if let Ok(Ok(_stream)) = tokio::time::timeout(
                std::time::Duration::from_millis(500),
                tokio::net::TcpStream::connect(&probe_addr),
            )
            .await
            {
                return Err(SocialDlError::Config(format!(
                    "SocialDL Bridge is already running (PID {} on {}:{}). Stop it with `socialdl stop` before starting another instance.",
                    existing.pid, existing.host, existing.port
                )));
            }
        }

        let info = BridgeLockInfo {
            pid: std::process::id(),
            host: host.to_string(),
            port,
            started_at: Utc::now(),
        };
        let json = serde_json::to_string_pretty(&info)
            .map_err(|e| SocialDlError::Config(format!("Lockfile serialize error: {e}")))?;
        std::fs::write(&lock_path, json)?;

        Ok(Self { lock_path })
    }

    pub fn read_existing(dirs: &AppDirectories) -> Option<BridgeLockInfo> {
        let raw = std::fs::read_to_string(dirs.lock_file()).ok()?;
        serde_json::from_str(&raw).ok()
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.lock_path);
    }
}

/// Checks whether a directory can be created and written to by the current user.
pub fn check_directory_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".socialdl_write_probe_{}", std::process::id()));
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Opens the downloaded file or reveals its containing folder using native OS mechanisms,
/// strictly verifying that the target path resides within the authorized download root.
pub fn open_path_in_os(
    authorized_base_dir: &Path,
    target_path: &Path,
    reveal_in_folder: bool,
) -> Result<(), SocialDlError> {
    std::fs::create_dir_all(authorized_base_dir)?;
    ensure_path_within_base(authorized_base_dir, target_path)?;

    if !target_path.exists() {
        return Err(SocialDlError::Validation(format!(
            "Target path '{}' no longer exists on disk",
            target_path.display()
        )));
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("explorer.exe");
        if reveal_in_folder && target_path.is_file() {
            cmd.arg(format!("/select,{}", target_path.display()));
        } else {
            cmd.arg(target_path);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if reveal_in_folder && target_path.is_file() {
            cmd.arg("-R");
        }
        cmd.arg(target_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let open_target = if reveal_in_folder && target_path.is_file() {
            target_path.parent().unwrap_or(authorized_base_dir)
        } else {
            target_path
        };
        std::process::Command::new("xdg-open")
            .arg(open_target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
    }

    Ok(())
}

/// Configures or removes optional non-admin OS user autostart for the headless bridge.
pub fn set_autostart_enabled(enable: bool) -> Result<(), SocialDlError> {
    let exe = std::env::current_exe()?;

    #[cfg(target_os = "windows")]
    {
        let status = if enable {
            let cmd_val = format!("\"{}\" serve", exe.display());
            std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "SocialDL",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &cmd_val,
                    "/f",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
        } else {
            std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "SocialDL",
                    "/f",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
        };
        if enable && !status.success() {
            return Err(SocialDlError::Config(
                "Failed registering Windows HKCU Run autostart entry".into(),
            ));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let agents_dir = std::path::PathBuf::from(home)
                .join("Library")
                .join("LaunchAgents");
            let plist_path = agents_dir.join("io.socialdl.bridge.plist");
            if enable {
                std::fs::create_dir_all(&agents_dir)?;
                let plist = format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>io.socialdl.bridge</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>serve</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#,
                    exe.display()
                );
                std::fs::write(&plist_path, plist)?;
            } else if plist_path.exists() {
                let _ = std::fs::remove_file(&plist_path);
            }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            });
        if let Some(cfg_root) = xdg_config {
            let autostart_dir = cfg_root.join("autostart");
            let desktop_file = autostart_dir.join("socialdl.desktop");
            if enable {
                std::fs::create_dir_all(&autostart_dir)?;
                let entry = format!(
                    "[Desktop Entry]\nType=Application\nName=SocialDL Bridge\nComment=Local SocialDL Media Bridge\nExec=\"{}\" serve\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                    exe.display()
                );
                std::fs::write(&desktop_file, entry)?;
            } else if desktop_file.exists() {
                let _ = std::fs::remove_file(&desktop_file);
            }
        }
    }

    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "SocialDL",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|h| {
                std::path::PathBuf::from(h)
                    .join("Library/LaunchAgents/io.socialdl.bridge.plist")
                    .exists()
            })
            .unwrap_or(false)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            });
        xdg_config
            .map(|c| c.join("autostart/socialdl.desktop").exists())
            .unwrap_or(false)
    }
}

pub fn build_diagnostic_report(
    dirs: &AppDirectories,
    config: &AppConfig,
    queue_paused: bool,
    active_tasks: usize,
    queued_tasks: usize,
    paired_clients_count: usize,
    dependencies: Vec<DependencyInfo>,
) -> SanitizedDiagnosticReport {
    SanitizedDiagnosticReport {
        generated_at: Utc::now(),
        bridge_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: PROTOCOL_VERSION.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        portable_mode: dirs.portable,
        listen_address: format!("{}:{}", config.network.host, config.network.port),
        ipv6_enabled: config.network.enable_ipv6_loopback,
        download_dir: config.paths.download_dir.to_string_lossy().to_string(),
        download_dir_writable: check_directory_writable(&config.paths.download_dir),
        autostart_enabled: is_autostart_enabled(),
        private_mode: config.ui.private_mode,
        queue_paused,
        active_tasks,
        queued_tasks,
        paired_clients_count,
        cookie_policy: format!("{:?}", config.auth.cookie_policy),
        dependencies,
    }
}
