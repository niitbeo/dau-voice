use std::time::{Duration, Instant};

/// Output of `PrefixStabilizer` implementing UFAL `LocalAgreement-2` at word boundaries.
/// `confirmed` is strictly monotonic (never rolls back or jumps), while `tentative`
/// holds only the soft trailing words still stabilizing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StabilizedText {
    pub confirmed: String,
    pub tentative: String,
    pub full: String,
    pub confirmed_grew: bool,
    pub should_emit: bool,
}

/// Word-boundary `LocalAgreement-2` streaming stabilizer with anti-thrash throttling.
/// Inspired by `ufal/whisper_streaming` & `ufal/SimulStreaming`.
pub struct PrefixStabilizer {
    confirmed_words: Vec<String>,
    prev_words: Vec<String>,
    last_emit: Option<Instant>,
    min_emit_interval: Duration,
}

impl PrefixStabilizer {
    pub fn new(min_emit_ms: u64) -> Self {
        Self {
            confirmed_words: Vec::new(),
            prev_words: Vec::new(),
            last_emit: None,
            min_emit_interval: Duration::from_millis(min_emit_ms),
        }
    }

    pub fn reset(&mut self) {
        self.confirmed_words.clear();
        self.prev_words.clear();
        self.last_emit = None;
    }

    pub fn update(&mut self, raw: &str) -> StabilizedText {
        let words = tokenize_units(raw);
        if words.is_empty() {
            let c = join_units(&self.confirmed_words);
            return StabilizedText {
                confirmed: c.clone(),
                tentative: String::new(),
                full: c,
                confirmed_grew: false,
                should_emit: false,
            };
        }

        // Compute Longest Common Prefix (case-insensitive on trailing punctuation stripped)
        // between previous hypothesis and current hypothesis (`LocalAgreement-2`).
        let mut lcp = 0usize;
        let max_cmp = self.prev_words.len().min(words.len());
        while lcp < max_cmp && words_agree(&self.prev_words[lcp], &words[lcp]) {
            lcp += 1;
        }

        // Never commit the very last word while still streaming if hypothesis grew just now,
        // unless it already agreed across 2 frames AND ends a clause or more words follow.
        let safe_lcp = if lcp == words.len() && words.len() > 1 && !ends_sentence(&words[lcp - 1]) {
            lcp.saturating_sub(1)
        } else {
            lcp
        };

        let mut confirmed_grew = false;
        if safe_lcp > self.confirmed_words.len() {
            self.confirmed_words = words[..safe_lcp].to_vec();
            confirmed_grew = true;
        }

        // Align `tentative` cleanly against `confirmed_words` so minor phrasing shifts
        // NEVER duplicate words or CJK characters!
        let tentative_start = find_tentative_start(&self.confirmed_words, &words);
        let tentative_slice = if words.len() > tentative_start {
            &words[tentative_start..]
        } else {
            &[]
        };

        let confirmed = join_units(&self.confirmed_words);
        let tentative = join_units(tentative_slice);
        let mut all_units = Vec::with_capacity(self.confirmed_words.len() + tentative_slice.len());
        all_units.extend_from_slice(&self.confirmed_words);
        all_units.extend_from_slice(tentative_slice);
        let full = join_units(&all_units);

        let changed = words != self.prev_words;
        self.prev_words = words;

        let now = Instant::now();
        let throttle_ok = self
            .last_emit
            .map(|t| now.duration_since(t) >= self.min_emit_interval)
            .unwrap_or(true);
        let should_emit = confirmed_grew || (changed && throttle_ok);
        if should_emit {
            self.last_emit = Some(now);
        }

        StabilizedText {
            confirmed,
            tentative,
            full,
            confirmed_grew,
            should_emit,
        }
    }
}

fn is_cjk_char(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3400}'..='\u{4DBF}').contains(&c)
        || ('\u{3040}'..='\u{30FF}').contains(&c)
}

fn is_cjk_punct(c: char) -> bool {
    matches!(c, '，' | '。' | '！' | '？' | '；' | '：' | '、' | '（' | '）' | '《' | '》' | '“' | '”')
}

fn tokenize_units(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for ws in raw.split_whitespace() {
        let mut buf = String::new();
        for ch in ws.chars() {
            if is_cjk_char(ch) {
                if !buf.is_empty() {
                    out.push(std::mem::take(&mut buf));
                }
                out.push(ch.to_string());
            } else if is_cjk_punct(ch) {
                if !buf.is_empty() {
                    buf.push(ch);
                    out.push(std::mem::take(&mut buf));
                } else if let Some(prev) = out.last_mut() {
                    prev.push(ch);
                } else {
                    out.push(ch.to_string());
                }
            } else {
                buf.push(ch);
            }
        }
        if !buf.is_empty() {
            out.push(buf);
        }
    }
    out
}

fn join_units(units: &[String]) -> String {
    let mut out = String::new();
    for u in units {
        if u.is_empty() {
            continue;
        }
        if !out.is_empty() {
            let prev_cjk = out
                .chars()
                .next_back()
                .map(|c| is_cjk_char(c) || is_cjk_punct(c))
                .unwrap_or(false);
            let next_cjk = u
                .chars()
                .next()
                .map(|c| is_cjk_char(c) || is_cjk_punct(c))
                .unwrap_or(false);
            if !prev_cjk && !next_cjk {
                out.push(' ');
            }
        }
        out.push_str(u);
    }
    out
}

fn normalize_token(s: &str) -> String {
    s.trim_matches(|c: char| {
        matches!(
            c,
            ',' | '.' | ';' | ':' | '!' | '?' | '…' | '，' | '。' | '！' | '？' | '；' | '：' | '、'
        )
    })
    .to_lowercase()
}

