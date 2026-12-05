use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::Serialize;
#[cfg(target_os = "macos")]
use std::io::Read;
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

pub const SYSTEM_AUDIO_DEVICE_INDEX: usize = 999;

#[cfg(target_os = "macos")]
pub fn find_macos_system_helper() -> Option<PathBuf> {
    let mut candidates = vec![PathBuf::from("./voicerecore-macos-helper")];
    if let Some(home) = dirs::home_dir() {
        candidates.push(
            home.join("VOICERECORE")
                .join("native-macos")
                .join("voicerecore-macos-helper"),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub fn find_macos_system_helper() -> Option<PathBuf> {
    None
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioDeviceInfo {
    pub index: usize,
    pub name: String,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

pub fn list_input_devices() -> Vec<AudioDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()))
        .unwrap_or_default();

    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    if find_macos_system_helper().is_some() {
        out.push(AudioDeviceInfo {
            index: SYSTEM_AUDIO_DEVICE_INDEX,
            name: "Âm thanh máy (YouTube / Video — ScreenCaptureKit)".to_string(),
            is_default: false,
            sample_rate: 16000,
            channels: 1,
        });
    }
    #[cfg(target_os = "windows")]
    if host.default_output_device().is_some() {
        out.push(AudioDeviceInfo {
            index: SYSTEM_AUDIO_DEVICE_INDEX,
            name: "Âm thanh máy (YouTube / Zoom — Windows WASAPI Loopback)".to_string(),
            is_default: false,
            sample_rate: 16000,
            channels: 1,
        });
    }
    if let Ok(devices) = host.input_devices() {
        for (idx, dev) in devices.enumerate() {
            let name = dev
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_else(|_| format!("Input Device #{idx}"));
            let cfg = dev.default_input_config().ok();
            let sample_rate = cfg.as_ref().map(|c| c.sample_rate()).unwrap_or(16000);
            let channels = cfg.as_ref().map(|c| c.channels()).unwrap_or(1);
            out.push(AudioDeviceInfo {
                index: idx,
                is_default: !default_name.is_empty() && name == default_name,
                name,
                sample_rate,
                channels,
            });
        }
    }
    out
}

/// Linear resampler from arbitrary input rate (e.g. 48000 / 44100 Hz) to 16000 Hz mono f32.
fn resample_to_16k(mono: &[f32], src_rate: u32) -> Vec<f32> {
    if src_rate == 16000 || mono.is_empty() {
        return mono.to_vec();
    }
    let ratio = src_rate as f64 / 16000.0;
    let out_len = ((mono.len() as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = mono[idx.min(mono.len() - 1)];
        let s1 = mono[(idx + 1).min(mono.len() - 1)];
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

pub struct MicCaptureHandle {
    stop_flag: Arc<AtomicBool>,
    child_proc: Option<Arc<std::sync::Mutex<Option<std::process::Child>>>>,
    join_handle: Option<std::thread::JoinHandle<()>>,
}

impl MicCaptureHandle {
    pub fn stop(mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(cp) = self.child_proc.take() {
            if let Ok(mut guard) = cp.lock() {
                if let Some(mut c) = guard.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
        }
        if let Some(h) = self.join_handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for MicCaptureHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(cp) = &self.child_proc {
            if let Ok(mut guard) = cp.lock() {
                if let Some(mut c) = guard.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
        }
    }
}

/// Starts live Pure-Rust `cpal` capture (or system audio loopback on macOS/Windows if index == 999).
/// Emits 16kHz mono PCM chunks (`~100ms` = 1600 samples) and live RMS level (`0.0..1.0`).
pub fn start_mic_capture(
    device_index: Option<usize>,
    pcm_tx: mpsc::SyncSender<Vec<f32>>,
    rms_tx: tokio::sync::broadcast::Sender<f32>,
) -> Result<(MicCaptureHandle, String)> {
    if device_index == Some(SYSTEM_AUDIO_DEVICE_INDEX) {
        #[cfg(target_os = "macos")]
        {
            return start_macos_system_capture(pcm_tx, rms_tx);
        }
        #[cfg(target_os = "windows")]
        {
            return start_windows_loopback_capture(pcm_tx, rms_tx);
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            return Err(anyhow!(
                "Thu âm thanh hệ thống chỉ hỗ trợ macOS (ScreenCaptureKit) hoặc Windows (WASAPI Loopback)"
            ));
        }
    }
    start_cpal_capture(
        false,
        device_index,
        pcm_tx,
        rms_tx,
        "Default Microphone",
        "Không tìm thấy micro đầu vào nào",
    )
}

#[cfg(target_os = "windows")]
fn start_windows_loopback_capture(
    pcm_tx: mpsc::SyncSender<Vec<f32>>,
    rms_tx: tokio::sync::broadcast::Sender<f32>,
) -> Result<(MicCaptureHandle, String)> {
    start_cpal_capture(
        true,
        None,
        pcm_tx,
        rms_tx,
        "Windows WASAPI Loopback",
        "Không tìm thấy thiết bị loa Windows mặc định cho WASAPI Loopback",
    )
}

fn start_cpal_capture(
    use_output_loopback: bool,
    device_index: Option<usize>,
    pcm_tx: mpsc::SyncSender<Vec<f32>>,
    rms_tx: tokio::sync::broadcast::Sender<f32>,
    fallback_label: &str,
    not_found_msg: &str,
) -> Result<(MicCaptureHandle, String)> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<String>>();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();
    let fallback_name = fallback_label.to_string();
    let missing_err = not_found_msg.to_string();

    let join_handle = std::thread::Builder::new()
        .name("auravoice-cpal".into())
        .spawn(move || {
            let host = cpal::default_host();
            let device = if use_output_loopback {
                host.default_output_device()
            } else {
                match device_index {
                    Some(idx) => host
                        .input_devices()
                        .ok()
                        .and_then(|mut it| it.nth(idx))
                        .or_else(|| host.default_input_device()),
                    None => host.default_input_device(),
                }
            };
            let Some(device) = device else {
                let _ = ready_tx.send(Err(anyhow!("{missing_err}")));
                return;
            };
            let dev_name = device
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or(fallback_name);

            let cfg = if use_output_loopback {
                device.default_output_config()
            } else {
                device.default_input_config()
            };
            let cfg = match cfg {
                Ok(c) => c,
                Err(e) => {
                    let _ = ready_tx.send(Err(anyhow!("Không lấy được cấu hình âm thanh: {e}")));
                    return;
                }
            };

            let src_rate = cfg.sample_rate();
            let channels = cfg.channels() as usize;
            let sample_format = cfg.sample_format();
            let stream_config: cpal::StreamConfig = cfg.into();

            let mut acc_16k: Vec<f32> = Vec::with_capacity(3200);
            let mut handle_samples = move |mono: Vec<f32>| {
                if mono.is_empty() {
                    return;
                }
                let resampled = resample_to_16k(&mono, src_rate);
                acc_16k.extend_from_slice(&resampled);
                // Emit every 1600 samples (100 ms @ 16 kHz)
                while acc_16k.len() >= 1600 {
                    let chunk: Vec<f32> = acc_16k.drain(..1600).collect();
                    let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
                    let rms = (sum_sq / chunk.len() as f32).sqrt().min(1.0);
                    let _ = rms_tx.send(rms);
                    let _ = pcm_tx.try_send(chunk);
                }
            };

            let err_fn = |err| tracing::warn!("cpal stream error: {err}");
            let stream_res = match sample_format {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    stream_config,
                    move |data: &[f32], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|fr| fr.iter().copied().sum::<f32>() / channels as f32)
                            .collect();
                        handle_samples(mono);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    stream_config,
                    move |data: &[i16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|fr| {
                                fr.iter().map(|&s| s as f32 / 32768.0).sum::<f32>()
                                    / channels as f32
                            })
                            .collect();
                        handle_samples(mono);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::U16 => device.build_input_stream(
                    stream_config,
                    move |data: &[u16], _| {
                        let mono: Vec<f32> = data
                            .chunks(channels)
                            .map(|fr| {
                                fr.iter()
                                    .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                    .sum::<f32>()
                                    / channels as f32
                            })
                            .collect();
                        handle_samples(mono);
                    },
                    err_fn,
                    None,
                ),
                other => {
                    let _ = ready_tx.send(Err(anyhow!("Unsupported sample format: {other:?}")));
                    return;
                }
            };

            let stream = match stream_res {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(anyhow!("Không mở được luồng cpal: {e}")));
                    return;
                }
            };

            if let Err(e) = stream.play() {
                let _ = ready_tx.send(Err(anyhow!("Không chạy được luồng âm thanh: {e}")));
                return;
            }

            let tag = if use_output_loopback { "Loopback " } else { "" };
            let _ = ready_tx.send(Ok(format!("{tag}{dev_name} ({src_rate} Hz -> 16 kHz)")));
            while !stop_clone.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            drop(stream);
        })
        .context("Failed to spawn cpal audio thread")?;

    let info = ready_rx
        .recv()
        .context("Audio thread closed before ready")??;

    Ok((
        MicCaptureHandle {
            stop_flag,
            child_proc: None,
            join_handle: Some(join_handle),
        },
        info,
    ))
}

#[cfg(target_os = "macos")]
fn start_macos_system_capture(
    pcm_tx: mpsc::SyncSender<Vec<f32>>,
    rms_tx: tokio::sync::broadcast::Sender<f32>,
) -> Result<(MicCaptureHandle, String)> {
    let helper = find_macos_system_helper()
        .ok_or_else(|| anyhow!("Không tìm thấy macOS ScreenCaptureKit helper"))?;

    let mut child = Command::new(&helper)
        .args(["--mode", "system-pcm"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Không khởi chạy được macOS ScreenCaptureKit helper")?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Helper stdout missing"))?;

    let child_arc = Arc::new(std::sync::Mutex::new(Some(child)));
    let child_bg = child_arc.clone();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();

    let join_handle = std::thread::Builder::new()
        .name("auravoice-sysaudio".into())
        .spawn(move || {
            // 1600 samples * 2 bytes (i16 LE) = 3200 bytes = 100 ms @ 16 kHz
            let mut raw_buf = vec![0u8; 3200];
            while !stop_clone.load(Ordering::Relaxed) {
                let mut filled = 0usize;
                let mut eof = false;
                while filled < raw_buf.len() {
                    if stop_clone.load(Ordering::Relaxed) {
                        eof = true;
                        break;
                    }
                    match stdout.read(&mut raw_buf[filled..]) {
                        Ok(0) => {
                            eof = true;
                            break;
                        }
                        Ok(n) => filled += n,
                        Err(_) => {
                            eof = true;
                            break;
                        }
                    }
                }
                if eof {
                    break;
                }
                let mut samples = Vec::with_capacity(1600);
                let mut sum_sq = 0.0f32;
                for pair in raw_buf.chunks_exact(2) {
                    let s = i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.0;
                    sum_sq += s * s;
                    samples.push(s);
                }
                let rms = (sum_sq / samples.len() as f32).sqrt().min(1.0);
                let _ = rms_tx.send(rms);
                let _ = pcm_tx.try_send(samples);
            }
            if let Ok(mut guard) = child_bg.lock() {
                if let Some(mut c) = guard.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
        })
        .context("Failed to spawn macOS system audio thread")?;

    Ok((
        MicCaptureHandle {
            stop_flag,
            child_proc: Some(child_arc),
            join_handle: Some(join_handle),
        },
        "Âm thanh máy (ScreenCaptureKit 16 kHz)".to_string(),
    ))
}
