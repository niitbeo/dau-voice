mod asr;
mod audio;
mod config;
mod google_stt;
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
use crate::room::AppState;
use crate::server::build_router;
use std::net::SocketAddr;
use std::time::Instant;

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
            _ => i += 1,
        }
    }

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let cold_start_ms = (t_boot.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
    let state = AppState::new(port, cold_start_ms);

    println!("============================================================");
    println!("  AuraVoice-RS v0.1.0 — 100% Pure Rust Voice & Metal GPU AI");
    println!("============================================================");
    println!("  Cold start   : {:.1} ms", cold_start_ms);
    println!("  Binary size  : {:.2} MB (single static native exe)", current_binary_size_mb());
    println!("  Idle RAM     : {:.1} MB RSS", current_rss_mb());
    println!("  Studio UI    : http://127.0.0.1:{port}");
    println!("  LED Overlay  : http://127.0.0.1:{port}/overlay");
    println!("  QR Audience  : {}", state.audience_url());
    println!("============================================================");

    let app = build_router(state);
    axum::serve(listener, app).await?;
    Ok(())
}