fn words_agree(a: &str, b: &str) -> bool {
    let na = normalize_token(a);
    let nb = normalize_token(b);
    !na.is_empty() && na == nb
}

fn ends_sentence(w: &str) -> bool {
    w.ends_with('.') || w.ends_with('?') || w.ends_with('!') || w.ends_with('。') || w.ends_with('？') || w.ends_with('！')
}

/// Find the exact start index of `tentative` in `cur` so confirmed tail words are NEVER duplicated
/// even when live MT slightly reorders or inserts/deletes 1–2 words earlier in the sentence.
fn find_tentative_start(confirmed: &[String], cur: &[String]) -> usize {
    if confirmed.is_empty() {
        return 0;
    }
    // 1. Match the last 3 or 2 words of `confirmed` anywhere inside `cur`
    //    (handles EN<->VI clause front-reordering where 5-10 words get prepended!)
    let max_k = confirmed.len().min(3);
    for k in (2..=max_k).rev() {
        let needle = &confirmed[confirmed.len() - k..];
        if k <= cur.len() {
            for pos in (0..=cur.len() - k).rev() {
                if (0..k).all(|j| words_agree(&needle[j], &cur[pos + j])) {
                    return pos + k;
                }
            }
        }
    }
    // 2. Fallback: single last word near confirmed.len()
    let last_word = &confirmed[confirmed.len() - 1];
    let lo = confirmed.len().saturating_sub(5);
    let hi = (confirmed.len() + 5).min(cur.len());
    for pos in (lo..hi).rev() {
        if words_agree(last_word, &cur[pos]) {
            return pos + 1;
        }
    }
    confirmed.len().min(cur.len())
}

/// Buffers subword LLM tokens and emits ONLY on clean word / CJK boundaries
/// with gentle cadence throttling so LED/Audience text glides smoothly without
/// half-word flicker (e.g., never emitting `"thông g"` -> `"thông gi"`).
pub struct WordStreamBuffer {
    accumulated: String,
    last_emitted_len: usize,
    last_emit: Option<Instant>,
    min_emit_interval: Duration,
}

impl WordStreamBuffer {
    pub fn new(min_emit_ms: u64) -> Self {
        Self {
            accumulated: String::new(),
            last_emitted_len: 0,
            last_emit: None,
            min_emit_interval: Duration::from_millis(min_emit_ms),
        }
    }

    /// Push a newly decoded subword piece. Returns `Some(clean_prefix)` only when
    /// a complete word boundary (or CJK character boundary) is reached and cadence allows.
    pub fn push_piece(&mut self, piece: &str) -> Option<String> {
        self.accumulated.push_str(piece);
        let now = Instant::now();
        let ready_time = self
            .last_emit
            .map(|t| now.duration_since(t) >= self.min_emit_interval)
            .unwrap_or(true);
        if !ready_time {
            return None;
        }
        let safe_end = last_clean_boundary(&self.accumulated);
        if safe_end > self.last_emitted_len {
            let trimmed = self.accumulated[..safe_end].trim_end();
            if !trimmed.is_empty() {
                self.last_emitted_len = safe_end;
                self.last_emit = Some(now);
                return Some(trimmed.to_string());
            }
        }
        None
    }

    pub fn flush(&mut self) -> Option<String> {
        let trimmed = self.accumulated.trim();
        if trimmed.len() > self.last_emitted_len || (!trimmed.is_empty() && self.last_emitted_len == 0) {
            self.last_emitted_len = self.accumulated.len();
            Some(trimmed.to_string())
        } else {
            None
        }
    }
}

fn is_cjk_or_punct_boundary(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            ',' | '.' | ';' | ':' | '!' | '?' | '、' | '。' | '，' | '！' | '？' | '—' | ')'
        )
        || ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3040}'..='\u{30FF}').contains(&c)
        || ('\u{AC00}'..='\u{D7AF}').contains(&c)
}

fn last_clean_boundary(s: &str) -> usize {
    let mut best = 0usize;
    for (idx, ch) in s.char_indices() {
        if is_cjk_or_punct_boundary(ch) {
            best = idx + ch.len_utf8();
        }
    }
    best
}

