use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};

const USD_TO_VND: f64 = 25_500.0;
// Official public cloud pricing rates:
// - Google Cloud STT v1 Streaming: $0.016 / 60s
// - Soniox Real-time Streaming: $0.12 / 3600s
// - Google Cloud Translate v2: $20.00 / 1,000,000 characters
// - Gemini 2.5 Flash: $0.30 / 1M input tokens, $2.50 / 1M output tokens
const GOOGLE_STT_USD_PER_MS: f64 = 0.016 / 60_000.0;
const SONIOX_STT_USD_PER_MS: f64 = 0.12 / 3_600_000.0;
const GOOGLE_TRANSLATE_USD_PER_CHAR: f64 = 20.0 / 1_000_000.0;
const GEMINI_IN_USD_PER_TOKEN: f64 = 0.30 / 1_000_000.0;
const GEMINI_OUT_USD_PER_TOKEN: f64 = 2.50 / 1_000_000.0;

#[derive(Debug, Clone, Serialize)]
pub struct UsageSnapshot {
    pub stt_seconds: f64,
    pub stt_google_sec: f64,
    pub stt_soniox_sec: f64,
    pub translate_chars: u64,
    pub translate_calls: u64,
    pub translate_est_tokens: u64,
    pub gemini_in_tokens: u64,
    pub gemini_out_tokens: u64,
    pub gemini_tokens: u64,
    pub local_metal_tokens: u64,
    pub total_tokens: u64,
    pub stt_usd: f64,
    pub translate_usd: f64,
    pub gemini_usd: f64,
    pub total_usd: f64,
    pub total_vnd: u64,
}

#[derive(Default)]
pub struct ApiUsageTracker {
    google_stt_ms: AtomicU64,
    soniox_stt_ms: AtomicU64,
    local_stt_ms: AtomicU64,
    translate_chars: AtomicU64,
    translate_calls: AtomicU64,
    local_translate_chars: AtomicU64,
    local_translate_calls: AtomicU64,
    gemini_in_tokens: AtomicU64,
    gemini_out_tokens: AtomicU64,
    local_metal_tokens: AtomicU64,
}

