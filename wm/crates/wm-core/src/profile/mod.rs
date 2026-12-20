//! L1 画像层：Pass A 产出 [`Profile`]，决定路由与调权。

pub mod cohesion;
pub mod pass_a;

pub use cohesion::Cohesion;

use std::collections::HashSet;

/// 运行模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RunMode {
    Clean,
    Standard,
    Dense,
    Technical,
}

/// 全书画像。
#[derive(Clone, Debug)]
pub struct Profile {
    pub mode: RunMode,
    /// 注入密度。
    pub density: f32,
    /// 周期强度（行号差分众数占比）。
    pub period_ratio: f32,
    /// 品牌锚点族。
    pub brand_set: Vec<String>,
    /// 编码字母表（出现过的强字符码点）。
    pub encoded_alphabet: HashSet<u32>,
    pub ascii_ratio: f32,
    pub emoticon_ratio: f32,
    pub tech_symbol_ratio: f32,
    /// 群号谱（本书记录的群号候选；学习侧按书隔离）。
    pub group_spectrum: Vec<u64>,
    pub cohesion: Cohesion,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            mode: RunMode::Standard,
            density: 0.0,
            period_ratio: 0.0,
            brand_set: Vec::new(),
            encoded_alphabet: HashSet::new(),
            ascii_ratio: 0.0,
            emoticon_ratio: 0.0,
            tech_symbol_ratio: 0.0,
            group_spectrum: Vec::new(),
            cohesion: Cohesion::default(),
        }
    }
}

/// 报告用摘要（可序列化，供宿主展示）。
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ProfileSummary {
    pub mode_name: String,
    pub density: f32,
    pub period_ratio: f32,
    pub ascii_ratio: f32,
    pub brand_count: u32,
    pub group_count: u32,
}
