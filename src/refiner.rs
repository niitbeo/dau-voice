use crate::config::find_lang;
use crate::mt_local::MetalMtEngine;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

/// Live Self-Learning Academic Session Brain (0% Slide, 0% Pre-loaded Glossary).
/// Automatically discovers the speaker's academic discipline(s), locks specialized terminology
/// bidirectionally (VI <-> EN and multilingual anchors), and tracks applied upgrades.
#[derive(Debug, Clone, Serialize)]
pub struct SessionBrain {
    pub detected_domain: String,
    pub domain_id: String,
    pub domain_override: String, // "auto" or specific discipline id
    pub running_topic: String,
    pub auto_terms: Vec<(String, String)>,
    pub custom_terms: Vec<(String, String)>,
    pub domain_scores: BTreeMap<String, usize>,
    pub utterances_seen: usize,
    pub total_refined: usize,
    pub total_phonetic_fixes: usize,
    pub total_terms_applied: usize,
    pub recent_keywords: Vec<String>,
}

impl Default for SessionBrain {
    fn default() -> Self {
        Self {
            detected_domain: "Tự động nhận diện 7 chuyên ngành (0% Slide)...".to_string(),
            domain_id: "general".to_string(),
            domain_override: "auto".to_string(),
            running_topic: String::new(),
            auto_terms: Vec::new(),
            custom_terms: Vec::new(),
            domain_scores: BTreeMap::new(),
            utterances_seen: 0,
            total_refined: 0,
            total_phonetic_fixes: 0,
            total_terms_applied: 0,
            recent_keywords: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RefineOutcome {
    pub changed: bool,
    pub refined_source: String,
    pub refined_translation: String,
    pub phonetic_fixes: Vec<String>,
    pub applied_terms: Vec<String>,
    pub new_terms: Vec<(String, String)>,
    pub detected_domain: String,
    pub running_topic: String,
    pub refine_ms: f64,
    pub backend: String,
    pub guard_note: String,
    pub gemini_in_tokens: u64,
    pub gemini_out_tokens: u64,
    pub local_tokens: u64,
}

struct DomainRule {
    id: &'static str,
    label_vi: &'static str,
    prompt_en: &'static str,
    signals: &'static [&'static str],
    /// Specialized bidirectional academic pairs: `(vietnamese_term, english_academic_term)`.
    terms: &'static [(&'static str, &'static str)],
}

const DOMAIN_RULES: &[DomainRule] = &[
    DomainRule {
        id: "architecture_urban",
        label_vi: "Kiến trúc • Quy hoạch Đô thị • Nội thất",
        prompt_en: "Academic Architecture, Urban Planning & Sustainable Design. Strictly use standard international architectural terminology (FAR, BCR, cross-ventilation, functional floor plan, transitional space, architectural heritage, TOD, microclimate).",
        signals: &[
            "kiến trúc", "quy hoạch", "đô thị", "mặt bằng", "công năng", "mật độ xây dựng",
            "hệ số sử dụng đất", "thông gió", "đối lưu", "vi khí hậu", "không gian",
            "cảnh quan", "di sản", "chỉ giới", "tỷ lệ vàng", "nội thất", "mặt đứng",
            "mặt cắt", "đồ án", "bền vững", "architecture", "urban planning", "floor area ratio",
            "building coverage", "cross-ventilation", "microclimate", "floor plan", "facade",
            "setback", "heritage", "landscape", "sustainable design", "bim",
        ],
        terms: &[
            ("mặt bằng công năng", "functional floor plan"),
            ("hệ số sử dụng đất", "Floor Area Ratio (FAR)"),
            ("mật độ xây dựng", "building coverage ratio (BCR)"),
            ("thông gió đối lưu chéo", "cross-ventilation"),
            ("thông gió tự nhiên", "natural ventilation"),
            ("chỉ giới xây dựng", "building setback line"),
            ("chỉ giới đường đỏ", "right-of-way boundary line"),
            ("không gian chuyển tiếp", "transitional space"),
            ("không gian công cộng", "public realm"),
            ("cảnh quan đô thị", "urban townscape"),
            ("di sản kiến trúc", "architectural heritage"),
            ("kiến trúc bền vững", "sustainable architecture"),
            ("kiến trúc xanh", "green architecture"),
            ("kiến trúc bản địa", "vernacular architecture"),
            ("vi khí hậu đô thị", "urban microclimate"),
            ("vi khí hậu", "microclimate"),
            ("hiệu ứng đảo nhiệt đô thị", "urban heat island (UHI) effect"),
            ("quy hoạch đô thị", "urban planning"),
            ("quy hoạch phân khu", "zoning plan"),
            ("đô thị thông minh", "smart city"),
            ("phát triển định hướng giao thông công cộng", "Transit-Oriented Development (TOD)"),
            ("mặt đứng công trình", "building facade"),
            ("tỷ lệ vàng", "golden ratio"),
            ("tiện nghi nhiệt", "thermal comfort"),
            ("hệ số truyền nhiệt", "thermal transmittance (U-value)"),
            ("chiếu sáng tự nhiên", "daylighting"),
            ("mô hình thông tin công trình", "Building Information Modeling (BIM)"),
            ("đồ án tốt nghiệp", "graduation capstone project"),
            ("đại học kiến trúc đà nẵng", "Da Nang University of Architecture"),
            ("bim", "BIM"),
        ],
    },
    DomainRule {
        id: "structural_civil",
        label_vi: "Kết cấu • Kỹ thuật Xây dựng • Địa kỹ thuật",
        prompt_en: "Structural Civil Engineering, Mechanics of Materials & Geotechnics. Strictly use exact structural engineering terms (finite element analysis, shear stress, bending moment, cantilever beam, plastic deformation, bored pile foundation, seismic load, prestressed reinforced concrete).",
        signals: &[
            "kết cấu", "xây dựng", "bê tông", "cốt thép", "dự ứng lực", "ứng lực trước",
            "tải trọng", "động đất", "ứng suất", "ứng xuất", "phần tử hữu hạn", "phần tử vô hạn",
            "mô-men", "mô men", "độ võng", "biến dạng dẻo", "đàn hồi", "công-xôn", "công xôn",
            "móng cọc", "khoan nhồi", "địa kỹ thuật", "chịu lực", "dầm", "cột",
            "structural", "concrete", "finite element", "shear stress", "bending moment",
            "cantilever beam", "plastic deformation", "deflection", "seismic load",
            "bored pile", "geotechnical", "prestressed", "load-bearing", "modulus of elasticity",
        ],
        terms: &[
            ("phân tích phần tử hữu hạn", "finite element analysis (FEA)"),
            ("phần tử hữu hạn", "finite element"),
            ("ứng suất cắt", "shear stress"),
            ("ứng suất nén", "compressive stress"),
            ("ứng suất kéo", "tensile stress"),
            ("ứng suất uốn", "flexural stress"),
            ("mô-men uốn", "bending moment"),
            ("mô men uốn", "bending moment"),
            ("lực cắt", "shear force"),
            ("dầm công-xôn", "cantilever beam"),
            ("dầm công xôn", "cantilever beam"),
            ("biến dạng dẻo", "plastic deformation"),
            ("biến dạng đàn hồi", "elastic deformation"),
            ("mô-đun đàn hồi", "modulus of elasticity"),
            ("độ võng", "deflection"),
            ("bê tông cốt thép dự ứng lực", "prestressed reinforced concrete"),
            ("bê tông ứng lực trước", "prestressed concrete"),
            ("bê tông cốt thép", "reinforced concrete"),
            ("móng cọc khoan nhồi", "bored pile foundation"),
            ("tải trọng động đất", "seismic load"),
            ("tải trọng gió", "wind load"),
            ("tải trọng tĩnh", "dead load"),
            ("hoạt tải", "live load"),
            ("khả năng chịu lực", "load-bearing capacity"),
            ("khung chịu lực", "load-bearing frame"),
            ("địa kỹ thuật", "geotechnical engineering"),
            ("cường độ chịu nén", "compressive strength"),
            ("hệ số an toàn", "factor of safety"),
        ],
    },
    DomainRule {
        id: "ai_computing",
        label_vi: "CNTT • Trí tuệ Nhân tạo (AI) • Kỹ thuật Hệ thống",
        prompt_en: "Computer Science, Artificial Intelligence & Systems Engineering. Strictly use standard CS/AI technical terminology (overfitting, backpropagation, reinforcement learning, attention mechanism, vector embedding, model quantization, inference latency, edge computing, concurrency).",
        signals: &[
            "trí tuệ nhân tạo", "ai", "mô hình", "quá khớp", "lan truyền ngược",
            "học tăng cường", "học sâu", "học máy", "lượng tử hóa", "nhúng vector",
            "cơ chế chú ý", "mạng nơ-ron", "transformer", "llm", "độ trễ suy luận",
            "tính toán biên", "bất đồng bộ", "đồng thời", "thuật toán", "lập trình",
            "ma trận", "gemini", "claude", "clo", "python", "ti thon", "rust", "gpu", "metal",
            "overfitting", "backpropagation", "reinforcement learning", "quantization",
            "attention mechanism", "vector embedding", "inference latency", "edge computing",
            "neural network", "machine learning", "deep learning", "fine-tuning",
        ],
        terms: &[
            ("hiện tượng quá khớp", "overfitting"),
            ("quá khớp", "overfitting"),
            ("chưa khớp", "underfitting"),
            ("lan truyền ngược", "backpropagation"),
            ("học tăng cường", "reinforcement learning"),
            ("học có giám sát", "supervised learning"),
            ("học không giám sát", "unsupervised learning"),
            ("học chuyển giao", "transfer learning"),
            ("lượng tử hóa mô hình", "model quantization"),
            ("lượng tử hóa", "quantization"),
            ("tinh chỉnh mô hình", "model fine-tuning"),
            ("cơ chế chú ý", "attention mechanism"),
            ("nhúng vector", "vector embedding"),
            ("truy xuất tăng cường tạo sinh", "Retrieval-Augmented Generation (RAG)"),
            ("mô hình ngôn ngữ lớn", "large language model (LLM)"),
            ("mạng nơ-ron tích chập", "convolutional neural network (CNN)"),
            ("mạng nơ-ron", "neural network"),
            ("độ trễ suy luận", "inference latency"),
            ("tính toán biên", "edge computing"),
            ("điện toán đám mây", "cloud computing"),
            ("xử lý ngôn ngữ tự nhiên", "natural language processing (NLP)"),
            ("thị giác máy tính", "computer vision"),
            ("nhận dạng giọng nói", "automatic speech recognition (ASR)"),
            ("dịch máy đồng thời", "simultaneous machine translation"),
            ("hàm mất mát", "loss function"),
            ("hạ gradient", "gradient descent"),
            ("phép nhân ma trận", "matrix multiplication"),
            ("trí tuệ nhân tạo", "artificial intelligence"),
            ("ngôn ngữ rust", "Rust"),
            ("apple metal gpu", "Apple Metal GPU"),
            ("claude", "Claude"),
            ("gemini", "Gemini"),
            ("python", "Python"),
        ],
    },
    DomainRule {
        id: "medical_bio",
        label_vi: "Y khoa • Dược học • Khoa học Y sinh",
        prompt_en: "Biomedical Science, Clinical Medicine & Pharmacology. Strictly use authoritative clinical terms (double-blind randomized controlled trial, incidence rate, prevalence, prognosis, differential diagnosis, adverse drug reaction, biomarker, herd immunity, gene expression).",
        signals: &[
            "lâm sàng", "đối chứng ngẫu nhiên", "mù đôi", "bệnh nhân", "chẩn đoán",
            "tiên lượng", "phác đồ", "tỷ lệ mắc mới", "tỷ lệ hiện mắc", "phản ứng có hại",
            "tế bào", "biểu hiện gen", "kháng thể", "kháng nguyên", "miễn dịch",
            "dấu ấn sinh học", "dịch tễ", "y khoa", "dược động học", "sinh khả dụng",
            "clinical trial", "randomized controlled", "double-blind", "incidence rate",
            "prevalence", "prognosis", "differential diagnosis", "adverse drug reaction",
            "biomarker", "pathology", "herd immunity", "gene expression", "pharmacokinetics",
        ],
        terms: &[
            ("đối chứng ngẫu nhiên mù đôi", "double-blind randomized controlled trial (RCT)"),
            ("thử nghiệm lâm sàng", "clinical trial"),
            ("tỷ lệ mắc mới", "incidence rate"),
            ("tỷ lệ hiện mắc", "prevalence"),
            ("chẩn đoán phân biệt", "differential diagnosis"),
            ("tiên lượng bệnh", "clinical prognosis"),
            ("tiên lượng", "prognosis"),
            ("phản ứng có hại của thuốc", "adverse drug reaction (ADR)"),
            ("phản ứng có hại", "adverse reaction"),
            ("phác đồ điều trị", "treatment protocol"),
            ("dấu ấn sinh học", "biomarker"),
            ("miễn dịch cộng đồng", "herd immunity"),
            ("biểu hiện gen", "gene expression"),
            ("kháng kháng sinh", "antimicrobial resistance (AMR)"),
            ("dược động học", "pharmacokinetics"),
            ("sinh khả dụng", "bioavailability"),
            ("nhóm đối chứng", "control group"),
            ("giả dược", "placebo"),
            ("tế bào gốc", "stem cell"),
            ("dịch tễ học", "epidemiology"),
        ],
    },
    DomainRule {
        id: "economics_law",
        label_vi: "Kinh tế • Tài chính • Pháp lý & Quản trị",
        prompt_en: "Economics, Corporate Finance & Law. Strictly use formal legal and economic terminology (force majeure clause, intellectual property, Net Present Value (NPV), Internal Rate of Return (IRR), contractionary monetary policy, fiscal policy, opportunity cost, information asymmetry, fiduciary duty).",
        signals: &[
            "kinh tế", "tài chính", "chính sách tiền tệ", "tài khóa", "giá trị hiện tại ròng",
            "tỷ suất sinh lời", "chi phí cơ hội", "bất cân xứng thông tin", "bất khả kháng",
            "sở hữu trí tuệ", "trách nhiệm pháp lý", "hợp đồng", "esg", "lạm phát",
            "quản trị doanh nghiệp", "tuân thủ", "pháp lý", "thuế quan", "thanh khoản",
            "force majeure", "intellectual property", "net present value", "internal rate of return",
            "monetary policy", "fiscal policy", "opportunity cost", "information asymmetry",
            "legal liability", "fiduciary", "liquidity", "macroeconomic", "arbitration",
        ],
        terms: &[
            ("điều khoản bất khả kháng", "force majeure clause"),
            ("bất khả kháng", "force majeure"),
            ("sở hữu trí tuệ", "intellectual property (IP)"),
            ("giá trị hiện tại ròng", "Net Present Value (NPV)"),
            ("tỷ suất sinh lời nội bộ", "Internal Rate of Return (IRR)"),
            ("chính sách tiền tệ thắt chặt", "contractionary monetary policy"),
            ("chính sách tiền tệ nới lỏng", "expansionary monetary policy"),
            ("chính sách tài khóa", "fiscal policy"),
            ("chi phí cơ hội", "opportunity cost"),
            ("bất cân xứng thông tin", "information asymmetry"),
            ("trách nhiệm pháp lý", "legal liability"),
            ("trọng tài thương mại", "commercial arbitration"),
            ("quản trị doanh nghiệp", "corporate governance"),
            ("tuân thủ quy định", "regulatory compliance"),
            ("tính thanh khoản", "liquidity"),
            ("kinh tế vĩ mô", "macroeconomics"),
            ("kinh tế tuần hoàn", "circular economy"),
            ("tăng trưởng bền vững", "sustainable growth"),
            ("esg", "ESG"),
        ],
    },
    DomainRule {
        id: "physics_env_energy",
        label_vi: "Vật lý • Hóa học • Môi trường & Năng lượng",
        prompt_en: "Physics, Chemistry, Environmental Science & Energy Engineering. Strictly use standard scientific terms (thermodynamics, Life Cycle Assessment (LCA), carbon neutrality, photocatalysis, renewable energy, volumetric flow rate, greenhouse gas emissions, energy efficiency).",
        signals: &[
            "nhiệt động lực học", "xúc tác quang", "đánh giá vòng đời", "trung hòa carbon",
            "net zero", "năng lượng tái tạo", "hiệu ứng nhà kính", "phát thải",
            "lưu lượng dòng chảy", "quang điện", "điện phân", "vật liệu nano",
            "ô nhiễm", "xử lý nước thải", "bức xạ nhiệt", "cân bằng năng lượng",
            "thermodynamics", "photocatalysis", "life cycle assessment", "carbon neutrality",
            "renewable energy", "greenhouse gas", "photovoltaic", "nanomaterial",
            "volumetric flow rate", "thermal conductivity", "decarbonization",
        ],
        terms: &[
            ("nhiệt động lực học", "thermodynamics"),
            ("đánh giá vòng đời", "Life Cycle Assessment (LCA)"),
            ("trung hòa carbon", "carbon neutrality"),
            ("phát thải ròng bằng không", "Net Zero emissions"),
            ("khí nhà kính", "greenhouse gas (GHG)"),
            ("hiệu ứng nhà kính", "greenhouse effect"),
            ("xúc tác quang", "photocatalysis"),
            ("năng lượng tái tạo", "renewable energy"),
            ("điện mặt trời quang điện", "solar photovoltaics (PV)"),
            ("vật liệu nano", "nanomaterial"),
            ("độ dẫn nhiệt", "thermal conductivity"),
            ("lưu lượng dòng chảy", "volumetric flow rate"),
            ("xử lý nước thải", "wastewater treatment"),
            ("hiệu suất năng lượng", "energy efficiency"),
            ("net zero", "Net Zero"),
        ],
    },
    DomainRule {
        id: "academic_research",
        label_vi: "Nghiên cứu Học thuật • Phương pháp luận (Liên ngành)",
        prompt_en: "Interdisciplinary Academic Research & Scientific Methodology. Strictly use standard scholarly terminology (literature review, theoretical framework, qualitative/quantitative methodology, independent/dependent variable, double-blind peer review, statistical significance, empirical validation).",
        signals: &[
            "tổng quan tài liệu", "khung lý thuyết", "phương pháp định tính",
            "phương pháp định lượng", "biến độc lập", "biến phụ thuộc", "phản biện ẩn danh",
            "ý nghĩa thống kê", "giả thuyết nghiên cứu", "thực chứng", "độ tin cậy",
            "độ giá trị", "cỡ mẫu", "hồi quy tuyến tính", "phương sai", "hội thảo khoa học",
            "literature review", "theoretical framework", "qualitative", "quantitative",
            "independent variable", "dependent variable", "peer review", "statistical significance",
            "empirical validation", "hypothesis", "sample size", "linear regression", "anova",
        ],
        terms: &[
            ("tổng quan tài liệu", "literature review"),
            ("khung lý thuyết", "theoretical framework"),
            ("phương pháp nghiên cứu định lượng", "quantitative research methodology"),
            ("phương pháp nghiên cứu định tính", "qualitative research methodology"),
            ("phương pháp định lượng", "quantitative methodology"),
            ("phương pháp định tính", "qualitative methodology"),
            ("phương pháp nghiên cứu", "research methodology"),
            ("biến độc lập", "independent variable"),
            ("biến phụ thuộc", "dependent variable"),
            ("phản biện ẩn danh hai chiều", "double-blind peer review"),
            ("phản biện ẩn danh", "blind peer review"),
            ("ý nghĩa thống kê", "statistical significance"),
            ("kết quả thực nghiệm", "experimental results"),
            ("đánh giá thực chứng", "empirical validation"),
            ("giả thuyết nghiên cứu", "research hypothesis"),
            ("hồi quy tuyến tính", "linear regression"),
            ("phân tích phương sai", "analysis of variance (ANOVA)"),
            ("cỡ mẫu", "sample size"),
            ("hội nghị khoa học quốc tế", "International Scientific Conference"),
            ("hội thảo khoa học quốc tế", "International Scientific Symposium"),
        ],
    },
];

/// Context-gated phonetic ASR repair rules (active ONLY when domain/context matches).
struct PhoneticRepairRule {
    wrong: &'static str,
    right: &'static str,
    domains: &'static [&'static str],
    context_triggers: &'static [&'static str],
}

