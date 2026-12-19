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

pub use contrib::is_strong;

use crate::arbiter::gate1::{self, ProtectHit, ProtectReason};
use crate::assets::Assets;
use crate::config::ScoreConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::{CharContrib, Engine, EngineOut, LineCtx, RegexHit};
use crate::profile::Profile;
use crate::report::Span;

/// 嫌疑行默认阈值（`SUSPECT_THRESHOLD`）。
pub const SUSPECT_THRESHOLD: f32 = 7.0;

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
    /// 候选区间（码点，已过滤 Gate1 保护）。
    pub candidates: Vec<Span>,
    /// Gate1 命中（行级/段级/颜文字/无同音字）。
    pub protected: Vec<ProtectHit>,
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
    /// 是否启用空白族（`WHITESPACE_MATCH_ENABLE`，默认开）。
    pub enable_whitespace: bool,
}

impl Default for ScoreEngine {
    fn default() -> Self {
        Self {
            require_regex: false,
            threshold: SUSPECT_THRESHOLD,
            cfg: ScoreConfig::default(),
            enable_whitespace: true,
        }
    }
}

impl ScoreEngine {
    /// 单行计分（`score_line_detail` 的 Rust 移植）。
    pub fn score_line(&self, ctx: &LineCtx<'_>) -> ScoreOut {
        let cfg = &self.cfg;
        let chars = ctx.chars;
        let n = chars.len();

        // ---- Gate1 行级豁免：整行跳过 ----
        let g1 = gate1::run_gate1(ctx.text, chars);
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

        // ---- 1. 正则族扫描 ----
        let origs: Vec<char> = chars.iter().map(|s| s.orig).collect();
        let mut regex_hits: Vec<RegexHit> = Vec::new();
        families::scan_all(&origs, self.enable_whitespace, &mut regex_hits);

        // ---- 1b. 骨架折叠单遍重扫（命中须覆盖至少一个被折叠位）----
        let folded: Vec<char> = chars.iter().map(|s| s.folded_char()).collect();
        if folded != origs {
            let mut skel: Vec<RegexHit> = Vec::new();
            families::scan_all(&folded, self.enable_whitespace, &mut skel);
            for mut h in skel {
                let s = h.start as usize;
                let e = (h.end as usize).min(n);
                if (s..e).any(|i| chars[i].folded != 0) {
                    h.via_skeleton = true;
                    regex_hits.push(h);
                }
            }
        }

        // ---- 2. region_mask + regions ----
        let mut region_mask = vec![false; n];
        let mut regions: Vec<(usize, usize)> = Vec::new();
        for h in &regex_hits {
            let s = (h.start as usize).min(n);
            let e = (h.end as usize).min(n);
            regions.push((s, e));
            for m in region_mask.iter_mut().take(e).skip(s) {
                *m = true;
            }
        }

        // ---- 3. 字符贡献（每字全行只计一次，正则区间内跳过）----
        let c_out = contrib::char_contributions(chars, &region_mask, cfg);

        // ---- 4. 正则计分 ----
        let mut regex_pts = 0.0f32;
        for h in &regex_hits {
            regex_pts += h.points as f32;
        }

        let char_pts = c_out.char_pts;
        let plain_pts = c_out.plain_pts;
        let punct_pts = c_out.punct_pts;
        let score = regex_pts + char_pts + plain_pts + punct_pts;

        // ---- 5. 候选枚举 + Gate1 候选保护 ----
        let raw_cands = candidates::enumerate_candidates(chars, &regions, &region_mask, cfg);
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
            if let Some(&(_, _, reason)) = span_marks
                .iter()
                .find(|&&(s, e, _)| (cs as u32) < e && (ce as u32) > s)
            {
                protected.push(ProtectHit {
                    start: cs as u32,
                    end: ce as u32,
                    reason,
                });
                continue;
            }
            let has_brand = chars[cs..ce].iter().any(|s| s.cls.contains(Class::BRAND));
            if let Some(reason) = gate1::check_candidate(chars, cs, ce, has_brand) {
                protected.push(ProtectHit {
                    start: cs as u32,
                    end: ce as u32,
                    reason,
                });
            } else {
                let text: String = chars[cs..ce].iter().map(|s| s.orig).collect();
                cand_spans.push(Span::new(cs as u32, ce as u32, text));
            }
        }

        let suspect = if self.require_regex && regex_hits.is_empty() {
            false
        } else {
            score >= self.threshold
        };

        ScoreOut {
            detail: ScoreDetail {
                score,
                regex_hits,
                char_hits: c_out.char_contrib,
                regex_pts,
                char_pts,
                plain_pts,
                punct_pts,
            },
            regions: regions
                .into_iter()
                .map(|(s, e)| {
                    let text: String = chars[s..e].iter().map(|c| c.orig).collect();
                    Span::new(s as u32, e as u32, text)
                })
                .collect(),
            candidates: cand_spans,
            protected,
            suspect,
        }
    }
}

impl Engine for ScoreEngine {
    fn name(&self) -> &'static str {
        "score"
    }

    fn run(&mut self, ctx: &LineCtx<'_>, _assets: &Assets, _profile: &Profile) -> EngineOut {
        let out = self.score_line(ctx);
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
        let out = eng.score_line(&ctx);
        assert!(out.candidates.is_empty(), "干净正文不应有候选");
    }

    #[test]
    fn emoticon_not_suspect_high() {
        let text = "Σ(°△°|||)";
        let sh = Shadow::build(text, &tables());
        let eng = ScoreEngine::default();
        let ctx = line_ctx(text, &sh.chars);
        let out = eng.score_line(&ctx);
        assert!(out.candidates.is_empty(), "颜文字不应有未保护候选");
    }

    #[test]
    fn version_line_no_candidate() {
        let text = "当前版本V1.0.32已发布";
        let sh = Shadow::build(text, &tables());
        let eng = ScoreEngine::default();
        let ctx = line_ctx(text, &sh.chars);
        let out = eng.score_line(&ctx);
        assert!(out.candidates.is_empty(), "版本行不应有未保护候选");
    }
}
