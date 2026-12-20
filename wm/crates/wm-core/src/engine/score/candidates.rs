//! 候选枚举：双阈值 + 整数占比比较 + 贪心不重叠。
//!
//! 照抄 ad_scan `find_ad_spans` 的枚举段（不含收缩/扩展/尾吸收/合并——那是 Annotate 的工作）。
//! 占比比较全程整数乘法：`ws * 10 >= wl * ratio_x10`。

use crate::config::ScoreConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{
    is_cutoff, is_edge_punct, is_foreign_alpha, is_normal_cjk, is_strong,
};

/// `eff_len`：连续空白折叠为 1 后的长度（照抄 ad_scan `re.sub(r"\s+", " ", s)` 的长度）。
///
/// 注：枚举热路径改为**增量维护**，此函数仅保留供测试/诊断。
#[cfg(test)]
#[inline]
fn eff_len(chars: &[Sch], start: usize, end: usize) -> usize {
    let mut len = 0usize;
    let mut prev_ws = false;
    for sch in &chars[start..end] {
        let ws = sch.orig.is_whitespace();
        if ws {
            if !prev_ws {
                len += 1;
            }
        } else {
            len += 1;
        }
        prev_ws = ws;
    }
    len
}

/// 计算 `(ad_flags, edge_flags)`（照抄 ad_scan `find_ad_spans` 的判定链）。
///
/// 判定链**严格按序**：
/// 1 `is_strong(c) || i∈region` → ad=true, edge=true
/// 2 `is_normal_cjk(c)` → edge=false（普通汉字不作边缘锚点）
/// 3 `c ∈ EDGE_PUNCT` → edge=true
/// 4 `c ∈ ZERO_WIDTH || category(c)=="Cf"` → edge=true
/// 5 `c.is_ascii_digit() || is_foreign_alpha(c)` → edge=true
/// 6 `c.is_ascii_alphabetic()` → edge=true
/// 7 else → edge=false
pub(crate) fn edge_ad_flags(chars: &[Sch], region_mask: &[bool]) -> (Vec<bool>, Vec<bool>) {
    let n = chars.len();
    let mut ad_flags = vec![false; n];
    let mut edge_flags = vec![false; n];
    for i in 0..n {
        let sch = &chars[i];
        if is_strong(sch) || *region_mask.get(i).unwrap_or(&false) {
            ad_flags[i] = true;
            edge_flags[i] = true;
        } else if is_normal_cjk(sch) {
            // edge_flags stays false
        } else if is_edge_punct(sch.orig)
            || sch.cls.contains(Class::INVISIBLE)
            || sch.orig.is_ascii_digit()
            || is_foreign_alpha(sch)
            || sch.orig.is_ascii_alphabetic()
        {
            // 步骤 3/4/5/6：边缘标点、隐形、数字/外文、ASCII 字母 → 边缘锚点。
            edge_flags[i] = true;
        }
    }
    (ad_flags, edge_flags)
}

/// 比较 `ws²/wl`，不做整数除法以免不同密度被并列。
fn compare_density(
    a: &(usize, usize, u32, usize),
    b: &(usize, usize, u32, usize),
) -> std::cmp::Ordering {
    match (a.3 == 0, b.3 == 0) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        (false, false) => {
            let a_sq = a.2 as u64 * a.2 as u64;
            let b_sq = b.2 as u64 * b.2 as u64;
            (b_sq * a.3 as u64).cmp(&(a_sq * b.3 as u64))
        }
    }
}

/// 枚举候选区间（码点下标）。
///
/// 返回 `Vec<(start, end)>`，已排序：贪心不重叠 + 未覆盖正则区追加。
///
/// 性能：`edge_flags` 单遍预建；`ws`（强字）/`foreign_cnt`/`region_cnt` 在内层随 `e`
/// **增量维护**，省去 3 条 O(n) 前缀和数组与 `ad_flags` 数组。
#[derive(Default)]
pub(crate) struct CandidateScratch {
    flags: Vec<u8>,
    next_ad: Vec<u32>,
}

pub fn enumerate_candidates(
    chars: &[Sch],
    regions: &[(usize, usize)],
    region_mask: &[bool],
    cfg: &ScoreConfig,
) -> Vec<(u32, u32)> {
    let (strong_total, foreign_total) =
        chars.iter().fold((0u32, 0u32), |(strong, foreign), sch| {
            (
                strong + u32::from(is_strong(sch)),
                foreign + u32::from(is_foreign_alpha(sch)),
            )
        });
    enumerate_candidates_with_scratch(
        chars,
        regions,
        region_mask,
        cfg,
        strong_total,
        foreign_total,
        &mut CandidateScratch::default(),
    )
}

