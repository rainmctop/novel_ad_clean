//! Score 引擎（嫌疑）。
//!
//! 做：正则族（8 族，每命中计分上限 3）+ 字符贡献计分（按字符全行去重）+ 候选枚举 + 保护扣分。
//! **不做**：决定边界、执行删除。
//!
//! 铁律：`is_strong` 只认 Unicode `No`/`Nl` 或显式数字码区；`Sm`/`So` 一律不算强字符
//! （使颜文字/音符/几何图形天然 0 分）。骨架折叠**单遍折叠后扫一次**，禁止 64 变体枚举。
//!
//! 本模块为 `ad_scan.py::score_line_detail()` 的**唯一移植实现**：main 与后续 API 共用。

pub mod candidates;
pub mod contrib;
pub mod families;
pub mod review;

pub use contrib::is_strong;

use std::cell::RefCell;
use std::collections::HashSet;

use crate::arbiter::gate1::{self, ProtectHit, ProtectReason};
use crate::assets::Assets;
use crate::config::{AnnotateConfig, ScoreConfig};
use crate::corpus::shadow::{Class, Sch};
use crate::engine::{CharContrib, Engine, EngineOut, LineCtx, RegexHit};
use crate::profile::Profile;
use crate::report::{Span, Tier};
use crate::trace::Reject;

/// 嫌疑行默认阈值（`SUSPECT_THRESHOLD`）。
pub const SUSPECT_THRESHOLD: f32 = 7.0;

/// 被拒片段记录上限（`REJECTS_MAX`）。
pub const REJECTS_MAX: usize = 64;

/// 计分明细（对外 DTO）。
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScoreDetail {
    pub score: f32,
    pub regex_hits: Vec<RegexHit>,
    pub char_hits: Vec<CharContrib>,
    pub regex_pts: f32,
    pub char_pts: f32,
    pub plain_pts: f32,
    pub punct_pts: f32,
}

/// 单行计分结果（对外 DTO）。
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScoreOut {
    pub detail: ScoreDetail,
    /// 正则命中区间（码点）。
    pub regions: Vec<Span>,
    /// 候选枚举全量（**仅诊断，不设门禁**）。
    pub raw_candidates: Vec<Span>,
    /// Gate1 候选保护后的幸存候选（复核前，兼容旧语义）。
    pub candidates: Vec<Span>,
    /// 复核 + 加固闸门后的最终片段（**门禁指标**）。
    pub final_spans: Vec<Span>,
    /// 复核通过但加固闸门判 `Tier::C` 的片段数（**诊断**，不入 `final_spans`）。
    pub tier_c_count: u32,
    /// Gate1 命中（行级/段级/颜文字/无同音字）。
    pub protected: Vec<ProtectHit>,
    /// 复核否决记录（诊断）。
    pub rejects: Vec<Reject>,
    /// 是否嫌疑行。
    pub suspect: bool,
}

/// Score 引擎实现。
pub struct ScoreEngine {
    /// Clean 模式：必须命中正则方可产出。
    pub require_regex: bool,
    /// 分数阈值（随模式变化）。
    pub threshold: f32,
    /// 计分配置。
    pub cfg: ScoreConfig,
    /// 边界配置。
    pub annotate_cfg: AnnotateConfig,
    /// 是否启用空白族（`WHITESPACE_MATCH_ENABLE`，默认开）。
    pub enable_whitespace: bool,
    /// 白名单群号（§2.3 A 分支）；默认空 → A 分支恒 false，只靠 B/C 分支。
    pub whitelist: HashSet<String>,
    /// Pass A 与正式扫描共享的计分缓存；正式处理到该行时取走，避免双扫。
    basic_cache: RefCell<Vec<Option<BasicScore>>>,
    family_scratch: RefCell<families::FamilyScratch>,
    candidate_scratch: RefCell<candidates::CandidateScratch>,
}

impl Default for ScoreEngine {
    fn default() -> Self {
        Self {
            require_regex: false,
            threshold: SUSPECT_THRESHOLD,
            cfg: ScoreConfig::default(),
            annotate_cfg: AnnotateConfig::default(),
            enable_whitespace: true,
            whitelist: HashSet::new(),
            basic_cache: RefCell::new(Vec::new()),
            family_scratch: RefCell::new(families::FamilyScratch::default()),
            candidate_scratch: RefCell::new(candidates::CandidateScratch::default()),
        }
    }
}

pub(crate) struct BasicScore {
    pub detail: ScoreDetail,
    pub regions: Vec<(usize, usize)>,
    pub region_mask: Vec<bool>,
    pub strong_total: u32,
    pub foreign_total: u32,
}

