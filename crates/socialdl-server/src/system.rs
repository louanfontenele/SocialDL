use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use socialdl_core::config::{AppConfig, AppDirectories, PROTOCOL_VERSION};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::DependencyInfo;
use socialdl_core::security::ensure_path_within_base;
use std::path::Path;
#[cfg(unix)]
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

/// Opens the downloaded file or reveals its containing folder in the foreground using native OS
/// desktop APIs across Windows, macOS, and Linux, strictly verifying that the target path resides
/// within the authorized download root.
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
        windows_shell_open(target_path, reveal_in_folder)?;
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("/usr/bin/open");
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
        linux_desktop_open(authorized_base_dir, target_path, reveal_in_folder)?;
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn normalize_windows_shell_path(path: &Path) -> std::path::PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = resolved.to_string_lossy();
    if let Some(unc_tail) = raw.strip_prefix(r"\\?\UNC\") {
        std::path::PathBuf::from(format!(r"\\{unc_tail}"))
    } else if let Some(std_tail) = raw.strip_prefix(r"\\?\") {
        std::path::PathBuf::from(std_tail)
    } else {
        resolved
    }
}

#[cfg(target_os = "windows")]
fn to_wide_null(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn windows_shell_open(target_path: &Path, reveal_in_folder: bool) -> Result<(), SocialDlError> {
    use std::ffi::c_void;

    const SW_SHOWNORMAL: i32 = 1;
    const ASFW_ANY: u32 = 0xFFFF_FFFF;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(dwProcessId: u32) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ILCreateFromPathW(pszPath: *const u16) -> *mut c_void;
        fn ILFree(pidl: *mut c_void);
        fn SHOpenFolderAndSelectItems(
            pidlFolder: *const c_void,
            cidl: u32,
            apidl: *const *const c_void,
            dwFlags: u32,
        ) -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lpOperation: *const u16,
            lpFile: *const u16,
            lpParameters: *const u16,
            lpDirectory: *const u16,
            nShowCmd: i32,
        ) -> isize;
    }

    let clean_path = normalize_windows_shell_path(target_path);
    let wide_target = to_wide_null(clean_path.as_os_str());

    // Grant foreground activation permission so Explorer or Media Player opens visibly on top
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }

    // 1. Reveal & select exact file in Windows Explorer via Shell COM (immune to commas, spaces, quotes, and emojis)
    if reveal_in_folder && clean_path.is_file() {
        let revealed = unsafe {
            let hr_init = CoInitializeEx(
                std::ptr::null_mut(),
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            );
            let pidl = ILCreateFromPathW(wide_target.as_ptr());
            let ok = if !pidl.is_null() {
                let hr = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
                ILFree(pidl);
                hr >= 0
            } else {
                false
            };
            if hr_init >= 0 {
                CoUninitialize();
            }
            ok
        };

        if revealed {
            return Ok(());
        }

        // Fallback: open parent directory visibly
        if let Some(parent) = clean_path.parent() {
            return windows_shell_open(parent, false);
        }
    }

    // 2. Open directory in File Explorer or open media file with explicit SW_SHOWNORMAL (never inheriting SW_HIDE)
    let work_dir = if clean_path.is_dir() {
        &clean_path
    } else {
        clean_path.parent().unwrap_or(&clean_path)
    };
    let wide_workdir = to_wide_null(work_dir.as_os_str());
    let verb_open = to_wide_null(std::ffi::OsStr::new("open"));
    let verb_explore = to_wide_null(std::ffi::OsStr::new("explore"));

    let rc = unsafe {
        if clean_path.is_dir() {
            let r = ShellExecuteW(
                std::ptr::null_mut(),
                verb_explore.as_ptr(),
                wide_target.as_ptr(),
                std::ptr::null(),
                wide_workdir.as_ptr(),
                SW_SHOWNORMAL,
            );
            if r > 32 {
                r
            } else {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    verb_open.as_ptr(),
                    wide_target.as_ptr(),
                    std::ptr::null(),
                    wide_workdir.as_ptr(),
                    SW_SHOWNORMAL,
                )
            }
        } else {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb_open.as_ptr(),
                wide_target.as_ptr(),
                std::ptr::null(),
                wide_workdir.as_ptr(),
                SW_SHOWNORMAL,
            )
        }
    };

    if rc <= 32 {
        return Err(SocialDlError::Io(std::io::Error::other(format!(
            "Windows ShellExecuteW failed with code {rc} for '{}'",
            clean_path.display()
        ))));
    }

    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_desktop_open(
    authorized_base_dir: &Path,
    target_path: &Path,
    reveal_in_folder: bool,
) -> Result<(), SocialDlError> {
    // 1. When revealing a file in its folder on Linux, prefer FreeDesktop FileManager1 D-Bus ShowItems
    //    so Nautilus, Dolphin, Nemo, and Thunar open in foreground AND highlight the exact file.
    if reveal_in_folder
        && target_path.is_file()
        && let Ok(canon) = std::fs::canonicalize(target_path)
        && let Ok(file_uri) = url::Url::from_file_path(&canon)
    {
        let dbus_arg = format!("array:string:{}", file_uri.as_str());
        let dbus_ok = std::process::Command::new("dbus-send")
            .args([
                "--session",
                "--print-reply",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &dbus_arg,
                "string:",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if dbus_ok {
            return Ok(());
        }
    }

    // 2. Open target file or directory via xdg-open (with gio open fallback for minimal Wayland setups)
    let open_target = if reveal_in_folder && target_path.is_file() {
        target_path.parent().unwrap_or(authorized_base_dir)
    } else {
        target_path
    };

    let spawned_xdg = std::process::Command::new("xdg-open")
        .arg(open_target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    match spawned_xdg {
        Ok(_) => Ok(()),
        Err(_) => {
            std::process::Command::new("gio")
                .arg("open")
                .arg(open_target)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            Ok(())
        }
    }
}

/// Configures or removes optional non-admin OS user autostart for the bridge.
pub fn set_autostart_enabled(enable: bool) -> Result<(), SocialDlError> {
    let exe = std::env::current_exe()?;
    set_autostart_enabled_for_exe(enable, &exe)
}

/// Configures or removes optional non-admin OS user autostart pointing to a specific executable path.
pub fn set_autostart_enabled_for_exe(enable: bool, exe: &Path) -> Result<(), SocialDlError> {

    #[cfg(target_os = "windows")]
    {
        let cmd_val = format!("\"{}\" tray", exe.display());
        windows_registry_set_autostart(enable, &cmd_val)?;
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
        <string>tray</string>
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
                    "[Desktop Entry]\nType=Application\nName=SocialDL Bridge\nComment=Local SocialDL Media Bridge\nExec=\"{}\" tray\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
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
        windows_registry_query_autostart()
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

#[cfg(target_os = "windows")]
fn windows_registry_set_autostart(enable: bool, cmd_val: &str) -> Result<(), SocialDlError> {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: *mut c_void = -2147483647isize as *mut c_void; // 0x80000001
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hKey: *mut c_void,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut *mut c_void,
        ) -> i32;
        fn RegSetValueExW(
            hKey: *mut c_void,
            lpValueName: *const u16,
            Reserved: u32,
            dwType: u32,
            lpData: *const u8,
            cbData: u32,
        ) -> i32;
        fn RegDeleteValueW(hKey: *mut c_void, lpValueName: *const u16) -> i32;
        fn RegCloseKey(hKey: *mut c_void) -> i32;
    }

    let subkey = to_wide_null(std::ffi::OsStr::new(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
    ));
    let val_name = to_wide_null(std::ffi::OsStr::new("SocialDL"));

    unsafe {
        let mut hkey: *mut c_void = std::ptr::null_mut();
        let rc = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if rc != 0 {
            return Err(SocialDlError::Config(format!(
                "Failed opening HKCU Run registry key (code {rc})"
            )));
        }

        let op_rc = if enable {
            let wide_data = to_wide_null(std::ffi::OsStr::new(cmd_val));
            let byte_len = (wide_data.len() * std::mem::size_of::<u16>()) as u32;
            RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_data.as_ptr() as *const u8,
                byte_len,
            )
        } else {
            let _ = RegDeleteValueW(hkey, val_name.as_ptr());
            0
        };

        let _ = RegCloseKey(hkey);
        if enable && op_rc != 0 {
            return Err(SocialDlError::Config(format!(
                "Failed writing HKCU Run autostart entry (code {op_rc})"
            )));
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn windows_registry_query_autostart() -> bool {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: *mut c_void = -2147483647isize as *mut c_void; // 0x80000001
    const KEY_QUERY_VALUE: u32 = 0x0001;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(
            hKey: *mut c_void,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut *mut c_void,
        ) -> i32;
        fn RegQueryValueExW(
            hKey: *mut c_void,
            lpValueName: *const u16,
            lpReserved: *const u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;
        fn RegCloseKey(hKey: *mut c_void) -> i32;
    }

    let subkey = to_wide_null(std::ffi::OsStr::new(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
    ));
    let val_name = to_wide_null(std::ffi::OsStr::new("SocialDL"));

    unsafe {
        let mut hkey: *mut c_void = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != 0
        {
            return false;
        }
        let mut data_len: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut data_len,
        );
        let _ = RegCloseKey(hkey);
        rc == 0 && data_len > 2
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