/// Incremental Clause / Sentence Committer for nonstop continuous speech (YouTube, fast lecturers).
/// Prevents 60–120 word walls of text when a speaker never pauses long enough for server `is_final`,
/// cleanly slicing completed clauses (10–22 words) out of high-stability `confirmed` words at `.?!`,
/// `,;`, or natural Vietnamese/English connectors while keeping anchor alignment immune to re-tokenization!
pub struct ClauseCommitter {
    committed_words: usize,
    last_tail: Vec<String>,
    min_words: usize,
    trigger_words: usize,
    min_cut: usize,
    max_cut: usize,
    fallback_cut: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClauseStep {
    /// Any newly completed crisp sentence/clause(s) ready to publish as `final` immediately.
    pub to_commit: Vec<String>,
    /// Remaining uncommitted confirmed prefix (for calm live spotlight / LED).
    pub rem_confirmed: String,
    /// Remaining uncommitted tentative tail.
    pub rem_tentative: String,
    /// Combined remaining live text (`rem_confirmed + rem_tentative`).
    pub rem_full: String,
}

/// Strong standalone 1-word clause starters (NEVER prepositions like "cho", "của", "về"!)
const STRONG_1WORD_CONNECTORS: &[&str] = &[
    "nhưng", "vậy", "nếu", "khi", "mà", "còn", "rồi", "nên", "hoặc",
    "but", "however", "therefore", "because", "although", "while", "meanwhile",
    "otherwise", "instead", "unless", "whereas", "since",
];

/// Strong 2-word Vietnamese clause connectors (checked BEFORE single-word fallbacks!)
const STRONG_2WORD_CONNECTORS: &[(&str, &str)] = &[
    ("vì", "vậy"),
    ("cho", "nên"),
    ("tuy", "nhiên"),
    ("do", "đó"),
    ("bởi", "vì"),
    ("ngoài", "ra"),
    ("đồng", "thời"),
    ("thực", "ra"),
    ("mặc", "dù"),
    ("tuy", "rằng"),
    ("nghĩa", "là"),
    ("sau", "đó"),
    ("tiếp", "theo"),
    ("tóm", "lại"),
    ("xong", "rồi"),
    ("thế", "là"),
    ("vậy", "là"),
    ("kế", "tới"),
    ("từ", "đó"),
    ("hoặc", "là"),
    ("thậm", "chí"),
    ("ví", "dụ"),
    ("cuối", "cùng"),
    ("nếu", "như"),
    ("tức", "là"),
];

/// Trailing function/classifier/preposition words that MUST NEVER end a mid-utterance cut
/// (prevents broken translations like `"...ảnh hưởng đến cái | hiệu quả..."` or `"...không có sự | cộng tác"`).
const DANGLING_TAIL_1WORD: &[&str] = &[
    // Vietnamese classifiers, determiners, nominalizers
    "cái", "sự", "những", "các", "một", "việc", "cuộc", "tính", "loại", "bộ",
    "chỗ", "nơi", "phần", "điều", "thứ", "chiếc", "bức", "tấm", "bản", "nhóm",
    // Vietnamese prepositions, conjunctions, auxiliaries, negators, adverbs
    "của", "đến", "tới", "về", "trong", "trên", "cho", "với", "bằng", "từ",
    "tại", "theo", "qua", "sang", "vào", "là", "mà", "rằng", "thì", "để",
    "nếu", "khi", "vì", "do", "bởi", "nhưng", "hoặc", "hay", "và", "vẫn",
    "đang", "sẽ", "đã", "cũng", "rất", "khá", "hơi", "không", "chưa", "chẳng",
    "đừng", "có", "bị", "được", "phải", "nên", "cần", "muốn", "như", "nhằm",
    "giúp", "tạo", "gây", "gọi", "tức", "những", "tất", "mọi", "từng",
    // English determiners, prepositions, conjunctions, auxiliaries
    "the", "a", "an", "of", "to", "in", "on", "at", "for", "with", "by", "from",
    "about", "into", "through", "and", "or", "but", "that", "which", "who",
    "whose", "where", "when", "while", "if", "because", "although", "since",
    "very", "really", "so", "is", "are", "was", "were", "be", "been", "have",
    "has", "had", "will", "would", "can", "could", "should", "may", "might",
    "must", "this", "these", "those", "their", "our", "your", "my", "his",
    "her", "its", "no", "not",
];

const DANGLING_TAIL_2WORD: &[(&str, &str)] = &[
    ("những", "câu"),
    ("các", "câu"),
    ("cái", "câu"),
    ("không", "có"),
    ("rất", "là"),
    ("tất", "cả"),
    ("nhiều", "cái"),
    ("một", "cái"),
    ("tức", "là"),
    ("gọi", "là"),
    ("nghĩa", "là"),
    ("như", "là"),
    ("ví", "dụ"),
    ("ảnh", "hưởng"),
    ("có", "thể"),
];

/// Valid Vietnamese 2-word compounds whose second syllable looks like a preposition/classifier
/// (e.g. `"hiện tại"`, `"công việc"`, `"nhân sự"`, `"cơ bản"`, `"bên trong"`, `"điểm đến"`) —
/// NEVER split these compounds when backtracking a fallback cut!
const SAFE_2WORD_COMPOUND_ENDINGS: &[(&str, &str)] = &[
    ("hiện", "tại"),
    ("tồn", "tại"),
    ("công", "việc"),
    ("làm", "việc"),
    ("nhân", "sự"),
    ("thời", "sự"),
    ("dân", "sự"),
    ("quân", "sự"),
    ("lịch", "sự"),
    ("thực", "sự"),
    ("sự", "việc"),
    ("cơ", "bản"),
    ("phiên", "bản"),
    ("văn", "bản"),
    ("nguyên", "bản"),
    ("bên", "trong"),
    ("bên", "trên"),
    ("bên", "dưới"),
    ("bên", "ngoài"),
    ("điểm", "đến"),
    ("sẵn", "có"),
    ("hiện", "có"),
    ("thành", "phần"),
    ("một", "phần"),
    ("bộ", "phận"),
    ("mọi", "nơi"),
    ("khắp", "nơi"),
    ("tại", "chỗ"),
    ("đứng", "đầu"),
    ("ban", "đầu"),
    ("sau", "cùng"),
    ("cuối", "cùng"),
];

/// Inseparable 2-syllable Vietnamese verbs, nouns, and relative/interrogative phrases
/// that MUST NEVER be split right down the middle across a clause cut
/// (prevents VTV24 splits like `"...tiếp | cận"`, `"...chứng | minh"`, `"...tìm | cách"`, `"...như thế | nào"`).
const INSEPARABLE_VI_COMPOUNDS: &[(&str, &str)] = &[
    ("tiếp", "cận"), ("tiếp", "tục"), ("tiếp", "nhận"), ("tiếp", "thu"), ("tiếp", "xúc"),
    ("chứng", "minh"), ("chứng", "tỏ"), ("chứng", "nhận"),
    ("tìm", "cách"), ("tìm", "hiểu"), ("tìm", "kiếm"), ("tìm", "ra"),
    ("khai", "thác"), ("khai", "triển"), ("khai", "mạc"),
    ("giáo", "viên"), ("giáo", "dục"), ("học", "sinh"), ("sinh", "viên"), ("giảng", "viên"),
    ("nghiên", "cứu"), ("sử", "dụng"), ("ứng", "dụng"), ("áp", "dụng"), ("tác", "dụng"),
    ("phát", "triển"), ("phát", "hiện"), ("phát", "biểu"),
    ("thực", "hiện"), ("thực", "tế"), ("thực", "tiễn"),
    ("giải", "quyết"), ("giải", "thích"), ("giải", "pháp"),
    ("xác", "định"), ("quyết", "định"), ("khẳng", "định"), ("nhận", "định"), ("ổn", "định"),
    ("thế", "nào"), ("như", "thế"), ("bao", "nhiêu"), ("tại", "sao"), ("làm", "sao"),
    ("cách", "mà"), ("điều", "mà"), ("thứ", "mà"), ("người", "mà"), ("nơi", "mà"),
    ("tư", "duy"), ("công", "nghệ"), ("kỹ", "năng"), ("kỹ", "thuật"),
    ("kiến", "trúc"), ("quy", "hoạch"), ("xây", "dựng"), ("đô", "thị"), ("bền", "vững"),
    ("trí", "tuệ"), ("nhân", "tạo"), ("tạo", "sinh"),
    ("tương", "tác"), ("cộng", "tác"), ("hợp", "tác"),
    ("đánh", "giá"), ("phân", "tích"), ("tổng", "hợp"), ("thiết", "kế"),
    ("điều", "khiển"), ("điều", "chỉnh"),
    ("khả", "năng"), ("vai", "trò"), ("ranh", "giới"), ("nền", "tảng"),
    ("chính", "sách"), ("bối", "cảnh"), ("vấn", "đề"), ("lĩnh", "vực"),
    ("phương", "pháp"), ("chương", "trình"), ("trải", "nghiệm"),
    ("kết", "quả"), ("hiệu", "quả"), ("chất", "lượng"),
    ("hướng", "dẫn"), ("quản", "lý"), ("đào", "tạo"), ("giảng", "dạy"), ("học", "tập"),
    ("quan", "trọng"), ("văn", "hóa"), ("bảo", "tồn"), ("di", "sản"), ("hạ", "tầng"),
    ("giao", "thông"), ("công", "cộng"), ("cộng", "đồng"), ("xã", "hội"), ("trách", "nhiệm"),
    ("chiến", "lược"), ("kế", "hoạch"), ("khả", "thi"), ("hội", "nhập"), ("quốc", "tế"),
    ("liên", "kết"), ("môi", "trường"), ("tài", "nguyên"),
    // Economics, Finance, Business & Management 2-syllable compounds
    ("kinh", "tế"), ("tài", "chính"), ("đầu", "tư"), ("doanh", "nghiệp"), ("thị", "trường"),
    ("lạm", "phát"), ("lãi", "suất"), ("tăng", "trưởng"), ("xuất", "khẩu"), ("nhập", "khẩu"),
    ("chuyển", "đổi"), ("số", "hóa"), ("chuỗi", "cung"), ("cung", "ứng"), ("ngân", "hàng"),
    ("chứng", "khoán"), ("bất", "động"), ("động", "sản"), ("tiền", "tệ"), ("tỷ", "giá"),
    ("trái", "phiếu"), ("cổ", "phiếu"), ("lợi", "nhuận"), ("chi", "phí"), ("doanh", "thu"),
    ("khách", "hàng"), ("sản", "phẩm"), ("dịch", "vụ"), ("cạnh", "tranh"), ("pháp", "lý"),
    ("chữ", "cái"), ("y", "dài"), ("ai", "trong"), ("tín", "dụng"), ("gần", "như"),
    ("phòng", "cháy"), ("chữa", "cháy"), ("quy", "chuẩn"), ("tiêu", "chuẩn"),
    ("đột", "quỵ"), ("nhồi", "máu"), ("cơ", "tim"), ("ung", "thư"),
    ("thay", "vì"), ("ngoài", "ra"), ("trong", "khi"), ("cho", "nên"), ("bởi", "vì"), ("tức", "là"),
];

/// Returns true if a finalized chunk ends on a dangling classifier/preposition/conjunction
/// (e.g. `"...dưới sự hướng dẫn của"`, `"...và có những cái"`, or a 1–2 word hesitation starter
/// like `"Để"` / `"Thế và một số"`) so the offline ASR commit loop can briefly wait & merge
/// the next spoken fragment into one complete sentence.
pub fn ends_with_dangling_tail(text: &str) -> bool {
    let words: Vec<String> = text.split_whitespace().map(|s| s.to_string()).collect();
    if words.is_empty() {
        return false;
    }
    let last_raw = &words[words.len() - 1];
    if ends_sentence(last_raw) {
        return false;
    }
    let last = normalize_token(last_raw);
    if words.len() == 1 {
        return DANGLING_TAIL_1WORD.contains(&last.as_str());
    }
    let prev = normalize_token(&words[words.len() - 2]);
    if SAFE_2WORD_COMPOUND_ENDINGS
        .iter()
        .any(|&(a, b)| a == prev && b == last)
    {
        return false;
    }
    DANGLING_TAIL_1WORD.contains(&last.as_str())
        || DANGLING_TAIL_2WORD
            .iter()
            .any(|&(a, b)| a == prev && b == last)
        || (prev == "một" && last == "số")
}

/// Backtrack a candidate clause cut past any dangling classifiers/prepositions/determiners
/// AND inseparable 2-syllable Vietnamese compounds so noun/verb phrases stay 100% intact!
fn avoid_dangling_tail(rem: &[String], candidate: usize, min_keep: usize) -> usize {
    let mut cut = candidate.min(rem.len());
    let floor = min_keep.min(cut);
    let mut steps = 0usize;
    while cut > floor && steps < 8 {
        let last = normalize_token(&rem[cut - 1]);
        // Never split an inseparable 2-syllable Vietnamese compound across the cut boundary!
        let splits_compound = cut < rem.len() && {
            let next = normalize_token(&rem[cut]);
            INSEPARABLE_VI_COMPOUNDS
                .iter()
                .any(|&(a, b)| a == last && b == next)
        };
        if splits_compound {
            cut -= 1;
            steps += 1;
            continue;
        }
        let is_safe_compound = cut >= 2 && {
            let prev = normalize_token(&rem[cut - 2]);
            SAFE_2WORD_COMPOUND_ENDINGS
                .iter()
                .any(|&(a, b)| a == prev && b == last)
        };
        if is_safe_compound {
            break;
        }
        let bad_1 = DANGLING_TAIL_1WORD.contains(&last.as_str());
        let bad_2 = cut >= 2 && {
            let prev = normalize_token(&rem[cut - 2]);
            DANGLING_TAIL_2WORD.iter().any(|&(a, b)| a == prev && b == last)
        };
        if bad_1 || bad_2 {
            cut -= 1;
            steps += 1;
        } else {
            break;
        }
    }
    cut
}

impl ClauseCommitter {
    pub fn new() -> Self {
        Self {
            committed_words: 0,
            last_tail: Vec::new(),
            min_words: 24,
            trigger_words: 46,
            min_cut: 28,
            max_cut: 44,
            fallback_cut: 36,
        }
    }

