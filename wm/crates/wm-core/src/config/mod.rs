//! 分层配置：**所有魔数集中于此**，禁止散落字面量。
//!
//! 覆盖顺序：`default → TOML → env → CLI`（后者覆盖前者）。P0 仅定义结构与默认值，
//! 具体解析见 [`Config::apply_toml`] / [`Config::apply_env`]（P1 起实现）。

use crate::error::Result;

/// 顶层配置聚合。
#[derive(Clone, Debug, Default)]
pub struct Config {
    pub corpus: CorpusConfig,
    pub profile: ProfileConfig,
    pub decode: DecodeConfig,
    pub score: ScoreConfig,
    pub annotate: AnnotateConfig,
    pub arbiter: ArbiterConfig,
    pub router: RouterConfig,
    pub learn: LearnConfig,
    pub perf: PerfConfig,
}

impl Config {
    /// 从内置默认 TOML 装载。
    pub fn from_default_file() -> Result<Self> {
        todo!("P1: 读取内置 default.toml")
    }

    /// 叠加 TOML 层。
    pub fn apply_toml(&mut self, _toml: &str) -> Result<()> {
        todo!("P1: TOML 解析（核心零依赖，需自研极小解析或转入 serde feature）")
    }

    /// 叠加环境变量层（如 `WM_SCORE__SPAN_MAX`）。
    pub fn apply_env(&mut self) -> Result<()> {
        todo!("P1: 环境变量覆盖")
    }
}

/// L0 语料层。
#[derive(Clone, Debug)]
pub struct CorpusConfig {
    /// 是否执行隐形字符清除（唯一允许的全局改写）。
    pub strip_invisible: bool,
    /// 非法 UTF-8 是否硬失败（必须 true，禁止静默丢字）。
    pub reject_invalid_utf8: bool,
    /// 零宽/隐形码点区间（半开区间 `[lo, hi]`，含端点），供 L0 判定与清除。
    /// 默认取自 [`crate::corpus::invisible::INVISIBLE_RANGES`]，禁止在别处再写死字面量。
    pub zero_width_ranges: Vec<(u32, u32)>,
    /// 是否启用折叠影子（同形归一）。关闭时影子串 `folded == orig`。
    pub fold_enabled: bool,
}

impl Default for CorpusConfig {
    fn default() -> Self {
        Self {
            strip_invisible: true,
            reject_invalid_utf8: true,
            zero_width_ranges: crate::corpus::invisible::INVISIBLE_RANGES.to_vec(),
            fold_enabled: true,
        }
    }
}

/// L1 画像层（Pass A）。
#[derive(Clone, Debug)]
pub struct ProfileConfig {
    /// 采样行数（0 表示全量）。
    pub sample_lines: u32,
    /// Clean 模式密度上限。
    pub density_clean_max: f32,
    /// Dense 模式密度下限。
    pub density_dense_min: f32,
    /// Dense 触发的周期占比阈值。
    pub period_ratio_dense: f32,
    /// Technical 触发的 ASCII 浓度阈值。
    pub ascii_ratio_technical: f32,
    /// 凝聚度倍数因子（整数比较 `freq*total >= factor*cnt_a*cnt_b`）。
    pub cohesion_factor: u32,
    /// 凝聚度最小共现频次。
    pub cohesion_freq_min: u32,
    /// 正则命中区间向外扩多少不计入凝聚度统计（防污染）。
    pub cohesion_regex_guard: u32,
}

impl Default for ProfileConfig {
    fn default() -> Self {
        Self {
            sample_lines: 0,
            density_clean_max: 0.001,
            density_dense_min: 0.05,
            period_ratio_dense: 0.6,
            ascii_ratio_technical: 0.15,
            cohesion_factor: 20,
            cohesion_freq_min: 3,
            cohesion_regex_guard: 1,
        }
    }
}

/// L3 Decode 引擎。
#[derive(Clone, Debug)]
pub struct DecodeConfig {
    /// Subseq 允许的诱饵位数上限。
    pub subseq_decoy_max: u32,
    /// Repair 汉明距离上限（等长）。
    pub repair_hamming_max: u32,
    /// 自举聚类计数达到该值方可进可信集。
    pub trust_min_count: u32,
    /// 字形观察转正所需次数。
    pub glyph_promote_count: u32,
}

impl Default for DecodeConfig {
    fn default() -> Self {
        Self {
            subseq_decoy_max: 3,
            repair_hamming_max: 1,
            trust_min_count: 2,
            glyph_promote_count: 2,
        }
    }
}