/// 唯一计分实现；Pass A 与候选管线共用，禁止复制第二套权重/正则逻辑。
pub(crate) fn score_basic(
    chars: &[Sch],
    sig: Class,
    cfg: &ScoreConfig,
    enable_whitespace: bool,
    totals: Option<(u32, u32)>,
    scratch: &mut families::FamilyScratch,
) -> BasicScore {
    let n = chars.len();
    let (strong_total, foreign_total) = totals.unwrap_or_else(|| {
        chars.iter().fold((0u32, 0u32), |(strong, foreign), sch| {
            (
                strong + u32::from(sch.cls.contains(Class::STRONG)),
                foreign + u32::from(sch.cls.contains(Class::FOREIGN)),
            )
        })
    });
    let mut regex_hits: Vec<RegexHit> = Vec::new();
    families::scan_all_with_scratch(chars, false, enable_whitespace, &mut regex_hits, scratch);

    if sig.contains(Class::EXOTIC) && chars.iter().any(|s| s.folded != 0) {
        let mut skel: Vec<RegexHit> = Vec::new();
        families::scan_all_with_scratch(chars, true, enable_whitespace, &mut skel, scratch);
        for mut h in skel {
            let s = h.start as usize;
            let e = (h.end as usize).min(n);
            if (s..e).any(|i| chars[i].folded != 0) {
                h.via_skeleton = true;
                regex_hits.push(h);
            }
        }
    }

    let mut region_mask = if regex_hits.is_empty() {
        Vec::new()
    } else {
        vec![false; n]
    };
    let mut regions: Vec<(usize, usize)> = Vec::new();
    for h in &regex_hits {
        let s = (h.start as usize).min(n);
        let e = (h.end as usize).min(n);
        regions.push((s, e));
        for m in region_mask.iter_mut().take(e).skip(s) {
            *m = true;
        }
    }

    let contribution_classes = Class::STRONG | Class::PLAIN_NUMERAL | Class::EDGE_PUNCT;
    let has_contribution = if sig.is_empty() && !chars.is_empty() {
        chars
            .iter()
            .any(|sch| sch.cls.intersects(contribution_classes))
    } else {
        sig.intersects(contribution_classes)
    };
    let c_out = if has_contribution {
        contrib::char_contributions(chars, &region_mask, cfg)
    } else {
        contrib::ContribOut::default()
    };
    let regex_pts = regex_hits.iter().map(|h| h.points as f32).sum();
    let score = regex_pts + c_out.char_pts + c_out.plain_pts + c_out.punct_pts;
    BasicScore {
        detail: ScoreDetail {
            score,
            regex_hits,
            char_hits: c_out.char_contrib,
            regex_pts,
            char_pts: c_out.char_pts,
            plain_pts: c_out.plain_pts,
            punct_pts: c_out.punct_pts,
        },
        regions,
        region_mask,
        strong_total,
        foreign_total,
    }
}

impl ScoreEngine {
    pub(crate) fn with_basic<R>(
        &self,
        ctx: &LineCtx<'_>,
        totals: (u32, u32),
        f: impl FnOnce(&BasicScore) -> R,
    ) -> R {
        let idx = ctx.no as usize;
        let mut cache = self.basic_cache.borrow_mut();
        if cache.len() <= idx {
            cache.resize_with(idx + 1, || None);
        }
        if cache[idx].is_none() {
            cache[idx] = Some(score_basic(
                ctx.chars,
                ctx.sig,
                &self.cfg,
                self.enable_whitespace,
                Some(totals),
                &mut self.family_scratch.borrow_mut(),
            ));
        }
        f(cache[idx].as_ref().expect("basic score inserted"))
    }

    fn take_basic(&self, ctx: &LineCtx<'_>) -> BasicScore {
        let idx = ctx.no as usize;
        if let Some(basic) = self
            .basic_cache
            .borrow_mut()
            .get_mut(idx)
            .and_then(Option::take)
        {
            return basic;
        }
        score_basic(
            ctx.chars,
            ctx.sig,
            &self.cfg,
            self.enable_whitespace,
            None,
            &mut self.family_scratch.borrow_mut(),
        )
    }

