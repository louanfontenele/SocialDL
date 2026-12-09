use socialdl_core::config::{AppConfig, AppDirectories};
use socialdl_core::error::SocialDlError;
use socialdl_core::models::DependencyInfo;
use socialdl_core::storage::Storage;
use socialdl_engines::deps::{DependencyManager, can_install_portable_asset};
use socialdl_server::run_bridge_server;
use socialdl_server::system::{
    SingleInstanceGuard, is_autostart_enabled, open_path_in_os, set_autostart_enabled,
};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const TRAY_DEP_TOOLS: [&str; 5] = ["yt-dlp", "ffmpeg", "ffprobe", "gallery-dl", "deno"];

#[derive(Debug, Clone)]
struct TrayDepSnapshot {
    name: String,
    available: bool,
    version: Option<String>,
    update_available: Option<String>,
    busy_stage: Option<String>,
}

#[derive(Debug, Clone)]
enum TrayDepAction {
    Discover,
    CheckUpdates,
    InstallOrUpdate(String),
    InstallOrUpdateAll,
}

fn initial_dep_snapshots() -> Vec<TrayDepSnapshot> {
    TRAY_DEP_TOOLS
        .iter()
        .map(|name| TrayDepSnapshot {
            name: (*name).to_string(),
            available: false,
            version: None,
            update_available: None,
            busy_stage: Some("Checking...".to_string()),
        })
        .collect()
}

fn snapshots_from_infos(infos: &[DependencyInfo]) -> Vec<TrayDepSnapshot> {
    TRAY_DEP_TOOLS
        .iter()
        .map(|name| {
            if let Some(info) = infos.iter().find(|d| d.name == *name) {
                TrayDepSnapshot {
                    name: info.name.clone(),
                    available: info.available,
                    version: info.version.clone(),
                    update_available: info.update_available.clone(),
                    busy_stage: None,
                }
            } else {
                TrayDepSnapshot {
                    name: (*name).to_string(),
                    available: false,
                    version: None,
                    update_available: None,
                    busy_stage: None,
                }
            }
        })
        .collect()
}

fn format_dep_menu_label(snap: &TrayDepSnapshot) -> String {
    if let Some(ref stage) = snap.busy_stage {
        return format!("{}: {stage}", snap.name);
    }

    let auto_supported = can_install_portable_asset(&snap.name);
    if snap.available {
        let ver = snap
            .version
            .as_deref()
            .map(|v| format!("v{}", v.trim_start_matches('v')))
            .unwrap_or_else(|| "installed".to_string());

        if let Some(ref latest) = snap.update_available {
            let latest_clean = latest.trim_start_matches('v');
            if auto_supported {
                format!("{}: {ver} -> v{latest_clean} - Click to Update", snap.name)
            } else {
                format!("{}: {ver} -> v{latest_clean} (Update Available)", snap.name)
            }
        } else if auto_supported {
            format!("{}: {ver} [OK] - Update / Reinstall", snap.name)
        } else {
            format!("{}: {ver} [OK]", snap.name)
        }
    } else if auto_supported {
        format!("{}: Missing - Click to Install", snap.name)
    } else {
        format!("{}: Missing - Click for Install Guide", snap.name)
    }
}

/// Win32 native menus interpret a single `&` as an accelerator mnemonic and hide it;
/// escape `&` as `&&` on Windows while keeping macOS and Linux labels literal.
#[cfg(any(test, target_os = "windows", target_os = "macos"))]
fn escape_tray_label(label: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        label.replace('&', "&&")
    }
    #[cfg(not(target_os = "windows"))]
    {
        label.to_string()
    }
}

fn mark_tool_busy(snaps: &mut [TrayDepSnapshot], tool: &str, stage: &str) {
    for snap in snaps.iter_mut() {
        let affected = snap.name == tool
            || ((tool == "ffmpeg" || tool == "ffprobe")
                && (snap.name == "ffmpeg" || snap.name == "ffprobe"));
        if affected {
            snap.busy_stage = Some(stage.to_string());
        }
    }
}