const PHONETIC_REPAIRS: &[PhoneticRepairRule] = &[
    PhoneticRepairRule {
        wrong: "nhỉnh hơn clo",
        right: "nhỉnh hơn Claude",
        domains: &["ai_computing"],
        context_triggers: &["gemini", "ai", "gpt", "mô hình", "llm", "model", "chat"],
    },
    PhoneticRepairRule {
        wrong: "so với clo",
        right: "so với Claude",
        domains: &["ai_computing"],
        context_triggers: &["gemini", "ai", "gpt", "mô hình", "llm", "model"],
    },
    PhoneticRepairRule {
        wrong: "ti thon",
        right: "Python",
        domains: &["ai_computing"],
        context_triggers: &["rust", "code", "lập trình", "ngôn ngữ", "gpu", "ai", "mô hình", "phiên dịch", "hệ thống"],
    },
    PhoneticRepairRule {
        wrong: "pi thon",
        right: "Python",
        domains: &["ai_computing"],
        context_triggers: &["rust", "code", "lập trình", "ngôn ngữ", "gpu", "ai", "mô hình"],
    },
    PhoneticRepairRule {
        wrong: "ngôn ngữ du",
        right: "ngôn ngữ Rust",
        domains: &["ai_computing"],
        context_triggers: &["gpu", "metal", "python", "ti thon", "phiên dịch", "hệ thống", "trại hoàn toàn", "chạy hoàn toàn"],
    },
    PhoneticRepairRule {
        wrong: "trại hoàn toàn",
        right: "chạy hoàn toàn",
        domains: &["ai_computing", "academic_research"],
        context_triggers: &["hệ thống", "ngôn ngữ", "mô hình", "gpu", "rust", "du"],
    },
    PhoneticRepairRule {
        wrong: "trên voft",
        right: "trên GPU Apple Metal",
        domains: &["ai_computing"],
        context_triggers: &["rust", "ngôn ngữ", "python", "ti thon", "phiên dịch", "hệ thống"],
    },
    PhoneticRepairRule {
        wrong: "phần tử vô hạn",
        right: "phần tử hữu hạn",
        domains: &["structural_civil", "architecture_urban", "academic_research"],
        context_triggers: &["mô hình", "mô phỏng", "kết cấu", "ứng suất", "ứng xuất", "bê tông", "cột", "dầm", "tải trọng", "phân tích"],
    },
    PhoneticRepairRule {
        wrong: "ứng xuất cách",
        right: "ứng suất cắt",
        domains: &["structural_civil", "architecture_urban", "academic_research"],
        context_triggers: &["bê tông", "kết cấu", "cột", "dầm", "phần tử", "mô phỏng", "tải trọng", "chịu lực"],
    },
    PhoneticRepairRule {
        wrong: "ứng suất cách",
        right: "ứng suất cắt",
        domains: &["structural_civil", "architecture_urban", "academic_research"],
        context_triggers: &["bê tông", "kết cấu", "cột", "dầm", "phần tử", "mô phỏng", "tải trọng", "chịu lực"],
    },
    PhoneticRepairRule {
        wrong: "ứng xuất nén",
        right: "ứng suất nén",
        domains: &["structural_civil"],
        context_triggers: &["bê tông", "kết cấu", "cột", "dầm", "tải trọng"],
    },
    PhoneticRepairRule {
        wrong: "ứng xuất kéo",
        right: "ứng suất kéo",
        domains: &["structural_civil"],
        context_triggers: &["bê tông", "kết cấu", "cột", "dầm", "thép"],
    },
    PhoneticRepairRule {
        wrong: "vi khí hạo",
        right: "vi khí hậu",
        domains: &["architecture_urban", "physics_env_energy"],
        context_triggers: &["nhiệt", "đô thị", "kiến trúc", "mô phỏng", "gió"],
    },
    PhoneticRepairRule {
        wrong: "dongong",
        right: "Da Nang",
        domains: &["architecture_urban", "structural_civil", "ai_computing", "academic_research"],
        context_triggers: &["conference", "architecture", "university", "vietnam", "artificial intelligence", "hội nghị", "kiến trúc"],
    },
];