    /// Wordly / Interprefy conference & fast-speech cadence for unpunctuated Offline ASR:
    /// Vietnamese is monosyllabic (~1.6 VI syllables per EN word), so 20–33 VI syllables = ~14–20 EN words (2 crisp lines).
    /// Keeps normal conference sentences 100% intact while slicing nonstop fast YouTube monologues (>= 34 syllables)
    /// into calm 18–30 syllable (2–3 line) thoughts at natural connectors!
    #[allow(dead_code)]
    pub fn new_offline_fast() -> Self {
        Self {
            committed_words: 0,
            last_tail: Vec::new(),
            min_words: 18,
            trigger_words: 34,
            min_cut: 18,
            max_cut: 30,
            fallback_cut: 24,
        }
    }

    pub fn reset(&mut self) {
        self.committed_words = 0;
        self.last_tail.clear();
    }

    /// Locate the exact start index after previously committed words, resilient to ±5 word shifts
    /// when Google re-normalizes numbers/punctuation earlier in the utterance (e.g. "hai nghìn" -> "2000").
    fn align_offset(&self, words: &[String]) -> usize {
        if self.committed_words == 0 {
            return 0;
        }
        if !self.last_tail.is_empty() {
            let max_k = self.last_tail.len().min(3);
            for k in (2..=max_k).rev() {
                let needle = &self.last_tail[self.last_tail.len() - k..];
                let lo = self.committed_words.saturating_sub(k + 6);
                let hi = (self.committed_words + 6).min(words.len());
                if lo + k <= hi {
                    for pos in (lo..=hi - k).rev() {
                        if (0..k).all(|j| words_agree(&needle[j], &words[pos + j])) {
                            return pos + k;
                        }
                    }
                }
            }
            if let Some(last_w) = self.last_tail.last() {
                let lo = self.committed_words.saturating_sub(4);
                let hi = (self.committed_words + 4).min(words.len());
                for pos in (lo..hi).rev() {
                    if words_agree(last_w, &words[pos]) {
                        return pos + 1;
                    }
                }
            }
        }
        self.committed_words.min(words.len())
    }