async fn execute_dep_action<F>(
    dirs: &AppDirectories,
    fallback_cfg: &AppConfig,
    deps_mgr: &DependencyManager,
    action: TrayDepAction,
    mut on_snapshot: F,
) where
    F: FnMut(Vec<TrayDepSnapshot>) + Send,
{
    let cfg = AppConfig::load_or_create(dirs).unwrap_or_else(|_| fallback_cfg.clone());

    match action {
        TrayDepAction::Discover => {
            let infos = deps_mgr.discover_all(&cfg).await;
            on_snapshot(snapshots_from_infos(&infos));
        }
        TrayDepAction::CheckUpdates => {
            let mut busy = snapshots_from_infos(&deps_mgr.discover_all(&cfg).await);
            for s in &mut busy {
                s.busy_stage = Some("Checking for updates...".to_string());
            }
            on_snapshot(busy);

            let infos = deps_mgr.discover_with_updates(&cfg).await;
            let snaps = snapshots_from_infos(&infos);
            let outdated: Vec<String> = snaps
                .iter()
                .filter_map(|s| {
                    s.update_available
                        .as_ref()
                        .map(|lat| format!("{} (v{})", s.name, lat.trim_start_matches('v')))
                })
                .collect();
            let missing: Vec<String> = snaps
                .iter()
                .filter(|s| !s.available)
                .map(|s| s.name.clone())
                .collect();
            on_snapshot(snaps);

            let mut lines = Vec::new();
            if outdated.is_empty() {
                lines.push("All installed dependencies are up to date.".to_string());
            } else {
                lines.push(format!("Updates available: {}", outdated.join(", ")));
            }
            if !missing.is_empty() {
                lines.push(format!("Missing tools: {}", missing.join(", ")));
            }
            notify_tray_message("SocialDL Dependency Check", &lines.join("\n"));
        }
        TrayDepAction::InstallOrUpdate(tool) => {
            let mut snaps = snapshots_from_infos(&deps_mgr.discover_all(&cfg).await);
            mark_tool_busy(&mut snaps, &tool, "Preparing...");
            on_snapshot(snaps.clone());

            let res = deps_mgr
                .install_or_update(&tool, cfg.dependencies.update_channel, |stage, pct| {
                    let progress_text = match pct {
                        Some(p) => format!("{stage} ({p:.0}%)"),
                        None => stage.to_string(),
                    };
                    mark_tool_busy(&mut snaps, &tool, &progress_text);
                    on_snapshot(snaps.clone());
                })
                .await;

            let fresh = snapshots_from_infos(&deps_mgr.discover_all(&cfg).await);
            on_snapshot(fresh);

            match res {
                Ok(installed) => {
                    notify_tray_message(
                        "SocialDL Dependencies",
                        &format!(
                            "Installed / updated {} v{} (SHA-256 verified).\n\nPath: {}",
                            installed.tool, installed.version, installed.installed_path
                        ),
                    );
                }
                Err(err) => {
                    let exp = err.explain();
                    notify_tray_message(
                        "SocialDL Dependencies",
                        &format!(
                            "Could not install/update {tool}:\n{}\n\nHow to fix: {}",
                            exp.message, exp.remediation
                        ),
                    );
                }
            }
        }
        TrayDepAction::InstallOrUpdateAll => {
            let mut snaps = snapshots_from_infos(&deps_mgr.discover_with_updates(&cfg).await);
            let targets: Vec<String> = ["yt-dlp", "ffmpeg", "gallery-dl", "deno"]
                .iter()
                .filter(|&&name| can_install_portable_asset(name))
                .filter(|&&name| {
                    snaps
                        .iter()
                        .find(|s| s.name == name)
                        .map(|s| !s.available || s.update_available.is_some())
                        .unwrap_or(true)
                })
                .map(|&name| name.to_string())
                .collect();

            if targets.is_empty() {
                on_snapshot(snaps);
                notify_tray_message(
                    "SocialDL Dependencies",
                    "All portable dependencies are already installed and up to date.",
                );
                return;
            }

            let mut succeeded = Vec::new();
            let mut failed = Vec::new();

            for tool in targets {
                mark_tool_busy(&mut snaps, &tool, "Preparing...");
                on_snapshot(snaps.clone());

                let res = deps_mgr
                    .install_or_update(&tool, cfg.dependencies.update_channel, |stage, pct| {
                        let progress_text = match pct {
                            Some(p) => format!("{stage} ({p:.0}%)"),
                            None => stage.to_string(),
                        };
                        mark_tool_busy(&mut snaps, &tool, &progress_text);
                        on_snapshot(snaps.clone());
                    })
                    .await;

                match res {
                    Ok(done) => succeeded.push(format!("{} v{}", done.tool, done.version)),
                    Err(err) => failed.push(format!("{tool}: {}", err.explain().message)),
                }

                snaps = snapshots_from_infos(&deps_mgr.discover_all(&cfg).await);
                on_snapshot(snaps.clone());
            }

            let mut msg_parts = Vec::new();
            if !succeeded.is_empty() {
                msg_parts.push(format!("Installed / Updated: {}", succeeded.join(", ")));
            }
            if !failed.is_empty() {
                msg_parts.push(format!("Failed:\n- {}", failed.join("\n- ")));
            }
            notify_tray_message("SocialDL Dependencies", &msg_parts.join("\n\n"));
        }
    }
}