const PRESERVE_ACRONYMS: &[&str] = &[
    "ADR", "AI", "AMR", "ANOVA", "API", "ASR", "BCR", "BIM", "CFD", "CNN", "CPU",
    "DAU", "DNA", "ESG", "FAR", "FEA", "FEM", "GDP", "GHG", "GPU", "GPT", "HVAC",
    "HTTP", "HTTPS", "IP", "IRR", "IT", "LCA", "LED", "LLM", "MT", "NLP", "NPV",
    "OBS", "ONNX", "PDF", "PV", "QR", "RAG", "RAM", "RCT", "RNA", "RTF", "SI",
    "SQL", "STT", "TOD", "TTS", "UHI", "URL", "VAD", "VTV", "WS",
];

const PROPER_CASE_WORDS: &[(&str, &str)] = &[
    ("việt nam", "Việt Nam"),
    ("đà nẵng", "Đà Nẵng"),
    ("hà nội", "Hà Nội"),
    ("đại học kiến trúc đà nẵng", "Đại học Kiến trúc Đà Nẵng"),
    ("apple silicon", "Apple Silicon"),
    ("apple metal", "Apple Metal"),
    ("gemini", "Gemini"),
    ("claude", "Claude"),
    ("python", "Python"),
    ("rust", "Rust"),
    ("net zero", "Net Zero"),
];

