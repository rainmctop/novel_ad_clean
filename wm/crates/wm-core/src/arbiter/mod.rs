//! L4 仲裁层：六维（D1..D6）+ 加权投票 + 冲突裁决 → 分级 A/B/C/P。
//!
//! 元规则：否定优先。任一维 -1 需另一维 +1 抵消；两维 -1 直接 Skip。
//! 冲突裁决优先级：D3>D5、D4>D5、D1>D5、D6>D3。

pub mod dims;
pub mod gate1;

use crate::engine::{Evidence, LineCtx};
use crate::profile::Profile;
use crate::report::{Span, Tier};

/// 维度标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DimId {
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
}

/// 仲裁结论。
#[derive(Clone, Debug)]
pub struct Verdict {
    pub tier: Tier,
    pub sum: f32,
    /// 六维投票 [D1..D6]。
    pub votes: [f32; 6],
    /// 命中硬否决的维度。
    pub veto_by: Option<DimId>,
}

/// 维度契约。`score ∈ [-1,1]`；`veto` 为硬否决。
pub trait Dimension {
    fn id(&self) -> DimId;
    fn score(&self, span: &Span, ctx: &LineCtx<'_>, ev: &Evidence) -> f32;
    fn veto(&self, span: &Span, ctx: &LineCtx<'_>) -> bool;
}

/// 仲裁器契约。
pub trait Arbiter {
    fn judge(&mut self, ctx: &LineCtx<'_>, span: Span, ev: &Evidence, profile: &Profile)
        -> Verdict;
}

/// 默认仲裁器：组合六维，按 [`crate::config::ArbiterConfig`] 调权。
pub struct ArbiterImpl {
    pub dims: Vec<Box<dyn Dimension>>,
}

impl Arbiter for ArbiterImpl {
    fn judge(
        &mut self,
        _ctx: &LineCtx<'_>,
        _span: Span,
        _ev: &Evidence,
        _profile: &Profile,
    ) -> Verdict {
        todo!("P4: 六维评分 + 元规则 + 冲突裁决 + 分级")
    }
}
