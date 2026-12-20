//! L3 引擎层。**三引擎正交、不可互替**：
//! - [`decode`]：六轴记号化 + 白名单匹配 + 真值对齐定最短段 + 自举学习（给「真值」）。
//! - [`score`]：正则族 + 字符贡献计分 + 候选枚举 + 保护扣分（给「嫌疑」）。
//! - [`annotate`]：12 规则收缩 + 复核 + 扩展 + 尾吸收 + 强边收束 + 散文岛截断（定「边界」）。

pub mod annotate;
pub mod decode;
pub mod score;

use crate::assets::Assets;
use crate::corpus::shadow::{Class, Sch, Sys};
use crate::profile::Profile;
use crate::report::{MatchKind, Reject, Span};
use crate::trace::Step;

/// 引擎/层身份，用于结构化步骤打标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum EngineId {
    Decode,
    Score,
    Annotate,
    Arbiter,
    Router,
    Corpus,
    Learn,
}

/// 单行上下文。**码点为规范单位**。
pub struct LineCtx<'a> {
    /// 行号（0 基）。
    pub no: u32,
    /// 该行原始文本（不含换行符）。
    pub text: &'a str,
    /// 该行影子字符（与 `text` 码点一一对应）。
    pub chars: &'a [Sch],
    /// 该行首字节在全书中的偏移。
    pub byte_base: u32,
    /// 该行 `Class` OR 签名（供 R1 快速筛选）。
    pub sig: Class,
}

impl<'a> LineCtx<'a> {
    /// 该行码点长度。
    #[inline]
    pub fn len(&self) -> u32 {
        self.chars.len() as u32
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }
}

/// 正则族（Score 用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RegexFamily {
    Brand,
    Lingmeng,
    Qunliao,
    Shoufa,
    Site,
    PinyinDigit,
    Roman,
    Whitespace,
}

/// 正则区间强度（P5.9 S2）：只有 Strong 计入 `strong_ratio` 分子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RegionStrength {
    /// 计入分子：品牌/群聊/首发/站点/带边界拼音/多字符罗马核心。
    Strong,
    /// 不计入：空白、裸 er、裸单字符 I/V。
    Weak,
}

/// 正则命中。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RegexHit {
    pub family: RegexFamily,
    pub start: u32,
    pub end: u32,
    /// 计分（`min(len, SCORE_REGEX_MAX)`）。
    pub points: u8,
    /// 是否由骨架折叠扫描得出（`via` = 骨架折叠）。
    pub via_skeleton: bool,
    /// 区间强度（P5.9 S2；`region_mask` 语义不变，仍用于收缩守卫）。
    pub strength: RegionStrength,
}

/// 字符贡献（按字符全行去重，正则区间内不计）。
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CharContrib {
    pub cp: u32,
    pub cls: Class,
    pub weight: f32,
}

/// 解码命中（真值）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DecodeHit {
    pub start: u32,
    pub end: u32,
    pub value: u64,
    pub kind: MatchKind,
    pub sys: Sys,
}

/// 引擎共享证据容器。
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    pub regex_hits: Vec<RegexHit>,
    pub char_contrib: Vec<CharContrib>,
    pub decode: Vec<DecodeHit>,
    /// 被保护、永不删除的区间。
    pub protected: Vec<Span>,
}

impl Evidence {
    /// 某码点是否落在任一带 lookaround 语义的正则命中区间内。
    #[inline]
    pub fn in_regex(&self, cp: u32) -> bool {
        self.regex_hits.iter().any(|h| cp >= h.start && cp < h.end)
    }
}

/// 单引擎产出。
#[derive(Default)]
pub struct EngineOut {
    /// 候选区间（码点下标）。
    pub candidates: Vec<Span>,
    pub evidence: Evidence,
    /// 被否决的候选及原因。
    pub rejects: Vec<Reject>,
    /// 增量步骤（可审计）。
    pub steps: Vec<Step>,
}

/// 引擎契约。
pub trait Engine {
    fn name(&self) -> &'static str;
    fn run(&mut self, ctx: &LineCtx<'_>, assets: &Assets, profile: &Profile) -> EngineOut;
}
