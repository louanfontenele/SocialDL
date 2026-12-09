use socialdl_core::config::{AppConfig, AppDirectories};
use socialdl_core::error::SocialDlError;
use socialdl_core::storage::Storage;
use socialdl_server::run_bridge_server;
use socialdl_server::system::{
    SingleInstanceGuard, is_autostart_enabled, open_path_in_os, set_autostart_enabled,
};
use std::path::Path;
use std::sync::Arc;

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
            // 1) Vertical arrow shaft: x in [14.2, 17.8], y in [7.0, 18.0]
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

fn notify_pairing_code(code: &str) {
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

        let msg = format!(
            "New SocialDL Pairing Code (copied to clipboard):\n\n    {code}\n\nPaste this code into SocialDL in your browser (valid for 10 minutes)."
        );
        let title = "SocialDL Local Bridge";
        std::thread::spawn(move || {
            let w_msg: Vec<u16> = std::ffi::OsStr::new(&msg)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let w_title: Vec<u16> = std::ffi::OsStr::new(title)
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
        let script = format!(
            "display notification \"Pairing code {code} copied to clipboard\" with title \"SocialDL Bridge\""
        );
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .spawn();
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let body = format!("Pairing code {code} copied to clipboard.");
        let _ = std::process::Command::new("notify-send")
            .args(["SocialDL Bridge", &body])
            .spawn();
    }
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
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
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
        format!(
            "SocialDL Bridge v{} (127.0.0.1:{port})",
            env!("CARGO_PKG_VERSION")
        ),
        false,
        None,
    );
    // Win32 native menus treat a single '&' as an underline mnemonic accelerator; escape as '&&'
    let pair_item = MenuItem::new("Generate && Copy Pairing Code", true, None);
    let open_dir_item = MenuItem::new("Open Downloads Folder", true, None);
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
    let _ = menu.append(&autostart_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let pair_id = pair_item.id().clone();
    let open_id = open_dir_item.id().clone();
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

    // Native zero-CPU Win32 message loop
    unsafe {
        let mut msg: WinMsg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);

            while let Ok(id) = menu_rx.try_recv() {
                if id == pair_id {
                    let _ = issue_and_copy_pairing_code(&storage);
                } else if id == open_id {
                    open_downloads_dir_action(&dl_dir);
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
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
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
    let _ = menu.append(&autostart_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let pair_id = pair_item.id().clone();
    let open_id = open_dir_item.id().clone();
    let autostart_id = autostart_item.id().clone();
    let quit_id = quit_item.id().clone();

    let _tray = TrayIconBuilder::new()
        .with_tooltip(format!("SocialDL Local Bridge (127.0.0.1:{port})"))
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .map_err(|e| SocialDlError::Config(format!("Failed initializing macOS status bar: {e}")))?;

    let dirs_menu = dirs.clone();
    let storage_menu = Arc::clone(&storage);
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == pair_id {
            let _ = issue_and_copy_pairing_code(&storage_menu);
        } else if event.id == open_id {
            open_downloads_dir_action(&dl_dir);
        } else if event.id == autostart_id {
            let next = !is_autostart_enabled();
            let _ = set_autostart_enabled(next);
            autostart_item.set_checked(is_autostart_enabled());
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
            for pixel in data.chunks_exact_mut(4) {
                pixel.rotate_right(1); // RGBA -> ARGB32 network byte order for StatusNotifierItem
            }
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
            };
            tray.spawn().await.ok()
        } else {
            None
        };

        run_bridge_server(dirs, config, storage, false).await
    })
}