    fn record_commit(&mut self, committed_slice: &[String], new_end_idx: usize) {
        self.committed_words = new_end_idx;
        let tail_start = committed_slice.len().saturating_sub(3);
        self.last_tail = committed_slice[tail_start..].to_vec();
    }

    /// Feed a live `Partial` update (`confirmed` = high-stability prefix, `tentative` = trailing tail).
    /// Returns any completed crisp clauses to commit immediately, plus the short remaining live text.
    pub fn on_partial(&mut self, confirmed: &str, tentative: &str) -> ClauseStep {
        let conf_words: Vec<String> = confirmed.split_whitespace().map(|s| s.to_string()).collect();
        let tent_words: Vec<String> = tentative.split_whitespace().map(|s| s.to_string()).collect();
        let mut all_words = Vec::with_capacity(conf_words.len() + tent_words.len());
        all_words.extend(conf_words.iter().cloned());
        all_words.extend(tent_words.iter().cloned());

        let mut start = self.align_offset(&all_words);
        let conf_end = conf_words.len();
        let mut to_commit: Vec<String> = Vec::new();

        // Greedily slice completed crisp clauses ONLY inside `conf_words` (never cutting tentative tail!)
        while start < conf_end {
            let rem = &conf_words[start..conf_end];
            if let Some(cut_len) = find_clean_clause_cut(
                rem,
                false,
                self.min_words,
                self.trigger_words,
                self.min_cut,
                self.max_cut,
                self.fallback_cut,
            ) {
                let chunk = &rem[..cut_len];
                let sentence = chunk.join(" ").trim().to_string();
                if !sentence.is_empty() {
                    to_commit.push(sentence);
                }
                start += cut_len;
                self.record_commit(chunk, start);
            } else {
                break;
            }
        }

        let rem_conf_slice = if start < conf_end {
            &conf_words[start..conf_end]
        } else {
            &[]
        };
        let rem_tent_slice = if start <= conf_end {
            &tent_words[..]
        } else if start < all_words.len() {
            &all_words[start..]
        } else {
            &[]
        };

        let rem_confirmed = rem_conf_slice.join(" ");
        let rem_tentative = rem_tent_slice.join(" ");
        let rem_full = if rem_confirmed.is_empty() {
            rem_tentative.clone()
        } else if rem_tentative.is_empty() {
            rem_confirmed.clone()
        } else {
            format!("{rem_confirmed} {rem_tentative}")
        };

        ClauseStep {
            to_commit,
            rem_confirmed,
            rem_tentative,
            rem_full,
        }
    }