pub fn list_academic_domains() -> Vec<serde_json::Value> {
    let mut out = vec![serde_json::json!({
        "id": "auto",
        "label_vi": "Tự động nhận diện 7 chuyên ngành (0% Slide)",
        "term_count": DOMAIN_RULES.iter().map(|r| r.terms.len()).sum::<usize>(),
    })];
    for r in DOMAIN_RULES {
        out.push(serde_json::json!({
            "id": r.id,
            "label_vi": r.label_vi,
            "term_count": r.terms.len(),
        }));
    }
    out
}

pub fn normalize_vi_caps(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let letters: Vec<char> = trimmed.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() < 4 {
        return trimmed.to_string();
    }
    let upper_count = letters.iter().filter(|c| c.is_uppercase()).count();
    let is_all_caps = (upper_count as f64 / letters.len() as f64) >= 0.85;
    if !is_all_caps {
        return trimmed.to_string();
    }

    let lowered_words: Vec<String> = trimmed
        .split_whitespace()
        .map(|w| {
            let core: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
            let core_up = core.to_uppercase();
            if PRESERVE_ACRONYMS.contains(&core_up.as_str()) {
                w.to_uppercase()
            } else {
                w.to_lowercase()
            }
        })
        .collect();
    let mut s = lowered_words.join(" ");

    for (needle, replacement) in PROPER_CASE_WORDS {
        s = replace_case_insensitive_whole(&s, needle, replacement);
    }

    let mut chars = s.chars();
    if let Some(first) = chars.next() {
        let mut out = String::with_capacity(s.len() + 4);
        for c in first.to_uppercase() {
            out.push(c);
        }
        out.push_str(chars.as_str());
        out
    } else {
        s
    }
}

fn replace_case_insensitive_whole(text: &str, needle_lower: &str, replacement: &str) -> String {
    let mut result = text.to_string();
    let mut search_from = 0usize;
    loop {
        let slice = &result[search_from..];
        let lower_slice = slice.to_lowercase();
        let Some(rel_pos) = lower_slice.find(needle_lower) else {
            break;
        };
        let char_idx = lower_slice[..rel_pos].chars().count();
        let needle_chars = needle_lower.chars().count();
        let start_byte = match slice.char_indices().nth(char_idx) {
            Some((b, _)) => search_from + b,
            None => break,
        };
        let end_byte = match slice.char_indices().nth(char_idx + needle_chars) {
            Some((b, _)) => search_from + b,
            None => result.len(),
        };

        let before_ok = result[..start_byte]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let after_ok = result[end_byte..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);

        if before_ok && after_ok {
            result.replace_range(start_byte..end_byte, replacement);
            search_from = start_byte + replacement.len();
        } else {
            search_from = end_byte;
        }
        if search_from >= result.len() {
            break;
        }
    }
    result
}

impl SessionBrain {
    pub fn set_domain_override(&mut self, domain_id: &str) {
        let clean = domain_id.trim();
        if clean.is_empty() || clean == "auto" {
            self.domain_override = "auto".to_string();
            if self.domain_scores.is_empty() {
                self.domain_id = "general".to_string();
                self.detected_domain = "Tự động nhận diện 7 chuyên ngành (0% Slide)...".to_string();
            }
        } else if let Some(rule) = DOMAIN_RULES.iter().find(|r| r.id == clean) {
            self.domain_override = rule.id.to_string();
            self.domain_id = rule.id.to_string();
            self.detected_domain = format!("{} (Đã chọn ngành)", rule.label_vi);
        }
    }

    pub fn add_custom_term(&mut self, src: &str, tgt: &str) -> bool {
        let s = src.trim();
        let t = tgt.trim();
        if s.is_empty() || t.is_empty() {
            return false;
        }
        self.custom_terms.retain(|(es, _)| !es.eq_ignore_ascii_case(s));
        self.custom_terms.push((s.to_string(), t.to_string()));
        self.upsert_term(s, t);
        true
    }

