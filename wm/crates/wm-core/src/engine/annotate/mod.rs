//! Annotate 引擎（边界）。**有否决权无发起权**。
//!
//! 当前接入权威后处理：收缩复核、双向扩展、尾吸收、重叠合并与 region 死区兜底。
//! 收缩规则按固定顺序迭代，命中即 restart；完整词组规则见 [`shrink`]。

pub mod expand;
mod phrases;
pub mod shrink;
mod unicode_tables;

use crate::assets::Assets;
use crate::config::AnnotateConfig;
use crate::corpus::shadow::Sch;
use crate::engine::score::review::ReviewedSpan;
use crate::engine::{Engine, EngineOut, LineCtx};
use crate::profile::Profile;
use crate::trace::Reject;

/// Annotate 引擎实现。独立运行没有候选输入，因此不会发起任何区间。
#[derive(Default)]
pub struct AnnotateEngine;

impl Engine for AnnotateEngine {
    fn name(&self) -> &'static str {
        "annotate"
    }

    fn run(&mut self, _ctx: &LineCtx<'_>, _assets: &Assets, _profile: &Profile) -> EngineOut {
        EngineOut::default()
    }
}

/// 边界处理输出：`spans` 已扩展并合并；`rejects` 来自收缩后的强字/长度复核。
pub struct AnnotateOut {
    pub spans: Vec<ReviewedSpan>,
    pub rejects: Vec<Reject>,
}

/// 边界处理共享的只读输入。
#[derive(Clone, Copy)]
pub struct AnnotateCtx<'a> {
    pub assets: &'a Assets,
    pub profile: &'a Profile,
    pub cfg: &'a AnnotateConfig,
}

/// 对 Score 幸存候选执行 annotate；空候选直接返回，不引入全书逐行分配。
pub fn annotate_spans(
    chars: &[Sch],
    candidates: &[(usize, usize)],
    region_mask: &[bool],
    regions: &[(usize, usize)],
    ctx: AnnotateCtx<'_>,
    rejects_max: usize,
) -> AnnotateOut {
    if candidates.is_empty() {
        return AnnotateOut {
            spans: Vec::new(),
            rejects: Vec::new(),
        };
    }

    let AnnotateCtx {
        assets,
        profile,
        cfg,
    } = ctx;

    // 收缩切掉的码点不得被后续扩展/尾吸收回拉。Vec<bool> 为位图存储。
    let shrunk: Vec<(usize, usize)> = candidates
        .iter()
        .map(|&(s, e)| shrink::shrink(chars, s, e, region_mask, assets, profile, cfg))
        .collect();
    let mut no_regrow = vec![false; chars.len()];
    for (&(s, e), &(ns, ne)) in candidates.iter().zip(&shrunk) {
        no_regrow[s..ns].fill(true);
        no_regrow[ne..e].fill(true);
    }

    let (kept, rejects) = crate::engine::score::review::review_pre_shrunk(
        chars,
        candidates,
        &shrunk,
        region_mask,
        regions,
        rejects_max,
        cfg,
    );
    if kept.is_empty() {
        return AnnotateOut {
            spans: Vec::new(),
            rejects,
        };
    }

    // 被切掉/拒绝的候选覆盖的 region 是死区，兜底不得复活。
    let mut dead_regions = vec![false; regions.len()];
    for &(s, e) in candidates {
        let kept_for_candidate = kept.iter().find(|r| r.os == s && r.oe == e);
        for (ri, &(rs, re)) in regions.iter().enumerate() {
            if s <= rs && re <= e {
                let covered = kept_for_candidate.is_some_and(|r| r.ns <= rs && r.ne >= re);
                if !covered {
                    dead_regions[ri] = true;
                }
            }
        }
    }

    let mut expanded: Vec<ReviewedSpan> = kept
        .into_iter()
        .map(|r| {
            let (ns, ne) = expand::expand_span(
                chars,
                r.ns,
                r.ne,
                region_mask,
                &no_regrow,
                AnnotateCtx {
                    assets,
                    profile,
                    cfg,
                },
            );
            ReviewedSpan { ns, ne, ..r }
        })
        .collect();
    merge_overlapping(&mut expanded);

    for (ri, &(rs, re)) in regions.iter().enumerate() {
        if dead_regions[ri] {
            continue;
        }
        if !expanded.iter().any(|r| r.ns <= rs && r.ne >= re) {
            expanded.push(ReviewedSpan {
                ns: rs,
                ne: re,
                os: rs,
                oe: re,
            });
        }
    }
    merge_overlapping(&mut expanded);
    AnnotateOut {
        spans: expanded,
        rejects,
    }
}

fn merge_overlapping(spans: &mut Vec<ReviewedSpan>) {
    spans.sort_by_key(|r| (r.ns, r.ne));
    let mut merged: Vec<ReviewedSpan> = Vec::with_capacity(spans.len());
    for r in spans.drain(..) {
        if let Some(last) = merged.last_mut() {
            if r.ns <= last.ne {
                last.ne = last.ne.max(r.ne);
                continue;
            }
        }
        merged.push(r);
    }
    *spans = merged;
}

/// 收缩规则枚举（顺序即执行序；命中即 restart 回到 A）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShrinkRule {
    AGeneral,
    BPunctSpace,
    C2StackAdHead,
    P1L,
    P1R,
    P2R,
    P2L,
    P2LR,
    P3R,
    P3L,
    P4Corner,
    C4bGrammar,
    C5Redup,
    C4SentenceHead,
}

/// 固定执行序（供实现与测试比对）。
pub const SHRINK_ORDER: [ShrinkRule; 14] = [
    ShrinkRule::AGeneral,
    ShrinkRule::BPunctSpace,
    ShrinkRule::C2StackAdHead,
    ShrinkRule::P1L,
    ShrinkRule::P1R,
    ShrinkRule::P2R,
    ShrinkRule::P2L,
    ShrinkRule::P2LR,
    ShrinkRule::P3R,
    ShrinkRule::P3L,
    ShrinkRule::P4Corner,
    ShrinkRule::C4bGrammar,
    ShrinkRule::C5Redup,
    ShrinkRule::C4SentenceHead,
];
