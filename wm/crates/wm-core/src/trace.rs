//! 结构化观测：`Step`（增量步骤）与 `Reject`（否决记录）全量保留，可审计。
//! 热路径**不打日志**，仅携带结构化数据由宿主决定如何呈现。

use crate::engine::EngineId;

/// 步骤种类：覆盖各层的关键动作，便于按 pass 回放/比对。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum StepKind {
    // L0 corpus
    Detect,
    Invisible,
    Fold,
    BmpClass,
    Signature,
    // L3 decode
    Tokenize,
    DecodeExact,
    DecodeSubseq,
    DecodeRepair,
    Bootstrap,
    // L3 score
    RegexHit,
    CharScore,
    CandidateEnum,
    Protect,
    // L3 annotate
    Shrink,
    Review,
    Expand,
    TailAbsorb,
    BoundarySnap,
    IslandCut,
    // L4 router/arbiter
    Route,
    Arbitrate,
    // L5 produce
    Collect,
    Rebuild,
    Cleanup,
    Learn,
    Report,
}

/// 单个增量步骤。区间为**码点下标**。
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    pub engine: EngineId,
    pub kind: StepKind,
    pub start: u32,
    pub end: u32,
    pub note: Option<String>,
}

impl Step {
    pub fn new(engine: EngineId, kind: StepKind, start: u32, end: u32) -> Self {
        Self {
            engine,
            kind,
            start,
            end,
            note: None,
        }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// 否决原因分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RejectReason {
    /// 强字数不足（复核或保护扣分后）。
    LowStrong,
    /// 收缩后长度低于 `min_keep`。
    TooShort,
    /// 命中文档级硬否决（D2/保护清单）。
    Vetoed,
    /// 命中保护模式（版本号/计量/日期/公式/颜文字括号对…）。
    Protected,
    /// 位于已丢弃 span 的正则区（dead region，不复活）。
    DeadRegion,
    /// 无可用边界锚点（如仅常用同音字/标准数词）。
    NoAnchor,
    /// 语义/语用判定为正常正文。
    NonWatermark,
    /// 凝聚度判定为正常搭配。
    Cohesion,
    /// 散文岛截断导致候选落空。
    Island,
    /// 扩展被 `no_regrow` 或词组一致性拦截。
    Regrow,
    /// 触及跨度/迭代上限。
    Limit,
}

/// 否决记录。区间为**码点下标**。
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Reject {
    pub start: u32,
    pub end: u32,
    pub reason: RejectReason,
    pub detail: Option<String>,
}

impl Reject {
    pub fn new(start: u32, end: u32, reason: RejectReason) -> Self {
        Self {
            start,
            end,
            reason,
            detail: None,
        }
    }
}