    /// Observe live utterance (works bidirectionally for BOTH Vietnamese and English speech!)
    /// Discovers active academic discipline(s) and extracts specialized academic terminology automatically.
    pub fn observe_utterance(&mut self, text: &str) -> Vec<(String, String)> {
        self.utterances_seen += 1;
        let low = text.to_lowercase();
        let mut newly_learned: Vec<(String, String)> = Vec::new();

        for rule in DOMAIN_RULES {
            let mut hits = 0usize;
            for sig in rule.signals {
                if contains_whole(&low, sig) {
                    hits += 1;
                }
            }
            for &(vi_term, en_term) in rule.terms {
                let en_core = strip_parenthetical(en_term).to_lowercase();
                let matched_vi = contains_whole(&low, vi_term);
                let matched_en = en_core.len() >= 4 && contains_whole(&low, &en_core);
                if matched_vi || matched_en {
                    hits += 2; // Direct specialized academic term match weighs strongly!
                    if self.upsert_term(vi_term, en_term) {
                        newly_learned.push((vi_term.to_string(), en_term.to_string()));
                    }
                }
            }
            if hits > 0 {
                *self.domain_scores.entry(rule.id.to_string()).or_insert(0) += hits;
            }
        }

        if self.domain_override == "auto" {
            if let Some((best_id, &best_score)) = self
                .domain_scores
                .iter()
                .max_by_key(|(_, score)| *score)
            {
                if best_score >= 1 {
                    if let Some(rule) = DOMAIN_RULES.iter().find(|r| r.id == best_id) {
                        self.domain_id = rule.id.to_string();
                        // If a second discipline also has strong score (>= 40% of best), display multi-discipline!
                        let mut top_labels = vec![rule.label_vi];
                        if let Some((sec_id, &sec_score)) = self
                            .domain_scores
                            .iter()
                            .filter(|(k, _)| *k != best_id)
                            .max_by_key(|(_, s)| *s)
                        {
                            if sec_score >= 2 && sec_score * 5 >= best_score * 2 {
                                if let Some(sec_rule) = DOMAIN_RULES.iter().find(|r| r.id == sec_id) {
                                    top_labels.push(sec_rule.label_vi);
                                }
                            }
                        }
                        self.detected_domain = top_labels.join(" + ");
                    }
                }
            }
        }

        for (src, _) in &newly_learned {
            if !self.recent_keywords.iter().any(|k| k.eq_ignore_ascii_case(src)) {
                self.recent_keywords.push(src.clone());
                if self.recent_keywords.len() > 10 {
                    self.recent_keywords.remove(0);
                }
            }
        }
        if !self.recent_keywords.is_empty() {
            self.running_topic = format!(
                "{} — Thuật ngữ nổi bật: {}",
                self.detected_domain,
                self.recent_keywords.join(", ")
            );
        } else if self.domain_id != "general" {
            self.running_topic = self.detected_domain.clone();
        }

        newly_learned
    }

    pub fn upsert_term(&mut self, src: &str, tgt: &str) -> bool {
        let s = src.trim();
        let t = tgt.trim();
        if s.is_empty() || t.is_empty() {
            return false;
        }
        if self
            .auto_terms
            .iter()
            .any(|(es, _)| es.eq_ignore_ascii_case(s))
        {
            return false;
        }
        if self.auto_terms.len() >= 50 {
            self.auto_terms.remove(0);
        }
        self.auto_terms.push((s.to_string(), t.to_string()));
        true
    }

    pub fn domain_prompt_hint(&self, src_lang: &str, tgt_lang: &str) -> String {
        let mut hints: Vec<&str> = Vec::new();
        if let Some(rule) = DOMAIN_RULES.iter().find(|r| r.id == self.domain_id) {
            hints.push(rule.prompt_en);
        } else {
            hints.push("Formal academic & scientific conference interpretation across disciplines. Always use exact specialized academic terminology rather than casual or word-for-word literal translations.");
        }
        if src_lang == "eng_Latn" && tgt_lang == "vie_Latn" {
            hints.push("Translate into standard Vietnamese academic terminology (e.g., 'plastic deformation' = 'biến dạng dẻo', 'literature review' = 'tổng quan tài liệu', 'overfitting' = 'quá khớp').");
        } else if tgt_lang == "eng_Latn" {
            hints.push("Use rigorous international English academic register and standard discipline abbreviations where appropriate.");
        }
        hints.join(" ")
    }

    /// Build safe, targeted phrases for `Google Cloud STT` `speechContexts` phrase boosting.
    /// STRICT RULE: NEVER inject unrelated cross-domain words when `domain_id == "general"`
    /// (prevents ASR hallucinations like biology/architecture words on general podcasts!).
    /// Only boosts user-added `custom_terms` OR a confidently locked/detected domain (score >= 8).
    pub fn stt_boost_phrases(&self, src_lang: &str) -> Vec<String> {
        let mut phrases: Vec<String> = Vec::with_capacity(32);
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut push_unique = |s: &str| {
            let clean = s.trim();
            if clean.len() < 3 || clean.len() > 64 || phrases.len() >= 25 {
                return;
            }
            let key = clean.to_lowercase();
            if seen.insert(key) {
                phrases.push(clean.to_string());
            }
        };

        let want_vi = src_lang == "vie_Latn" || src_lang == "auto";
        let want_en = src_lang == "eng_Latn" || src_lang == "auto";

        // 1. User's explicit custom terms always get boosted
        for (s, t) in &self.custom_terms {
            if want_vi {
                push_unique(s);
            }
            if want_en {
                push_unique(t);
            }
            if !want_vi && !want_en {
                push_unique(s);
                push_unique(t);
            }
        }

        // 2. Active domain terms ONLY if user locked a domain OR high-confidence score >= 8
        let domain_score = self.domain_scores.get(&self.domain_id).copied().unwrap_or(0);
        let domain_confirmed = self.domain_override != "auto" || domain_score >= 8;
        if domain_confirmed {
            for (s, t) in self.auto_terms.iter().rev() {
                if want_vi {
                    push_unique(s);
                }
                if want_en {
                    push_unique(t);
                }
            }
            if let Some(rule) = DOMAIN_RULES.iter().find(|r| r.id == self.domain_id) {
                for &(vi, en) in rule.terms {
                    if want_vi {
                        push_unique(vi);
                    }
                    if want_en {
                        let main_en = en.split('(').next().unwrap_or(en).trim();
                        push_unique(main_en);
                    }
                }
            }
        }
        phrases
    }

    pub fn repair_asr_phonetic(&self, text: &str, recent_context: &[String]) -> (String, Vec<String>) {
        let mut cur = text.to_string();
        let combined_ctx = format!(
            "{} {} {}",
            text.to_lowercase(),
            recent_context.join(" ").to_lowercase(),
            self.running_topic.to_lowercase()
        );
        let mut fixes = Vec::new();

        for rule in PHONETIC_REPAIRS {
            if !contains_whole(&cur.to_lowercase(), rule.wrong) {
                continue;
            }
            let domain_active = rule.domains.iter().any(|&d| d == self.domain_id);
            let ctx_active = rule
                .context_triggers
                .iter()
                .any(|&trig| contains_whole(&combined_ctx, trig));
            if domain_active || ctx_active {
                let updated = replace_case_insensitive_whole(&cur, rule.wrong, rule.right);
                if updated != cur {
                    cur = updated;
                    fixes.push(format!("{} → {}", rule.wrong, rule.right));
                }
            }
        }
        (cur, fixes)
    }