pub(crate) fn enumerate_candidates_with_scratch(
    chars: &[Sch],
    regions: &[(usize, usize)],
    region_mask: &[bool],
    cfg: &ScoreConfig,
    strong_total: u32,
    foreign_total: u32,
    scratch: &mut CandidateScratch,
) -> Vec<(u32, u32)> {
    if region_mask.is_empty() {
        enumerate_candidates_impl::<false>(
            chars,
            regions,
            region_mask,
            cfg,
            strong_total,
            foreign_total,
            scratch,
        )
    } else {
        enumerate_candidates_impl::<true>(
            chars,
            regions,
            region_mask,
            cfg,
            strong_total,
            foreign_total,
            scratch,
        )
    }
}

fn enumerate_candidates_impl<const HAS_REGION: bool>(
    chars: &[Sch],
    regions: &[(usize, usize)],
    region_mask: &[bool],
    cfg: &ScoreConfig,
    strong_total: u32,
    foreign_total: u32,
    scratch: &mut CandidateScratch,
) -> Vec<(u32, u32)> {
    let n = chars.len();
    if n < 2 {
        return vec![];
    }

    let covered = |i: usize| HAS_REGION && *region_mask.get(i).unwrap_or(&false);
    if regions.is_empty()
        && (strong_total < cfg.special_min_strong
            || (strong_total < cfg.plain_min_strong && foreign_total < 3))
        && !region_mask.iter().any(|&covered| covered)
    {
        return vec![];
    }

    // ---- 单遍预建每字判定标志（O(n)），供内外层 O(1) 消费（语义等价）----
    // 内层枚举原为 O(n·span_max) 次谓词调用（`is_strong` 尤重），此处折叠为一次。
    const STRONG: u8 = 1 << 0;
    const FOREIGN: u8 = 1 << 1;
    const WEAK: u8 = 1 << 2;
    const CUTOFF: u8 = 1 << 3;
    const EDGE: u8 = 1 << 4;
    scratch.flags.clear();
    scratch.flags.resize(n, 0);
    let flags = &mut scratch.flags;
    for (i, sch) in chars.iter().enumerate() {
        let is_nk = is_normal_cjk(sch);
        let is_strong_c = is_strong(sch);
        let is_foreign = is_foreign_alpha(sch);
        let edge = if is_strong_c || covered(i) {
            true
        } else if is_nk {
            false
        } else {
            is_edge_punct(sch.orig)
                || sch.cls.contains(Class::INVISIBLE)
                || sch.orig.is_ascii_digit()
                || is_foreign
                || sch.orig.is_ascii_alphabetic()
        };
        let mut f = 0u8;
        if is_strong_c {
            f |= STRONG;
        }
        if is_foreign {
            f |= FOREIGN;
        }
        if is_nk || sch.cls.contains(Class::CJK_TEXT_PUNCT) {
            f |= WEAK;
        }
        if is_cutoff(sch) {
            f |= CUTOFF;
        }
        if edge {
            f |= EDGE;
        }
        flags[i] = f;
    }
    // ---- 枚举 ----
    let span_max = cfg.span_max as usize;
    let global_max_len = (cfg.special_max_len.max(cfg.plain_max_len)) as usize;
    // 整数占比：ratio * 10（0.3→3, 0.2→2）
    let special_ratio_x10 = (cfg.special_min_ratio * 10.0) as u32;
    let plain_ratio_x10 = (cfg.plain_min_ratio * 10.0) as u32;
    // 最小强字数（`min_ws`）恒 ≥1，故「窗口内无广告字符（强字符或正则覆盖）」的起点
    // 不可能产出候选。预建 `next_ad` 单遍 O(n) 以剪掉这些起点（语义等价，仅省算）。
    scratch.next_ad.clear();
    scratch.next_ad.resize(n + 1, n as u32);
    let next_ad = &mut scratch.next_ad;
    for i in (0..n).rev() {
        next_ad[i] = if flags[i] & STRONG != 0 || covered(i) {
            i as u32
        } else {
            next_ad[i + 1]
        };
    }

    // (start, end, ws, wl)
    let mut cands: Vec<(usize, usize, u32, usize)> = Vec::new();

    for s in 0..n {
        if flags[s] & EDGE == 0 {
            continue;
        }
        let end_bound = n.min(s + span_max);
        if next_ad[s] as usize >= end_bound {
            continue;
        }
        let mut weak_run = 0u32;
        // 增量维护 `eff_len(s, e)`（连续空白折叠为 1）与区间计数。
        let mut wl = 0usize;
        let mut prev_ws = false;
        let mut ws = 0u32;
        let mut foreign_cnt = 0u32;
        let mut region_cnt = 0u32;
        for e in (s + 1)..=end_bound {
            let idx = e - 1;
            if flags[idx] & CUTOFF != 0 {
                break;
            }
            let sch = &chars[idx];
            let ws_char = sch.cls.contains(Class::WHITESPACE);
            if !ws_char || !prev_ws {
                wl += 1;
            }
            prev_ws = ws_char;

            // 区间计数增量（覆盖字符 `idx`）
            if flags[idx] & STRONG != 0 || covered(idx) {
                ws += 1;
            }
            if flags[idx] & FOREIGN != 0 {
                foreign_cnt += 1;
            }
            if covered(idx) {
                region_cnt += 1;
            }

            if flags[idx] & WEAK != 0 {
                weak_run += 1;
                if weak_run >= cfg.weak_run_break {
                    break;
                }
            } else {
                weak_run = 0;
            }

            if e - s < 2 {
                continue;
            }
            if flags[idx] & EDGE == 0 {
                continue;
            }

            if wl > global_max_len {
                break;
            }

            let has_regex = region_cnt > 0;

            let (min_len, min_ws, ratio_x10) = if has_regex || foreign_cnt >= 3 {
                (
                    cfg.special_min_len as usize,
                    cfg.special_min_strong,
                    special_ratio_x10,
                )
            } else {
                (
                    cfg.plain_min_len as usize,
                    cfg.plain_min_strong,
                    plain_ratio_x10,
                )
            };

            // 对应 max_len 检查
            let max_len = if has_regex || foreign_cnt >= 3 {
                cfg.special_max_len as usize
            } else {
                cfg.plain_max_len as usize
            };
            if wl > max_len {
                break;
            }
            if wl < min_len {
                continue;
            }

            // 整数占比比较：ws * 10 >= wl * ratio_x10
            if ws >= min_ws && ws * 10 >= (wl as u32) * ratio_x10 {
                cands.push((s, e, ws, wl));
            }
        }
    }

    // ---- 排序：ws 降序 → ws²/wl 降序 → 起点升序 ----
    cands.sort_by(|a, b| {
        b.2.cmp(&a.2)
            .then_with(|| compare_density(a, b))
            .then_with(|| a.0.cmp(&b.0))
    });

    // ---- 贪心不重叠 ----
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for &(s, e, _, _) in &cands {
        if !spans.iter().any(|&(ps, pe)| s < pe && e > ps) {
            spans.push((s, e));
        }
    }

    // ---- 未被候选覆盖的正则区追加 ----
    for &(rs, re) in regions {
        if !spans.iter().any(|&(s, e)| s <= rs && e >= re) {
            spans.push((rs, re));
        }
    }

    spans
        .into_iter()
        .map(|(s, e)| (s as u32, e as u32))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    #[test]
    fn clean_line_no_candidates() {
        let t = tables();
        let text = "少年林夜独自踏上了寻找身世之谜的旅途";
        let sh = Shadow::build(text, &t);
        let mask = vec![false; sh.chars.len()];
        let cands = enumerate_candidates(&sh.chars, &[], &mask, &ScoreConfig::default());
        assert!(cands.is_empty(), "干净正文不应有候选");
    }

    #[test]
    fn density_sort_does_not_floor_ratio() {
        let a = (0, 10, 5, 10); // 25/10 = 2.5
        let b = (5, 14, 5, 9); // 25/9 ≈ 2.78，整数除法会错误并列
        assert_eq!(compare_density(&a, &b), std::cmp::Ordering::Greater);
        assert_eq!(compare_density(&b, &a), std::cmp::Ordering::Less);
    }

    #[test]
    fn watermark_dense_produces_candidate() {
        let t = tables();
        // 8 个 CORE 同音字（吴/巴/拔/令/异/起/气/奇）→ 普通阈值（wl≥8, ws≥3, 占比≥0.3）
        let text = "吴巴拔令异起气奇";
        let sh = Shadow::build(text, &t);
        let mask = vec![false; sh.chars.len()];
        let cands = enumerate_candidates(&sh.chars, &[], &mask, &ScoreConfig::default());
        assert!(!cands.is_empty(), "密集同音水印应产出候选");
    }

    /// H2：`、`(U+3001) 与 `”`(U+201D) 不在 `EDGE_PUNCT`（不作边缘锚点），`,` 在。
    #[test]
    fn h2_edge_flags_punct_partition() {
        let t = tables();
        let text = "\u{3001}\u{201d},"; // 、(U+3001) ”(U+201D) ASCII逗号
        let sh = Shadow::build(text, &t);
        let mask = vec![false; sh.chars.len()];
        let (_ad, edge) = edge_ad_flags(&sh.chars, &mask);
        assert!(!edge[0], "、 不应为边缘锚点");
        assert!(!edge[1], "” 不应为边缘锚点");
        assert!(edge[2], ", 应为边缘锚点");
    }
}
