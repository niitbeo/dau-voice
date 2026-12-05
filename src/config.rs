use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LangInfo {
    pub code: &'static str,       // NLLB-style code e.g. "vie_Latn"
    pub short: &'static str,      // ISO-639-1 e.g. "vi"
    pub label_vi: &'static str,   // Vietnamese UI label
    pub native: &'static str,     // Native name for QR chip
    pub english: &'static str,    // English name for Hy-MT2 prompt
    pub quick_chip: bool,
}

pub const LANGUAGES: &[LangInfo] = &[
    LangInfo { code: "vie_Latn", short: "vi", label_vi: "Tiếng Việt", native: "Tiếng Việt", english: "Vietnamese", quick_chip: true },
    LangInfo { code: "eng_Latn", short: "en", label_vi: "Tiếng Anh", native: "English", english: "English", quick_chip: true },
    LangInfo { code: "kor_Hang", short: "ko", label_vi: "Tiếng Hàn", native: "한국어", english: "Korean", quick_chip: true },
    LangInfo { code: "jpn_Jpan", short: "ja", label_vi: "Tiếng Nhật", native: "日本語", english: "Japanese", quick_chip: true },
    LangInfo { code: "zho_Hans", short: "zh-CN", label_vi: "Tiếng Trung (Giản thể)", native: "中文", english: "Simplified Chinese", quick_chip: true },
    LangInfo { code: "zho_Hant", short: "zh-TW", label_vi: "Tiếng Trung (Phồn thể)", native: "繁體中文", english: "Traditional Chinese", quick_chip: false },
    LangInfo { code: "tha_Thai", short: "th", label_vi: "Tiếng Thái", native: "ไทย", english: "Thai", quick_chip: true },
    LangInfo { code: "fra_Latn", short: "fr", label_vi: "Tiếng Pháp", native: "Français", english: "French", quick_chip: true },
    LangInfo { code: "deu_Latn", short: "de", label_vi: "Tiếng Đức", native: "Deutsch", english: "German", quick_chip: true },
    LangInfo { code: "spa_Latn", short: "es", label_vi: "Tiếng Tây Ban Nha", native: "Español", english: "Spanish", quick_chip: false },
    LangInfo { code: "rus_Cyrl", short: "ru", label_vi: "Tiếng Nga", native: "Русский", english: "Russian", quick_chip: false },
    LangInfo { code: "ind_Latn", short: "id", label_vi: "Tiếng Indonesia", native: "Bahasa Indonesia", english: "Indonesian", quick_chip: false },
    LangInfo { code: "khm_Khmr", short: "km", label_vi: "Tiếng Khmer", native: "ភាសាខ្មែរ", english: "Khmer", quick_chip: false },
    LangInfo { code: "lao_Laoo", short: "lo", label_vi: "Tiếng Lào", native: "ລາວ", english: "Lao", quick_chip: false },
    LangInfo { code: "ita_Latn", short: "it", label_vi: "Tiếng Ý", native: "Italiano", english: "Italian", quick_chip: false },
    LangInfo { code: "por_Latn", short: "pt", label_vi: "Tiếng Bồ Đào Nha", native: "Português", english: "Portuguese", quick_chip: false },
    LangInfo { code: "arb_Arab", short: "ar", label_vi: "Tiếng Ả Rập", native: "العربية", english: "Arabic", quick_chip: false },
    LangInfo { code: "hin_Deva", short: "hi", label_vi: "Tiếng Hindi", native: "हिन्दी", english: "Hindi", quick_chip: false },
];

pub fn find_lang(code: &str) -> &'static LangInfo {
    LANGUAGES
        .iter()
        .find(|l| l.code == code || l.short.eq_ignore_ascii_case(code))
        .unwrap_or(&LANGUAGES[1])
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredModels {
    pub cache_root: PathBuf,
    pub zipformer_vi: Option<PathBuf>,
    pub zipformer_vi_70k: Option<PathBuf>,
    pub zipformer_multi: Option<PathBuf>,
    pub whisper_turbo: Option<PathBuf>,
    pub moonshine_en: Option<PathBuf>,
    pub moonshine_ja: Option<PathBuf>,
    pub moonshine_ko: Option<PathBuf>,
    pub silero_vad: Option<PathBuf>,
    pub hy_mt2_gguf: Option<PathBuf>,
    pub gemmax2_2b_gguf: Option<PathBuf>,
    pub hy_mt15_7b_gguf: Option<PathBuf>,
}

impl DiscoveredModels {
    pub fn discover() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let cache_root = home.join(".cache").join("voicerecore");
        let models = cache_root.join("models");

        let dir_if = |name: &str| {
            let p = models.join(name);
            if p.is_dir() { Some(p) } else { None }
        };

        let whisper_turbo = dir_if("sherpa-onnx-whisper-turbo");
        let silero_vad = whisper_turbo
            .as_ref()
            .map(|d| d.join("silero_vad_v5.onnx"))
            .filter(|p| p.is_file());

        let hy_mt2_gguf = dir_if("hy-mt2-1.8b-gguf")
            .map(|d| d.join("Hy-MT2-1.8B-Q4_K_M.gguf"))
            .filter(|p| p.is_file());

        let gemmax2_2b_gguf = dir_if("gemmax2-28-2b-gguf")
            .map(|d| d.join("GemmaX2-28-2B-v0.1.Q4_K_M.gguf"))
            .filter(|p| p.is_file());