    /// Match specialized academic terms inside the current utterance for BOTH VI->EN, EN->VI,
    /// and multilingual (VI->KO/JA/ZH) targets — preferring longest specific phrases first!
    pub fn match_academic_terms(
        &self,
        text: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> (Vec<(String, String)>, Vec<String>) {
        let low = text.to_lowercase();
        let mut candidates: Vec<(String, String)> = Vec::new();

        // 1. User's live custom terms take highest priority
        for (s, t) in &self.custom_terms {
            if contains_whole(&low, &s.to_lowercase()) {
                candidates.push((s.clone(), t.clone()));
            } else if src_lang == "eng_Latn" && contains_whole(&low, &t.to_lowercase()) {
                candidates.push((t.clone(), s.clone()));
            }
        }

        // 2. Specialized academic lexicon across all 7 disciplines (longest phrases first to avoid partial overlap)
        let mut all_pairs: Vec<(&str, &str)> = Vec::new();
        for rule in DOMAIN_RULES {
            for &(vi, en) in rule.terms {
                all_pairs.push((vi, en));
            }
        }
        // Sort longest source phrase first
        if src_lang == "eng_Latn" {
            all_pairs.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
        } else {
            all_pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        }

        let mut covered_sources: Vec<String> = Vec::new();
        for (vi_term, en_term) in all_pairs {
            if src_lang == "eng_Latn" && tgt_lang == "vie_Latn" {
                let en_core = strip_parenthetical(en_term);
                let en_low = en_core.to_lowercase();
                if en_low.len() >= 3
                    && contains_whole(&low, &en_low)
                    && !covered_sources.iter().any(|c| c.contains(&en_low))
                {
                    covered_sources.push(en_low);
                    candidates.push((en_core, vi_term.to_string()));
                }
            } else if src_lang == "vie_Latn" && tgt_lang == "eng_Latn" {
                if contains_whole(&low, vi_term)
                    && !covered_sources.iter().any(|c| c.contains(vi_term))
                {
                    covered_sources.push(vi_term.to_string());
                    candidates.push((vi_term.to_string(), en_term.to_string()));
                }
            } else if src_lang == "vie_Latn" {
                // For KO/JA/ZH/FR/DE targets: provide the international English concept anchor
                // only for acronyms / exact proper terms to guide Hy-MT2 without forcing English prose
                if contains_whole(&low, vi_term)
                    && !covered_sources.iter().any(|c| c.contains(vi_term))
                    && (en_term.contains('(') || en_term.chars().all(|c| c.is_uppercase() || !c.is_alphabetic()))
                {
                    covered_sources.push(vi_term.to_string());
                    candidates.push((vi_term.to_string(), en_term.to_string()));
                }
            }
        }

        // Deduplicate & cap at 10 highest-precision terms per sentence
        let mut dedup: Vec<(String, String)> = Vec::new();
        for (s, t) in candidates {
            if !dedup.iter().any(|(es, _)| es.eq_ignore_ascii_case(&s)) {
                dedup.push((s, t));
            }
            if dedup.len() >= 10 {
                break;
            }
        }
        let labels: Vec<String> = dedup
            .iter()
            .map(|(s, t)| format!("{s} → {t}"))
            .collect();
        (dedup, labels)
    }
}

fn strip_parenthetical(s: &str) -> String {
    if let Some(idx) = s.find('(') {
        s[..idx].trim().to_string()
    } else {
        s.trim().to_string()
    }
}

fn contains_whole(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(rel) = haystack_lower[start..].find(needle_lower) {
        let abs = start + rel;
        let end = abs + needle_lower.len();
        let before_ok = haystack_lower[..abs]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        let after_ok = haystack_lower[end..]
            .chars()
            .next()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = end;
        if start >= haystack_lower.len() {
            break;
        }
    }
    false
}

fn extract_numbers(s: &str) -> HashSet<String> {
    let mut nums = HashSet::new();
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() || ((ch == '.' || ch == ',') && !cur.is_empty()) {
            cur.push(ch);
        } else if !cur.is_empty() {
            let trimmed = cur.trim_end_matches(['.', ',']).replace(',', ".");
            if trimmed.chars().any(|c| c.is_ascii_digit()) {
                nums.insert(trimmed);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let trimmed = cur.trim_end_matches(['.', ',']).replace(',', ".");
        if trimmed.chars().any(|c| c.is_ascii_digit()) {
            nums.insert(trimmed);
        }
    }
    nums
}

pub fn text_similarity(a: &str, b: &str) -> f64 {
    let tok = |s: &str| -> HashSet<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_string())
            .collect()
    };
    let sa = tok(a);
    let sb = tok(b);
    if sa.is_empty() && sb.is_empty() {
        return 1.0;
    }
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let inter = sa.intersection(&sb).count();
    (2.0 * inter as f64) / ((sa.len() + sb.len()) as f64)
}

/// Detect obvious foreign script leakage in Pass-1 (e.g., Google Translate leaking Russian "консоль" into Vietnamese).
fn has_foreign_script_leak(text: &str, tgt_lang: &str) -> bool {
    let is_latin_target = matches!(
        tgt_lang,
        "vie_Latn" | "eng_Latn" | "fra_Latn" | "deu_Latn" | "spa_Latn" | "ind_Latn" | "zsm_Latn"
    );
    if !is_latin_target {
        return false;
    }
    text.chars().any(|c| {
        ('\u{0400}'..='\u{04FF}').contains(&c) // Cyrillic
            || ('\u{4E00}'..='\u{9FFF}').contains(&c) // CJK
            || ('\u{3040}'..='\u{30FF}').contains(&c) // Japanese Kana
            || ('\u{AC00}'..='\u{D7AF}').contains(&c) // Korean Hangul
    })
}

pub fn passes_scientific_guard(
    source_text: &str,
    draft_translation: &str,
    refined_translation: &str,
    has_high_value_upgrade: bool,
) -> (bool, String) {
    let r = refined_translation.trim();
    if r.is_empty() {
        return (false, "Pass 2 trống — giữ bản tạm".to_string());
    }
    let src_nums = extract_numbers(source_text);
    if !src_nums.is_empty() {
        let out_nums = extract_numbers(r);
        let missing: Vec<&String> = src_nums.difference(&out_nums).collect();
        if !missing.is_empty() {
            return (
                false,
                format!("Chặn Pass 2 vì thiếu số liệu {:?} — giữ bản tạm an toàn", missing),
            );
        }
    }
    let d_len = draft_translation.trim().chars().count().max(12);
    let r_len = r.chars().count();
    if r_len as f64 > (d_len as f64) * 2.25 && r_len > 160 {
        return (
            false,
            "Chặn Pass 2 vì diễn giải quá dài (>2.25× bản tạm)".to_string(),
        );
    }
    let sim = text_similarity(draft_translation, r);
    // If draft and refined are literally identical (case-insensitive), never flicker
    if draft_translation.trim().eq_ignore_ascii_case(r) {
        return (false, "Bản tạm đã khớp chính xác thuật ngữ học thuật".to_string());
    }
    if !has_high_value_upgrade && sim >= 0.94 {
        return (
            false,
            format!("Bản tạm đã chuẩn ({:.0}% tương đồng) — giữ nguyên không nhấp nháy", sim * 100.0),
        );
    }
    (true, format!("Đã chuẩn hóa thuật ngữ chuyên ngành (độ đổi mới {:.0}%)", (1.0 - sim) * 100.0))
}

#[derive(Deserialize)]
struct GeminiRefineJson {
    #[serde(default)]
    changed: bool,
    #[serde(default)]
    detected_domain: String,
    #[serde(default)]
    running_topic: String,
    #[serde(default)]
    refined_source: String,
    #[serde(default)]
    refined_translation: String,
    #[serde(default)]
    phonetic_fixes: Vec<String>,
    #[serde(default)]
    applied_terms: Vec<String>,
    #[serde(default)]
    new_terms: Vec<GeminiTermPair>,
}

#[derive(Deserialize)]
struct GeminiTermPair {
    source: String,
    target: String,
}

#[derive(Clone)]
pub struct ScientificRefiner {
    http: reqwest::Client,
}