    /// Feed Google's `Final` transcript for the turn. Returns ONLY the remaining uncommitted tail
    /// (only splitting if the final tail itself is a >46-word wall of text) and resets state.
    pub fn on_final(&mut self, final_text: &str) -> Vec<String> {
        let words: Vec<String> = final_text.split_whitespace().map(|s| s.to_string()).collect();
        let mut start = self.align_offset(&words);
        let mut out: Vec<String> = Vec::new();

        let max_single = self.trigger_words + 2;
        while start < words.len() {
            let rem = &words[start..];
            if rem.len() <= max_single {
                let tail = rem.join(" ").trim().to_string();
                if !tail.is_empty() {
                    out.push(tail);
                }
                break;
            }
            let cut = find_clean_clause_cut(
                rem,
                true,
                self.min_words,
                self.trigger_words,
                self.min_cut,
                self.max_cut,
                self.fallback_cut,
            )
            .unwrap_or_else(|| {
                avoid_dangling_tail(
                    rem,
                    self.fallback_cut.min(rem.len()),
                    self.min_cut.saturating_sub(4).max(10),
                )
            });
            let chunk = rem[..cut].join(" ").trim().to_string();
            if !chunk.is_empty() {
                out.push(chunk);
            }
            start += cut;
        }
        self.reset();
        out
    }
}

/// Calm, readable Goldilocks cadence:
/// - Keeps full thoughts together calmly on screen so audience has time to read & follow effortlessly
/// - Prevents nonstop fast monologues (YouTube, rapid lecturers) from piling up into 5–6 line walls of text!
fn find_clean_clause_cut(
    rem: &[String],
    allow_trailing_punct: bool,
    min_words: usize,
    trigger_words: usize,
    min_cut: usize,
    max_cut: usize,
    fallback_cut: usize,
) -> Option<usize> {
    let n = rem.len();
    if n < min_words {
        return None;
    }

    // Rule A: Strong sentence boundary (`.`, `?`, `!`) once we have a full readable thought
    // When called during interim partials (`!allow_trailing_punct`), require at least 2 confirmed words
    // AFTER the punctuation (`i + 2 < n`) so temporary trailing `.` never cuts mid-phrase!
    let mut best_sent: Option<usize> = None;
    let sent_min = min_words.saturating_sub(4).max(12);
    for (i, w) in rem.iter().enumerate().take(max_cut.min(n)) {
        if i + 1 >= sent_min && ends_sentence(w) && (allow_trailing_punct || i + 2 < n) {
            best_sent = Some(i + 1);
        }
    }
    if best_sent.is_some() {
        return best_sent;
    }

    // Rule B: Comma / semicolon pause once block approaches cap
    let comma_trigger = trigger_words.saturating_sub(10).max(min_words);
    if n >= comma_trigger {
        let max_idx = n.saturating_sub(3).min(max_cut);
        if min_words <= max_idx {
            for i in (min_words..=max_idx).rev() {
                let w = &rem[i];
                if w.ends_with(',') || w.ends_with(';') || w.ends_with(':') {
                    return Some(i + 1);
                }
            }
        }
    }

    // Rule C: Anti-wall-of-text cap for nonstop unpunctuated speech —
    // cut right BEFORE a strong 2-word or 1-word clause connector in min_cut..=max_cut,
    // and ALWAYS backtrack past dangling classifiers/prepositions (`cái`, `sự`, `những`, `của`, `đến`...)!
    if n >= trigger_words {
        let min_safe = min_cut.saturating_sub(4).max(10);
        let hi = max_cut.min(n.saturating_sub(2));
        if min_cut <= hi {
            for i in (min_cut..=hi).rev() {
                if i + 1 < n {
                    let w0 = normalize_token(&rem[i]);
                    let w1 = normalize_token(&rem[i + 1]);
                    if STRONG_2WORD_CONNECTORS
                        .iter()
                        .any(|&(a, b)| a == w0 && b == w1)
                    {
                        return Some(avoid_dangling_tail(rem, i, min_safe));
                    }
                }
            }
            for i in (min_cut..=hi).rev() {
                let low = normalize_token(&rem[i]);
                if STRONG_1WORD_CONNECTORS.contains(&low.as_str()) {
                    return Some(avoid_dangling_tail(rem, i, min_safe));
                }
            }
        }
        return Some(avoid_dangling_tail(rem, fallback_cut.min(n), min_safe));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_agreement_monotonic_prefix() {
        let mut st = PrefixStabilizer::new(0);
        let r1 = st.update("Đồ án điều chỉnh mật độ");
        assert_eq!(r1.confirmed, "");
        assert_eq!(r1.tentative, "Đồ án điều chỉnh mật độ");

        // Second frame agrees on "Đồ án điều chỉnh mật độ" and adds more
        let r2 = st.update("Đồ án điều chỉnh mật độ xây dựng và hệ số");
        assert_eq!(r2.confirmed, "Đồ án điều chỉnh mật độ");
        assert_eq!(r2.tentative, "xây dựng và hệ số");
        assert!(r2.confirmed_grew);

        // Even if ASR tail flickers briefly, confirmed prefix NEVER shrinks!
        let r3 = st.update("Đồ án điều chỉnh mật độ sai dựng");
        assert_eq!(r3.confirmed, "Đồ án điều chỉnh mật độ");
        assert_eq!(r3.tentative, "sai dựng");
        assert!(!r3.confirmed_grew);
    }

    #[test]
    fn test_local_agreement_no_duplicate_words_on_rephrase() {
        let mut st = PrefixStabilizer::new(0);
        st.update("The world of Web 1.0 at that time was like a vast community garden where anyone could freely create");
        let r2 = st.update("The world of Web 1.0 at that time was like a vast community garden where anyone could freely create and share");
        assert!(r2.confirmed.ends_with("freely create"));
        // Slight earlier rephrase ("The Web 1.0 world" = 1 fewer word) must NOT duplicate "create"!
        let r3 = st.update("The Web 1.0 world at that time was like a vast community garden where anyone could freely create and share data");
        assert!(!r3.tentative.starts_with("create"), "tentative was {:?}", r3.tentative);
        assert_eq!(r3.tentative, "and share data");
    }

    #[test]
    fn test_word_stream_buffer_no_half_words() {
        let mut buf = WordStreamBuffer::new(0);
        // Subword pieces inside "thông" -> should NOT emit half word
        assert_eq!(buf.push_piece("th"), None);
        assert_eq!(buf.push_piece("ông"), None);
        // Space completes the word -> emits clean word "thông"
        assert_eq!(buf.push_piece(" gi"), Some("thông".to_string()));
        assert_eq!(buf.push_piece("ó "), Some("thông gió".to_string()));
        assert_eq!(buf.push_piece("chéo"), None);
        assert_eq!(buf.flush(), Some("thông gió chéo".to_string()));
    }

    #[test]
    fn test_clause_committer_slices_long_youtube_monologue() {
        let mut cc = ClauseCommitter::new();
        // 1. Short 12-word sentence must NOT chop too fast — keeps full context calmly on screen!
        let short = cc.on_partial("Vậy ở thời điểm hiện tại bạn có nên học lập trình không?", "Câu trả lời");
        assert!(short.to_commit.is_empty(), "Short 13-word sentence should stay calm, not flash immediately!");

        // 2. Full 27-word thought commits ONLY once the next sentence has >= 2 confirmed words following `.`
        // (ignoring Google STT's temporary trailing period!)
        cc.reset();
        let s_trail = cc.on_partial(
            "Có thể là một thử thách rất lớn, nhưng cũng có thể là một cơ hội chưa từng có dành cho bạn trong thời gian sắp tới.",
            "Ở Việt Nam",
        );
        assert!(s_trail.to_commit.is_empty(), "Trailing interim period must NOT commit prematurely!");

        let s1 = cc.on_partial(
            "Có thể là một thử thách rất lớn, nhưng cũng có thể là một cơ hội chưa từng có dành cho bạn trong thời gian sắp tới. Ở Việt Nam hiện tại",
            "có rất nhiều",
        );
        assert_eq!(s1.to_commit.len(), 1);
        assert!(s1.to_commit[0].ends_with("sắp tới."));
        assert_eq!(s1.rem_confirmed, "Ở Việt Nam hiện tại");
        assert_eq!(s1.rem_tentative, "có rất nhiều");

        // 3. Final arrives -> emits ONLY the remaining tail cleanly, zero duplicates!
        let fin = cc.on_final(
            "Có thể là một thử thách rất lớn, nhưng cũng có thể là một cơ hội chưa từng có dành cho bạn trong thời gian sắp tới. Ở Việt Nam hiện tại bạn có nên học lập trình không?",
        );
        assert_eq!(
            fin,
            vec!["Ở Việt Nam hiện tại bạn có nên học lập trình không?".to_string()]
        );
    }

    #[test]
    fn test_clause_committer_cuts_unpunctuated_runon_at_connector() {
        let mut cc = ClauseCommitter::new();
        let long_vi = "món quà này ở giữa video nhé trước tiên bạn cần hiểu thật kỹ vì sao cơ hội việc làm cho người mới đang bị thu hẹp rất mạnh ở thời điểm hiện tại nhưng năm hai nghìn không trăm hai mươi sáu mọi thứ đã khác hoàn toàn so với trước đây rồi";
        let step = cc.on_partial(long_vi, "bạn nhé");
        assert_eq!(step.to_commit.len(), 1);
        let wc = step.to_commit[0].split_whitespace().count();
        assert!((28..=44).contains(&wc), "Expected comfortable 28..=44 words, got {wc}: {}", step.to_commit[0]);
        assert!(step.rem_confirmed.starts_with("nhưng"), "Expected cut right before connector 'nhưng', got: {}", step.rem_confirmed);
    }

    #[test]
    fn test_clause_committer_ignores_trailing_interim_period() {
        let mut cc = ClauseCommitter::new();
        let step1 = cc.on_partial(
            "chúng ta có cái mầm căn ác trong người để ngăn chặn nó để mà nếu chúng ta không có kiểm soát được những cái.",
            "phần giữ",
        );
        assert!(step1.to_commit.is_empty(), "Must NOT commit on Google's trailing interim period!");

        let step2 = cc.on_partial(
            "chúng ta có cái mầm căn ác trong người để ngăn chặn nó để mà nếu chúng ta không có kiểm soát được những cái phần đó. Đó là lý do mà chúng ta cần bình tĩnh lại",
            "ngay lúc này",
        );
        assert_eq!(step2.to_commit.len(), 1);
        assert!(step2.to_commit[0].ends_with("phần đó."));
        assert!(step2.rem_confirmed.starts_with("Đó là lý do"));
    }

    #[test]
    fn test_local_agreement_cjk_chinese_monotonic() {
        let mut st = PrefixStabilizer::new(0);
        let r1 = st.update("试图维持朝鲜半岛的和平稳定");
        assert_eq!(r1.confirmed, "");
        assert_eq!(r1.tentative, "试图维持朝鲜半岛的和平稳定");

        let r2 = st.update("试图维持朝鲜半岛的和平稳定，并推动该问题的政治解决");
        assert!(r2.confirmed.starts_with("试图维持朝鲜半岛的和平稳定"));
        assert_eq!(r2.tentative, "并推动该问题的政治解决");
        assert_eq!(r2.full, "试图维持朝鲜半岛的和平稳定，并推动该问题的政治解决");
    }

    #[test]
    fn test_clause_committer_offline_fast_prevents_youtube_wall_of_text() {
        let mut cc = ClauseCommitter::new_offline_fast();
        // Normal 30-syllable Vietnamese conference sentence (~18 EN words = 2 lines) stays 100% whole
        let conf = "Trong phiên khai mạc hôm nay chúng tôi giới thiệu các giải pháp tối ưu hóa mật độ xây dựng hệ số sử dụng đất và thông gió đối lưu";
        let s_conf = cc.on_partial(conf, "nhiệt đới");
        assert!(s_conf.to_commit.is_empty(), "Normal 30-syllable conference sentence should stay whole");

        // Nonstop fast YouTube monologue (>= 34 syllables) slices cleanly at natural Vietnamese connector
        cc.reset();
        let yt = "Thành cái lò đất kế tới là khuôn mặt chỗ này mình té một cú đá ông minh ghi hàm dài tóc vuốt keo bận vết trắng nó rè nguyên ông tây chuyện miền tây nhưng ông này tây thiệt bạn phải tả cho ra người xứ mình áo dài khăn đống mặt tròn";
        let s_yt = cc.on_partial(yt, "nhìn đẹp");
        assert!(!s_yt.to_commit.is_empty(), "Nonstop fast speech must slice before becoming a 6-line wall");
        let wc = s_yt.to_commit[0].split_whitespace().count();
        assert!((14..=30).contains(&wc), "Expected crisp 14..=30 syllable clause, got {wc}: {}", s_yt.to_commit[0]);
    }

    #[test]
    fn test_clause_committer_never_cuts_on_dangling_vi_classifier_or_preposition() {
        let mut cc = ClauseCommitter::new_offline_fast();
        // Exact real YouTube conference transcript that previously cut at "...ảnh hưởng đến cái" and "...không có sự"
        let real_yt = "Hay là mình sẽ trình bày bằng cách nào thì tất cả những cái phương tiện hiện đại đó cũng sẽ ảnh hưởng đến cái hiệu quả của bài báo cáo cuối cùng đó là người tham dự";
        let step = cc.on_partial(real_yt, "họ im re");
        assert!(!step.to_commit.is_empty(), "Expected clean clause slice");
        let last = step.to_commit[0]
            .split_whitespace()
            .last()
            .unwrap_or("")
            .to_lowercase();
        assert!(
            !matches!(last.as_str(), "cái" | "đến" | "sự" | "của" | "những" | "các" | "cho" | "với"),
            "Clause must NOT end on dangling word '{last}': {}",
            step.to_commit[0]
        );
    }

    #[test]
    fn test_clause_committer_never_splits_vi_2syllable_compounds() {
        // Real VTV24 sentence where fallback cut previously split "chứng | minh" and "tìm | cách"
        let words: Vec<String> = "mà còn là điều cần thiết chúng tôi không nhìn nhận vấn đề như vậy tôi vẫn chưa thấy một nghiên cứu nào chứng minh rằng AI có lợi cho học sinh tiểu học"
            .split_whitespace()
            .map(String::from)
            .collect();
        let idx_chung = words.iter().position(|w| w == "chứng").unwrap();
        assert_eq!(words[idx_chung + 1], "minh");
        let safe_cut = avoid_dangling_tail(&words, idx_chung + 1, 14);
        assert_ne!(safe_cut, idx_chung + 1, "Must NOT split 'chứng | minh'!");
        assert_eq!(words[safe_cut], "chứng", "Entire compound 'chứng minh' must move together to next clause");

        // Real VTV24 & VTV Index dangling endpoint detection ("...hướng dẫn của", "...có những cái", single-word "ĐỂ", "Thế và một số")
        assert!(ends_with_dangling_tail("ngoài ra học sinh cũng được phép sử dụng AI dưới sự hướng dẫn của"));
        assert!(ends_with_dangling_tail("đó là một quyết định tương đối thận trọng và có những cái"));
        assert!(ends_with_dangling_tail("ĐỂ"));
        assert!(ends_with_dangling_tail("Thế và một số"));
        assert!(!ends_with_dangling_tail("học sinh sử dụng AI dưới sự hướng dẫn của giáo viên"));
        assert!(!ends_with_dangling_tail("giải quyết công việc hiện tại"));

        // Architecture & Economics compounds ("quan trọng", "văn hóa", "tăng trưởng", "lãi suất")
        let econ: Vec<String> = "đây là yếu tố rất quan trọng giúp thúc đẩy tăng trưởng kinh tế và kiểm soát lãi suất ngân hàng trong năm tới"
            .split_whitespace()
            .map(String::from)
            .collect();
        let idx_qt = econ.iter().position(|w| w == "quan").unwrap();
        assert_ne!(avoid_dangling_tail(&econ, idx_qt + 1, 2), idx_qt + 1, "Must NOT split 'quan | trọng'");
        let idx_tt = econ.iter().position(|w| w == "tăng").unwrap();
        assert_ne!(avoid_dangling_tail(&econ, idx_tt + 1, 5), idx_tt + 1, "Must NOT split 'tăng | trưởng'");
    }
}