/// Procedurally renders a crisp 32x32 anti-aliased RGBA SocialDL badge icon
/// (blue-indigo rounded square with white downward download arrow and tray bar).
pub fn generate_socialdl_rgba_icon() -> (Vec<u8>, u32, u32) {
    const W: u32 = 32;
    const H: u32 = 32;
    let mut buf = vec![0u8; (W * H * 4) as usize];

    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // Signed distance to a 28x28 rounded box centered at (16, 16) with corner radius 7.0
            let qx = (fx - 16.0).abs() - (14.0 - 7.0);
            let qy = (fy - 16.0).abs() - (14.0 - 7.0);
            let dist = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - 7.0;

            if dist >= 0.8 {
                continue;
            }
            let bg_alpha = (0.5 - dist).clamp(0.0, 1.0);

            // Rich vertical blue gradient (#3B82F6 -> #1D4ED8)
            let t = (fy / H as f32).clamp(0.0, 1.0);
            let mut r = 59.0 * (1.0 - t) + 29.0 * t;
            let mut g = 130.0 * (1.0 - t) + 78.0 * t;
            let mut b = 246.0 * (1.0 - t) + 216.0 * t;

            // Subtle inner highlight near the top rim
            if dist > -1.3 && fy < 14.0 {
                r = (r + 28.0).min(255.0);
                g = (g + 28.0).min(255.0);
                b = (b + 28.0).min(255.0);
            }

            // White download glyph:
            // 1) Vertical arrow shaft: x in [14.2, 17.8], y in [7.0, 18.2]
            let in_shaft = (14.2..=17.8).contains(&fx) && (7.0..=18.2).contains(&fy);
            // 2) Downward chevron head: tip at (16.0, 21.5), y in [14.5, 21.5]
            let dy_tip = 21.5 - fy;
            let dx_center = (fx - 16.0).abs();
            let in_head = (0.0..=7.0).contains(&dy_tip)
                && dx_center <= dy_tip + 0.8
                && dx_center >= (dy_tip - 3.2).max(0.0);
            // 3) Tray base bar: x in [9.0, 23.0], y in [23.2, 25.8]
            let in_bar = (9.0..=23.0).contains(&fx) && (23.2..=25.8).contains(&fy);

            if in_shaft || in_head || in_bar {
                r = 255.0;
                g = 255.0;
                b = 255.0;
            }

            let idx = ((y * W + x) * 4) as usize;
            buf[idx] = r.round() as u8;
            buf[idx + 1] = g.round() as u8;
            buf[idx + 2] = b.round() as u8;
            buf[idx + 3] = (bg_alpha * 255.0).round() as u8;
        }
    }

    (buf, W, H)
}

pub fn issue_and_copy_pairing_code(storage: &Storage) -> Result<String, SocialDlError> {
    let issued = storage.issue_pairing_code(600)?;
    copy_text_to_clipboard(&issued.code);
    notify_pairing_code(&issued.code);
    Ok(issued.code)
}

pub fn open_downloads_dir_action(download_dir: &Path) {
    let _ = std::fs::create_dir_all(download_dir);
    let _ = open_path_in_os(download_dir, download_dir, false);
}

pub fn trigger_graceful_shutdown_sync(
    dirs: &AppDirectories,
    storage: &Storage,
    fallback_port: u16,
) {
    let lock = SingleInstanceGuard::read_existing(dirs);
    let (host, port) = lock
        .map(|l| (l.host, l.port))
        .unwrap_or_else(|| ("127.0.0.1".into(), fallback_port));

    if let Ok(pairing) = storage.issue_pairing_code(30)
        && let Ok((temp_token, client_rec)) =
            storage.redeem_pairing_code(&pairing.code, "SocialDL Tray Quit", None)
    {
        let url = format!("http://{host}:{port}/api/v1/system/shutdown");
        let _ = std::thread::spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                rt.block_on(async move {
                    if let Ok(http) = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_secs(2))
                        .build()
                    {
                        let _ = http
                            .post(url)
                            .header("Authorization", format!("Bearer {temp_token}"))
                            .send()
                            .await;
                    }
                });
            }
        })
        .join();
        let _ = storage.revoke_client(&client_rec.id);
    }
}

fn copy_text_to_clipboard(text: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use std::os::windows::ffi::OsStrExt;

        const CF_UNICODETEXT: u32 = 13;
        const GMEM_MOVEABLE: u32 = 0x0002;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn OpenClipboard(hWndNewOwner: *mut c_void) -> i32;
            fn EmptyClipboard() -> i32;
            fn SetClipboardData(uFormat: u32, hMem: *mut c_void) -> *mut c_void;
            fn CloseClipboard() -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> *mut c_void;
            fn GlobalLock(hMem: *mut c_void) -> *mut c_void;
            fn GlobalUnlock(hMem: *mut c_void) -> i32;
        }

        let wide: Vec<u16> = std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let byte_len = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                let _ = EmptyClipboard();
                let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
                if !hmem.is_null() {
                    let dst = GlobalLock(hmem);
                    if !dst.is_null() {
                        std::ptr::copy_nonoverlapping(
                            wide.as_ptr() as *const u8,
                            dst as *mut u8,
                            byte_len,
                        );
                        let _ = GlobalUnlock(hmem);
                        let _ = SetClipboardData(CF_UNICODETEXT, hmem);
                    }
                }
                let _ = CloseClipboard();
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        if let Ok(mut child) = Command::new("/usr/bin/pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let candidates: &[(&str, &[&str])] = &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ];
        for (bin, args) in candidates {
            if let Ok(mut child) = Command::new(bin)
                .args(*args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    break;
                }
            }
        }
    }
}