impl ScientificRefiner {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    pub async fn refine(
        &self,
        raw_source: &str,
        draft_translation: &str,
        src_lang: &str,
        tgt_lang: &str,
        recent_context: &[String],
        brain: &mut SessionBrain,
        backend_mode: &str,
        gemini_key: &str,
        metal_mt: Option<&MetalMtEngine>,
    ) -> Result<RefineOutcome> {
        let t0 = Instant::now();
        let normalized_src = normalize_vi_caps(raw_source);
        let mut newly_learned = brain.observe_utterance(&normalized_src);

        let use_gemini = (backend_mode == "auto" || backend_mode == "gemini")
            && !gemini_key.trim().is_empty();

        if use_gemini {
            if let Ok((g, gem_in, gem_out)) = self
                .call_gemini_refine(
                    &normalized_src,
                    draft_translation,
                    src_lang,
                    tgt_lang,
                    recent_context,
                    brain,
                    gemini_key,
                )
                .await
            {
                let refined_src = if g.refined_source.trim().is_empty() {
                    normalized_src.clone()
                } else {
                    g.refined_source.trim().to_string()
                };
                let refined_tr = if g.refined_translation.trim().is_empty() {
                    draft_translation.to_string()
                } else {
                    g.refined_translation.trim().to_string()
                };

                if !g.detected_domain.trim().is_empty() && brain.domain_override == "auto" {
                    brain.detected_domain = g.detected_domain.trim().to_string();
                }
                if !g.running_topic.trim().is_empty() {
                    brain.running_topic = g.running_topic.trim().to_string();
                }
                for tp in g.new_terms {
                    if brain.upsert_term(&tp.source, &tp.target) {
                        newly_learned.push((tp.source, tp.target));
                    }
                }
                let has_upgrade = !g.phonetic_fixes.is_empty()
                    || !g.applied_terms.is_empty()
                    || refined_src != normalized_src;
                let (ok, note) = passes_scientific_guard(&refined_src, draft_translation, &refined_tr, has_upgrade);
                let final_changed = g.changed && ok;
                if final_changed {
                    brain.total_refined += 1;
                    brain.total_phonetic_fixes += g.phonetic_fixes.len();
                    brain.total_terms_applied += g.applied_terms.len();
                }
                return Ok(RefineOutcome {
                    changed: final_changed,
                    refined_source: if final_changed { refined_src } else { normalized_src },
                    refined_translation: if final_changed { refined_tr } else { draft_translation.to_string() },
                    phonetic_fixes: if final_changed { g.phonetic_fixes } else { vec![] },
                    applied_terms: if final_changed { g.applied_terms } else { vec![] },
                    new_terms: newly_learned,
                    detected_domain: brain.detected_domain.clone(),
                    running_topic: brain.running_topic.clone(),
                    refine_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                    backend: "Gemini 2.5 Flash (Thuật ngữ Học thuật Mở)".to_string(),
                    guard_note: note,
                    gemini_in_tokens: gem_in,
                    gemini_out_tokens: gem_out,
                    local_tokens: 0,
                });
            }
        }

        // 100% Offline Academic Terminology Pass-2 (7-Discipline Lexicon + Apple M2 Metal GPU Hy-MT2-1.8B!)
        let (repaired_src, phonetic_fixes) = brain.repair_asr_phonetic(&normalized_src, recent_context);
        if repaired_src != normalized_src {
            let extra_terms = brain.observe_utterance(&repaired_src);
            brain.utterances_seen = brain.utterances_seen.saturating_sub(1);
            newly_learned.extend(extra_terms);
        }

        let (matched_pairs, applied_term_labels) =
            brain.match_academic_terms(&repaired_src, src_lang, tgt_lang);
        let domain_hint = brain.domain_prompt_hint(src_lang, tgt_lang);
        let script_leak = has_foreign_script_leak(draft_translation, tgt_lang);
        let has_upgrade = !phonetic_fixes.is_empty()
            || !applied_term_labels.is_empty()
            || script_leak;

        // ZERO-DEGRADATION SMART GATE:
        // Never overwrite a clean everyday Google Cloud Translate sentence with a smaller 1.8B local model
        // unless at least 1 academic term, 1 ASR phonetic fix, or a foreign-script leak (e.g. Cyrillic) was found!
        if !has_upgrade {
            return Ok(RefineOutcome {
                changed: false,
                refined_source: normalized_src,
                refined_translation: draft_translation.to_string(),
                phonetic_fixes: vec![],
                applied_terms: vec![],
                new_terms: newly_learned,
                detected_domain: brain.detected_domain.clone(),
                running_topic: brain.running_topic.clone(),
                refine_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                backend: "Tầng 1 Giữ nguyên (Không có thuật ngữ cần sửa)".to_string(),
                guard_note: "Câu phổ thông đã chuẩn ở Tầng 1 — giữ nguyên 0% nhấp nháy & 0ms trễ GPU".to_string(),
                gemini_in_tokens: 0,
                gemini_out_tokens: 0,
                local_tokens: 0,
            });
        }

        let metal_ok = metal_mt
            .map(|m| m.supports_pair(src_lang, tgt_lang))
            .unwrap_or(false);
        if !metal_ok {
            return Ok(RefineOutcome {
                changed: false,
                refined_source: normalized_src,
                refined_translation: draft_translation.to_string(),
                phonetic_fixes: vec![],
                applied_terms: vec![],
                new_terms: newly_learned,
                detected_domain: brain.detected_domain.clone(),
                running_topic: brain.running_topic.clone(),
                refine_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                backend: "Tầng 1 Giữ nguyên (Ngôn ngữ dùng Cloud)".to_string(),
                guard_note: "Giữ bản dịch Google Cloud chuẩn chữ Lào/Khmer".to_string(),
                gemini_in_tokens: 0,
                gemini_out_tokens: 0,
                local_tokens: 0,
            });
        }

        let metal = metal_mt.ok_or_else(|| anyhow!("Không có model Apple Metal GPU cho Pass 2 Offline"))?;
        // Skip redundant re-translation on GemmaX2 when neither phonetic ASR repair nor domain script leak occurred
        if matches!(metal.flavor(), crate::mt_local::MetalMtFlavor::GemmaX2)
            && phonetic_fixes.is_empty()
            && !script_leak
        {
            return Ok(RefineOutcome {
                changed: false,
                refined_source: normalized_src,
                refined_translation: draft_translation.to_string(),
                phonetic_fixes: vec![],
                applied_terms: applied_term_labels,
                new_terms: newly_learned,
                detected_domain: brain.detected_domain.clone(),
                running_topic: brain.running_topic.clone(),
                refine_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                backend: "GemmaX2-2B Tầng 1 Giữ nguyên (Không cần dịch lại)".to_string(),
                guard_note: "Nguyên văn không có lỗi phiên âm — giữ nguyên bản dịch GemmaX2 để giảm trễ GPU".to_string(),
                gemini_in_tokens: 0,
                gemini_out_tokens: 0,
                local_tokens: 0,
            });
        }

        let res = metal
            .translate_full(
                repaired_src.clone(),
                src_lang.to_string(),
                tgt_lang.to_string(),
                matched_pairs,
                recent_context.to_vec(),
                domain_hint,
                None,
            )
            .await?;

        let (ok, note) = passes_scientific_guard(
            &repaired_src,
            draft_translation,
            &res.translation,
            has_upgrade,
        );
        if ok {
            brain.total_refined += 1;
            brain.total_phonetic_fixes += phonetic_fixes.len();
            brain.total_terms_applied += applied_term_labels.len();
        }

        Ok(RefineOutcome {
            changed: ok,
            refined_source: if ok { repaired_src } else { normalized_src },
            refined_translation: if ok {
                res.translation
            } else {
                draft_translation.to_string()
            },
            phonetic_fixes: if ok { phonetic_fixes } else { vec![] },
            applied_terms: if ok { applied_term_labels } else { vec![] },
            new_terms: newly_learned,
            detected_domain: brain.detected_domain.clone(),
            running_topic: brain.running_topic.clone(),
            refine_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
            backend: format!("Apple Metal GPU Học thuật ({:.1} tok/s • 100% Offline)", res.tok_per_sec),
            guard_note: note,
            gemini_in_tokens: 0,
            gemini_out_tokens: 0,
            local_tokens: res.tokens as u64,
        })
    }

