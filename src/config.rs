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

/// Strict whitelist for audience WebSocket language selection (prevents DoS/billing amplification).
pub fn is_valid_lang_code(code: &str) -> bool {
    code == "main" || LANGUAGES.iter().any(|l| l.code == code)
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredModels {
    pub cache_root: PathBuf,
    pub zipformer_vi: Option<PathBuf>,
    pub zipformer_vi_70k: Option<PathBuf>,
    pub bkai_gipformer_vi: Option<PathBuf>,
    pub zipformer_multi: Option<PathBuf>,
    pub zipformer_fr: Option<PathBuf>,
    pub whisper_turbo: Option<PathBuf>,
    pub moonshine_en: Option<PathBuf>,
    pub moonshine_zh: Option<PathBuf>,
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
            .filter(|p| p.is_file())
            .or_else(|| {
                let top = models.join("silero_vad_v5.onnx");
                if top.is_file() { Some(top) } else { None }
            });

        // Prefer highest-fidelity Hy-MT3 / Hy-MT2 1.8B GGUF (Q8_0 > Q6_K > Q4_K_M > IQ4_XS),
        // or honor `DAU_HYMT_PREFER=q4|q6|q8` (useful for CPU-only PCs & A/B testing).
        let prefer_env = std::env::var("DAU_HYMT_PREFER").ok();
        let find_best_hymt_18b = |dir: &Path| -> Option<PathBuf> {
            let names: Vec<String> = std::fs::read_dir(dir)
                .ok()?
                .flatten()
                .filter(|e| e.path().is_file())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            let chosen = pick_hymt_18b_filename(&names, prefer_env.as_deref())?;
            Some(dir.join(chosen))
        };

        let hy_mt2_gguf = dir_if("hy-mt3-1.8b-gguf")
            .and_then(|d| find_best_hymt_18b(&d))
            .or_else(|| dir_if("hy-mt2-1.8b-gguf").and_then(|d| find_best_hymt_18b(&d)));

        let gemmax2_2b_gguf = dir_if("gemmax2-28-2b-gguf")
            .map(|d| d.join("GemmaX2-28-2B-v0.1.Q4_K_M.gguf"))
            .filter(|p| p.is_file());

        let hy_mt15_7b_gguf = dir_if("hy-mt3-7b-gguf")
            .or_else(|| dir_if("hy-mt1.5-7b-gguf"))
            .and_then(|d| {
                for preferred in [
                    "Hy-MT3-7B-Q4_K_M.gguf",
                    "Hy-MT2-7B-Q4_K_M.gguf",
                    "HY-MT1.5-7B-Q4_K_M.gguf",
                ] {
                    let p = d.join(preferred);
                    if p.is_file() {
                        return Some(p);
                    }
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

        let has_transducer_files = |d: &Path| -> bool {
            d.join("tokens.txt").is_file()
                && std::fs::read_dir(d)
                    .ok()
                    .map(|rd| {
                        rd.flatten().any(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .ends_with(".onnx")
                        })
                    })
                    .unwrap_or(false)
        };
        let zipformer_vi = dir_if("zipformer-30m-streaming-vi")
            .or_else(|| dir_if("sherpa-onnx-zipformer-vi-30M-int8-2026-02-09"));
        let zipformer_vi_70k = dir_if("sherpa-onnx-zipformer-vi-int8-2025-04-20")
            .or_else(|| dir_if("sherpa-onnx-zipformer-vi-2025-04-20"))
            .filter(|d| has_transducer_files(d));
        let bkai_gipformer_vi = dir_if("bkai-gipformer-vi-int8")
            .or_else(|| dir_if("bkai-gipformer-rs"))
            .filter(|d| has_transducer_files(d));

        Self {
            cache_root,
            zipformer_vi,
            zipformer_vi_70k,
            bkai_gipformer_vi,
            zipformer_multi: dir_if("sherpa-onnx-streaming-zipformer-ar_en_id_ja_ru_th_vi_zh-2025-02-10"),
            zipformer_fr: dir_if("sherpa-onnx-streaming-zipformer-fr-kroko-2025-08-06"),
            whisper_turbo,
            moonshine_en: dir_if("sherpa-onnx-moonshine-base-en-quantized-2026-02-27"),
            moonshine_zh: dir_if("sherpa-onnx-moonshine-base-zh-quantized-2026-02-27"),
            moonshine_ja: dir_if("sherpa-onnx-moonshine-base-ja-quantized-2026-02-27"),
            moonshine_ko: dir_if("sherpa-onnx-moonshine-tiny-ko-quantized-2026-02-27"),
            silero_vad,
            hy_mt2_gguf,
            gemmax2_2b_gguf,
            hy_mt15_7b_gguf,
        }
    }
}

/// Choose best Hy-MT3 / Hy-MT2 1.8B GGUF filename from a directory listing, supporting
/// official Tencent hyphen names (`Hy-MT3-1.8B-Q4_K_M.gguf`), imatrix dot names
/// (`Hy-MT3-1.8B.i1-Q4_K_M.gguf`), and optional `DAU_HYMT_PREFER=q4|q6|q8`.
pub fn pick_hymt_18b_filename(names: &[String], prefer: Option<&str>) -> Option<String> {
    let ggufs: Vec<&String> = names
        .iter()
        .filter(|n| n.to_ascii_lowercase().ends_with(".gguf"))
        .collect();
    if ggufs.is_empty() {
        return None;
    }
    let pref = prefer.unwrap_or("").trim().to_ascii_lowercase();
    let quant_order: &[&str] = if pref.starts_with("iq4") {
        &["iq4_xs", "q4_k_m", "q5_k_m", "q6_k", "q8_0"]
    } else if pref.starts_with("q4") {
        &["q4_k_m", "iq4_xs", "q5_k_m", "q6_k", "q8_0"]
    } else if pref.starts_with("q6") {
        &["q6_k", "q8_0", "q5_k_m", "q4_k_m", "iq4_xs"]
    } else {
        &["q8_0", "q6_k", "q5_k_m", "q4_k_m", "iq4_xs"]
    };

    for family in ["mt3", "mt2", ""] {
        for q in quant_order {
            if let Some(found) = ggufs.iter().find(|n| {
                let low = n.to_ascii_lowercase();
                (family.is_empty() || low.contains(family)) && low.contains(q)
            }) {
                return Some((*found).clone());
            }
        }
    }
    Some(ggufs[0].clone())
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
    /// Read-only load from existing VOICERECORE cloud_config.json (UTF-8 BOM safe for Windows Notepad/PowerShell).
    pub fn load_readonly(cache_root: &Path) -> Self {
        let path = cache_root.join("cloud_config.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse_json_str(&raw)
    }

    pub fn parse_json_str(raw: &str) -> Self {
        let clean_raw = raw.trim_start_matches('\u{FEFF}').trim();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(clean_raw) else {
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

    /// Persist Google Cloud API key to local user cache as clean UTF-8 (no BOM), preserving other keys.
    pub fn save_google_key(cache_root: &Path, api_key: &str) -> anyhow::Result<()> {
        std::fs::create_dir_all(cache_root)?;
        let path = cache_root.join("cloud_config.json");
        let mut root: serde_json::Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(raw.trim_start_matches('\u{FEFF}')).ok())
            .filter(|v: &serde_json::Value| v.is_object())
            .unwrap_or_else(|| serde_json::json!({}));
        let clean_key = api_key.trim();
        if let Some(obj) = root.as_object_mut() {
            obj.insert("google_api_key".to_string(), serde_json::json!(clean_key));
            let providers = obj
                .entry("providers".to_string())
                .or_insert_with(|| serde_json::json!({}));
            if let Some(p_obj) = providers.as_object_mut() {
                p_obj.insert(
                    "google".to_string(),
                    serde_json::json!({ "api_key": clean_key }),
                );
            }
        }
        std::fs::write(&path, serde_json::to_string_pretty(&root)?)?;
        Ok(())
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
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{FEFF}')) else {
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
            let needle_lower = wrong.trim().to_lowercase();
            if needle_lower.is_empty() {
                continue;
            }
            let needle_chars = needle_lower.chars().count();
            let mut search_from = 0usize;
            while search_from < s.len() {
                let slice = &s[search_from..];
                let lower_slice = slice.to_lowercase();
                let Some(rel_pos) = lower_slice.find(&needle_lower) else {
                    break;
                };
                let char_idx = lower_slice[..rel_pos].chars().count();
                let Some((b_start, _)) = slice.char_indices().nth(char_idx) else {
                    break;
                };
                let start_byte = search_from + b_start;
                let end_byte = slice
                    .char_indices()
                    .nth(char_idx + needle_chars)
                    .map(|(b, _)| search_from + b)
                    .unwrap_or(s.len());
                let before_ok = s[..start_byte]
                    .chars()
                    .next_back()
                    .map(|c| !c.is_alphanumeric())
                    .unwrap_or(true);
                let after_ok = s[end_byte..]
                    .chars()
                    .next()
                    .map(|c| !c.is_alphanumeric())
                    .unwrap_or(true);
                if before_ok && after_ok {
                    s.replace_range(start_byte..end_byte, right);
                    search_from = start_byte + right.len();
                } else {
                    search_from = end_byte;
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

#[cfg(target_os = "windows")]
pub fn current_rss_mb() -> f64 {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    let mut pmc = std::mem::MaybeUninit::<ProcessMemoryCounters>::zeroed();
    let size = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    unsafe {
        (*pmc.as_mut_ptr()).cb = size;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), pmc.as_mut_ptr(), size) != 0 {
            let ws = (*pmc.as_ptr()).WorkingSetSize as f64;
            return (ws / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        }
    }
    0.0
}

#[cfg(not(any(unix, target_os = "windows")))]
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
    // Probe external route first, then common RFC1918 gateways for offline conference LANs
    for probe in [
        "8.8.8.8:80",
        "192.168.1.1:80",
        "192.168.0.1:80",
        "10.0.0.1:80",
        "172.16.0.1:80",
    ] {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(probe).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    let ip = addr.ip().to_string();
                    if !ip.starts_with("127.") && ip != "0.0.0.0" {
                        return ip;
                    }
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_lang_code_whitelist() {
        assert!(is_valid_lang_code("main"));
        assert!(is_valid_lang_code("vie_Latn"));
        assert!(is_valid_lang_code("eng_Latn"));
        assert!(is_valid_lang_code("lao_Laoo"));
        assert!(!is_valid_lang_code("evil_lang"));
        assert!(!is_valid_lang_code(""));
        assert!(!is_valid_lang_code("en"));
    }

    #[test]
    fn test_apply_asr_fixes_unicode_safe_whole_word() {
        let g = SharedGlossary {
            asr_fixes: vec![("ti thon".into(), "Python".into())],
            term_locks: vec![],
        };
        assert_eq!(
            g.apply_asr_fixes("Học TI THON và ti thon rất nhanh"),
            "Học Python và Python rất nhanh"
        );
        // Should not replace partial word
        assert_eq!(g.apply_asr_fixes("anti thonx"), "anti thonx");
    }

    #[test]
    fn test_cloud_config_handles_utf8_bom() {
        let bom_json = "\u{FEFF}{\"google_api_key\": \"AIzaTestKey123\", \"providers\": {\"google\": {\"api_key\": \"AIzaTestKey123\"}}}";
        let cfg = SharedCloudConfig::parse_json_str(bom_json);
        assert_eq!(cfg.google_api_key, "AIzaTestKey123");
    }

    #[test]
    fn test_pick_hymt_18b_filename_and_prefer_env() {
        let files = vec![
            "Hy-MT3-1.8B-Q4_K_M.gguf".to_string(),
            "Hy-MT3-1.8B-Q8_0.gguf".to_string(),
            "Hy-MT3-1.8B.i1-Q6_K.gguf".to_string(),
        ];
        assert_eq!(
            pick_hymt_18b_filename(&files, None).as_deref(),
            Some("Hy-MT3-1.8B-Q8_0.gguf")
        );
        assert_eq!(
            pick_hymt_18b_filename(&files, Some("q4")).as_deref(),
            Some("Hy-MT3-1.8B-Q4_K_M.gguf")
        );
        assert_eq!(
            pick_hymt_18b_filename(&files, Some("q6")).as_deref(),
            Some("Hy-MT3-1.8B.i1-Q6_K.gguf")
        );
        let imat_only = vec!["Hy-MT3-1.8B.i1-IQ4_XS.gguf".to_string()];
        assert_eq!(
            pick_hymt_18b_filename(&imat_only, None).as_deref(),
            Some("Hy-MT3-1.8B.i1-IQ4_XS.gguf")
        );
    }
}