fn notify_tray_message(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use std::os::windows::ffi::OsStrExt;

        const MB_OK: u32 = 0x0000_0000;
        const MB_ICONINFORMATION: u32 = 0x0000_0040;
        const MB_SETFOREGROUND: u32 = 0x0001_0000;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hWnd: *mut c_void,
                lpText: *const u16,
                lpCaption: *const u16,
                uType: u32,
            ) -> i32;
        }

        let msg_owned = body.to_string();
        let title_owned = title.to_string();
        std::thread::spawn(move || {
            let w_msg: Vec<u16> = std::ffi::OsStr::new(&msg_owned)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let w_title: Vec<u16> = std::ffi::OsStr::new(&title_owned)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                let _ = MessageBoxW(
                    std::ptr::null_mut(),
                    w_msg.as_ptr(),
                    w_title.as_ptr(),
                    MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
                );
            }
        });
    }

    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', " ")
        };
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc(body),
            esc(title)
        );
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .spawn();
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("notify-send")
            .args([title, body])
            .spawn();
    }
}

fn notify_pairing_code(code: &str) {
    let msg = format!(
        "New SocialDL Pairing Code (copied to clipboard):\n\n    {code}\n\nPaste this code into SocialDL in your browser (valid for 10 minutes)."
    );
    notify_tray_message("SocialDL Local Bridge", &msg);
}

/// On Windows, hides/detaches the console window when `socialdl tray` is invoked or when
/// `socialdl.exe` was double-clicked directly in File Explorer (owning its console alone).
#[cfg(target_os = "windows")]
pub fn detach_windows_console_for_tray(force_detach: bool) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(lpdwProcessList: *mut u32, dwProcessCount: u32) -> u32;
        fn FreeConsole() -> i32;
    }

    unsafe {
        let mut pids = [0u32; 2];
        let attached_count = GetConsoleProcessList(pids.as_mut_ptr(), 2);
        if force_detach || attached_count == 1 {
            let _ = FreeConsole();
        }
    }
}

fn is_bridge_already_listening(host: &str, port: u16) -> bool {
    let check_host = if host == "localhost" {
        "127.0.0.1"
    } else {
        host
    };
    if let Ok(addr) = format!("{check_host}:{port}").parse() {
        std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(350)).is_ok()
    } else {
        false
    }
}

/// Runs the local SocialDL Bridge server alongside a native OS System Tray icon
/// across Windows (`tray-icon` Win32), macOS (`tray-icon` AppKit `NSStatusItem`),
/// and Linux (`ksni` StatusNotifierItem D-Bus, zero GTK/C deps).
pub fn run_tray_daemon(
    dirs: AppDirectories,
    config: AppConfig,
    storage: Arc<Storage>,
    force_detach_console: bool,
) -> Result<(), SocialDlError> {
    if is_bridge_already_listening(&config.network.host, config.network.port) {
        // If user double-clicked socialdl while already running in tray, open Downloads folder politely
        open_downloads_dir_action(&config.paths.download_dir);
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        run_windows_tray_daemon(dirs, config, storage, force_detach_console)
    }

    #[cfg(target_os = "macos")]
    {
        let _ = force_detach_console;
        run_macos_tray_daemon(dirs, config, storage)
    }

    #[cfg(target_os = "linux")]
    {
        let _ = force_detach_console;
        run_linux_tray_daemon(dirs, config, storage)
    }
}