    async fn call_gemini_refine(
        &self,
        source: &str,
        draft: &str,
        src_lang: &str,
        tgt_lang: &str,
        recent_context: &[String],
        brain: &SessionBrain,
        api_key: &str,
    ) -> Result<(GeminiRefineJson, u64, u64)> {
        let src_name = find_lang(src_lang).english;
        let tgt_name = find_lang(tgt_lang).english;
        let ctx_block = if recent_context.is_empty() {
            "(Start of talk — infer the exact academic field from this sentence)".to_string()
        } else {
            recent_context
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{}. {}", i + 1, s))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let terms_block = if brain.auto_terms.is_empty() {
            "(None yet)".to_string()
        } else {
            brain
                .auto_terms
                .iter()
                .take(24)
                .map(|(s, t)| format!("{s} = {t}"))
                .collect::<Vec<_>>()
                .join("; ")
        };

        let prompt = format!(
            "You are a Domain-Specialized Academic & Scientific Conference Interpreter (Zero-Slide).\n\
             Your TOP PRIORITY is replacing casual / literal word-by-word translations in the Pass-1 draft with EXACT authoritative specialized terminology for the speaker's discipline (e.g., 'plastic deformation' -> 'biến dạng dẻo' NOT 'biến dạng nhựa'; 'literature review' -> 'tổng quan tài liệu' NOT 'đánh giá văn học'; 'hệ số sử dụng đất' -> 'Floor Area Ratio (FAR)'; 'quá khớp' -> 'overfitting'; 'điều khoản bất khả kháng' -> 'force majeure clause').\n\
             Return JSON:\n\
             - `changed`: boolean\n\
             - `detected_domain`: concise Vietnamese academic discipline name\n\
             - `running_topic`: 1-sentence summary of the talk\n\
             - `refined_source`: source text (only repair obvious phonetic ASR errors; NEVER alter numbers or invent meaning)\n\
             - `refined_translation`: authoritative academic translation into {tgt_name}\n\
             - `applied_terms`: array of strings `'source_term → academic_target_term'` showing specialized terms enforced\n\
             - `phonetic_fixes`: array of strings `'wrong → right'` if any ASR homophone was repaired\n\
             - `new_terms`: array of `{{source, target}}` specialized terms to lock for the rest of the session\n\n\
             Direction: {src_name} -> {tgt_name}\n\
             Recent discourse:\n{ctx_block}\n\n\
             Locked session terms: {terms_block}\n\
             Current utterance: {source}\n\
             Pass-1 draft: {draft}"
        );

        let url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent";
        let body = serde_json::json!({
            "contents": [{"role": "user", "parts": [{"text": prompt}]}],
            "generationConfig": {
                "temperature": 0.1,
                "maxOutputTokens": 750,
                "responseMimeType": "application/json",
                "thinkingConfig": { "thinkingBudget": 0 }
            }
        });
        let resp = self
            .http
            .post(url)
            .header("x-goog-api-key", api_key.trim())
            .json(&body)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Gemini refine HTTP {}", resp.status()));
        }
        let v: serde_json::Value = resp.json().await?;
        let in_tok = v["usageMetadata"]["promptTokenCount"].as_u64().unwrap_or(0);
        let out_tok = v["usageMetadata"]["candidatesTokenCount"].as_u64().unwrap_or(0);
        let raw = v["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .ok_or_else(|| anyhow!("Empty Gemini JSON"))?;
        let parsed: GeminiRefineJson = serde_json::from_str(raw)?;
        Ok((parsed, in_tok, out_tok))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_vi_caps() {
        let raw = "XIN CHÀO QUÝ VỊ ĐẠI BIỂU ĐẾN VỚI HỘI NGHỊ AI VÀ GPU TẠI ĐẠI HỌC KIẾN TRÚC ĐÀ NẴNG";
        let norm = normalize_vi_caps(raw);
        assert!(norm.starts_with("Xin chào quý vị đại biểu"));
        assert!(norm.contains("AI"));
        assert!(norm.contains("GPU"));
        assert!(norm.contains("Đại học Kiến trúc Đà Nẵng"));
    }

    #[test]
    fn test_bidirectional_academic_terminology_across_fields() {
        let mut brain = SessionBrain::default();

        // 1. Architecture & Urban Planning (VI -> EN)
        let arch = "Đồ án điều chỉnh mật độ xây dựng, hệ số sử dụng đất và bố trí mặt bằng công năng tối ưu thông gió đối lưu chéo.";
        brain.observe_utterance(arch);
        assert_eq!(brain.domain_id, "architecture_urban");
        let (pairs, labels) = brain.match_academic_terms(arch, "vie_Latn", "eng_Latn");
        assert!(pairs.iter().any(|(_, t)| t.contains("Floor Area Ratio (FAR)")));
        assert!(pairs.iter().any(|(_, t)| t.contains("building coverage ratio (BCR)")));
        assert!(pairs.iter().any(|(_, t)| t == "functional floor plan"));
        assert!(pairs.iter().any(|(_, t)| t == "cross-ventilation"));
        assert_eq!(labels.len(), 4);

        // 2. Structural & Research (EN -> VI) — classic false-friend trap ("plastic deformation", "literature review")!
        let mut en_brain = SessionBrain::default();
        let en_txt = "The cantilever beam showed plastic deformation when the bending moment exceeded the limit reported in our literature review.";
        en_brain.observe_utterance(en_txt);
        let (en_pairs, _) = en_brain.match_academic_terms(en_txt, "eng_Latn", "vie_Latn");
        assert!(en_pairs.iter().any(|(s, t)| s.eq_ignore_ascii_case("plastic deformation") && t == "biến dạng dẻo"));
        assert!(en_pairs.iter().any(|(s, t)| s.eq_ignore_ascii_case("literature review") && t == "tổng quan tài liệu"));
        assert!(en_pairs.iter().any(|(s, t)| s.eq_ignore_ascii_case("cantilever beam") && t.contains("dầm công")));
        assert!(en_pairs.iter().any(|(s, t)| s.eq_ignore_ascii_case("bending moment") && t.contains("mô-men uốn")));

        // 3. Medical & Economics/Law (VI -> EN)
        let med = "Nghiên cứu đối chứng ngẫu nhiên mù đôi đánh giá tỷ lệ mắc mới, tiên lượng và phản ứng có hại của thuốc.";
        let (med_pairs, _) = en_brain.match_academic_terms(med, "vie_Latn", "eng_Latn");
        assert!(med_pairs.iter().any(|(_, t)| t.contains("double-blind randomized controlled trial")));
        assert!(med_pairs.iter().any(|(_, t)| t == "incidence rate"));
        assert!(med_pairs.iter().any(|(_, t)| t == "adverse drug reaction (ADR)"));

        let law = "Hợp đồng quy định rõ điều khoản bất khả kháng, quyền sở hữu trí tuệ, giá trị hiện tại ròng và tỷ suất sinh lời nội bộ.";
        let (law_pairs, _) = en_brain.match_academic_terms(law, "vie_Latn", "eng_Latn");
        assert!(law_pairs.iter().any(|(_, t)| t == "force majeure clause"));
        assert!(law_pairs.iter().any(|(_, t)| t == "Net Present Value (NPV)"));
        assert!(law_pairs.iter().any(|(_, t)| t == "Internal Rate of Return (IRR)"));
    }

    #[test]
    fn test_scientific_guard_preserves_numbers_and_prevents_flicker() {
        let (ok, _) = passes_scientific_guard(
            "Nhiệt độ giảm 15.4% vào năm 2030.",
            "Temperature drops 15.4% by 2030.",
            "Temperature drops significantly in the future.",
            false,
        );
        assert!(!ok);

        let (ok2, _) = passes_scientific_guard(
            "Xin chào mọi người.",
            "Hello everyone at the conference.",
            "Hello everyone at the conference.",
            true,
        );
        assert!(!ok2);

        let (ok3, _) = passes_scientific_guard(
            "Mô hình phần tử hữu hạn giảm 15.4% ứng suất cắt vào năm 2030.",
            "The infinite element model cuts 15.4% manner stress in 2030.",
            "The finite element model reduces shear stress by 15.4% by 2030.",
            true,
        );
        assert!(ok3);
    }
}