    /// 单行计分（`score_line_detail` 的 Rust 移植）。
    pub fn score_line(&self, ctx: &LineCtx<'_>, assets: &Assets, profile: &Profile) -> ScoreOut {
        let cfg = &self.cfg;
        let chars = ctx.chars;
        let n = chars.len();

        // ---- Gate1 行级豁免：整行跳过 ----
        let g1 = gate1::run_gate1_with_sig(ctx.text, chars, ctx.sig);
        if g1.line_exempt {
            let mut protected = vec![ProtectHit {
                start: 0,
                end: n as u32,
                reason: ProtectReason::LineExempt,
            }];
            protected.extend(g1.protected);
            return ScoreOut {
                protected,
                suspect: false,
                ..Default::default()
            };
        }

        let basic = self.take_basic(ctx);
        let score = basic.detail.score;
        let has_regex = !basic.detail.regex_hits.is_empty();
        let BasicScore {
            detail,
            regions,
            region_mask,
            strong_total,
            foreign_total,
        } = basic;

        // ---- 5. 候选枚举 + Gate1 候选保护 ----
        let raw_cands = candidates::enumerate_candidates_with_scratch(
            chars,
            &regions,
            &region_mask,
            cfg,
            strong_total,
            foreign_total,
            &mut self.candidate_scratch.borrow_mut(),
        );
        let raw_candidate_spans: Vec<Span> = raw_cands
            .iter()
            .map(|&(s, e)| span_of(chars, s as usize, e as usize))
            .collect();
        // 段级保护标记（(start, end, reason)），用于候选重叠判定。
        let span_marks: Vec<(u32, u32, ProtectReason)> = g1
            .protected
            .iter()
            .map(|h| (h.start, h.end, h.reason))
            .collect();
        let mut protected: Vec<ProtectHit> = g1.protected;
        let mut cand_spans: Vec<Span> = Vec::new();
        for (cs, ce) in raw_cands {
            let (cs, ce) = (cs as usize, ce as usize);
            if cs >= ce {
                continue;
            }
            // 候选与段级保护区间重叠 → 保护。
            //
            // 例外（P2.5 修复 B）：`PureAscii` 命中仅表示「区间内嵌有一段纯 ASCII 串」，
            // 而真实水印常把拼音/罗马嵌入 CJK 同音字流（如 `令斯IX祁san司` 的 `san`）。
            // 若候选**自身**已有足量水印证据（CJK 同音字 ≥3 或品牌锚点），则不得被
            // 内嵌的纯 ASCII 子串整体否决，应交最小复核 + 加固闸门裁决。
            let homo = gate1::cjk_homophone_count(chars, cs, ce);
            let has_brand = chars[cs..ce].iter().any(|s| s.cls.contains(Class::BRAND));
            let veto_reason = if homo == 0 && !has_brand {
                Some(ProtectReason::NoCjkHomophone)
            } else {
                span_marks
                    .iter()
                    .find(|&&(s, e, reason)| {
                        (cs as u32) < e
                            && (ce as u32) > s
                            && !(reason == ProtectReason::PureAscii && (homo >= 3 || has_brand))
                    })
                    .map(|&(_, _, reason)| reason)
            };
            if let Some(reason) = veto_reason {
                protected.push(ProtectHit {
                    start: cs as u32,
                    end: ce as u32,
                    reason,
                });
                continue;
            }
            cand_spans.push(span_of(chars, cs, ce));
        }

        // ---- 5b. Annotate：收缩复核 → 扩展/尾吸收 → 合并/region 兜底 ----
        let survivor_pairs: Vec<(usize, usize)> = cand_spans
            .iter()
            .map(|s| (s.start as usize, s.end as usize))
            .collect();
        let annotated = crate::engine::annotate::annotate_spans(
            chars,
            &survivor_pairs,
            &region_mask,
            &regions,
            crate::engine::annotate::AnnotateCtx {
                assets,
                profile,
                cfg: &self.annotate_cfg,
            },
            REJECTS_MAX,
        );
        let kept = annotated.spans;
        let rejects = annotated.rejects;

        // ---- 5c. 候选级保护 + 加固闸门（§2.3）----
        let mut final_spans: Vec<Span> = Vec::with_capacity(kept.len());
        let mut tier_c_count: u32 = 0;
        for r in &kept {
            let has_brand = chars[r.ns..r.ne]
                .iter()
                .any(|s| s.cls.contains(Class::BRAND));
            if let Some(reason) = gate1::check_candidate(chars, r.ns, r.ne, has_brand) {
                protected.push(ProtectHit {
                    start: r.ns as u32,
                    end: r.ne as u32,
                    reason,
                });
                continue;
            }
            // 能到这里即已从 Gate1 候选保护与 `check_candidate` 幸存，满足 C 分支的
            // `!protected`；不得再把已豁免的内部 PureAscii 子区间当作整段保护。
            let (tier, _sig) = review::gate(chars, r.ns, r.ne, &self.whitelist);
            if matches!(tier, Tier::A | Tier::B) {
                final_spans.push(span_of(chars, r.ns, r.ne));
            } else {
                // 其余（Tier::C）：降为人工队列，不计入 final_spans。
                tier_c_count += 1;
            }
        }

        let suspect = if self.require_regex && !has_regex {
            false
        } else {
            score >= self.threshold
        };

        ScoreOut {
            detail,
            regions: regions
                .into_iter()
                .map(|(s, e)| span_of(chars, s, e))
                .collect(),
            raw_candidates: raw_candidate_spans,
            candidates: cand_spans,
            final_spans,
            tier_c_count,
            protected: gate1::merge_maximal(protected),
            rejects,
            suspect,
        }
    }
}

