//! 候选枚举：双阈值 + 整数占比比较 + 贪心不重叠。
//!
//! 照抄 ad_scan `find_ad_spans` 的枚举段（不含收缩/扩展/尾吸收/合并——那是 Annotate 的工作）。
//! 占比比较全程整数乘法：`ws * 10 >= wl * ratio_x10`。

use crate::config::ScoreConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{
    is_cjk_text_punct, is_cutoff, is_edge_punct, is_foreign_alpha, is_normal_cjk, is_strong,
};

/// `eff_len`：连续空白折叠为 1 后的长度（照抄 ad_scan `re.sub(r"\s+", " ", s)` 的长度）。
#[inline]
fn eff_len(chars: &[Sch], start: usize, end: usize) -> usize {
    let mut len = 0usize;
    let mut prev_ws = false;
    for i in start..end {
        let ws = chars[i].orig.is_whitespace();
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

/// 枚举候选区间（码点下标）。
///
/// 返回 `Vec<(start, end)>`，已排序：贪心不重叠 + 未覆盖正则区追加。
pub fn enumerate_candidates(
    chars: &[Sch],
    regions: &[(usize, usize)],
    region_mask: &[bool],
    cfg: &ScoreConfig,
) -> Vec<(u32, u32)> {
    let n = chars.len();
    if n < 2 {
        return vec![];
    }

    // ---- 构建 ad_flags / edge_flags ----
    let mut ad_flags = vec![false; n];
    let mut edge_flags = vec![false; n];
    for i in 0..n {
        let sch = &chars[i];
        if is_strong(sch) || *region_mask.get(i).unwrap_or(&false) {
            ad_flags[i] = true;
            edge_flags[i] = true;
        } else if is_normal_cjk(sch) {
            // edge_flags stays false
        } else if is_edge_punct(sch.orig) {
            edge_flags[i] = true;
        } else if sch.cls.contains(Class::INVISIBLE) {
            edge_flags[i] = true;
        } else if sch.orig.is_ascii_digit() || is_foreign_alpha(sch) {
            edge_flags[i] = true;
        } else if sch.orig.is_ascii_alphabetic() {
            edge_flags[i] = true;
        }
    }

    // ---- 前缀和 ----
    let mut ad_prefix = vec![0u32; n + 1];
    let mut foreign_prefix = vec![0u32; n + 1];
    for i in 0..n {
        ad_prefix[i + 1] = ad_prefix[i] + u32::from(ad_flags[i]);
        foreign_prefix[i + 1] = foreign_prefix[i] + u32::from(is_foreign_alpha(&chars[i]));
    }

    // ---- 枚举 ----
    let span_max = cfg.span_max as usize;
    let global_max_len = (cfg.special_max_len.max(cfg.plain_max_len)) as usize;
    // 整数占比：ratio * 10（0.3→3, 0.2→2）
    let special_ratio_x10 = (cfg.special_min_ratio * 10.0) as u32;
    let plain_ratio_x10 = (cfg.plain_min_ratio * 10.0) as u32;

    // (start, end, ws, wl)
    let mut cands: Vec<(usize, usize, u32, usize)> = Vec::new();

    for s in 0..n {
        if !edge_flags[s] {
            continue;
        }
        let mut weak_run = 0u32;
        let end_bound = n.min(s + span_max);
        for e in (s + 1)..=end_bound {
            let sch = &chars[e - 1];
            if is_cutoff(sch) {
                break;
            }
            let is_weak = is_normal_cjk(sch) || is_cjk_text_punct(sch.orig);
            if is_weak {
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
            if !edge_flags[e - 1] {
                continue;
            }

            let wl = eff_len(chars, s, e);
            if wl > global_max_len {
                break;
            }

            let has_regex = regions.iter().any(|&(rs, re)| s < re && e > rs);
            let foreign_cnt = foreign_prefix[e] - foreign_prefix[s];
            let ws = ad_prefix[e] - ad_prefix[s];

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
        b.2.cmp(&a.2).then_with(|| {
            // ws²/wl 降序（避免浮点：交叉乘法 a²*b_wl vs b²*a_wl）
            let a_sq_wl = if a.3 > 0 {
                (a.2 as u64 * a.2 as u64) / a.3 as u64
            } else {
                0
            };
            let b_sq_wl = if b.3 > 0 {
                (b.2 as u64 * b.2 as u64) / b.3 as u64
            } else {
                0
            };
            b_sq_wl.cmp(&a_sq_wl)
        }).then_with(|| a.0.cmp(&b.0))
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
    fn watermark_dense_produces_candidate() {
        let t = tables();
        // 8 个 CORE 同音字（吴/巴/拔/令/异/起/气/奇）→ 普通阈值（wl≥8, ws≥3, 占比≥0.3）
        let text = "吴巴拔令异起气奇";
        let sh = Shadow::build(text, &t);
        let mask = vec![false; sh.chars.len()];
        let cands = enumerate_candidates(&sh.chars, &[], &mask, &ScoreConfig::default());
        assert!(!cands.is_empty(), "密集同音水印应产出候选");
    }
}
