#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Windows Job Object handle with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so that even if
/// `dau-voice.exe` crashes or is terminated via Task Manager, Windows OS immediately kills
/// the `auravoice-rs.exe` sidecar (zero orphaned audio/port locks!).
#[cfg(windows)]
struct WinJobGuard(*mut std::ffi::c_void);

#[cfg(windows)]
unsafe impl Send for WinJobGuard {}
#[cfg(windows)]
unsafe impl Sync for WinJobGuard {}

#[cfg(windows)]
impl Drop for WinJobGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                win_ffi::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
mod win_ffi {
    use std::ffi::c_void;

    pub const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
    pub const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

    #[repr(C)]
    #[derive(Default)]
    pub struct JobObjectBasicLimitInformation {
        pub per_process_user_time_limit: i64,
        pub per_job_user_time_limit: i64,
        pub limit_flags: u32,
        pub minimum_working_set_size: usize,
        pub maximum_working_set_size: usize,
        pub active_process_limit: u32,
        pub affinity: usize,
        pub priority_class: u32,
        pub scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct IoCounters {
        pub read_operation_count: u64,
        pub write_operation_count: u64,
        pub other_operation_count: u64,
        pub read_transfer_count: u64,
        pub write_transfer_count: u64,
        pub other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct JobObjectExtendedLimitInformation {
        pub basic_limit_information: JobObjectBasicLimitInformation,
        pub io_info: IoCounters,
        pub process_memory_limit: usize,
        pub job_memory_limit: usize,
        pub peak_process_memory_used: usize,
        pub peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateJobObjectW(lp_job_attributes: *mut c_void, lp_name: *const u16)
            -> *mut c_void;
        pub fn SetInformationJobObject(
            h_job: *mut c_void,
            job_object_info_class: u32,
            lp_job_object_info: *const c_void,
            cb_job_object_info_length: u32,
        ) -> i32;
        pub fn AssignProcessToJobObject(h_job: *mut c_void, h_process: *mut c_void) -> i32;
        pub fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    #[link(name = "bcrypt")]
    extern "system" {
        pub fn BCryptGenRandom(
            h_algorithm: *mut c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }
}

#[cfg(windows)]
fn attach_kill_on_close_job(child: &Child) -> Option<WinJobGuard> {
    unsafe {
        let job = win_ffi::CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut info = win_ffi::JobObjectExtendedLimitInformation::default();
        info.basic_limit_information.limit_flags = win_ffi::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok_set = win_ffi::SetInformationJobObject(
            job,
            win_ffi::JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
            &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<win_ffi::JobObjectExtendedLimitInformation>() as u32,
        );
        if ok_set == 0 {
            win_ffi::CloseHandle(job);
            return None;
        }
        let ok_assign = win_ffi::AssignProcessToJobObject(job, child.as_raw_handle() as *mut _);
        if ok_assign == 0 {
            win_ffi::CloseHandle(job);
            return None;
        }
        Some(WinJobGuard(job))
    }
}

fn generate_admin_token() -> String {
    let mut bytes = [0u8; 16];
    #[cfg(windows)]
    unsafe {
        let st = win_ffi::BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            win_ffi::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        );
        if st != 0 {
            panic!("BCryptGenRandom failed: {st}");
        }
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut f = std::fs::File::open("/dev/urandom").expect("open /dev/urandom");
        f.read_exact(&mut bytes).expect("read /dev/urandom");
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct SidecarHandle {
    child: Option<Child>,
    #[cfg(windows)]
    _job: Option<WinJobGuard>,
}

struct SidecarState {
    handle: Arc<Mutex<SidecarHandle>>,
    port: Arc<AtomicU16>,
    admin_token: Arc<Mutex<String>>,
    quitting: Arc<AtomicBool>,
}

impl SidecarState {
    fn kill_if_running(&self) {
        if let Ok(mut guard) = self.handle.lock() {
            if let Some(mut child) = guard.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            #[cfg(windows)]
            {
                guard._job = None;
            }
        }
    }

    fn current_port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    fn current_token(&self) -> String {
        self.admin_token
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Lightweight zero-dependency check against local sidecar `/api/rooms` to determine if
/// any conference room is currently live before deciding whether `X` hides to tray or exits.
fn has_active_translation_room(port: u16, admin_token: &str) -> bool {
    if port == 0 {
        return false;
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
    let req = format!(
        "GET /api/rooms HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Admin-Token: {admin_token}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut body = String::new();
    let _ = stream.read_to_string(&mut body);
    if let Some(idx) = body.find("\"active_rooms\"") {
        let rest = &body[idx + "\"active_rooms\"".len()..];
        if let Some(colon) = rest.find(':') {
            let digits: String = rest[colon + 1..]
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = digits.parse::<usize>() {
                return n > 0;
            }
        }
    }
    false
}

fn open_url_external(url: &str) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn restore_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn find_free_port(preferred: u16) -> u16 {
    for port in preferred..=preferred.saturating_add(64) {
        if TcpListener::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(preferred)
}

fn resolve_sidecar_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;

    let candidates = [
        dir.join("auravoice-rs.exe"),
        dir.join("auravoice-rs-x86_64-pc-windows-msvc.exe"),
        dir.join("binaries")
            .join("auravoice-rs-x86_64-pc-windows-msvc.exe"),
        dir.join("auravoice-rs"),
    ];

    candidates.into_iter().find(|p| p.is_file())
}

fn open_sidecar_log() -> (Stdio, Stdio) {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let log_dir = base.join(".cache").join("voicerecore");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("sidecar.log");
    if let Ok(f1) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
    {
        if let Ok(f2) = f1.try_clone() {
            return (Stdio::from(f1), Stdio::from(f2));
        }
    }
    (Stdio::null(), Stdio::null())
}

fn spawn_backend(port: u16, admin_token: &str) -> Result<Child, String> {
    let sidecar = resolve_sidecar_path()
        .ok_or_else(|| "Không tìm thấy file auravoice-rs.exe bên cạnh ứng dụng.".to_string())?;

    let (stdout, stderr) = open_sidecar_log();
    let mut cmd = Command::new(&sidecar);
    cmd.args(["--port", &port.to_string(), "--admin-token", admin_token])
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(stderr);

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("Không thể khởi động {}: {e}", sidecar.display()))
}

enum StartupOutcome {
    Ready,
    ExitedEarly(Option<i32>),
    TimedOut,
}

fn wait_for_port_or_exit(
    port: u16,
    holder: &Arc<Mutex<SidecarHandle>>,
    timeout: Duration,
) -> StartupOutcome {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(120),
        )
        .is_ok()
        {
            return StartupOutcome::Ready;
        }
        if let Ok(mut guard) = holder.lock() {
            if let Some(child) = guard.child.as_mut() {
                if let Ok(Some(status)) = child.try_wait() {
                    return StartupOutcome::ExitedEarly(status.code());
                }
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    StartupOutcome::TimedOut
}

fn main() {
    let sidecar_holder: Arc<Mutex<SidecarHandle>> = Arc::new(Mutex::new(SidecarHandle {
        child: None,
        #[cfg(windows)]
        _job: None,
    }));
    let port_shared = Arc::new(AtomicU16::new(0));
    let token_shared = Arc::new(Mutex::new(String::new()));
    let quitting_shared = Arc::new(AtomicBool::new(false));

    let setup_holder = sidecar_holder.clone();
    let setup_port = port_shared.clone();
    let setup_token = token_shared.clone();

    let app = tauri::Builder::default()
        .manage(SidecarState {
            handle: sidecar_holder.clone(),
            port: port_shared.clone(),
            admin_token: token_shared.clone(),
            quitting: quitting_shared.clone(),
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app_handle = window.app_handle();
                if let Some(state) = app_handle.try_state::<SidecarState>() {
                    if !state.quitting.load(Ordering::SeqCst) {
                        let port = state.current_port();
                        let tok = state.current_token();
                        if has_active_translation_room(port, &tok) {
                            // Protect live auditorium conference from accidental X-click: hide to tray!
                            api.prevent_close();
                            let _ = window.hide();
                            return;
                        }
                    }
                }
            }
        })
        .setup(move |app| {
            let port = find_free_port(18888);
            let admin_token = generate_admin_token();
            setup_port.store(port, Ordering::Relaxed);
            if let Ok(mut g) = setup_token.lock() {
                *g = admin_token.clone();
            }

            // Build Windows/macOS System Tray icon + menu for background conference operation
            let show_i = MenuItem::with_id(app, "show", "Mở cửa sổ điều khiển DAU Voice", true, None::<&str>)?;
            let overlay_i = MenuItem::with_id(app, "overlay", "Mở màn hình chiếu LED", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Thoát hoàn toàn DAU Voice", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_i, &overlay_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::with_id("dau-voice-tray")
                .tooltip("DAU Voice v2.0 — Phiên dịch Hội nghị")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        restore_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => restore_main_window(app),
                    "overlay" => {
                        if let Some(st) = app.try_state::<SidecarState>() {
                            let p = st.current_port();
                            let t = st.current_token();
                            if p > 0 {
                                open_url_external(&format!("http://127.0.0.1:{p}/overlay?token={t}"));
                            }
                        }
                    }
                    "quit" => {
                        if let Some(st) = app.try_state::<SidecarState>() {
                            st.quitting.store(true, Ordering::SeqCst);
                            st.kill_if_running();
                        }
                        app.exit(0);
                    }
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            let handle = app.handle().clone();
            let holder = setup_holder.clone();

            std::thread::spawn(move || match spawn_backend(port, &admin_token) {
                Ok(child) => {
                    #[cfg(windows)]
                    let job = attach_kill_on_close_job(&child);
                    if let Ok(mut guard) = holder.lock() {
                        guard.child = Some(child);
                        #[cfg(windows)]
                        {
                            guard._job = job;
                        }
                    }
                    match wait_for_port_or_exit(port, &holder, Duration::from_secs(12)) {
                        StartupOutcome::Ready => {
                            if let Some(win) = handle.get_webview_window("main") {
                                if let Ok(url) = tauri::Url::parse(&format!(
                                    "http://127.0.0.1:{port}/?token={admin_token}"
                                )) {
                                    let _ = win.navigate(url);
                                }
                            }
                        }
                        StartupOutcome::ExitedEarly(code) => {
                            if let Some(win) = handle.get_webview_window("main") {
                                // 0xC0000135 (-1073741515) = STATUS_DLL_NOT_FOUND (e.g. missing vulkan-1.dll on old PC)
                                let msg = if code == Some(-1073741515) {
                                    "Máy tính này chưa có driver Vulkan (thiếu vulkan-1.dll). Vui lòng tải bản DAU-Voice CPU-Universal (-CPU-setup.exe) để chạy không cần card rời."
                                } else {
                                    "Máy chủ AI cục bộ thoát sớm. Kiểm tra nhật ký tại %USERPROFILE%\\.cache\\voicerecore\\sidecar.log."
                                };
                                let safe = msg.replace('\\', "\\\\").replace('\'', "\\'");
                                let _ = win.eval(&format!(
                                    "document.getElementById('status').textContent = '{safe}';"
                                ));
                            }
                        }
                        StartupOutcome::TimedOut => {
                            if let Some(win) = handle.get_webview_window("main") {
                                let _ = win.eval(
                                    "document.getElementById('status').textContent = 'Lỗi: Máy chủ AI cục bộ không phản hồi kịp thời.';",
                                );
                            }
                        }
                    }
                }
                Err(err) => {
                    if let Some(win) = handle.get_webview_window("main") {
                        let safe = err.replace('\\', "\\\\").replace('\'', "\\'");
                        let _ = win.eval(&format!(
                            "document.getElementById('status').textContent = 'Lỗi khởi động: {safe}';"
                        ));
                    }
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to build DAU Voice desktop application");

    app.run(move |app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<SidecarState>() {
                state.kill_if_running();
            }
        }
    });
}
