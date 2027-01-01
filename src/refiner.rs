use crate::config::find_lang;
use crate::mt_local::{MetalMtEngine, MtPriority};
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
            ("Đại học Kiến trúc Đà Nẵng", "Da Nang University of Architecture"),
            ("BIM", "BIM"),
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
            ("ESG", "ESG"),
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
            ("Net Zero", "Net Zero"),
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

/// Curated 6-language bidirectional university & conference terminology table
/// for Da Nang University of Architecture (VI, EN, ZH, FR, JA, KO).
struct MultiLangTerm {
    vi: &'static str,
    en: &'static str,
    zh: &'static str,
    fr: &'static str,
    ja: &'static str,
    ko: &'static str,
}

impl MultiLangTerm {
    fn for_lang(&self, code: &str) -> Option<&'static str> {
        match code {
            "vie_Latn" => Some(self.vi),
            "eng_Latn" => Some(self.en),
            "zho_Hans" | "zho_Hant" => Some(self.zh),
            "fra_Latn" => Some(self.fr),
            "jpn_Jpan" => Some(self.ja),
            "kor_Hang" => Some(self.ko),
            _ => None,
        }
    }
}

const MULTILINGUAL_CONFERENCE_TERMS: &[MultiLangTerm] = &[
    MultiLangTerm {
        vi: "Đại học Kiến trúc Đà Nẵng",
        en: "Da Nang University of Architecture",
        zh: "岘港建筑大学",
        fr: "Université d'Architecture de Da Nang",
        ja: "ダナン建築大学",
        ko: "다낭건축대학교",
    },
    MultiLangTerm {
        vi: "hội nghị khoa học quốc tế",
        en: "International Scientific Conference",
        zh: "国际科学会议",
        fr: "Conférence scientifique internationale",
        ja: "国際学術会議",
        ko: "국제학술회의",
    },
    MultiLangTerm {
        vi: "hội thảo khoa học quốc tế",
        en: "International Scientific Symposium",
        zh: "国际学术研讨会",
        fr: "Colloque scientifique international",
        ja: "国際学術シンポジウム",
        ko: "국제학술심포지엄",
    },
    MultiLangTerm {
        vi: "hội nghị quốc tế",
        en: "international conference",
        zh: "国际会议",
        fr: "conférence internationale",
        ja: "国際会議",
        ko: "국제회의",
    },
    MultiLangTerm {
        vi: "kính thưa quý vị đại biểu",
        en: "distinguished delegates",
        zh: "各位尊敬的代表",
        fr: "Mesdames et Messieurs les délégués",
        ja: "ご出席の皆様",
        ko: "존경하는 내빈 여러분",
    },
    MultiLangTerm {
        vi: "ban tổ chức",
        en: "Organizing Committee",
        zh: "组委会",
        fr: "Comité d'organisation",
        ja: "実行委員会",
        ko: "조직위원회",
    },
    MultiLangTerm {
        vi: "hợp tác quốc tế",
        en: "international cooperation",
        zh: "国际合作",
        fr: "coopération internationale",
        ja: "国際協力",
        ko: "국제 협력",
    },
    MultiLangTerm {
        vi: "biên bản ghi nhớ",
        en: "Memorandum of Understanding (MOU)",
        zh: "谅解备忘录",
        fr: "protocole d'accord",
        ja: "覚書 (MOU)",
        ko: "양해각서 (MOU)",
    },
    MultiLangTerm {
        vi: "trao đổi sinh viên",
        en: "student exchange",
        zh: "学生交流",
        fr: "échange universitaire",
        ja: "学生交換",
        ko: "교환학생",
    },
    MultiLangTerm {
        vi: "đồ án tốt nghiệp",
        en: "graduation capstone project",
        zh: "毕业设计",
        fr: "projet de fin d'études",
        ja: "卒業設計",
        ko: "졸업설계",
    },
    MultiLangTerm {
        vi: "quy hoạch đô thị",
        en: "urban planning",
        zh: "城市规划",
        fr: "urbanisme",
        ja: "都市計画",
        ko: "도시계획",
    },
    MultiLangTerm {
        vi: "kiến trúc bền vững",
        en: "sustainable architecture",
        zh: "可持续建筑",
        fr: "architecture durable",
        ja: "持続可能な建築",
        ko: "지속가능한 건축",
    },
    MultiLangTerm {
        vi: "di sản kiến trúc",
        en: "architectural heritage",
        zh: "建筑遗产",
        fr: "patrimoine architectural",
        ja: "建築遺産",
        ko: "건축유산",
    },
    MultiLangTerm {
        vi: "sở hữu trí tuệ",
        en: "intellectual property (IP)",
        zh: "知识产权",
        fr: "propriété intellectuelle",
        ja: "知的財産",
        ko: "지식재산권",
    },
    MultiLangTerm {
        vi: "giá trị hiện tại ròng",
        en: "Net Present Value (NPV)",
        zh: "净现值",
        fr: "valeur actuelle nette",
        ja: "正味現在価値",
        ko: "순현재가치",
    },
    MultiLangTerm {
        vi: "điều khoản bất khả kháng",
        en: "force majeure clause",
        zh: "不可抗力条款",
        fr: "clause de force majeure",
        ja: "不可抗力条項",
        ko: "불가항력 조항",
    },
    MultiLangTerm {
        vi: "quá khớp",
        en: "overfitting",
        zh: "过拟合",
        fr: "surapprentissage",
        ja: "過学習",
        ko: "과적합",
    },
    MultiLangTerm {
        vi: "lượng tử hóa mô hình",
        en: "model quantization",
        zh: "模型量化",
        fr: "quantification de modèle",
        ja: "モデル量子化",
        ko: "모델 양자화",
    },
    MultiLangTerm {
        vi: "học tăng cường",
        en: "reinforcement learning",
        zh: "强化学习",
        fr: "apprentissage par renforcement",
        ja: "強化学習",
        ko: "강화 학습",
    },
    MultiLangTerm {
        vi: "lan truyền ngược",
        en: "backpropagation",
        zh: "反向传播",
        fr: "rétropropagation",
        ja: "誤差逆伝播",
        ko: "역전파",
    },
    MultiLangTerm {
        vi: "mật độ xây dựng",
        en: "building coverage ratio (BCR)",
        zh: "建筑密度",
        fr: "coefficient d'emprise au sol",
        ja: "建ぺい率",
        ko: "건폐율",
    },
    MultiLangTerm {
        vi: "hệ số sử dụng đất",
        en: "Floor Area Ratio (FAR)",
        zh: "容积率",
        fr: "coefficient d'occupation des sols (COS)",
        ja: "容積率",
        ko: "용적률",
    },
    MultiLangTerm {
        vi: "thông gió đối lưu chéo",
        en: "cross-ventilation",
        zh: "穿堂风自然通风",
        fr: "ventilation transversale",
        ja: "通風換気",
        ko: "교차 환기",
    },
    MultiLangTerm {
        vi: "mặt bằng công năng",
        en: "functional floor plan",
        zh: "功能平面图",
        fr: "plan fonctionnel",
        ja: "機能平面図",
        ko: "기능 평면도",
    },
    MultiLangTerm {
        vi: "vi khí hậu đô thị",
        en: "urban microclimate",
        zh: "城市微气候",
        fr: "microclimat urbain",
        ja: "都市微気候",
        ko: "도시 미기후",
    },
    MultiLangTerm {
        vi: "đô thị thông minh",
        en: "smart city",
        zh: "智慧城市",
        fr: "ville intelligente",
        ja: "スマートシティ",
        ko: "스마트 시티",
    },
    MultiLangTerm {
        vi: "bê tông cốt thép",
        en: "reinforced concrete",
        zh: "钢筋混凝土",
        fr: "béton armé",
        ja: "鉄筋コンクリート",
        ko: "철근콘크리트",
    },
    MultiLangTerm {
        vi: "phân tích phần tử hữu hạn",
        en: "finite element analysis (FEA)",
        zh: "有限元分析",
        fr: "analyse par éléments finis",
        ja: "有限要素解析",
        ko: "유한요소해석",
    },
    MultiLangTerm {
        vi: "trí tuệ nhân tạo",
        en: "artificial intelligence (AI)",
        zh: "人工智能",
        fr: "intelligence artificielle (IA)",
        ja: "人工知能",
        ko: "인공지능",
    },
    MultiLangTerm {
        vi: "chuyển đổi số",
        en: "digital transformation",
        zh: "数字化转型",
        fr: "transformation numérique",
        ja: "デジタルトランスフォーメーション",
        ko: "디지털 전환",
    },
    MultiLangTerm {
        vi: "mô hình ngôn ngữ lớn",
        en: "large language model (LLM)",
        zh: "大语言模型",
        fr: "grand modèle de langage",
        ja: "大規模言語モデル",
        ko: "대규모 언어 모델",
    },
    MultiLangTerm {
        vi: "tổng quan tài liệu",
        en: "literature review",
        zh: "文献综述",
        fr: "revue de littérature",
        ja: "文献レビュー",
        ko: "문헌 고찰",
    },
    MultiLangTerm {
        vi: "phương pháp nghiên cứu",
        en: "research methodology",
        zh: "研究方法",
        fr: "méthodologie de recherche",
        ja: "研究手法",
        ko: "연구 방법론",
    },
    MultiLangTerm {
        vi: "biến đổi khí hậu",
        en: "climate change",
        zh: "气候变化",
        fr: "changement climatique",
        ja: "気候変動",
        ko: "기후변화",
    },
    MultiLangTerm {
        vi: "phát triển bền vững",
        en: "sustainable development",
        zh: "可持续发展",
        fr: "développement durable",
        ja: "持続可能な開発",
        ko: "지속가능한 발전",
    },
    MultiLangTerm {
        vi: "thiết kế kháng chấn",
        en: "seismic design",
        zh: "抗震设计",
        fr: "conception parasismique",
        ja: "耐震設計",
        ko: "내진 설계",
    },
    MultiLangTerm {
        vi: "quy hoạch đô thị thích ứng",
        en: "resilient urban planning",
        zh: "韧性城市规划",
        fr: "urbanisme résilient",
        ja: "レジリエントな都市計画",
        ko: "회복탄력적 도시계획",
    },
    MultiLangTerm {
        vi: "dầm bê tông cốt thép",
        en: "reinforced concrete beam",
        zh: "钢筋混凝土梁",
        fr: "poutre en béton armé",
        ja: "鉄筋コンクリート梁",
        ko: "철근콘크리트 보",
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
        wrong: "thiết kế kháng cho",
        right: "thiết kế kháng chấn cho",
        domains: &["structural_civil", "architecture_urban"],
        context_triggers: &["công trình", "cao tầng", "động đất", "kết cấu", "kiến trúc"],
    },
    PhoneticRepairRule {
        wrong: "kính hội thảo",
        right: "kính chúc hội thảo",
        domains: &["academic_research", "architecture_urban"],
        context_triggers: &["cảm ơn", "ban tổ chức", "thành công", "quốc tế", "tốt đẹp"],
    },
    PhoneticRepairRule {
        wrong: "dongong",
        right: "Da Nang",
        domains: &["architecture_urban", "structural_civil", "ai_computing", "academic_research"],
        context_triggers: &["conference", "architecture", "university", "vietnam", "artificial intelligence", "hội nghị", "kiến trúc"],
    },
    PhoneticRepairRule {
        wrong: "cắt cớ",
        right: "cắc cớ",
        domains: &["general", "academic_research", "economics_law", "ai_computing", "architecture_urban"],
        context_triggers: &["câu hỏi", "hỏi", "những câu", "trình bày", "thuyết trình", "khán giả", "báo cáo"],
    },
    PhoneticRepairRule {
        wrong: "lỗ hỏng",
        right: "lỗ hổng",
        domains: &["general", "ai_computing", "economics_law", "structural_civil", "architecture_urban"],
        context_triggers: &["quản lý", "sản phẩm", "hệ thống", "bảo mật", "góp ý", "vấn đề"],
    },
    PhoneticRepairRule {
        wrong: "vinhom",
        right: "Vinhomes",
        domains: &["general", "architecture_urban", "economics_law"],
        context_triggers: &["khách hàng", "vingroup", "bất động sản", "dự án", "đô thị", "sản phẩm"],
    },
];

