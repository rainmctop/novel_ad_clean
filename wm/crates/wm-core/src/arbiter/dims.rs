//! 六维基础判据。权重与阈值集中于 [`crate::config::ArbiterConfig`]。

use crate::engine::{Evidence, LineCtx};
use crate::report::Span;

use super::{DimId, Dimension};

/// D1 语义连贯：trigram 流畅度 DP，`argmax logP(prefix)+logP(suffix)`，Witten-Bell 平滑；
/// 搜索范围候选 ±6，`O(n·12)`；硬约束——D5 命中的对齐槽位必须落在最终区间内。
#[derive(Default)]
pub struct D1Semantic;

impl Dimension for D1Semantic {
    fn id(&self) -> DimId {
        DimId::D1
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: trigram DP")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        false
    }
}

/// D2 语用意图：句法框架（致谢/系统名/日期/计量/公式/日文/称谓/物品计数）→ 命中即硬否决。
#[derive(Default)]
pub struct D2Pragmatic;

impl Dimension for D2Pragmatic {
    fn id(&self) -> DimId {
        DimId::D2
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: 句法框架匹配")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        todo!("P4: 命中即 veto=true（硬否决）")
    }
}

/// D3 韵律分布：周期强度 / 连续段占比 / 字面一致率 / 解码一致率。
/// `水印残骸 = 周期高 ∧ 连续低 ∧ 字面异`；`正文符号 = 连续高 ∨ 字面一致高`。
#[derive(Default)]
pub struct D3Rhythm;

impl Dimension for D3Rhythm {
    fn id(&self) -> DimId {
        DimId::D3
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: 周期/连续/字面/解码一致性")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        false
    }
}

/// D4 字符拓扑：Unicode 块跳跃度 / 类别交替率 / 增补平面占比 / 折叠碰撞度。
#[derive(Default)]
pub struct D4Topology;

impl Dimension for D4Topology {
    fn id(&self) -> DimId {
        DimId::D4
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: 块跳跃/交替率/增补占比/折叠碰撞")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        false
    }
}

/// D5 解码真值：白名单命中类型；命中即短路 A。
#[derive(Default)]
pub struct D5Truth;

impl Dimension for D5Truth {
    fn id(&self) -> DimId {
        DimId::D5
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: Exact/Subseq/Repair 命中 → 短路 A")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        false
    }
}

/// D6 形态句法：词组精确匹配（P1/P2/P3/P4）。
#[derive(Default)]
pub struct D6Morph;

impl Dimension for D6Morph {
    fn id(&self) -> DimId {
        DimId::D6
    }
    fn score(&self, _span: &Span, _ctx: &LineCtx<'_>, _ev: &Evidence) -> f32 {
        todo!("P4: 词组表精确匹配")
    }
    fn veto(&self, _span: &Span, _ctx: &LineCtx<'_>) -> bool {
        false
    }
}