        let hy_mt15_7b_gguf = dir_if("hy-mt1.5-7b-gguf").and_then(|d| {
            let preferred = d.join("HY-MT1.5-7B-Q4_K_M.gguf");
            if preferred.is_file() {
                return Some(preferred);
            }
            std::fs::read_dir(&d)
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|s| s.to_str())
                            .map(|ext| ext.eq_ignore_ascii_case("gguf"))
                            .unwrap_or(false)
                })
        });

        let zipformer_vi_70k = dir_if("sherpa-onnx-zipformer-vi-int8-2025-04-20")
            .or_else(|| dir_if("sherpa-onnx-zipformer-vi-2025-04-20"));

        Self {
            cache_root,
            zipformer_vi: dir_if("zipformer-30m-streaming-vi"),
            zipformer_vi_70k,
            zipformer_multi: dir_if("sherpa-onnx-streaming-zipformer-ar_en_id_ja_ru_th_vi_zh-2025-02-10"),
            whisper_turbo,
            moonshine_en: dir_if("sherpa-onnx-moonshine-base-en-quantized-2026-02-27"),
            moonshine_ja: dir_if("sherpa-onnx-moonshine-base-ja-quantized-2026-02-27"),
            moonshine_ko: dir_if("sherpa-onnx-moonshine-tiny-ko-quantized-2026-02-27"),
            silero_vad,
            hy_mt2_gguf,
            gemmax2_2b_gguf,
            hy_mt15_7b_gguf,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SharedCloudConfig {
    #[serde(default)]
    pub google_api_key: String,
    #[serde(default)]
    pub soniox_api_key: String,
    #[serde(default)]
    pub gemini_api_key: String,
}

impl SharedCloudConfig {
    /// Read-only load from existing VOICERECORE cloud_config.json (never modifies VOICERECORE files).
    pub fn load_readonly(cache_root: &Path) -> Self {
        let path = cache_root.join("cloud_config.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return Self::default();
        };
        let provider_key = |prov: &str, flat: &str| -> String {
            v.get("providers")
                .and_then(|p| p.get(prov))
                .and_then(|obj| obj.get("api_key"))
                .and_then(|x| x.as_str())
                .or_else(|| v.get(flat).and_then(|x| x.as_str()))
                .unwrap_or("")
                .trim()
                .to_string()
        };
        Self {
            google_api_key: provider_key("google", "google_api_key"),
            soniox_api_key: provider_key("soniox", "soniox_api_key"),
            gemini_api_key: provider_key("gemini", "gemini_api_key"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SharedGlossary {
    pub asr_fixes: Vec<(String, String)>,
    pub term_locks: Vec<(String, String)>,
}

#[allow(dead_code)]
impl SharedGlossary {
    pub fn load_readonly(cache_root: &Path) -> Self {
        let path = cache_root.join("glossary.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return Self::default();
        };
        if !v.get("enabled").and_then(|b| b.as_bool()).unwrap_or(true) {
            return Self::default();
        }
        let mut out = Self::default();
        if let Some(arr) = v.get("asr_fixes").and_then(|x| x.as_array()) {
            for item in arr {
                if let (Some(w), Some(r)) = (
                    item.get("wrong").and_then(|x| x.as_str()),
                    item.get("right").and_then(|x| x.as_str()),
                ) {
                    if !w.trim().is_empty() && !r.trim().is_empty() {
                        out.asr_fixes.push((w.trim().to_string(), r.trim().to_string()));
                    }
                }
            }
        }
        if let Some(arr) = v.get("term_locks").and_then(|x| x.as_array()) {
            for item in arr {
                if let Some(s) = item.get("source").and_then(|x| x.as_str()) {
                    let t = item
                        .get("target")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .trim();
                    if !s.trim().is_empty() {
                        out.term_locks.push((
                            s.trim().to_string(),
                            if t.is_empty() { s.trim().to_string() } else { t.to_string() },
                        ));
                    }
                }
            }
        }
        out
    }

    pub fn apply_asr_fixes(&self, text: &str) -> String {
        let mut s = text.to_string();
        for (wrong, right) in &self.asr_fixes {
            if !wrong.is_empty() && s.to_lowercase().contains(&wrong.to_lowercase()) {
                // Case-insensitive simple replace
                let lower = s.to_lowercase();
                let w_low = wrong.to_lowercase();
                if let Some(pos) = lower.find(&w_low) {
                    if s.is_char_boundary(pos) && s.is_char_boundary(pos + wrong.len()) {
                        s.replace_range(pos..pos + wrong.len(), right);
                    }
                }
            }
        }
        s
    }

    pub fn matched_terms(&self, text: &str) -> Vec<(String, String)> {
        let low = text.to_lowercase();
        self.term_locks
            .iter()
            .filter(|(src, _)| !src.is_empty() && low.contains(&src.to_lowercase()))
            .take(8)
            .cloned()
            .collect()
    }
}

#[cfg(unix)]
pub fn current_rss_mb() -> f64 {
    let pid = std::process::id().to_string();
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output();
    if let Ok(o) = out {
        if let Ok(s) = String::from_utf8(o.stdout) {
            if let Ok(kb) = s.trim().parse::<f64>() {
                return (kb / 1024.0 * 10.0).round() / 10.0;
            }
        }
    }
    0.0
}

#[cfg(not(unix))]
pub fn current_rss_mb() -> f64 {
    0.0
}

pub fn current_binary_size_mb() -> f64 {
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(meta) = std::fs::metadata(exe) {
            return (meta.len() as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0;
        }
    }
    0.0
}

pub fn detect_lan_ip() -> String {
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".to_string()
}