// Note: "AI" is handled contextually in `normalize_vi_caps` so Vietnamese pronoun "ai" ("who":
// "yêu ai", "không ai", "hỏi ai") is NEVER mis-capitalized into "AI" (Artificial Intelligence)!
const PRESERVE_ACRONYMS: &[&str] = &[
    "ADR", "AMR", "ANOVA", "API", "ASR", "BCR", "BIM", "CFD", "CNN", "CPU",
    "DAU", "DNA", "ESG", "FAR", "FEA", "FEM", "GDP", "GHG", "GPU", "GPT", "HVAC",
    "HTTP", "HTTPS", "IP", "IRR", "IT", "LCA", "LED", "LLM", "MT", "NLP", "NPV",
    "OBS", "ONNX", "PDF", "PV", "QR", "RAG", "RAM", "RCT", "RNA", "RTF", "SI",
    "SQL", "STT", "TOD", "TTS", "UHI", "URL", "VAD", "VTV", "WS",
];

const VI_AI_PRONOUN_PREV: &[&str] = &[
    "yêu", "hỏi", "gặp", "nhờ", "của", "cho", "với", "về", "không", "chẳng", "chả",
    "mọi", "bất", "có", "một", "biết", "nghe", "tin", "xem", "gọi", "nhớ", "ghét",
    "sợ", "bảo", "khuyên", "thấy", "tìm", "cần", "chọn", "lấy", "cưới", "đợi", "chờ",
    "làm", "nói", "đến", "từ", "vì", "bởi", "như", "là", "nếu", "khi",
];

const VI_AI_PRONOUN_NEXT: &[&str] = &[
    "cũng", "đó", "đấy", "nào", "nấy", "ngờ", "biết", "lại", "mà", "thì", "đâu", "hết",
    "ơi", "nhỉ", "nhé", "vậy", "thế", "kia", "này",
];

const VI_AI_TECH_CONTEXT: &[&str] = &[
    "trí tuệ", "công nghệ", "mô hình", "máy tính", "thuật toán", "dữ liệu", "lập trình",
    "phần mềm", "ứng dụng", "tự động", "robot", "gpu", "cpu", "llm", "gpt", "chatgpt",
    "gemini", "claude", "hội nghị", "kỷ nguyên", "thời đại", "agent", "chuyển đổi số",
    "học sâu", "học máy", "đào tạo", "tạo sinh", "trợ lý", "hệ thống", "kỹ thuật số",
    "mạng nơ", "công cụ",
];

const PROPER_CASE_WORDS: &[(&str, &str)] = &[
    ("đại học kiến trúc đà nẵng", "Đại học Kiến trúc Đà Nẵng"),
    ("tp. hồ chí minh", "TP. Hồ Chí Minh"),
    ("hồ chí minh", "Hồ Chí Minh"),
    ("việt nam", "Việt Nam"),
    ("đà nẵng", "Đà Nẵng"),
    ("hà nội", "Hà Nội"),
    ("trung quốc", "Trung Quốc"),
    ("nhật bản", "Nhật Bản"),
    ("hàn quốc", "Hàn Quốc"),
    ("đài loan", "Đài Loan"),
    ("thái lan", "Thái Lan"),
    ("singapore", "Singapore"),
    ("hoa kỳ", "Hoa Kỳ"),
    ("châu âu", "Châu Âu"),
    ("đông nam á", "Đông Nam Á"),
    ("nước pháp", "nước Pháp"),
    ("tiếng pháp", "tiếng Pháp"),
    ("người pháp", "người Pháp"),
    ("từ pháp", "từ Pháp"),
    ("nước anh", "nước Anh"),
    ("tiếng anh", "tiếng Anh"),
    ("người anh", "người Anh"),
    ("từ anh", "từ Anh"),
    ("tiếng nhật", "tiếng Nhật"),
    ("tiếng hàn", "tiếng Hàn"),
    ("tiếng trung", "tiếng Trung"),
    ("tiếng việt", "tiếng Việt"),
    ("apple silicon", "Apple Silicon"),
    ("apple metal", "Apple Metal"),
    ("chatgpt", "ChatGPT"),
    ("vinhomes", "Vinhomes"),
    ("vingroup", "Vingroup"),
    ("youtube", "YouTube"),
    ("codex", "Codex"),
    ("revit", "Revit"),
    ("autocad", "AutoCAD"),
    ("sketchup", "SketchUp"),
    ("gemini", "Gemini"),
    ("claude", "Claude"),
    ("python", "Python"),
    ("rust", "Rust"),
    ("net zero", "Net Zero"),
];