#[cfg(target_os = "windows")]
fn run_windows_tray_daemon(
    dirs: AppDirectories,
    config: AppConfig,
    storage: Arc<Storage>,
    force_detach_console: bool,
) -> Result<(), SocialDlError> {
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    detach_windows_console_for_tray(force_detach_console);

    #[repr(C)]
    struct WinPoint {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct WinMsg {
        hwnd: *mut std::ffi::c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: WinPoint,
    }

    enum TrayDepUiUpdate {
        Snapshots(Vec<TrayDepSnapshot>),
        Busy(bool),
    }

    const WM_QUIT: u32 = 0x0012;
    const WM_APP_TRAY_WAKE: u32 = 0x8001;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostThreadMessageW(idThread: u32, Msg: u32, wParam: usize, lParam: isize) -> i32;
        fn GetMessageW(
            lpMsg: *mut WinMsg,
            hWnd: *mut std::ffi::c_void,
            wMsgFilterMin: u32,
            wMsgFilterMax: u32,
        ) -> i32;
        fn TranslateMessage(lpMsg: *const WinMsg) -> i32;
        fn DispatchMessageW(lpMsg: *const WinMsg) -> isize;
    }

    let main_tid = unsafe { GetCurrentThreadId() };
    let port = config.network.port;
    let dl_dir = config.paths.download_dir.clone();

    let (rgba, w, h) = generate_socialdl_rgba_icon();
    let icon = Icon::from_rgba(rgba, w, h)
        .map_err(|e| SocialDlError::Config(format!("Failed creating tray icon: {e}")))?;

    let menu = Menu::new();
    let header_item = MenuItem::new(
        escape_tray_label(&format!(
            "SocialDL Bridge v{} (127.0.0.1:{port})",
            env!("CARGO_PKG_VERSION")
        )),
        false,
        None,
    );
    let pair_item = MenuItem::new(
        escape_tray_label("Generate & Copy Pairing Code"),
        true,
        None,
    );
    let open_dir_item = MenuItem::new("Open Downloads Folder", true, None);

    // Dependencies submenu showing yt-dlp, ffmpeg, ffprobe, gallery-dl, and deno with live install/update actions
    let deps_submenu = Submenu::new("Dependencies", true);
    let initial_snaps = initial_dep_snapshots();
    let mut dep_items: Vec<(String, MenuItem, tray_icon::menu::MenuId)> =
        Vec::with_capacity(initial_snaps.len());
    for snap in &initial_snaps {
        let item = MenuItem::new(escape_tray_label(&format_dep_menu_label(snap)), true, None);
        let id = item.id().clone();
        let _ = deps_submenu.append(&item);
        dep_items.push((snap.name.clone(), item, id));
    }
    let _ = deps_submenu.append(&PredefinedMenuItem::separator());
    let check_deps_item = MenuItem::new("Check for Dependency Updates", true, None);
    let install_all_deps_item = MenuItem::new("Install / Update All Dependencies", true, None);
    let _ = deps_submenu.append(&check_deps_item);
    let _ = deps_submenu.append(&install_all_deps_item);

    let autostart_item = CheckMenuItem::new(
        "Start Automatically at Login",
        true,
        is_autostart_enabled(),
        None,
    );
    let quit_item = MenuItem::new("Quit SocialDL Bridge", true, None);

    let _ = menu.append(&header_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&pair_item);
    let _ = menu.append(&open_dir_item);
    let _ = menu.append(&deps_submenu);
    let _ = menu.append(&autostart_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let pair_id = pair_item.id().clone();
    let open_id = open_dir_item.id().clone();
    let check_deps_id = check_deps_item.id().clone();
    let install_all_deps_id = install_all_deps_item.id().clone();
    let autostart_id = autostart_item.id().clone();
    let quit_id = quit_item.id().clone();

    let _tray = TrayIconBuilder::new()
        .with_tooltip(format!("SocialDL Local Bridge (127.0.0.1:{port})"))
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| SocialDlError::Config(format!("Failed initializing Windows tray: {e}")))?;

    let (menu_tx, menu_rx) = std::sync::mpsc::channel::<tray_icon::menu::MenuId>();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let _ = menu_tx.send(event.id);
        unsafe {
            let _ = PostThreadMessageW(main_tid, WM_APP_TRAY_WAKE, 0, 0);
        }
    }));

    let dl_dir_for_click = dl_dir.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            open_downloads_dir_action(&dl_dir_for_click);
        }
    }));

    let (dep_ui_tx, dep_ui_rx) = std::sync::mpsc::channel::<TrayDepUiUpdate>();
    let dep_busy = Arc::new(AtomicBool::new(false));
    let deps_mgr_shared = Arc::new(DependencyManager::new(dirs.clone())?);

    let spawn_dep_job = |action: TrayDepAction| {
        if dep_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        let ui_tx = dep_ui_tx.clone();
        let busy_flag = Arc::clone(&dep_busy);
        let dirs_job = dirs.clone();
        let cfg_job = config.clone();
        let mgr_job = Arc::clone(&deps_mgr_shared);
        let _ = ui_tx.send(TrayDepUiUpdate::Busy(true));
        unsafe {
            let _ = PostThreadMessageW(main_tid, WM_APP_TRAY_WAKE, 0, 0);
        }

        let _ = std::thread::Builder::new()
            .name("socialdl-tray-deps".into())
            .spawn(move || {
                if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    let tx_prog = ui_tx.clone();
                    rt.block_on(execute_dep_action(
                        &dirs_job,
                        &cfg_job,
                        &mgr_job,
                        action,
                        move |snaps| {
                            let _ = tx_prog.send(TrayDepUiUpdate::Snapshots(snaps));
                            unsafe {
                                let _ = PostThreadMessageW(main_tid, WM_APP_TRAY_WAKE, 0, 0);
                            }
                        },
                    ));
                }
                busy_flag.store(false, Ordering::SeqCst);
                let _ = ui_tx.send(TrayDepUiUpdate::Busy(false));
                unsafe {
                    let _ = PostThreadMessageW(main_tid, WM_APP_TRAY_WAKE, 0, 0);
                }
            });
    };

    // Populate live dependency statuses right after tray creation without blocking startup
    spawn_dep_job(TrayDepAction::Discover);

    // Run async loopback server on background Tokio runtime; post WM_QUIT when server terminates
    let dirs_srv = dirs.clone();
    let cfg_srv = config.clone();
    let storage_srv = Arc::clone(&storage);
    let server_err: Arc<std::sync::Mutex<Option<SocialDlError>>> =
        Arc::new(std::sync::Mutex::new(None));
    let server_err_clone = Arc::clone(&server_err);

    let server_handle = std::thread::Builder::new()
        .name("socialdl-tokio-bridge".into())
        .spawn(move || {
            match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => {
                    if let Err(e) =
                        rt.block_on(run_bridge_server(dirs_srv, cfg_srv, storage_srv, false))
                        && let Ok(mut slot) = server_err_clone.lock()
                    {
                        *slot = Some(e);
                    }
                }
                Err(e) => {
                    if let Ok(mut slot) = server_err_clone.lock() {
                        *slot = Some(SocialDlError::Io(e));
                    }
                }
            }
            unsafe {
                let _ = PostThreadMessageW(main_tid, WM_QUIT, 0, 0);
            }
        })?;

    // Native zero-CPU Win32 message loop (all muda MenuItem updates happen strictly on this UI thread)
    unsafe {
        let mut msg: WinMsg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);

            while let Ok(update) = dep_ui_rx.try_recv() {
                match update {
                    TrayDepUiUpdate::Snapshots(snaps) => {
                        for snap in &snaps {
                            if let Some((_, item, _)) =
                                dep_items.iter().find(|(n, _, _)| n == &snap.name)
                            {
                                item.set_text(escape_tray_label(&format_dep_menu_label(snap)));
                            }
                        }
                    }
                    TrayDepUiUpdate::Busy(is_busy) => {
                        for (_, item, _) in &dep_items {
                            item.set_enabled(!is_busy);
                        }
                        check_deps_item.set_enabled(!is_busy);
                        install_all_deps_item.set_enabled(!is_busy);
                    }
                }
            }

            while let Ok(id) = menu_rx.try_recv() {
                if id == pair_id {
                    let _ = issue_and_copy_pairing_code(&storage);
                } else if id == open_id {
                    open_downloads_dir_action(&dl_dir);
                } else if id == check_deps_id {
                    spawn_dep_job(TrayDepAction::CheckUpdates);
                } else if id == install_all_deps_id {
                    spawn_dep_job(TrayDepAction::InstallOrUpdateAll);
                } else if let Some((tool_name, _, _)) =
                    dep_items.iter().find(|(_, _, item_id)| *item_id == id)
                {
                    spawn_dep_job(TrayDepAction::InstallOrUpdate(tool_name.clone()));
                } else if id == autostart_id {
                    let next = !is_autostart_enabled();
                    let _ = set_autostart_enabled(next);
                    autostart_item.set_checked(is_autostart_enabled());
                } else if id == quit_id {
                    trigger_graceful_shutdown_sync(&dirs, &storage, port);
                }
            }
        }
    }

    let _ = server_handle.join();
    if let Ok(mut guard) = server_err.lock()
        && let Some(err) = guard.take()
    {
        return Err(err);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn run_macos_tray_daemon(
    dirs: AppDirectories,
    config: AppConfig,
    storage: Arc<Storage>,
) -> Result<(), SocialDlError> {
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::MainThreadMarker;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use tray_icon::{Icon, TrayIconBuilder};

    let Some(mtm) = MainThreadMarker::new() else {
        // Fallback to headless server if not invoked on main OS thread
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        return rt.block_on(run_bridge_server(dirs, config, storage, false));
    };

    let app = NSApplication::sharedApplication(mtm);
    let _ = app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let port = config.network.port;
    let dl_dir = config.paths.download_dir.clone();

    let deps_mgr_shared = Arc::new(DependencyManager::new(dirs.clone())?);

    // Perform initial dependency discovery (instant on warm disk cache, parallel on cold start)
    let initial_snaps = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
        .map(|rt| {
            rt.block_on(async {
                snapshots_from_infos(&deps_mgr_shared.discover_all(&config).await)
            })
        })
        .unwrap_or_else(initial_dep_snapshots);

    let (rgba, w, h) = generate_socialdl_rgba_icon();
    let icon = Icon::from_rgba(rgba, w, h)
        .map_err(|e| SocialDlError::Config(format!("Failed creating macOS menu bar icon: {e}")))?;

    let menu = Menu::new();
    let header_item = MenuItem::new(
        format!(
            "SocialDL Bridge v{} (127.0.0.1:{port})",
            env!("CARGO_PKG_VERSION")
        ),
        false,
        None,
    );
    let pair_item = MenuItem::new("Generate & Copy Pairing Code", true, None);
    let open_dir_item = MenuItem::new("Open Downloads Folder", true, None);

    let deps_submenu = Submenu::new("Dependencies", true);
    let mut dep_item_ids: Vec<(String, tray_icon::menu::MenuId)> =
        Vec::with_capacity(initial_snaps.len());
    for snap in &initial_snaps {
        let item = MenuItem::new(format_dep_menu_label(snap), true, None);
        let id = item.id().clone();
        let _ = deps_submenu.append(&item);
        dep_item_ids.push((snap.name.clone(), id));
    }
    let _ = deps_submenu.append(&PredefinedMenuItem::separator());
    let check_deps_item = MenuItem::new("Check for Dependency Updates", true, None);
    let install_all_deps_item = MenuItem::new("Install / Update All Dependencies", true, None);
    let _ = deps_submenu.append(&check_deps_item);
    let _ = deps_submenu.append(&install_all_deps_item);

    let autostart_item = CheckMenuItem::new(
        "Start Automatically at Login",
        true,
        is_autostart_enabled(),
        None,
    );
    let quit_item = MenuItem::new("Quit SocialDL Bridge", true, None);

    let _ = menu.append(&header_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&pair_item);
    let _ = menu.append(&open_dir_item);
    let _ = menu.append(&deps_submenu);
    let _ = menu.append(&autostart_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let pair_id = pair_item.id().clone();
    let open_id = open_dir_item.id().clone();
    let check_deps_id = check_deps_item.id().clone();
    let install_all_deps_id = install_all_deps_item.id().clone();
    let autostart_id = autostart_item.id().clone();
    let quit_id = quit_item.id().clone();

    let _tray = TrayIconBuilder::new()
        .with_tooltip(format!("SocialDL Local Bridge (127.0.0.1:{port})"))
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .map_err(|e| SocialDlError::Config(format!("Failed initializing macOS status bar: {e}")))?;

    let dirs_menu = dirs.clone();
    let cfg_menu = config.clone();
    let storage_menu = Arc::clone(&storage);
    let dep_busy = Arc::new(AtomicBool::new(false));
    let deps_mgr_menu = Arc::clone(&deps_mgr_shared);

    // Only capture Send + Sync values (MenuId, Arc, PathBuf) in the macOS event handler
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let spawn_mac_dep = |action: TrayDepAction| {
            if dep_busy.swap(true, Ordering::SeqCst) {
                notify_tray_message(
                    "SocialDL Dependencies",
                    "A dependency check or installation is already in progress.",
                );
                return;
            }
            let dirs_job = dirs_menu.clone();
            let cfg_job = cfg_menu.clone();
            let mgr_job = Arc::clone(&deps_mgr_menu);
            let busy_flag = Arc::clone(&dep_busy);
            let _ = std::thread::Builder::new()
                .name("socialdl-tray-deps".into())
                .spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        rt.block_on(execute_dep_action(
                            &dirs_job,
                            &cfg_job,
                            &mgr_job,
                            action,
                            |_| {},
                        ));
                    }
                    busy_flag.store(false, Ordering::SeqCst);
                });
        };

        if event.id == pair_id {
            let _ = issue_and_copy_pairing_code(&storage_menu);
        } else if event.id == open_id {
            open_downloads_dir_action(&dl_dir);
        } else if event.id == check_deps_id {
            spawn_mac_dep(TrayDepAction::CheckUpdates);
        } else if event.id == install_all_deps_id {
            spawn_mac_dep(TrayDepAction::InstallOrUpdateAll);
        } else if let Some((tool_name, _)) = dep_item_ids.iter().find(|(_, id)| *id == event.id) {
            spawn_mac_dep(TrayDepAction::InstallOrUpdate(tool_name.clone()));
        } else if event.id == autostart_id {
            let next = !is_autostart_enabled();
            let _ = set_autostart_enabled(next);
        } else if event.id == quit_id {
            trigger_graceful_shutdown_sync(&dirs_menu, &storage_menu, port);
            std::process::exit(0);
        }
    }));

    std::thread::Builder::new()
        .name("socialdl-tokio-bridge".into())
        .spawn(move || {
            if let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                let _ = rt.block_on(run_bridge_server(dirs, config, storage, false));
            }
            std::process::exit(0);
        })?;

    app.run();
    Ok(())
}

