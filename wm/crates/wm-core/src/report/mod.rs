//! L5 产出层 DTO：引擎/仲裁结果的**对外数据契约**。宿主只消费 DTO，不含判定逻辑。

use crate::profile::ProfileSummary;
pub use crate::trace::{Reject, Step};

/// 输出区间。**码点下标**，`text` 为对应子串（冗余携带便于宿主直接渲染）。
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

impl Span {
    pub fn new(start: u32, end: u32, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
        }
    }

    /// 跨度（码点数）。
    pub fn len(&self) -> u32 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

/// 候选唯一标识（用于宿主逐条决策与撤销栈）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ItemId(pub u32);

/// 匹配类型（Decode 真值）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MatchKind {
    /// 白名单精确命中。
    Exact,
    /// 子序列命中（诱饵 ≤ 上限）。
    Subseq,
    /// 修复命中（等长汉明 ≤ 上限，或缺 1 位子序列）。
    Repair,
}

/// 分级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Tier {
    /// D5 真值 + 复核通过 + 长度≥8：自动删。
    A,
    /// 有正则证据 + 达标 + 复核通过：默认勾选。
    B,
    /// 仅字符撞分 / Repair / 擦线：人工逐条。
    C,
    /// 任一硬否决：永不删，仅记录。
    P,
    /// 不进产出。
    Skip,
}

/// 单条候选的对外描述。
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ItemDto {
    pub id: ItemId,
    pub line: u32,
    pub span: Span,
    pub tier: Tier,
    pub votes: [f32; 6],
    pub sum: f32,
    /// 解码真值（若有）。
    pub decoded: Option<String>,
    pub match_kind: Option<MatchKind>,
    /// 增量步骤（可审计）。
    pub steps: Vec<Step>,
    /// 前后各 20 字上下文（前, 后）。
    pub context: (String, String),
}

/// 全书报告。
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ReportDto {
    pub items: Vec<ItemDto>,
    pub rejects: Vec<Reject>,
    /// 被保护、永不删除的区间。
    pub protected: Vec<Span>,
    pub profile: ProfileSummary,
    /// 仅本次新增的学习增量（非历史全量）。
    pub learn_delta: LearnDelta,
    pub stats: Stats,
}

/// 学习增量：只列**本次新增**（初始快照差集）。
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LearnDelta {
    /// 新增可信群号。
    pub new_groups: Vec<u64>,
    /// 新增字形观察（字符 → 数字值）。
    pub new_glyphs: Vec<(char, u8)>,
}

/// 运行统计。
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stats {
    /// 全书码点数。
    pub total_cp: u64,
    pub total_lines: u64,
    /// 隐形字符清除计数。
    pub invisible_removed: u64,
    /// 各分级命中数 [A,B,C,P,Skip]。
    pub tier_counts: [u64; 5],
    /// 删除总码点数。
    pub removed_cp: u64,
    /// 用时（微秒），由宿主上报。
    pub elapsed_us: u64,
}