impl Engine for ScoreEngine {
    fn name(&self) -> &'static str {
        "score"
    }

    fn run(&mut self, ctx: &LineCtx<'_>, assets: &Assets, profile: &Profile) -> EngineOut {
        let out = self.score_line(ctx, assets, profile);
        let mut eo = EngineOut {
            candidates: out.candidates,
            ..Default::default()
        };
        eo.evidence.regex_hits = out.detail.regex_hits;
        eo.evidence.char_contrib = out.detail.char_hits;
        eo.evidence.protected = out
            .protected
            .iter()
            .map(|p| {
                let s = p.start as usize;
                let e = (p.end as usize).min(ctx.chars.len());
                let text: String = ctx.chars[s..e].iter().map(|c| c.orig).collect();
                Span::new(p.start, p.end, text)
            })
            .collect();
        eo
    }
}

/// 计分辅助：某字符是否为「强字符」（`Sch` 版）。
#[inline]
pub fn is_strong_sch(sch: &Sch) -> bool {
    contrib::is_strong(sch)
}

/// 构造码点区间 `[s, e)` 的 [`Span`]（携带原文）。
#[inline]
fn span_of(chars: &[Sch], s: usize, e: usize) -> Span {
    let text: String = chars[s..e].iter().map(|c| c.orig).collect();
    Span::new(s as u32, e as u32, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    fn line_ctx<'a>(text: &'a str, chars: &'a [Sch]) -> LineCtx<'a> {
        LineCtx {
            no: 0,
            text,
            chars,
            byte_base: 0,
            sig: Class::NONE,
        }
    }

    #[test]
    fn clean_line_no_candidate() {
        let text = "少年林夜独自踏上了寻找身世之谜的旅途";
        let sh = Shadow::build(text, &tables());
        let eng = ScoreEngine::default();
        let ctx = line_ctx(text, &sh.chars);
        let out = eng.score_line(&ctx, &Assets::default(), &Profile::default());
        assert!(out.candidates.is_empty(), "干净正文不应有候选");
    }

    #[test]
    fn emoticon_not_suspect_high() {
        let text = "Σ(°△°|||)";
        let sh = Shadow::build(text, &tables());
        let eng = ScoreEngine::default();
        let ctx = line_ctx(text, &sh.chars);
        let out = eng.score_line(&ctx, &Assets::default(), &Profile::default());
        assert!(out.candidates.is_empty(), "颜文字不应有未保护候选");
    }

    #[test]
    fn version_line_no_candidate() {
        let text = "当前版本V1.0.32已发布";
        let sh = Shadow::build(text, &tables());
        let eng = ScoreEngine::default();
        let ctx = line_ctx(text, &sh.chars);
        let out = eng.score_line(&ctx, &Assets::default(), &Profile::default());
        assert!(out.candidates.is_empty(), "版本行不应有未保护候选");
    }

    #[test]
    fn segment_zero_homophone_is_rejected_before_review() {
        let text = "①②③④⑤⑥⑦⑧";
        let sh = Shadow::build(text, &tables());
        let out = ScoreEngine::default().score_line(
            &line_ctx(text, &sh.chars),
            &Assets::default(),
            &Profile::default(),
        );
        assert!(out.final_spans.is_empty());
        assert!(out
            .protected
            .iter()
            .any(|p| { p.reason == ProtectReason::NoCjkHomophone && p.start == 0 && p.end == 8 }));
        for (i, a) in out.protected.iter().enumerate() {
            for b in out.protected.iter().skip(i + 1) {
                assert!(
                    !(a.start <= b.start && a.end >= b.end || b.start <= a.start && b.end >= a.end),
                    "保护区间不得互相包含: {a:?} / {b:?}"
                );
            }
        }
    }
}