#[cfg(target_os = "linux")]
struct LinuxKsniTray {
    dirs: AppDirectories,
    storage: Arc<Storage>,
    download_dir: std::path::PathBuf,
    port: u16,
    autostart_checked: bool,
    argb_icon: ksni::Icon,
    deps: Vec<TrayDepSnapshot>,
    deps_busy: bool,
    dep_cmd_tx: tokio::sync::mpsc::UnboundedSender<TrayDepAction>,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxKsniTray {
    fn id(&self) -> String {
        "io.socialdl.bridge".into()
    }

    fn title(&self) -> String {
        format!("SocialDL Bridge (127.0.0.1:{})", self.port)
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.argb_icon.clone()]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        open_downloads_dir_action(&self.download_dir);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        let mut dep_submenu_items: Vec<ksni::MenuItem<Self>> = self
            .deps
            .iter()
            .map(|snap| {
                let tool_name = snap.name.clone();
                StandardItem {
                    label: format_dep_menu_label(snap),
                    enabled: !self.deps_busy,
                    activate: Box::new(move |this: &mut Self| {
                        let _ = this
                            .dep_cmd_tx
                            .send(TrayDepAction::InstallOrUpdate(tool_name.clone()));
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect();

        dep_submenu_items.push(ksni::MenuItem::Separator);
        dep_submenu_items.push(
            StandardItem {
                label: "Check for Dependency Updates".into(),
                enabled: !self.deps_busy,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.dep_cmd_tx.send(TrayDepAction::CheckUpdates);
                }),
                ..Default::default()
            }
            .into(),
        );
        dep_submenu_items.push(
            StandardItem {
                label: "Install / Update All Dependencies".into(),
                enabled: !self.deps_busy,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.dep_cmd_tx.send(TrayDepAction::InstallOrUpdateAll);
                }),
                ..Default::default()
            }
            .into(),
        );

        vec![
            StandardItem {
                label: format!(
                    "SocialDL Bridge v{} (127.0.0.1:{})",
                    env!("CARGO_PKG_VERSION"),
                    self.port
                ),
                enabled: false,
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Generate & Copy Pairing Code".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = issue_and_copy_pairing_code(&this.storage);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Open Downloads Folder".into(),
                activate: Box::new(|this: &mut Self| {
                    open_downloads_dir_action(&this.download_dir);
                }),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: "Dependencies".into(),
                submenu: dep_submenu_items,
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Start Automatically at Login".into(),
                checked: self.autostart_checked,
                activate: Box::new(|this: &mut Self| {
                    let next = !is_autostart_enabled();
                    if set_autostart_enabled(next).is_ok() {
                        this.autostart_checked = next;
                    }
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Quit SocialDL Bridge".into(),
                activate: Box::new(|this: &mut Self| {
                    trigger_graceful_shutdown_sync(&this.dirs, &this.storage, this.port);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(target_os = "linux")]
fn run_linux_tray_daemon(
    dirs: AppDirectories,
    config: AppConfig,
    storage: Arc<Storage>,
) -> Result<(), SocialDlError> {
    use ksni::TrayMethods;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    rt.block_on(async move {
        // Attempt StatusNotifierItem registration when a desktop session bus exists;
        // gracefully degrade to pure headless daemon on SSH / container hosts.
        let _tray_handle = if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
            || std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some()
        {
            let (mut data, w, h) = generate_socialdl_rgba_icon();
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1); // RGBA -> ARGB32 network byte order for StatusNotifierItem
            }
            let (dep_cmd_tx, mut dep_cmd_rx) =
                tokio::sync::mpsc::unbounded_channel::<TrayDepAction>();
            let tray = LinuxKsniTray {
                dirs: dirs.clone(),
                storage: Arc::clone(&storage),
                download_dir: config.paths.download_dir.clone(),
                port: config.network.port,
                autostart_checked: is_autostart_enabled(),
                argb_icon: ksni::Icon {
                    width: w as i32,
                    height: h as i32,
                    data,
                },
                deps: initial_dep_snapshots(),
                deps_busy: false,
                dep_cmd_tx: dep_cmd_tx.clone(),
            };
            let handle_opt = tray.spawn().await.ok();
            if let Some(ref handle) = handle_opt {
                let h_bg = handle.clone();
                let dirs_bg = dirs.clone();
                let cfg_bg = config.clone();
                let _ = dep_cmd_tx.send(TrayDepAction::Discover);

                tokio::spawn(async move {
                    let Ok(deps_mgr_bg) = DependencyManager::new(dirs_bg.clone()) else {
                        return;
                    };
                    let dep_busy = AtomicBool::new(false);
                    while let Some(action) = dep_cmd_rx.recv().await {
                        if dep_busy.swap(true, Ordering::SeqCst) {
                            continue;
                        }
                        let _ = h_bg.update(|t| t.deps_busy = true).await;

                        let (snap_tx, mut snap_rx) =
                            tokio::sync::mpsc::unbounded_channel::<Vec<TrayDepSnapshot>>();
                        let h_snap = h_bg.clone();
                        let updater = tokio::spawn(async move {
                            while let Some(snaps) = snap_rx.recv().await {
                                let _ = h_snap.update(move |t| t.deps = snaps).await;
                            }
                        });

                        execute_dep_action(&dirs_bg, &cfg_bg, &deps_mgr_bg, action, |snaps| {
                            let _ = snap_tx.send(snaps);
                        })
                        .await;
                        drop(snap_tx);
                        let _ = updater.await;

                        dep_busy.store(false, Ordering::SeqCst);
                        let _ = h_bg.update(|t| t.deps_busy = false).await;
                    }
                });
            }
            handle_opt
        } else {
            None
        };

        run_bridge_server(dirs, config, storage, false).await
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tray_dependency_menu_labels_and_order() {
        let init = initial_dep_snapshots();
        let names: Vec<&str> = init.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["yt-dlp", "ffmpeg", "ffprobe", "gallery-dl", "deno"]
        );
        assert_eq!(format_dep_menu_label(&init[0]), "yt-dlp: Checking...");

        let outdated = TrayDepSnapshot {
            name: "yt-dlp".into(),
            available: true,
            version: Some("2025.10.01".into()),
            update_available: Some("2025.12.08".into()),
            busy_stage: None,
        };
        let label = format_dep_menu_label(&outdated);
        assert!(label.contains("v2025.10.01 -> v2025.12.08"), "{label}");

        let missing = TrayDepSnapshot {
            name: "deno".into(),
            available: false,
            version: None,
            update_available: None,
            busy_stage: None,
        };
        assert!(format_dep_menu_label(&missing).starts_with("deno: Missing"));
    }

    #[test]
    fn test_escape_tray_label_windows_ampersand() {
        let escaped = escape_tray_label("Generate & Copy Pairing Code");
        if cfg!(target_os = "windows") {
            assert_eq!(escaped, "Generate && Copy Pairing Code");
        } else {
            assert_eq!(escaped, "Generate & Copy Pairing Code");
        }
    }
}
