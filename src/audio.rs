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
pub const BROWSER_MIC_DEVICE_INDEX: usize = 1001;
pub const BROWSER_TAB_DEVICE_INDEX: usize = 1002;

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

/// Continuous-phase stateful resampler with cascaded 1-pole anti-aliasing pre-filter.
/// Avoids high-frequency aliasing (`48kHz -> 16kHz`) and eliminates sample drift across
/// `44.1kHz` callback boundaries without per-callback allocations.
struct Resampler16k {
    src_rate: u32,
    ratio: f64,
    phase: f64,
    prev_sample: f32,
    has_prev: bool,
    lp1: f32,
    lp2: f32,
    lp_alpha: f32,
    use_lp: bool,
}

impl Resampler16k {
    fn new(src_rate: u32) -> Self {
        let rate = src_rate.max(1);
        let ratio = rate as f64 / 16000.0;
        // Cutoff near 7.2 kHz (< 8 kHz Nyquist of 16 kHz) when downsampling > 1.15x
        let use_lp = rate > 18_400;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * 7200.0);
        let dt = 1.0 / (rate as f32);
        let lp_alpha = (dt / (rc + dt)).clamp(0.05, 1.0);
        Self {
            src_rate: rate,
            ratio,
            phase: 0.0,
            prev_sample: 0.0,
            has_prev: false,
            lp1: 0.0,
            lp2: 0.0,
            lp_alpha,
            use_lp,
        }
    }

    fn process(&mut self, mono: &[f32], out: &mut Vec<f32>) {
        if mono.is_empty() {
            return;
        }
        if self.src_rate == 16000 {
            out.extend_from_slice(mono);
            return;
        }
        // Apply anti-aliasing pre-filter in-place via streaming state & linearly interpolate
        let mut filtered_prev = self.prev_sample;
        for (i, &raw) in mono.iter().enumerate() {
            let cur = if self.use_lp {
                self.lp1 += self.lp_alpha * (raw - self.lp1);
                self.lp2 += self.lp_alpha * (self.lp1 - self.lp2);
                self.lp2
            } else {
                raw
            };
            if !self.has_prev {
                self.prev_sample = cur;
                filtered_prev = cur;
                self.has_prev = true;
                if self.phase <= 0.0 {
                    out.push(cur);
                    self.phase += self.ratio;
                }
                continue;
            }
            // Emit any output samples whose phase falls in [i_prev, i_cur] (relative interval [0.0, 1.0])
            while self.phase <= 1.0 {
                let frac = self.phase.clamp(0.0, 1.0) as f32;
                out.push(filtered_prev + (cur - filtered_prev) * frac);
                self.phase += self.ratio;
            }
            self.phase -= 1.0;
            filtered_prev = cur;
            let _ = i;
        }
        self.prev_sample = filtered_prev;
    }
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
            let mut resampler = Resampler16k::new(src_rate);
            let mut dropped_chunks: u64 = 0;
            let mut handle_samples = move |mono: &[f32]| {
                if mono.is_empty() {
                    return;
                }
                resampler.process(mono, &mut acc_16k);
                // Emit every 1600 samples (100 ms @ 16 kHz)
                while acc_16k.len() >= 1600 {
                    let chunk: Vec<f32> = acc_16k.drain(..1600).collect();
                    let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
                    let rms = (sum_sq / chunk.len() as f32).sqrt().min(1.0);
                    let _ = rms_tx.send(rms);
                    if pcm_tx.try_send(chunk).is_err() {
                        dropped_chunks += 1;
                        if dropped_chunks == 1 || dropped_chunks == 10 || dropped_chunks % 50 == 0 {
                            tracing::warn!(
                                "Audio PCM channel full — dropped {} chunk(s) (100ms each); ASR thread overloaded",
                                dropped_chunks
                            );
                        }
                    }
                }
            };

            let err_fn = |err| tracing::warn!("cpal stream error: {err}");
            let mut mono_buf: Vec<f32> = Vec::with_capacity(2048);
            let stream_res = match sample_format {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    stream_config,
                    move |data: &[f32], _| {
                        mono_buf.clear();
                        let inv_ch = 1.0 / (channels.max(1) as f32);
                        for fr in data.chunks(channels.max(1)) {
                            mono_buf.push(fr.iter().copied().sum::<f32>() * inv_ch);
                        }
                        handle_samples(&mono_buf);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    stream_config,
                    move |data: &[i16], _| {
                        mono_buf.clear();
                        let inv = 1.0 / (32768.0 * channels.max(1) as f32);
                        for fr in data.chunks(channels.max(1)) {
                            mono_buf.push(fr.iter().map(|&s| s as f32).sum::<f32>() * inv);
                        }
                        handle_samples(&mono_buf);
                    },
                    err_fn,
                    None,
                ),
                cpal::SampleFormat::U16 => device.build_input_stream(
                    stream_config,
                    move |data: &[u16], _| {
                        mono_buf.clear();
                        let inv = 1.0 / (32768.0 * channels.max(1) as f32);
                        for fr in data.chunks(channels.max(1)) {
                            mono_buf.push(
                                fr.iter().map(|&s| s as f32 - 32768.0).sum::<f32>() * inv,
                            );
                        }
                        handle_samples(&mono_buf);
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

#[cfg(test)]
mod tests {
    use super::Resampler16k;

    #[test]
    fn test_resampler_44k1_continuous_phase_no_drift() {
        let mut r = Resampler16k::new(44_100);
        let mut out = Vec::new();
        // Feed 1 second of 44.1 kHz audio in small 441-sample callbacks (10ms each)
        let chunk = vec![0.25f32; 441];
        for _ in 0..100 {
            r.process(&chunk, &mut out);
        }
        // Expected 16,000 samples ± 2 samples (no per-callback truncation drift!)
        assert!(
            (15_998..=16_002).contains(&out.len()),
            "Expected ~16000 samples from 1s of 44.1kHz, got {}",
            out.len()
        );
    }

    #[test]
    fn test_resampler_48k_to_16k_exact_rate() {
        let mut r = Resampler16k::new(48_000);
        let mut out = Vec::new();
        let chunk = vec![0.5f32; 480];
        for _ in 0..100 {
            r.process(&chunk, &mut out);
        }
        assert!(
            (15_998..=16_002).contains(&out.len()),
            "Expected ~16000 samples from 1s of 48kHz, got {}",
            out.len()
        );
    }
}