/// Disambiguate `"Pháp"` / `"Anh"` inside unpunctuated ASR country lists (e.g. `"từ Anh Trung Quốc pháp Nhật Bản và Hàn Quốc"`)
/// and insert clean commas between adjacent country names so MT translates all 5 partner nations accurately!
fn format_vi_country_lists(input: &str) -> String {
    let mut s = input.to_string();
    let has_neighbor_country = ["Trung Quốc", "Nhật Bản", "Hàn Quốc", "Việt Nam", "Hoa Kỳ", "Singapore", "Thái Lan", "nước Anh", "từ Anh"]
        .iter()
        .any(|c| s.contains(c));
    if has_neighbor_country {
        // Capitalize standalone "pháp" only when adjacent to another country (never inside "giải pháp"/"phương pháp")
        for (pat, rep) in [
            ("Trung Quốc pháp ", "Trung Quốc, Pháp "),
            ("Trung Quốc pháp", "Trung Quốc, Pháp"),
            ("Nhật Bản pháp ", "Nhật Bản, Pháp "),
            ("Hàn Quốc pháp ", "Hàn Quốc, Pháp "),
            ("Anh pháp ", "Anh, Pháp "),
            (" pháp Nhật Bản", " Pháp, Nhật Bản"),
            (" pháp Hàn Quốc", " Pháp, Hàn Quốc"),
            (" pháp Trung Quốc", " Pháp, Trung Quốc"),
            (" pháp và ", " Pháp và "),
        ] {
            if s.contains(pat) {
                s = s.replace(pat, rep);
            }
        }
        // Insert commas between directly adjacent country names emitted without punctuation by Zipformer ASR
        let countries = [
            "Anh", "Trung Quốc", "Pháp", "Nhật Bản", "Hàn Quốc", "Việt Nam",
            "Đức", "Hoa Kỳ", "Singapore", "Thái Lan", "Đài Loan",
        ];
        for &c1 in &countries {
            for &c2 in &countries {
                if c1 == c2 {
                    continue;
                }
                let joined = format!("{c1} {c2}");
                if s.contains(&joined) {
                    let comma = format!("{c1}, {c2}");
                    s = s.replace(&joined, &comma);
                }
            }
        }
    }
    s
}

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
        // Even on mixed-case Zipformer text, always collapse spaced "a i" / "A I" -> "AI"
        return replace_case_insensitive_whole(trimmed, "a i", "AI");
    }

    let raw_words: Vec<&str> = trimmed.split_whitespace().collect();
    let lower_joined = trimmed.to_lowercase();
    let has_tech_ai_ctx = VI_AI_TECH_CONTEXT
        .iter()
        .any(|k| lower_joined.contains(k));
    let lowered_words: Vec<String> = raw_words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let core: String = w.chars().filter(|c| c.is_alphanumeric()).collect();
            let core_up = core.to_uppercase();
            if PRESERVE_ACRONYMS.contains(&core_up.as_str()) {
                w.to_uppercase()
            } else if core_up == "AI" {
                let prev_low = if i > 0 {
                    raw_words[i - 1]
                        .trim_matches(|c: char| !c.is_alphanumeric())
                        .to_lowercase()
                } else {
                    String::new()
                };
                let next_low = if i + 1 < raw_words.len() {
                    raw_words[i + 1]
                        .trim_matches(|c: char| !c.is_alphanumeric())
                        .to_lowercase()
                } else {
                    String::new()
                };
                let looks_like_pronoun = VI_AI_PRONOUN_PREV.contains(&prev_low.as_str())
                    || VI_AI_PRONOUN_NEXT.contains(&next_low.as_str());
                let direct_tech_neighbor = matches!(
                    prev_low.as_str(),
                    "công" | "nghệ" | "thời" | "đại" | "kỷ" | "nguyên" | "mô" | "hình"
                        | "cụ" | "trợ" | "lý" | "hội" | "nghị" | "ứng" | "dụng" | "bởi"
                        | "dùng" | "sử" | "học" | "dạy" | "về" | "tạo" | "của"
                ) || matches!(
                    next_low.as_str(),
                    "và" | "tạo" | "đang" | "giúp" | "trong" | "cho" | "tại"
                );
                if has_tech_ai_ctx && !looks_like_pronoun && (direct_tech_neighbor || i > 0) {
                    w.to_uppercase()
                } else {
                    w.to_lowercase()
                }
            } else {
                w.to_lowercase()
            }
        })
        .collect();
    let mut s = lowered_words.join(" ");
    s = replace_case_insensitive_whole(&s, "a i", "AI");

    for (needle, replacement) in PROPER_CASE_WORDS {
        s = replace_case_insensitive_whole(&s, needle, replacement);
    }
    s = format_vi_country_lists(&s);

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

const VI_STUTTER_DEDUP_WORDS: &[&str] = &[
    "cái", "những", "các", "sự", "đã", "đang", "sẽ", "là", "thì", "mà", "và", "hoặc",
    "của", "cho", "với", "về", "đến", "tới", "trong", "trên", "dưới", "bởi", "vì", "nếu",
    "khi", "nhưng", "tuy", "nên", "để", "bằng", "bị", "được", "phải", "cần", "có", "không",
    "chưa", "cũng", "rất", "quá", "này", "đó", "đấy", "kia", "ấy", "mình", "tôi", "ta",
    "họ", "chúng", "bạn", "mọi", "một", "nói", "làm", "hỏi", "xem", "biết", "thấy", "nghĩ",
    "muốn", "dùng", "như", "theo", "qua", "lại", "thôi", "rồi", "xong",
];

const EN_STUTTER_DEDUP_WORDS: &[&str] = &[
    "the", "a", "an", "to", "of", "in", "on", "at", "for", "with", "and", "or", "but",
    "that", "this", "is", "are", "was", "were", "be", "been", "have", "has", "had",
    "do", "does", "did", "i", "we", "you", "they", "he", "she", "it", "my", "our", "your",
    "so", "just", "very", "really",
];

const VI_FILLER_A_AFTER_PREV: &[&str] = &[
    "xong", "đó", "đấy", "này", "vậy", "thế", "tác", "nói", "bày", "cáo", "hỏi", "nghe",
    "làm", "rồi", "đây", "kia", "mình", "họ", "nữa", "luôn", "thôi",
];

const VI_FILLER_A_BEFORE_NEXT: &[&str] = &[
    "thì", "là", "mà", "nên", "thậm", "hoặc", "nhưng", "rồi", "nhá", "nhé", "đó", "đấy",
    "này", "vậy", "tức", "mình", "họ", "chúng", "các", "người", "cũng", "sẽ", "đã", "không",
];

const VI_ASIA_PREV: &[&str] = &["châu", "nam", "đông", "tây", "bắc", "trung"];

