use crate::config::find_lang;
use crate::usage::ApiUsageTracker;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct CloudTranslationResult {
    pub translation: String,
    pub total_ms: f64,
    pub backend: String,
}

#[derive(Clone)]
pub struct CloudTranslator {
    client: reqwest::Client,
    pub google_api_key: String,
    usage: Arc<ApiUsageTracker>,
}

impl CloudTranslator {
    pub fn new(google_api_key: String, usage: Arc<ApiUsageTracker>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .pool_max_idle_per_host(8)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            client,
            google_api_key,
            usage,
        }
    }

    pub fn has_google_key(&self) -> bool {
        !self.google_api_key.trim().is_empty()
    }

    pub async fn translate(
        &self,
        text: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> Result<CloudTranslationResult> {
        let clean = text.trim();
        if clean.is_empty() {
            return Ok(CloudTranslationResult {
                translation: String::new(),
                total_ms: 0.0,
                backend: "none".to_string(),
            });
        }
        let tgt_short = find_lang(tgt_lang).short;
        let src_short = if src_lang == "auto" || src_lang.is_empty() {
            None
        } else {
            Some(find_lang(src_lang).short)
        };
        if src_short == Some(tgt_short) {
            return Ok(CloudTranslationResult {
                translation: clean.to_string(),
                total_ms: 0.0,
                backend: "Same-Language Pass-Through".to_string(),
            });
        }

        let t0 = Instant::now();
        if self.has_google_key() {
            let mut body = serde_json::json!({
                "q": clean,
                "target": tgt_short,
                "format": "text"
            });
            if let Some(s) = src_short {
                body["source"] = serde_json::json!(s);
            }
            let url = format!(
                "https://translation.googleapis.com/language/translate/v2?key={}",
                urlencoding::encode(&self.google_api_key)
            );
            let resp = self.client.post(&url).json(&body).send().await?;
            if resp.status().is_success() {
                let v: serde_json::Value = resp.json().await?;
                if let Some(t) = v["data"]["translations"][0]["translatedText"].as_str() {
                    self.usage.add_translate_chars(clean.chars().count() as u64);
                    return Ok(CloudTranslationResult {
                        translation: unescape_html(t),
                        total_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                        backend: "Google Cloud Translate v2 (Rust reqwest)".to_string(),
                    });
                }
            }
        }

        // Lightweight fallback HTTPS translate when no Google Cloud API key is configured
        self.translate_free(text, src_lang, tgt_lang).await
    }

    /// Zero-billing translation endpoint (never uses paid Google Cloud API key or increments billing counters).
    pub async fn translate_free(
        &self,
        text: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> Result<CloudTranslationResult> {
        let clean = text.trim();
        if clean.is_empty() {
            return Ok(CloudTranslationResult {
                translation: String::new(),
                total_ms: 0.0,
                backend: "none".to_string(),
            });
        }
        let tgt_short = find_lang(tgt_lang).short;
        let src_short = if src_lang == "auto" || src_lang.is_empty() {
            None
        } else {
            Some(find_lang(src_lang).short)
        };
        if src_short == Some(tgt_short) {
            return Ok(CloudTranslationResult {
                translation: clean.to_string(),
                total_ms: 0.0,
                backend: "Same-Language Pass-Through".to_string(),
            });
        }
        let t0 = Instant::now();
        let sl = src_short.unwrap_or("auto");
        let url = format!(
            "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&q={}",
            urlencoding::encode(sl),
            urlencoding::encode(tgt_short),
            urlencoding::encode(clean)
        );
        let resp = self.client.get(&url).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Free HTTPS translate HTTP {}", resp.status()));
        }
        let v: serde_json::Value = resp.json().await?;
        let mut out = String::new();
        if let Some(arr) = v.get(0).and_then(|x| x.as_array()) {
            for seg in arr {
                if let Some(s) = seg.get(0).and_then(|x| x.as_str()) {
                    out.push_str(s);
                }
            }
        }
        Ok(CloudTranslationResult {
            translation: out.trim().to_string(),
            total_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
            backend: "Miễn phí $0 (Hỗ trợ Lào/Khmer)".to_string(),
        })
    }
}

fn unescape_html(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
}
