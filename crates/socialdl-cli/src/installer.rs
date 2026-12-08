use crate::tray::trigger_graceful_shutdown_sync;
use socialdl_core::config::{AppConfig, AppDirectories};
use socialdl_core::error::SocialDlError;
use socialdl_core::storage::Storage;
use socialdl_server::system::set_autostart_enabled;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn default_user_install_binary_path() -> Result<PathBuf, SocialDlError> {
    #[cfg(target_os = "windows")]
    {
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| {
                SocialDlError::Config("LOCALAPPDATA environment variable is missing".into())
            })?;
        Ok(local_app_data
            .join("Programs")
            .join("SocialDL")
            .join("socialdl.exe"))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| SocialDlError::Config("HOME environment variable is missing".into()))?;
        Ok(home.join(".local").join("bin").join("socialdl"))
    }
}

/// Installs the SocialDL Bridge executable into the standard per-user bin directory
/// (no administrator/root privileges required), registers System Tray login autostart
/// across Windows, macOS, and Linux, and launches the background tray daemon immediately.
pub fn install_user_tray_service(
    dirs: &AppDirectories,
    config: &AppConfig,
    storage: &Storage,
) -> Result<PathBuf, SocialDlError> {
    let current_exe = std::env::current_exe()?;
    let target_exe = default_user_install_binary_path()?;

    // Stop any running instance gracefully so the binary can be updated cleanly on Windows
    trigger_graceful_shutdown_sync(dirs, storage, config.network.port);
    std::thread::sleep(std::time::Duration::from_millis(450));

    if let Some(parent) = target_exe.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let same_file = std::fs::canonicalize(&current_exe)
        .ok()
        .zip(std::fs::canonicalize(&target_exe).ok())
        .map(|(a, b)| a == b)
        .unwrap_or(false);

    if !same_file {
        std::fs::copy(&current_exe, &target_exe)?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&target_exe, std::fs::Permissions::from_mode(0o755))?;
    }

    register_installed_autostart(&target_exe)?;

    #[cfg(target_os = "windows")]
    if let Some(bin_dir) = target_exe.parent() {
        let _ = ensure_windows_user_path_contains(bin_dir);
    }

    #[cfg(target_os = "linux")]
    let _ = write_linux_app_menu_desktop_file(&target_exe);

    spawn_detached_tray_process(&target_exe)?;

    Ok(target_exe)
}

/// Stops any running SocialDL Bridge instance, removes OS login autostart entries,
/// and deletes the user-installed binary (preserving user downloads).
pub fn uninstall_user_tray_service(
    dirs: &AppDirectories,
    config: &AppConfig,
    storage: &Storage,
) -> Result<(), SocialDlError> {
    trigger_graceful_shutdown_sync(dirs, storage, config.network.port);
    std::thread::sleep(std::time::Duration::from_millis(450));

    let _ = set_autostart_enabled(false);

    #[cfg(target_os = "linux")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let app_desktop = home.join(".local/share/applications/socialdl.desktop");
        let _ = std::fs::remove_file(app_desktop);
    }

    if let Ok(target_exe) = default_user_install_binary_path()
        && target_exe.exists()
    {
        let current_exe = std::env::current_exe().ok();
        let is_self = current_exe
            .and_then(|c| std::fs::canonicalize(c).ok())
            .zip(std::fs::canonicalize(&target_exe).ok())
            .map(|(a, b)| a == b)
            .unwrap_or(false);
        if !is_self {
            let _ = std::fs::remove_file(&target_exe);
        }
    }

    Ok(())
}

fn spawn_detached_tray_process(exe_path: &Path) -> Result<(), SocialDlError> {
    let mut cmd = Command::new(exe_path);
    cmd.arg("tray")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS (0x00000008) detaches from the parent console without setting SW_HIDE
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(DETACHED_PROCESS);
    }

    cmd.spawn()?;
    Ok(())
}

fn register_installed_autostart(installed_exe: &Path) -> Result<(), SocialDlError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let cmd_val = format!("\"{}\" tray", installed_exe.display());
        let status = Command::new("reg")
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
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if !status.success() {
            return Err(SocialDlError::Config(
                "Failed registering Windows HKCU Run autostart entry".into(),
            ));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let agents_dir = home.join("Library").join("LaunchAgents");
            std::fs::create_dir_all(&agents_dir)?;
            let plist_path = agents_dir.join("io.socialdl.bridge.plist");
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
        <string>tray</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#,
                installed_exe.display()
            );
            std::fs::write(&plist_path, plist)?;
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
        if let Some(cfg_root) = xdg_config {
            let autostart_dir = cfg_root.join("autostart");
            std::fs::create_dir_all(&autostart_dir)?;
            let desktop_file = autostart_dir.join("socialdl.desktop");
            let entry = format!(
                "[Desktop Entry]\nType=Application\nName=SocialDL Bridge\nComment=Local SocialDL Media Bridge\nExec=\"{}\" tray\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                installed_exe.display()
            );
            std::fs::write(&desktop_file, entry)?;
        }
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn write_linux_app_menu_desktop_file(installed_exe: &Path) -> Result<(), SocialDlError> {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let apps_dir = home.join(".local/share/applications");
        std::fs::create_dir_all(&apps_dir)?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=SocialDL Bridge\nComment=Universal Local Social Media Downloader Bridge\nExec=\"{}\" tray\nTerminal=false\nCategories=Network;FileTransfer;AudioVideo;\n",
            installed_exe.display()
        );
        std::fs::write(apps_dir.join("socialdl.desktop"), entry)?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn ensure_windows_user_path_contains(bin_dir: &Path) -> Result<(), SocialDlError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let output = Command::new("reg")
        .args(["query", r"HKCU\Environment", "/v", "Path"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;

    let dir_str = bin_dir.to_string_lossy();
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Extract current user PATH value after REG_SZ or REG_EXPAND_SZ
    let current_user_path = stdout
        .lines()
        .find_map(|line| {
            line.split_once("REG_EXPAND_SZ")
                .or_else(|| line.split_once("REG_SZ"))
                .map(|(_, val)| val.trim().to_string())
        })
        .unwrap_or_default();

    let already_present = current_user_path
        .split(';')
        .any(|seg| seg.trim().eq_ignore_ascii_case(&dir_str));

    if !already_present {
        let updated = if current_user_path.is_empty() {
            dir_str.to_string()
        } else {
            format!("{};{}", current_user_path.trim_end_matches(';'), dir_str)
        };
        let _ = Command::new("reg")
            .args([
                "add",
                r"HKCU\Environment",
                "/v",
                "Path",
                "/t",
                "REG_EXPAND_SZ",
                "/d",
                &updated,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok(())
}