impl ApiUsageTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_google_stt_ms(&self, ms: u64) {
        self.google_stt_ms.fetch_add(ms, Ordering::Relaxed);
    }

    pub fn add_soniox_stt_ms(&self, ms: u64) {
        self.soniox_stt_ms.fetch_add(ms, Ordering::Relaxed);
    }

    pub fn add_local_stt_ms(&self, ms: u64) {
        self.local_stt_ms.fetch_add(ms, Ordering::Relaxed);
    }

    pub fn add_translate_chars(&self, chars: u64) {
        self.translate_chars.fetch_add(chars, Ordering::Relaxed);
        self.translate_calls.fetch_add(1, Ordering::Relaxed);
    }

    pub fn add_local_translate_chars(&self, chars: u64) {
        self.local_translate_chars.fetch_add(chars, Ordering::Relaxed);
        self.local_translate_calls.fetch_add(1, Ordering::Relaxed);
    }

    pub fn add_gemini_tokens(&self, in_tok: u64, out_tok: u64) {
        self.gemini_in_tokens.fetch_add(in_tok, Ordering::Relaxed);
        self.gemini_out_tokens.fetch_add(out_tok, Ordering::Relaxed);
    }

    pub fn add_local_metal_tokens(&self, tokens: u64) {
        self.local_metal_tokens.fetch_add(tokens, Ordering::Relaxed);
    }

    pub fn reset(&self) {
        self.google_stt_ms.store(0, Ordering::Relaxed);
        self.soniox_stt_ms.store(0, Ordering::Relaxed);
        self.local_stt_ms.store(0, Ordering::Relaxed);
        self.translate_chars.store(0, Ordering::Relaxed);
        self.translate_calls.store(0, Ordering::Relaxed);
        self.local_translate_chars.store(0, Ordering::Relaxed);
        self.local_translate_calls.store(0, Ordering::Relaxed);
        self.gemini_in_tokens.store(0, Ordering::Relaxed);
        self.gemini_out_tokens.store(0, Ordering::Relaxed);
        self.local_metal_tokens.store(0, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> UsageSnapshot {
        let g_ms = self.google_stt_ms.load(Ordering::Relaxed);
        let s_ms = self.soniox_stt_ms.load(Ordering::Relaxed);
        let l_stt_ms = self.local_stt_ms.load(Ordering::Relaxed);
        let tr_chars = self.translate_chars.load(Ordering::Relaxed);
        let tr_calls = self.translate_calls.load(Ordering::Relaxed);
        let l_tr_chars = self.local_translate_chars.load(Ordering::Relaxed);
        let l_tr_calls = self.local_translate_calls.load(Ordering::Relaxed);
        let gem_in = self.gemini_in_tokens.load(Ordering::Relaxed);
        let gem_out = self.gemini_out_tokens.load(Ordering::Relaxed);
        let metal_tok = self.local_metal_tokens.load(Ordering::Relaxed);

        let stt_google_sec = g_ms as f64 / 1000.0;
        let stt_soniox_sec = s_ms as f64 / 1000.0;
        let stt_seconds = stt_google_sec + stt_soniox_sec + (l_stt_ms as f64 / 1000.0);

        let translate_est_tokens = if tr_chars > 0 { (tr_chars + 3) / 4 } else { 0 };
        let gemini_tokens = gem_in + gem_out;
        let total_tokens = translate_est_tokens + gemini_tokens;

        let stt_usd = (g_ms as f64 * GOOGLE_STT_USD_PER_MS) + (s_ms as f64 * SONIOX_STT_USD_PER_MS);
        let translate_usd = tr_chars as f64 * GOOGLE_TRANSLATE_USD_PER_CHAR;
        let gemini_usd =
            (gem_in as f64 * GEMINI_IN_USD_PER_TOKEN) + (gem_out as f64 * GEMINI_OUT_USD_PER_TOKEN);
        let total_usd = stt_usd + translate_usd + gemini_usd;
        let total_vnd = (total_usd * USD_TO_VND).round() as u64;

        UsageSnapshot {
            stt_seconds,
            stt_google_sec,
            stt_soniox_sec,
            translate_chars: tr_chars + l_tr_chars,
            translate_calls: tr_calls + l_tr_calls,
            translate_est_tokens,
            gemini_in_tokens: gem_in,
            gemini_out_tokens: gem_out,
            gemini_tokens,
            local_metal_tokens: metal_tok,
            total_tokens,
            stt_usd,
            translate_usd,
            gemini_usd,
            total_usd,
            total_vnd,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_usage_tracker_cost_and_reset() {
        let tracker = ApiUsageTracker::new();
        tracker.add_google_stt_ms(60_000); // $0.016
        tracker.add_soniox_stt_ms(3_600_000); // $0.12
        tracker.add_translate_chars(100_000); // $2.00, 25000 est tokens
        tracker.add_gemini_tokens(1_000_000, 100_000); // $0.30 + $0.25 = $0.55
        tracker.add_local_metal_tokens(350);

        let snap = tracker.snapshot();
        assert!((snap.stt_google_sec - 60.0).abs() < 1e-6);
        assert!((snap.stt_soniox_sec - 3600.0).abs() < 1e-6);
        assert!((snap.stt_usd - 0.136).abs() < 1e-9);
        assert!((snap.translate_usd - 2.0).abs() < 1e-9);
        assert!((snap.gemini_usd - 0.55).abs() < 1e-9);
        assert!((snap.total_usd - 2.686).abs() < 1e-9);
        assert_eq!(snap.translate_calls, 1);
        assert_eq!(snap.translate_est_tokens, 25_000);
        assert_eq!(snap.gemini_tokens, 1_100_000);
        assert_eq!(snap.total_tokens, 1_125_000);
        assert_eq!(snap.local_metal_tokens, 350);
        assert_eq!(snap.total_vnd, (2.686 * 25_500.0_f64).round() as u64);

        tracker.reset();
        let cleared = tracker.snapshot();
        assert_eq!(cleared.total_tokens, 0);
        assert_eq!(cleared.translate_chars, 0);
        assert_eq!(cleared.translate_calls, 0);
        assert_eq!(cleared.total_vnd, 0);
        assert!((cleared.total_usd).abs() < 1e-12);
    }
}
