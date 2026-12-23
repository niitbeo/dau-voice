#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Manager, RunEvent};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct SidecarState(Arc<Mutex<Option<Child>>>);

impl SidecarState {
    fn kill_if_running(&self) {
        if let Ok(mut guard) = self.0.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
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
        dir.join("binaries").join("auravoice-rs-x86_64-pc-windows-msvc.exe"),
        dir.join("auravoice-rs"),
    ];

    candidates.into_iter().find(|p| p.is_file())
}

fn spawn_backend(port: u16) -> Result<Child, String> {
    let sidecar = resolve_sidecar_path()
        .ok_or_else(|| "Khong tim thay file auravoice-rs.exe ben canh ung dung.".to_string())?;

    let mut cmd = Command::new(&sidecar);
    cmd.args(["--port", &port.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("Khong the khoi dong {}: {e}", sidecar.display()))
}

fn wait_for_port(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(120),
        )
        .is_ok()
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    false
}

fn main() {
    let sidecar_holder: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let setup_holder = sidecar_holder.clone();

    let app = tauri::Builder::default()
        .manage(SidecarState(sidecar_holder.clone()))
        .setup(move |app| {
            let port = find_free_port(18888);
            let handle = app.handle().clone();
            let holder = setup_holder.clone();

            std::thread::spawn(move || match spawn_backend(port) {
                Ok(child) => {
                    if let Ok(mut guard) = holder.lock() {
                        *guard = Some(child);
                    }
                    if wait_for_port(port, Duration::from_secs(10)) {
                        if let Some(win) = handle.get_webview_window("main") {
                            if let Ok(url) = tauri::Url::parse(&format!("http://127.0.0.1:{port}/"))
                            {
                                let _ = win.navigate(url);
                            }
                        }
                    } else if let Some(win) = handle.get_webview_window("main") {
                        let _ = win.eval(
                            "document.getElementById('status').textContent = 'Lỗi: Máy chủ AI cục bộ không phản hồi kịp thời.';",
                        );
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