/// L3 Score 引擎。
#[derive(Clone, Debug)]
pub struct ScoreConfig {
    // 字符贡献权重与上限
    pub strong_core: f32,
    /// 补充强字计分权重。S2 固定为 0：SUPP 只进 `is_strong`（候选枚举），不计分。
    pub strong_supp: f32,
    pub strong_other: f32,
    pub digit_weight: f32,
    pub digit_kind_cap: u32,
    pub punct_weight: f32,
    pub punct_cap: u32,
    // 正则族每命中计分上限
    pub regex_family_cap: u32,
    // 候选枚举：双阈值
    pub special_min_len: u32,
    pub special_max_len: u32,
    pub special_min_strong: u32,
    pub special_min_ratio: f32,
    pub plain_min_len: u32,
    pub plain_max_len: u32,
    pub plain_min_strong: u32,
    pub plain_min_ratio: f32,
    /// 跨度硬上限。
    pub span_max: u32,
    /// 连续弱字符达到该数量即 break。
    pub weak_run_break: u32,
}

impl Default for ScoreConfig {
    fn default() -> Self {
        Self {
            strong_core: 1.0,
            strong_supp: 0.0,
            strong_other: 1.0,
            digit_weight: 0.5,
            digit_kind_cap: 3,
            punct_weight: 0.1,
            punct_cap: 5,
            regex_family_cap: 3,
            special_min_len: 4,
            special_max_len: 29,
            special_min_strong: 1,
            special_min_ratio: 0.2,
            plain_min_len: 8,
            plain_max_len: 26,
            plain_min_strong: 3,
            plain_min_ratio: 0.3,
            span_max: 40,
            weak_run_break: 3,
        }
    }
}

/// L3 Annotate 引擎。
#[derive(Clone, Debug)]
pub struct AnnotateConfig {
    /// 12 规则迭代收缩轮数上限。
    pub shrink_rounds_max: u32,
    /// 非特殊 span 复核所需最少强字数。
    pub review_min_strong: u32,
    /// `min_keep`：有正则证据 / 无正则。
    pub min_keep_regex: u32,
    pub min_keep_plain: u32,
    /// 扩展每侧上限。
    pub expand_side_max: u32,
    /// 尾吸收每侧上限。
    pub tail_absorb_side_max: u32,
    /// 散文岛（连续未知汉字）截断阈值。
    pub island_min_run: u32,
    /// P4 角组合拼词长度区间。
    pub p4_min_len: u32,
    pub p4_max_len: u32,
}

impl Default for AnnotateConfig {
    fn default() -> Self {
        Self {
            shrink_rounds_max: 10,
            review_min_strong: 3,
            min_keep_regex: 2,
            min_keep_plain: 5,
            expand_side_max: 2,
            tail_absorb_side_max: 8,
            island_min_run: 3,
            p4_min_len: 2,
            p4_max_len: 6,
        }
    }
}

/// L4 仲裁层。
#[derive(Clone, Debug)]
pub struct ArbiterConfig {
    /// D1..D6 基础权重。
    pub weights: [f32; 6],
    /// 抵消 -1 所需的 +1 数量（元规则：否定优先）。
    pub veto_offset: f32,
    /// 两维 -1 直接 Skip。
    pub skip_two_neg: bool,
    /// 分级阈值：加权和 ≥ `tier_a` → A 级（自动删）。
    pub tier_a: f32,
    /// 加权和 ≥ `tier_b` → B 级（默认勾选）。
    pub tier_b: f32,
    /// 加权和 ≥ `tier_c` → C 级（人工逐条）；否则 Skip。
    pub tier_c: f32,
}

impl Default for ArbiterConfig {
    fn default() -> Self {
        Self {
            weights: [1.0, 1.0, 0.3, 0.2, 1.0, 0.4],
            veto_offset: 1.0,
            skip_two_neg: true,
            tier_a: 0.70,
            tier_b: 0.45,
            tier_c: 0.20,
        }
    }
}

/// L2 路由层。
#[derive(Clone, Debug)]
pub struct RouterConfig {
    /// Technical 模式下 PLAIN_CAP。
    pub plain_cap_technical: u32,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            plain_cap_technical: 2,
        }
    }
}

/// L5 学习层。
#[derive(Clone, Debug)]
pub struct LearnConfig {
    /// 汉明距离聚类阈值。
    pub hamming_max: u32,
    /// 是否允许跨书共享默认库（恒为 false）。
    pub shared_default_db: bool,
}

impl Default for LearnConfig {
    fn default() -> Self {
        Self {
            hamming_max: 1,
            shared_default_db: false,
        }
    }
}

/// 性能目标与预算。
#[derive(Clone, Debug)]
pub struct PerfConfig {
    /// 233 万字 native 单线程目标（ms）。
    pub target_native_ms: u32,
    /// WASM 目标（ms）。
    pub target_wasm_ms: u32,
    /// 峰值内存 ≤ 文本倍数。
    pub mem_factor: f32,
}

impl Default for PerfConfig {
    fn default() -> Self {
        Self {
            target_native_ms: 100,
            target_wasm_ms: 150,
            mem_factor: 3.0,
        }
    }
}