/// Detect phonotactically impossible non-Vietnamese voice-over ASR garbage tokens
/// (e.g. `"Enft"` from English TV voice-over bleed into Vietnamese Zipformer)
/// while strictly preserving valid acronyms (`NFT`, `PDF`, `GPU`) and real English words.
fn is_vi_asr_consonant_garbage(tok: &str) -> bool {
    let core = tok.trim_matches(|c: char| !c.is_alphanumeric());
    let len = core.len();
    if !(3..=6).contains(&len) || !core.is_ascii() || !core.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    // Never touch intentional all-caps acronyms (e.g. "NFT", "PDF", "GPU", "HTTP")
    if core.chars().all(|c| c.is_ascii_uppercase()) {
        return false;
    }
    let low = core.to_ascii_lowercase();
    let has_non_vi_letter = low.contains('f') || low.contains('j') || low.contains('w') || low.contains('z');
    if !has_non_vi_letter {
        return false;
    }
    // Check for 3+ consecutive ASCII consonants involving f/j/w/z (e.g. "enft", "efnt", "zft")
    let bytes = low.as_bytes();
    let is_vowel = |b: u8| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y');
    let mut run = 0usize;
    let mut max_run = 0usize;
    for &b in bytes {
        if !is_vowel(b) {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    max_run >= 3
        && !matches!(
            low.as_str(),
            "world" | "first" | "shift" | "draft" | "swift" | "craft" | "trust" | "smart" | "start" | "watch" | "match" | "fetch" | "patch" | "batch" | "front" | "print" | "light" | "right" | "night" | "fight" | "might" | "sight" | "tight" | "eight" | "worth" | "forth" | "north" | "south" | "month" | "depth" | "width" | "fifth" | "sixth" | "build" | "field" | "yield" | "child" | "found" | "sound" | "round" | "bound" | "point" | "joint" | "works" | "words" | "forms" | "films" | "flows" | "shows" | "knows" | "grows" | "draws" | "views" | "tools" | "files"
        )
}

/// High-precision spoken disfluency & conference ASR cleaner (Tongyi Tingwu style).
/// Removes pure hesitation fillers ("ờ", "ừm", mid-clause colloquial "á"), collapses spoken
/// stutters ("đã đã" -> "đã", "những cái câu những câu" -> "những câu", 2-word stutters),
/// repairs spaced `"a i"` / contextual `"ai"` -> `"AI"`, strips voice-over consonant garbage,
/// and fixes common conference brand/homophone errors BEFORE sending to Hy-MT3 / Google Cloud.
/// Preserves genuine Vietnamese reduplicatives ("từ từ", "dần dần", "ngày ngày", "Châu Á").
fn parse_vi_digit(w: &str) -> Option<u32> {
    match w {
        "không" => Some(0),
        "một" | "mốt" => Some(1),
        "hai" => Some(2),
        "ba" => Some(3),
        "bốn" | "tư" => Some(4),
        "năm" | "lăm" => Some(5),
        "sáu" => Some(6),
        "bảy" | "bẩy" => Some(7),
        "tám" => Some(8),
        "chín" => Some(9),
        _ => None,
    }
}

/// Convert spoken Vietnamese 4-digit calendar years (1900–2099) into crisp Arabic numerals
/// so small 1.8B offline models NEVER misread Northern Vietnamese `"linh/lẻ"` years
/// (e.g. `"năm hai nghìn không trăm linh bảy"` -> `"năm 2007"`, `"năm hai nghìn hai mươi sáu"` -> `"năm 2026"`).
fn normalize_vi_spoken_years(text: &str) -> String {
    let raw: Vec<&str> = text.split_whitespace().collect();
    if raw.len() < 3 {
        return text.to_string();
    }
    let low: Vec<String> = raw
        .iter()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .collect();

    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    let mut i = 0usize;
    while i < raw.len() {
        // Pattern 1: "hai nghìn/ngàn [không trăm] [linh/lẻ <d> | mười [<d>] | <d> mươi [<d>]]" -> 2001..2099
        if i + 2 < raw.len() && low[i] == "hai" && matches!(low[i + 1].as_str(), "nghìn" | "ngàn") {
            let mut k = i + 2;
            let mut had_zero_hundred = false;
            if k + 1 < raw.len() && low[k] == "không" && low[k + 1] == "trăm" {
                had_zero_hundred = true;
                k += 2;
            }
            let mut year: Option<(u32, usize)> = None;
            if k + 1 < raw.len() && matches!(low[k].as_str(), "linh" | "lẻ") {
                if let Some(d) = parse_vi_digit(&low[k + 1]) {
                    if (1..=9).contains(&d) {
                        year = Some((2000 + d, k + 2));
                    }
                }
            } else if k < raw.len() && low[k] == "mười" {
                if k + 1 < raw.len() {
                    if let Some(d) = parse_vi_digit(&low[k + 1]) {
                        if (1..=9).contains(&d) {
                            year = Some((2010 + d, k + 2));
                        }
                    }
                }
                if year.is_none() {
                    year = Some((2010, k + 1));
                }
            } else if k + 1 < raw.len() && low[k + 1] == "mươi" {
                if let Some(tens) = parse_vi_digit(&low[k]) {
                    if (2..=9).contains(&tens) {
                        let mut ones = 0u32;
                        let mut end = k + 2;
                        if end < raw.len() {
                            // Guard: do NOT consume "năm" as digit 5 when used as temporal noun "năm qua / năm tới / năm nay"
                            let is_year_noun_nam = low[end] == "năm"
                                && end + 1 < raw.len()
                                && matches!(
                                    low[end + 1].as_str(),
                                    "qua" | "tới" | "nay" | "ngoái" | "sau" | "trước" | "liền" | "trời"
                                );
                            if !is_year_noun_nam {
                                if let Some(d) = parse_vi_digit(&low[end]) {
                                    if (1..=9).contains(&d) {
                                        ones = d;
                                        end += 1;
                                    }
                                }
                            }
                        }
                        year = Some((2000 + tens * 10 + ones, end));
                    }
                }
            } else if had_zero_hundred {
                // "hai nghìn không trăm" followed by nothing special -> skip, don't convert
            }
            if let Some((yr, end_idx)) = year {
                let trailing_punct: String = raw[end_idx - 1]
                    .chars()
                    .rev()
                    .take_while(|c| !c.is_alphanumeric())
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                out.push(format!("{yr}{trailing_punct}"));
                i = end_idx;
                continue;
            }
        }

        // Pattern 2: "một nghìn/ngàn chín trăm [<d> mươi [<d>] | mười [<d>] | linh/lẻ <d>]" -> 1900..1999
        if i + 4 < raw.len()
            && low[i] == "một"
            && matches!(low[i + 1].as_str(), "nghìn" | "ngàn")
            && low[i + 2] == "chín"
            && low[i + 3] == "trăm"
        {
            let k = i + 4;
            let mut year: Option<(u32, usize)> = None;
            if k + 1 < raw.len() && matches!(low[k].as_str(), "linh" | "lẻ") {
                if let Some(d) = parse_vi_digit(&low[k + 1]) {
                    if (1..=9).contains(&d) {
                        year = Some((1900 + d, k + 2));
                    }
                }
            } else if k < raw.len() && low[k] == "mười" {
                if k + 1 < raw.len() {
                    if let Some(d) = parse_vi_digit(&low[k + 1]) {
                        if (1..=9).contains(&d) {
                            year = Some((1910 + d, k + 2));
                        }
                    }
                }
                if year.is_none() {
                    year = Some((1910, k + 1));
                }
            } else if k + 1 < raw.len() && low[k + 1] == "mươi" {
                if let Some(tens) = parse_vi_digit(&low[k]) {
                    if (2..=9).contains(&tens) {
                        let mut ones = 0u32;
                        let mut end = k + 2;
                        if end < raw.len() {
                            // Guard: do NOT consume "năm" as digit 5 when used as temporal noun "năm qua / năm tới / năm nay"
                            let is_year_noun_nam = low[end] == "năm"
                                && end + 1 < raw.len()
                                && matches!(
                                    low[end + 1].as_str(),
                                    "qua" | "tới" | "nay" | "ngoái" | "sau" | "trước" | "liền" | "trời"
                                );
                            if !is_year_noun_nam {
                                if let Some(d) = parse_vi_digit(&low[end]) {
                                    if (1..=9).contains(&d) {
                                        ones = d;
                                        end += 1;
                                    }
                                }
                            }
                        }
                        year = Some((1900 + tens * 10 + ones, end));
                    }
                }
            }
            if let Some((yr, end_idx)) = year {
                let trailing_punct: String = raw[end_idx - 1]
                    .chars()
                    .rev()
                    .take_while(|c| !c.is_alphanumeric())
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                out.push(format!("{yr}{trailing_punct}"));
                i = end_idx;
                continue;
            }
        }

        out.push(raw[i].to_string());
        i += 1;
    }
    out.join(" ")
}

#[allow(dead_code)]
pub fn clean_spoken_for_mt(text: &str, src_lang: &str) -> String {
    clean_spoken_for_mt_with_ctx(text, src_lang, false)
}

pub fn clean_spoken_for_mt_with_ctx(text: &str, src_lang: &str, ai_domain_active: bool) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let is_vi = src_lang == "vie_Latn" || src_lang == "auto";
    let is_en = src_lang == "eng_Latn";

    let mut s = trimmed.to_string();
    // 1. Safe high-precision conference ASR brand, acronym & homophone repairs
    for (wrong, right) in [
        ("a i", "AI"),
        ("rum tín dụng", "room tín dụng"),
        ("zoom tín dụng", "room tín dụng"),
        ("run tín dụng", "room tín dụng"),
        ("rung tín dụng", "room tín dụng"),
        ("inter disciclinary", "interdisciplinary"),
        ("inter disciplinary", "interdisciplinary"),
        ("interplandery", "interdisciplinary"),
        ("cha gbt", "ChatGPT"),
        ("chat gbt", "ChatGPT"),
        ("chát gbt", "ChatGPT"),
        ("chat gpt", "ChatGPT"),
        ("chát gpt", "ChatGPT"),
        ("chatg", "ChatGPT"),
        ("vin homes", "Vinhomes"),
        ("vin home", "Vinhomes"),
        ("vinhom", "Vinhomes"),
        ("vin group", "Vingroup"),
        ("vingroup", "Vingroup"),
        ("cắt cớ", "cắc cớ"),
        ("lỗ hỏng", "lỗ hổng"),
    ] {
        s = replace_case_insensitive_whole(&s, wrong, right);
    }

    if is_vi {
        s = normalize_vi_spoken_years(&s);
        // High-precision unambiguous Vietnamese phrases where "ai" means Artificial Intelligence
        for (wrong, right) in [
            ("dạy và học ai", "dạy và học AI"),
            ("dạy học ai", "dạy học AI"),
            ("học ai như", "học AI như"),
            ("dùng ai", "dùng AI"),
            ("sử dụng ai", "sử dụng AI"),
            ("ứng dụng ai", "ứng dụng AI"),
            ("công cụ ai", "công cụ AI"),
            ("mô hình ai", "mô hình AI"),
            ("trợ lý ai", "trợ lý AI"),
            ("ai tạo sinh", "AI tạo sinh"),
            ("học về ai", "học về AI"),
            ("nghiên cứu về ai", "nghiên cứu về AI"),
            ("nhiều năm về ai", "nhiều năm về AI"),
            ("vai trò phù hợp của ai", "vai trò phù hợp của AI"),
            ("vai trò của ai trong", "vai trò của AI trong"),
            ("ai trong giáo dục", "AI trong giáo dục"),
            ("ai trong giảng dạy", "AI trong giảng dạy"),
            ("ai trong kiến trúc", "AI trong kiến trúc"),
            ("ai trong xây dựng", "AI trong xây dựng"),
            ("ai trong thiết kế", "AI trong thiết kế"),
            ("ai trong y tế", "AI trong y tế"),
        ] {
            s = replace_case_insensitive_whole(&s, wrong, right);
        }
    }

    let raw_tokens: Vec<&str> = s.split_whitespace().collect();
    if raw_tokens.len() < 2 {
        return s;
    }

    let core_lower = |tok: &str| -> String {
        tok.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let ends_punct = |tok: &str| -> bool {
        tok.chars()
            .last()
            .map(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?'))
            .unwrap_or(false)
    };

    // Detect if this sentence itself or the active session is discussing AI / tech
    let s_low = s.to_lowercase();
    let sentence_has_ai_ctx = ai_domain_active
        || s_low.contains("trí tuệ nhân tạo")
        || s_low.contains("công nghệ")
        || s_low.contains("công cụ")
        || s_low.contains("mô hình")
        || s_low.contains("sử dụng")
        || s_low.contains("ứng dụng")
        || s_low.contains("hệ thống")
        || s_low.contains("chatgpt")
        || s_low.contains("tạo sinh")
        || s_low.contains("thuật toán")
        || s.split_whitespace().any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == "AI");

    // 2. Strip pure hesitation fillers, voice-over consonant garbage, & upgrade session-contextual "ai" -> "AI"
    let mut filtered: Vec<String> = Vec::with_capacity(raw_tokens.len());
    for i in 0..raw_tokens.len() {
        let tok = raw_tokens[i];
        let low = core_lower(tok);
        if is_vi {
            if is_vi_asr_consonant_garbage(tok) {
                continue;
            }
            if matches!(low.as_str(), "ờ" | "ờm" | "ừm" | "ưm" | "ơ" | "ờ" | "ừm") {
                continue;
            }
            // Session-contextual Vietnamese "ai" -> "AI" (strictly guards against human pronoun "ai")
            if sentence_has_ai_ctx && low == "ai" && tok != "AI" {
                let prev_low = if i > 0 { core_lower(raw_tokens[i - 1]) } else { String::new() };
                let next_low = if i + 1 < raw_tokens.len() { core_lower(raw_tokens[i + 1]) } else { String::new() };
                let prev_is_ai_prep = matches!(
                    prev_low.as_str(),
                    "về" | "học" | "dạy" | "dùng" | "dụng" | "là" | "của" | "với" | "cho"
                        | "từ" | "bằng" | "nhờ" | "hay" | "và" | "cụ" | "hình" | "lý"
                );
                let next_is_pronoun_pred = matches!(
                    next_low.as_str(),
                    "cũng" | "đó" | "đây" | "vậy" | "thế" | "nhỉ" | "nữa" | "đâu" | "ngờ"
                        | "mà" | "biết" | "nói" | "làm" | "đi" | "tới" | "đến" | "muốn"
                        | "thích" | "yêu" | "hỏi" | "gọi" | "bảo" | "bị" | "được" | "người"
                );
                if prev_is_ai_prep && !next_is_pronoun_pred {
                    let upgraded = tok.replace("ai", "AI").replace("Ai", "AI");
                    filtered.push(upgraded);
                    continue;
                }
            }
            // Strip colloquial filler particle "á" (strictly lowercase, never "Châu Á" / "Đông Nam Á" / "Á quân")
            if tok == "á" && i > 0 && i + 1 < raw_tokens.len() {
                let prev_low = core_lower(raw_tokens[i - 1]);
                let next_low = core_lower(raw_tokens[i + 1]);
                let is_geo_asia = VI_ASIA_PREV.contains(&prev_low.as_str())
                    || matches!(next_low.as_str(), "quân" | "hậu" | "đông" | "âu");
                if !is_geo_asia
                    && (VI_FILLER_A_AFTER_PREV.contains(&prev_low.as_str())
                        || VI_FILLER_A_BEFORE_NEXT.contains(&next_low.as_str()))
                {
                    continue;
                }
            }
        } else if is_en
            && matches!(low.as_str(), "uh" | "um" | "uhm" | "erm" | "hmm" | "umm")
        {
            continue;
        }
        filtered.push(tok.to_string());
    }

    if filtered.is_empty() {
        return s;
    }

    // 3. Collapse Vietnamese classifier self-repair stutter:
    //    "những cái câu những câu" -> "những câu", "các cái bước các bước" -> "các bước"
    let mut stage3: Vec<String> = Vec::with_capacity(filtered.len());
    let mut i = 0usize;
    while i < filtered.len() {
        if is_vi && i + 4 < filtered.len() {
            let w0 = core_lower(&filtered[i]);
            let w1 = core_lower(&filtered[i + 1]);
            let w2 = core_lower(&filtered[i + 2]);
            let w3 = core_lower(&filtered[i + 3]);
            let w4 = core_lower(&filtered[i + 4]);
            if matches!(w0.as_str(), "những" | "các" | "một")
                && w1 == "cái"
                && w3 == w0
                && w4 == w2
                && !w2.is_empty()
                && !ends_punct(&filtered[i + 2])
            {
                stage3.push(filtered[i].clone());
                stage3.push(filtered[i + 4].clone());
                i += 5;
                continue;
            }
        }
        stage3.push(filtered[i].clone());
        i += 1;
    }

    // 4. Collapse 1-word stutters (function/auxiliary words: 2+ -> 1)
    //    AND universal ASR hallucination repetition-loop guard (ANY identical word 3+ times in a row -> 1,
    //    INCLUDING punctuated Moonshine/Whisper loops like "그렇죠? 그렇죠. 그렇죠. 그렇죠." -> "그렇죠?",
    //    while strictly preserving genuine 2-word VI reduplicatives like "từ từ", "dần dần"!)
    let mut stage4: Vec<String> = Vec::with_capacity(stage3.len());
    let mut run_word = String::new();
    let mut run_len = 0usize;
    for tok in stage3 {
        let c_low = core_lower(&tok);
        if !c_low.is_empty() && c_low == run_word {
            run_len += 1;
        } else {
            run_word = c_low.clone();
            run_len = 1;
        }
        if run_len >= 3 {
            // ASR hallucination repetition loop (3+ identical tokens, with or without punctuation):
            // collapse back to single first occurrence!
            if run_len == 3
                && stage4.len() >= 2
                && core_lower(&stage4[stage4.len() - 1]) == c_low
                && core_lower(&stage4[stage4.len() - 2]) == c_low
            {
                stage4.pop();
            }
            continue;
        }
        if let Some(prev) = stage4.last() {
            let p_low = core_lower(prev);
            let allowed = if is_vi {
                VI_STUTTER_DEDUP_WORDS.contains(&c_low.as_str())
            } else if is_en {
                EN_STUTTER_DEDUP_WORDS.contains(&c_low.as_str())
            } else {
                false
            };
            if allowed && p_low == c_low && !ends_punct(prev) {
                continue;
            }
        }
        stage4.push(tok);
    }

    // 5. Collapse adjacent exact 2-word stutters: "những câu những câu" -> "những câu", "bởi vì bởi vì" -> "bởi vì"
    let mut stage5: Vec<String> = Vec::with_capacity(stage4.len());
    let mut j = 0usize;
    while j < stage4.len() {
        if j + 3 < stage4.len() {
            let a0 = core_lower(&stage4[j]);
            let a1 = core_lower(&stage4[j + 1]);
            let b0 = core_lower(&stage4[j + 2]);
            let b1 = core_lower(&stage4[j + 3]);
            if !a0.is_empty()
                && !a1.is_empty()
                && a0 != a1
                && a0 == b0
                && a1 == b1
                && !ends_punct(&stage4[j])
                && !ends_punct(&stage4[j + 1])
            {
                stage5.push(stage4[j].clone());
                stage5.push(stage4[j + 1].clone());
                j += 4;
                continue;
            }
        }
        stage5.push(stage4[j].clone());
        j += 1;
    }

    let joined = stage5.join(" ");
    // Restore leading capitalization if original started uppercase and leading filler was removed
    let orig_starts_upper = trimmed
        .chars()
        .next()
        .map(|c| c.is_uppercase())
        .unwrap_or(false);
    if orig_starts_upper {
        let mut chars = joined.chars();
        if let Some(first) = chars.next() {
            if first.is_lowercase() {
                let mut out = String::with_capacity(joined.len() + 4);
                for c in first.to_uppercase() {
                    out.push(c);
                }
                out.push_str(chars.as_str());
                return out;
            }
        }
    }
    joined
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
                let vi_low = vi_term.to_lowercase();
                let en_core = strip_parenthetical(en_term).to_lowercase();
                let matched_vi = contains_whole(&low, &vi_low);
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

    /// Merge results from a detached Pass-2 snapshot back into the live SessionBrain
    /// so `brain.lock()` is NEVER held across `.await` network/LLM calls!
    pub fn merge_refine_outcome(&mut self, outcome: &RefineOutcome, source_observed: &str) {
        self.observe_utterance(source_observed);
        if self.domain_override == "auto"
            && !outcome.detected_domain.trim().is_empty()
            && !outcome.detected_domain.starts_with("Tự động nhận diện")
        {
            self.detected_domain = outcome.detected_domain.clone();
        }
        if !outcome.running_topic.trim().is_empty() {
            self.running_topic = outcome.running_topic.clone();
        }
        for (s, t) in &outcome.new_terms {
            self.upsert_term(s, t);
        }
        if outcome.changed {
            self.total_refined += 1;
            self.total_phonetic_fixes += outcome.phonetic_fixes.len();
            self.total_terms_applied += outcome.applied_terms.len();
        }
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

        // 1.5. Curated 6-language bidirectional university & conference glossary (VI <-> EN/ZH/FR/JA/KO)
        let mut covered_sources: Vec<String> = Vec::new();
        for mt in MULTILINGUAL_CONFERENCE_TERMS {
            let (Some(src_raw), Some(tgt_raw)) = (mt.for_lang(src_lang), mt.for_lang(tgt_lang)) else {
                continue;
            };
            if src_lang == tgt_lang {
                continue;
            }
            let src_core = strip_parenthetical(src_raw);
            let src_low = src_core.to_lowercase();
            let is_cjk = src_low.chars().any(|c| {
                ('\u{4E00}'..='\u{9FFF}').contains(&c)
                    || ('\u{3040}'..='\u{30FF}').contains(&c)
                    || ('\u{AC00}'..='\u{D7AF}').contains(&c)
            });
            let matched = if is_cjk {
                !src_low.is_empty() && low.contains(&src_low)
            } else {
                src_low.len() >= 3 && contains_whole(&low, &src_low)
            };
            if matched && !covered_sources.iter().any(|c| c.contains(&src_low)) {
                covered_sources.push(src_low);
                candidates.push((src_core, tgt_raw.to_string()));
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

        for (vi_term, en_term) in all_pairs {
            let vi_low = vi_term.to_lowercase();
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
                if contains_whole(&low, &vi_low)
                    && !covered_sources.iter().any(|c| c.contains(&vi_low))
                {
                    covered_sources.push(vi_low);
                    candidates.push((vi_term.to_string(), en_term.to_string()));
                }
            } else if src_lang == "vie_Latn" {
                // For KO/JA/ZH/FR/DE/ES/IT/PT targets: ONLY pass pure all-caps international acronyms
                // (never English phrases like "Net Present Value (NPV)" which leak English into Chinese/Korean!)
                let is_pure_acronym = en_term.len() >= 2
                    && en_term.chars().any(|c| c.is_ascii_uppercase())
                    && en_term.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
                if is_pure_acronym
                    && contains_whole(&low, &vi_low)
                    && !covered_sources.iter().any(|c| c.contains(&vi_low))
                {
                    covered_sources.push(vi_low);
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

    /// Build Pass-1 MT glossary combining exact academic/custom terms PLUS context-gated
    /// conference/auditorium colloquial idioms (e.g., `"ở dưới"` -> `"in the audience"` in a
    /// presentation context, never `"downstairs"`), without polluting academic terminology badges.
    pub fn match_pass1_glossary(
        &self,
        text: &str,
        src_lang: &str,
        tgt_lang: &str,
    ) -> Vec<(String, String)> {
        let (mut pairs, _) = self.match_academic_terms(text, src_lang, tgt_lang);
        if src_lang != "vie_Latn" || src_lang == tgt_lang {
            return pairs;
        }
        let low = text.to_lowercase();
        let has_pres_ctx = [
            "thuyết trình", "trình bày", "diễn giả", "khán giả", "người tham dự",
            "hội trường", "hội nghị", "hội thảo", "bài báo cáo", "tương tác",
            "cộng tác", "câu hỏi", "điện thoại", "im re", "cắc cớ",
        ]
        .iter()
        .any(|k| low.contains(k));

        let mut push_if_absent = |src: &str, tgt: &str| {
            if pairs.len() < 12 && !pairs.iter().any(|(es, _)| es.eq_ignore_ascii_case(src)) {
                pairs.push((src.to_string(), tgt.to_string()));
            }
        };

        if has_pres_ctx {
            if contains_whole(&low, "ở dưới")
                && (low.contains("điện thoại")
                    || low.contains("khán giả")
                    || low.contains("người tham dự")
                    || low.contains("im re")
                    || low.contains("ngồi")
                    || low.contains("nói chuyện")
                    || low.contains("thuyết trình")
                    || low.contains("trình bày"))
            {
                match tgt_lang {
                    "eng_Latn" => push_if_absent("ở dưới", "in the audience"),
                    "fra_Latn" => push_if_absent("ở dưới", "dans le public"),
                    "zho_Hans" => push_if_absent("ở dưới", "在台下"),
                    "jpn_Jpan" => push_if_absent("ở dưới", "客席で"),
                    "kor_Hang" => push_if_absent("ở dưới", "객석에서"),
                    _ => {}
                }
            }
            if contains_whole(&low, "nghe điện thoại") {
                match tgt_lang {
                    "eng_Latn" => push_if_absent("nghe điện thoại", "take phone calls"),
                    "fra_Latn" => push_if_absent("nghe điện thoại", "répondre au téléphone"),
                    "zho_Hans" => push_if_absent("nghe điện thoại", "接听电话"),
                    "jpn_Jpan" => push_if_absent("nghe điện thoại", "電話に出る"),
                    "kor_Hang" => push_if_absent("nghe điện thoại", "전화를 받다"),
                    _ => {}
                }
            }
            if contains_whole(&low, "cắc cớ") {
                match tgt_lang {
                    "eng_Latn" => push_if_absent("cắc cớ", "tricky or loaded"),
                    "fra_Latn" => push_if_absent("cắc cớ", "pièges ou difficiles"),
                    "zho_Hans" => push_if_absent("cắc cớ", "刁钻的"),
                    "jpn_Jpan" => push_if_absent("cắc cớ", "意地悪な"),
                    "kor_Hang" => push_if_absent("cắc cớ", "까다로운"),
                    _ => {}
                }
            }
            if contains_whole(&low, "im re") && tgt_lang == "eng_Latn" {
                push_if_absent("im re", "stay completely silent");
            }
            if contains_whole(&low, "bài báo cáo")
                && (low.contains("trình bày") || low.contains("thuyết trình") || low.contains("hiệu quả"))
                && tgt_lang == "eng_Latn"
            {
                push_if_absent("bài báo cáo", "presentation");
            }
        }
        pairs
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
pub fn has_foreign_script_leak(text: &str, tgt_lang: &str) -> bool {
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

/// Check whether the Pass-1 draft ALREADY contains every matched target term (ignoring spacing differences
/// in CJK/Hangul such as `"다낭 건축대학교"` vs `"다낭건축대학교"` and case differences in Latin).
/// Prevents Pass-2 from needlessly rewriting clean Google Cloud translations or degrading polite JA/KO register!
pub fn draft_already_has_all_terms(
    draft: &str,
    matched_pairs: &[(String, String)],
    tgt_lang: &str,
) -> bool {
    if matched_pairs.is_empty() {
        return false;
    }
    let is_cjk_or_ko = matches!(tgt_lang, "jpn_Jpan" | "kor_Hang" | "zho_Hans" | "zho_Hant");
    let norm = |s: &str| -> String {
        let low = s.to_lowercase();
        if is_cjk_or_ko {
            low.chars().filter(|c| !c.is_whitespace()).collect()
        } else {
            low.split_whitespace().collect::<Vec<_>>().join(" ")
        }
    };
    let draft_norm = norm(draft);
    for (_, tgt) in matched_pairs {
        let core = strip_parenthetical(tgt);
        let core_norm = norm(&core);
        if core_norm.is_empty() {
            continue;
        }
        // Accept polite ceremonial Japanese/Korean delegate greeting synonyms (e.g. ご列席の皆様 / ご来賓の皆様 for ご出席の皆様)
        if tgt_lang == "jpn_Jpan" && core == "ご出席の皆様" {
            if draft_norm.contains("皆様") || draft_norm.contains("みなさん") {
                continue;
            }
        }
        if tgt_lang == "kor_Hang" && core == "존경하는 내빈 여러분" {
            if draft_norm.contains("여러분") {
                continue;
            }
        }
        if tgt_lang == "zho_Hans" && core == "各位尊敬的代表" {
            if draft_norm.contains("来宾") || draft_norm.contains("代表") || draft_norm.contains("各位") {
                continue;
            }
        }
        if tgt_lang == "fra_Latn" && core == "Mesdames et Messieurs les délégués" {
            if draft_norm.contains("mesdames") || draft_norm.contains("délégués") || draft_norm.contains("distingués") {
                continue;
            }
        }
        if !draft_norm.contains(&core_norm) {
            return false;
        }
    }
    true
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
    let is_compact_script = r.chars().any(|c| {
        ('\u{3040}'..='\u{30FF}').contains(&c)
            || ('\u{4E00}'..='\u{9FFF}').contains(&c)
            || ('\u{AC00}'..='\u{D7AF}').contains(&c)
    });
    let max_ratio = if is_compact_script { 1.85 } else { 2.25 };
    let min_bloat_chars = if is_compact_script { 48 } else { 140 };
    if r_len as f64 > (d_len as f64) * max_ratio && r_len > min_bloat_chars {
        return (
            false,
            format!("Chặn Pass 2 vì diễn giải quá dài ({r_len} vs {d_len} ký tự — nghi lặp ngữ cảnh)"),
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
                // Always verify numbers against the original ASR text (not Gemini's self-edited source!)
                let (ok, note) = passes_scientific_guard(&normalized_src, draft_translation, &refined_tr, has_upgrade);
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

        // Preserve clean Pass-1 translations (especially polite JA/KO/FR Google Cloud outputs!)
        // whenever all matched domain terms are already present and no ASR phonetic/script error occurred.
        if !script_leak
            && phonetic_fixes.is_empty()
            && draft_already_has_all_terms(draft_translation, &matched_pairs, tgt_lang)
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
                backend: "Tầng 1 Giữ nguyên (Đã đủ thuật ngữ chuẩn)".to_string(),
                guard_note: "Bản Tầng 1 đã chứa đủ thuật ngữ chuyên ngành — giữ nguyên kính ngữ & 0ms trễ GPU".to_string(),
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

        // Prevent 1.8B Hy-MT3 from accidentally copying earlier sentences into CJK/KO Pass-2 outputs:
        // Pass-2 already supplies exact matched glossary + domain_hint, so keep context minimal.
        let p2_context: Vec<String> = if matches!(tgt_lang, "jpn_Jpan" | "zho_Hans" | "zho_Hant" | "kor_Hang") {
            vec![]
        } else {
            recent_context
                .iter()
                .rev()
                .take(1)
                .cloned()
                .collect()
        };
        let res = metal
            .translate_with_priority(
                repaired_src.clone(),
                src_lang.to_string(),
                tgt_lang.to_string(),
                matched_pairs,
                p2_context,
                domain_hint,
                None,
                MtPriority::Pass2,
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

        #[cfg(target_os = "macos")]
        let p2_label = format!("Apple Metal GPU Học thuật ({:.1} tok/s • 100% Offline)", res.tok_per_sec);
        #[cfg(all(not(target_os = "macos"), feature = "windows-vulkan"))]
        let p2_label = format!("Vulkan GPU Học thuật ({:.1} tok/s • 100% Offline)", res.tok_per_sec);
        #[cfg(all(not(target_os = "macos"), not(feature = "windows-vulkan")))]
        let p2_label = format!("Local Offline Học thuật ({:.1} tok/s • 100% Offline)", res.tok_per_sec);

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
            backend: p2_label,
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

        // Partner country list disambiguation + comma insertion without breaking "giải pháp"
        let countries = "VỚI CÁC ĐỐI TÁC TỪ ANH TRUNG QUỐC PHÁP NHẬT BẢN VÀ HÀN QUỐC";
        let norm_c = normalize_vi_caps(countries);
        assert_eq!(
            norm_c,
            "Với các đối tác từ Anh, Trung Quốc, Pháp, Nhật Bản và Hàn Quốc"
        );
        let safe_phrase = "CHÚNG TÔI GIỚI THIỆU CÁC GIẢI PHÁP TỐI ƯU HÓA TẠI VIỆT NAM";
        let norm_s = normalize_vi_caps(safe_phrase);
        assert!(norm_s.contains("giải pháp"));
        assert!(norm_s.contains("Việt Nam"));

        // Contextual Vietnamese pronoun "ai" ("who") vs acronym "AI" (Artificial Intelligence)
        assert_eq!(
            normalize_vi_caps("YÊU AI LỰA CHỌN CÔNG VIỆC GÌ"),
            "Yêu ai lựa chọn công việc gì"
        );
        assert_eq!(
            normalize_vi_caps("KHÔNG AI BIẾT TRƯỚC ĐƯỢC"),
            "Không ai biết trước được"
        );
        assert_eq!(
            normalize_vi_caps("AI CŨNG BIẾT CÔNG NGHỆ NÀY"),
            "Ai cũng biết công nghệ này"
        );
        assert_eq!(
            normalize_vi_caps("RA QUYẾT ĐỊNH TRONG THỜI ĐẠI AI"),
            "Ra quyết định trong thời đại AI"
        );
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

        // 4. 6-Language University Conference Glossary (VI <-> FR / ZH / JA / KO)
        let dau = "Đại học Kiến trúc Đà Nẵng tổ chức hội nghị khoa học quốc tế về quy hoạch đô thị và kiến trúc bền vững.";
        let (fr_pairs, _) = en_brain.match_academic_terms(dau, "vie_Latn", "fra_Latn");
        assert!(fr_pairs.iter().any(|(_, t)| t == "Université d'Architecture de Da Nang"));
        assert!(fr_pairs.iter().any(|(_, t)| t == "urbanisme"));
        assert!(fr_pairs.iter().any(|(_, t)| t == "architecture durable"));
        let (zh_pairs, _) = en_brain.match_academic_terms(dau, "vie_Latn", "zho_Hans");
        assert!(zh_pairs.iter().any(|(_, t)| t == "岘港建筑大学"));
        let (ja_pairs, _) = en_brain.match_academic_terms(dau, "vie_Latn", "jpn_Jpan");
        assert!(ja_pairs.iter().any(|(_, t)| t == "ダナン建築大学"));
        let (ko_pairs, _) = en_brain.match_academic_terms(dau, "vie_Latn", "kor_Hang");
        assert!(ko_pairs.iter().any(|(_, t)| t == "다낭건축대학교"));
        // Reverse French -> Vietnamese
        let (fr_vi, _) = en_brain.match_academic_terms("L'urbanisme et l'architecture durable à Da Nang.", "fra_Latn", "vie_Latn");
        assert!(fr_vi.iter().any(|(_, t)| t == "quy hoạch đô thị"));
        assert!(fr_vi.iter().any(|(_, t)| t == "kiến trúc bền vững"));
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

    #[test]
    fn test_clean_spoken_for_mt_removes_disfluencies_and_preserves_reduplicatives() {
        let live = "Ờ sau khi mình trình bày xong á thì họ đã đã hỏi những cái câu những câu rất là cắt cớ về cái cái sản phẩm của vinhom và chat gbt";
        let cleaned = clean_spoken_for_mt(live, "vie_Latn");
        assert_eq!(
            cleaned,
            "Sau khi mình trình bày xong thì họ đã hỏi những câu rất là cắc cớ về cái sản phẩm của Vinhomes và ChatGPT"
        );

        // Preserve genuine Vietnamese reduplicatives and "Châu Á" / "Đông Nam Á"
        let safe = "Chúng ta làm từ từ, từng bước một ở khu vực Đông Nam Á và Châu Á để cải thiện dần dần.";
        assert_eq!(clean_spoken_for_mt(safe, "vie_Latn"), safe);

        // Context-gated auditorium idioms
        let brain = SessionBrain::default();
        let aud = "Họ im re hoặc nghe điện thoại ở dưới rồi hỏi những câu rất là cắc cớ sau bài báo cáo thuyết trình.";
        let pairs = brain.match_pass1_glossary(aud, "vie_Latn", "eng_Latn");
        assert!(pairs.iter().any(|(s, t)| s == "ở dưới" && t == "in the audience"));
        assert!(pairs.iter().any(|(s, t)| s == "cắc cớ" && t == "tricky or loaded"));
        assert!(pairs.iter().any(|(s, t)| s == "bài báo cáo" && t == "presentation"));
        // Non-presentation context ("ở dưới tầng một") must NOT map to "in the audience"
        let non_pres = "Kho lưu trữ nằm ở dưới tầng một của tòa nhà.";
        let pairs2 = brain.match_pass1_glossary(non_pres, "vie_Latn", "eng_Latn");
        assert!(!pairs2.iter().any(|(s, _)| s == "ở dưới"));
    }

    #[test]
    fn test_draft_already_has_all_terms_preserves_polite_ja_ko_and_triggers_on_missing() {
        let brain = SessionBrain::default();
        let dau = "Đại học Kiến trúc Đà Nẵng tổ chức hội nghị khoa học quốc tế về quy hoạch đô thị và kiến trúc bền vững.";
        // Google's polite Korean translation (spaced) must match all 4 terms -> skip Pass-2!
        let (ko_pairs, _) = brain.match_academic_terms(dau, "vie_Latn", "kor_Hang");
        let google_ko = "다낭 건축대학교는 도시 계획 및 지속 가능한 건축에 관한 국제 학술 회의를 개최합니다.";
        assert!(draft_already_has_all_terms(google_ko, &ko_pairs, "kor_Hang"));

        // Google's polite Japanese translation must match all 4 terms -> skip Pass-2!
        let (ja_pairs, _) = brain.match_academic_terms(dau, "vie_Latn", "jpn_Jpan");
        let google_ja = "ダナン建築大学は、都市計画と持続可能な建築に関する国際学術会議を開催します。";
        assert!(draft_already_has_all_terms(google_ja, &ja_pairs, "jpn_Jpan"));

        // Google's amateur architecture EN translation ("land use ratio") MUST NOT pass -> trigger Pass-2!
        let arch = "Đồ án điều chỉnh mật độ xây dựng, hệ số sử dụng đất và bố trí mặt bằng công năng nhằm tối ưu thông gió đối lưu chéo.";
        let (en_pairs, _) = brain.match_academic_terms(arch, "vie_Latn", "eng_Latn");
        let google_arch = "The project involves adjusting building density, land use ratio, and functional layout to optimize cross-convective ventilation.";
        assert!(!draft_already_has_all_terms(google_arch, &en_pairs, "eng_Latn"));
        // Cyrillic leak check
        assert!(has_foreign_script_leak("Dầm консоль thể hiện biến dạng dẻo", "vie_Latn"));

        // Polite Japanese ceremonial greeting synonym (ご列席の皆様) must NOT trigger Pass-2 overwrite
        let greet = "Kính thưa quý vị đại biểu, chúng tôi rất vinh dự đón tiếp các giáo sư đến từ Nhật Bản.";
        let (greet_ja_pairs, _) = brain.match_academic_terms(greet, "vie_Latn", "jpn_Jpan");
        assert!(draft_already_has_all_terms(
            "ご列席の皆様、日本からお越しいただいた教授陣を心より歓迎いたします。",
            &greet_ja_pairs,
            "jpn_Jpan"
        ));

        // CJK context-copy hallucination guard must block bloated 3.4x Japanese output!
        let (ok_cjk, _) = passes_scientific_guard(
            greet,
            "ご列席の皆様、日本からお越しいただいた教授陣を心より歓迎いたします。",
            "ご出席の皆様、ダナン建築大学が都市計画および持続可能な建築に関する国際学術会議を開催することは、大変光栄に存じます。建築密度の調整、土地利用係数および機能面積の配置に関する論文は、交差対流風通を最適化することを目的としています。",
            true,
        );
        assert!(!ok_cjk);
    }

    #[test]
    fn test_vtv24_ai_caps_and_voiceover_noise_repairs() {
        // 1. Spaced "a i" -> "AI" (both mixed-case and ALL CAPS Zipformer output)
        assert_eq!(
            normalize_vi_caps("trước đây chúng ta dùng a i một cách bị động"),
            "trước đây chúng ta dùng AI một cách bị động"
        );
        assert_eq!(
            clean_spoken_for_mt("trước đây chúng ta dùng a i một cách bị động", "vie_Latn"),
            "trước đây chúng ta dùng AI một cách bị động"
        );

        // 2. Unambiguous Vietnamese AI discussion phrases (even without domain lock)
        assert_eq!(
            clean_spoken_for_mt("trước khi thảo luận về chủ đề dạy và học ai như thế nào", "vie_Latn"),
            "trước khi thảo luận về chủ đề dạy và học AI như thế nào"
        );
        assert_eq!(
            clean_spoken_for_mt("xác định vai trò phù hợp của ai trong giáo dục", "vie_Latn"),
            "xác định vai trò phù hợp của AI trong giáo dục"
        );
        assert_eq!(
            clean_spoken_for_mt("một người đã nghiên cứu rất là nhiều năm về ai thì anh nghĩ thế nào", "vie_Latn"),
            "một người đã nghiên cứu rất là nhiều năm về AI thì anh nghĩ thế nào"
        );

        // 3. Session-contextual "ai" -> "AI" vs preserving human pronoun "ai"
        assert_eq!(
            clean_spoken_for_mt_with_ctx("những thứ mình đang sử dụng đấy là ai còn bây giờ", "vie_Latn", true),
            "những thứ mình đang sử dụng đấy là AI còn bây giờ"
        );
        // Human pronoun "ai" MUST NEVER be turned into "AI" even inside an AI seminar!
        assert_eq!(
            clean_spoken_for_mt_with_ctx("không ai biết anh ấy yêu ai cũng được", "vie_Latn", true),
            "không ai biết anh ấy yêu ai cũng được"
        );

        // 4. Voice-over consonant-soup garbage ("Enft") stripped while keeping acronyms ("NFT")
        assert_eq!(clean_spoken_for_mt("Enft giới chức giáo dục", "vie_Latn"), "Giới chức giáo dục");
        assert_eq!(clean_spoken_for_mt("Công nghệ NFT và blockchain", "vie_Latn"), "Công nghệ NFT và blockchain");

        // 5. ASR hallucination 3+ repetition loop collapsed (both unpunctuated Whisper & punctuated Moonshine-KO!)
        assert_eq!(
            clean_spoken_for_mt("integration international integration integration integration integration integration", "vie_Latn"),
            "integration international integration"
        );
        assert_eq!(
            clean_spoken_for_mt("그렇죠? 그렇죠. 그렇죠. 그렇죠. 그렇죠. 그렇죠.", "kor_Hang"),
            "그렇죠?"
        );
        assert_eq!(
            clean_spoken_for_mt("chúng ta phát triển từ từ và dần dần", "vie_Latn"),
            "chúng ta phát triển từ từ và dần dần"
        );

        // 6. Spoken Vietnamese 4-digit calendar years & banking "rum tín dụng"
        assert_eq!(
            clean_spoken_for_mt("đặc biệt là năm hai nghìn không trăm linh bảy tăng trưởng rất mạnh", "vie_Latn"),
            "đặc biệt là năm 2007 tăng trưởng rất mạnh"
        );
        assert_eq!(
            clean_spoken_for_mt("giai đoạn năm hai nghìn hai mươi sáu và rum tín dụng", "vie_Latn"),
            "giai đoạn năm 2026 và room tín dụng"
        );
        assert_eq!(
            clean_spoken_for_mt("áp dụng zoom tín dụng và run tín dụng", "vie_Latn"),
            "áp dụng room tín dụng và room tín dụng"
        );
        assert_eq!(
            clean_spoken_for_mt("được những thứ mình đang sử dụng đấy là ai còn bây giờ", "vie_Latn"),
            "được những thứ mình đang sử dụng đấy là AI còn bây giờ"
        );
        assert_eq!(
            clean_spoken_for_mt("chữ y là inter disciclinary là văn hóa hợp tác đa ngành", "vie_Latn"),
            "chữ y là interdisciplinary là văn hóa hợp tác đa ngành"
        );
        assert_eq!(
            clean_spoken_for_mt("từ năm một nghìn chín trăm chín mươi lăm đến năm hai nghìn không trăm mười tám.", "vie_Latn"),
            "từ năm 1995 đến năm 2018."
        );
        // Temporal noun "năm qua" MUST NOT be merged into "2025 qua"
        assert_eq!(
            clean_spoken_for_mt("trong giai đoạn hai nghìn hai mươi năm qua chúng ta phát triển mạnh", "vie_Latn"),
            "trong giai đoạn 2020 năm qua chúng ta phát triển mạnh"
        );
    }

    #[test]
    fn test_normalize_vi_caps_preserves_tinyasr_mixed_case_and_punctuation() {
        let tiny_vi = "Thưa thầy Lê Công Thành, đồ án City Design tại New York áp dụng Nghị định 136 và chứng chỉ HQE năm 2026.";
        assert_eq!(normalize_vi_caps(tiny_vi), tiny_vi);

        let tiny_ai = "Công nghệ a i giúp mô phỏng vi khí hậu và thông gió đối lưu chéo tại Đà Nẵng.";
        assert_eq!(
            normalize_vi_caps(tiny_ai),
            "Công nghệ AI giúp mô phỏng vi khí hậu và thông gió đối lưu chéo tại Đà Nẵng."
        );
    }

    #[test]
    fn test_multilingual_glossary_uses_native_zh_ko_without_english_leaks() {
        let brain = SessionBrain::default();
        let law = "Hợp đồng quy định rõ điều khoản bất khả kháng, quyền sở hữu trí tuệ và giá trị hiện tại ròng.";
        let (zh_pairs, _) = brain.match_academic_terms(law, "vie_Latn", "zho_Hans");
        assert!(zh_pairs.iter().any(|(_, t)| t == "知识产权"), "got {zh_pairs:?}");
        assert!(zh_pairs.iter().any(|(_, t)| t == "净现值"), "got {zh_pairs:?}");
        assert!(!zh_pairs.iter().any(|(_, t)| t.contains("Net Present Value")), "English leaked into ZH: {zh_pairs:?}");

        let ai = "Để tránh hiện tượng quá khớp, nhóm nghiên cứu áp dụng lượng tử hóa mô hình trong mạng học tăng cường.";
        let (ko_pairs, _) = brain.match_academic_terms(ai, "vie_Latn", "kor_Hang");
        assert!(ko_pairs.iter().any(|(_, t)| t == "과적합"), "got {ko_pairs:?}");
        assert!(ko_pairs.iter().any(|(_, t)| t == "강화 학습"), "got {ko_pairs:?}");
    }
}
