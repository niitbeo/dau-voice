mod asr;
mod audio;
mod config;
mod google_stt;
mod model_manager;
mod mt_cloud;
mod mt_local;
mod refiner;
mod room;
mod server;
mod soniox_asr;
mod stabilizer;
mod ui;
mod usage;

use crate::config::{current_binary_size_mb, current_rss_mb};
use crate::room::RoomManager;
use crate::server::build_router;
use std::net::SocketAddr;
use std::time::Instant;

fn generate_os_admin_token() -> String {
    let mut bytes = [0u8; 16];
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                h_algorithm: *mut std::ffi::c_void,
                pb_buffer: *mut u8,
                cb_buffer: u32,
                dw_flags: u32,
            ) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status != 0 {
            panic!("Windows BCryptGenRandom failed with status {status}");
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

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let t_boot = Instant::now();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "auravoice_rs=info".into()),
        )
        .init();

    let mut port: u16 = 18888;
    let mut host = "0.0.0.0".to_string();
    let mut lan_ip_override: Option<String> = None;
    let mut admin_token: Option<String> = std::env::var("AURAVOICE_ADMIN_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if i + 1 < args.len() => {
                port = args[i + 1].parse().unwrap_or(18888);
                i += 2;
            }
            "--host" if i + 1 < args.len() => {
                host = args[i + 1].clone();
                i += 2;
            }
            "--lan-ip" if i + 1 < args.len() => {
                let ip = args[i + 1].trim().to_string();
                if !ip.is_empty() {
                    lan_ip_override = Some(ip);
                }
                i += 2;
            }
            "--admin-token" if i + 1 < args.len() => {
                let tok = args[i + 1].trim().to_string();
                if !tok.is_empty() {
                    admin_token = Some(tok);
                }
                i += 2;
            }
            _ => i += 1,
        }
    }

    // Always enforce an Admin Token for remote (LAN / Cloudflare Tunnel) operator access.
    // Direct local loopback on the host PC remains frictionless while audience Wi-Fi guests are blocked.
    let token_was_explicit = admin_token.is_some();
    let admin_token_val = admin_token.unwrap_or_else(generate_os_admin_token);
    let admin_token = Some(admin_token_val.clone());

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let cold_start_ms = (t_boot.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
    let manager = RoomManager::new_with_options(port, cold_start_ms, lan_ip_override, admin_token);
    manager.spawn_idle_reaper();
    let default_room = manager.default_room().await;

    let auth_mode = "Direct Loopback + Admin Token (Remote LAN / Cloudflare Locked)";
    println!("============================================================");
    println!(
        "  DAU Voice v{} — Pure-Rust TinyASR + Multi-Room Live AI",
        env!("CARGO_PKG_VERSION")
    );
    println!("  Da Nang University of Architecture (Apache-2.0 / 0đ Offline)");
    println!("============================================================");
    println!("  Cold start   : {:.1} ms", cold_start_ms);
    println!("  Binary size  : {:.2} MB (single static native exe)", current_binary_size_mb());
    println!("  Idle RAM     : {:.1} MB RSS", current_rss_mb());
    println!("  Admin Guard  : {auth_mode}");
    if !token_was_explicit {
        println!("  Admin Token  : {admin_token_val}");
    } else {
        println!("  Admin Token  : (configured via host/env — copy remote link in /rooms)");
    }
    println!("  Rooms Lobby  : http://127.0.0.1:{port}/rooms");
    println!("  Studio UI    : http://127.0.0.1:{port}");
    println!("  LED Overlay  : http://127.0.0.1:{port}/overlay");
    println!("  QR Audience  : {}", default_room.audience_url());
    println!("============================================================");

    let app = build_router(manager);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
