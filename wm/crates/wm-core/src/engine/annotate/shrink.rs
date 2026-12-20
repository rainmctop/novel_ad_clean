//! 14 条有序规则迭代收缩（原文称“12 规则”），命中即 restart，最多 10 轮。
//! 几何、优先级与守卫逐项对照 `ad_scan.py::_edge_word_shrink`。

use crate::assets::Assets;
use crate::config::AnnotateConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{
    is_cjk_text_punct, is_foreign_alpha, is_normal_cjk, is_strong,
};
use crate::engine::score::review::{self, ReviewedSpan};
use crate::profile::Profile;
use crate::trace::Reject;

use super::phrases;
use super::AnnotateCtx;

#[inline]
fn strong_cls(sch: &Sch) -> bool {
    sch.cls.intersects(Class::CORE | Class::SUPP)
}

#[inline]
fn strong(sch: &Sch) -> bool {
    strong_cls(sch) || is_strong(sch)
}

#[inline]
fn adish(sch: &Sch) -> bool {
    strong(sch) || is_foreign_alpha(sch) || sch.orig.is_ascii_alphabetic()
}

#[inline]
fn han_strong_cls(sch: &Sch) -> bool {
    (0x4E00..=0x9FFF).contains(&(sch.orig as u32)) && strong_cls(sch)
}

pub fn shrink(
    chars: &[Sch],
    s: usize,
    e: usize,
    region_mask: &[bool],
    assets: &Assets,
    profile: &Profile,
    cfg: &AnnotateConfig,
) -> (usize, usize) {
    let n = chars.len();
    let mut ns = s;
    let mut ne = e;
    let region = |i: usize| region_mask.get(i).copied().unwrap_or(false);

    for _ in 0..cfg.shrink_rounds_max {
        if ns >= ne {
            break;
        }
        let mut changed = false;

        // A. 常规正常汉字收缩。
        while ne - ns > 1 && is_normal_cjk(&chars[ns]) && !region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 1 && is_normal_cjk(&chars[ne - 1]) && !region(ne - 1) {
            ne -= 1;
            changed = true;
        }

        // B. 边缘中文标点 / 空白剥离。
        while ne - ns > 2 && is_cjk_text_punct(chars[ne - 1].orig) && !region(ne - 1) {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && is_cjk_text_punct(chars[ns].orig) && !region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 2 && chars[ne - 1].orig.is_whitespace() && adish(&chars[ne - 2]) {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && chars[ns].orig.is_whitespace() && adish(&chars[ns + 1]) {
            ns += 1;
            changed = true;
        }
        if changed {
            continue;
        }

        let mut cut = false;

        // C2. 叠字广告头；被保留的外侧字必须在原 span 外。
        if ns >= 2
            && !region(ns)
            && ns - 1 < s
            && strong_cls(&chars[ns])
            && chars[ns - 1].orig == chars[ns].orig
            && ns + 1 < ne
            && !strong(&chars[ns + 1])
            && phrases::contiguous(chars, ns - 2, ns, assets, profile)
        {
            ns += 1;
            cut = true;
        }
        if !cut
            && ne >= 2
            && ne + 3 <= n
            && !region(ne - 1)
            && ne > e
            && strong_cls(&chars[ne - 1])
            && chars[ne].orig == chars[ne - 1].orig
            && ne - 2 >= ns
            && !strong(&chars[ne - 2])
            && phrases::contiguous(chars, ne + 1, ne + 3, assets, profile)
        {
            ne -= 1;
            cut = true;
        }

        // P1L：可信词组以左边缘字结尾。
        if !cut && ns >= 1 && han_strong_cls(&chars[ns]) {
            for k in 2..=phrases::MAX_LEN.min(ns + 1) {
                if phrases::contiguous(chars, ns + 1 - k, ns + 1, assets, profile) {
                    ns += 1;
                    cut = true;
                    break;
                }
            }
        }

        // P1R：可信词组以右边缘字开头。
        if !cut && ne < n && ne > ns && han_strong_cls(&chars[ne - 1]) {
            for k in 2..=phrases::MAX_LEN.min(n - (ne - 1)) {
                if phrases::contiguous(chars, ne - 1, ne - 1 + k, assets, profile) {
                    ne -= 1;
                    cut = true;
                    break;
                }
            }
        }

        // P2R：左外侧前缀 + 右内侧后缀，优先长词组。
        if !cut && ne - ns > 1 {
            'p2r: for len in (2..=phrases::MAX_LEN).rev() {
                for i in 1..len {
                    let j = len - i;
                    if ns < i || j > ne || ne - j <= ns {
                        continue;
                    }
                    if !(ne - j..ne).all(|p| han_strong_cls(&chars[p])) {
                        continue;
                    }
                    if phrases::parts(chars, &[(ns - i, ns), (ne - j, ne)], assets, profile) {
                        ne -= j;
                        cut = true;
                        break 'p2r;
                    }
                }
            }
        }

        // P2L：左内侧前缀 + 右外侧后缀。
        if !cut && ne - ns > 1 {
            'p2l: for len in (2..=phrases::MAX_LEN).rev() {
                for i in 1..len {
                    let j = len - i;
                    if ne + i > n || ns + j >= ne {
                        continue;
                    }
                    if !(ns..ns + j).all(|p| han_strong_cls(&chars[p])) {
                        continue;
                    }
                    if phrases::parts(chars, &[(ns, ns + j), (ne, ne + i)], assets, profile) {
                        ns += j;
                        cut = true;
                        break 'p2l;
                    }
                }
            }
        }

        // P2LR：内侧头 + 内侧尾；切出位置不得覆盖 region。
        if !cut && ne - ns > 2 {
            'p2lr: for len in (2..=phrases::MAX_LEN).rev() {
                for jl in 1..len {
                    let jr = len - jl;
                    if ns + jl + jr >= ne {
                        continue;
                    }
                    if !(ns..ns + jl)
                        .chain(ne - jr..ne)
                        .all(|p| han_strong_cls(&chars[p]))
                        || (ns..ns + jl).chain(ne - jr..ne).any(&region)
                    {
                        continue;
                    }
                    if phrases::parts(chars, &[(ns, ns + jl), (ne - jr, ne)], assets, profile) {
                        ns += jl;
                        ne -= jr;
                        cut = true;
                        break 'p2lr;
                    }
                }
            }
        }

        // P3R：完整词组跨右边缘，窗口必须覆盖锚字。
        if !cut && ns < ne && !region(ne - 1) && han_strong_cls(&chars[ne - 1]) {
            'p3r: for start in ns.max(ne.saturating_sub(phrases::MAX_LEN - 1))..ne {
                for len in 2..=phrases::MAX_LEN {
                    if start + len <= ne - 1 {
                        continue;
                    }
                    if start + len > n {
                        break;
                    }
                    if phrases::contiguous(chars, start, start + len, assets, profile) {
                        cut = true;
                        break 'p3r;
                    }
                }
            }
            if cut {
                ne -= 1;
            }
        }

        // P3L：完整词组跨左边缘，窗口必须覆盖锚字。
        if !cut && ns < ne && !region(ns) && han_strong_cls(&chars[ns]) {
            'p3l: for start in ns.saturating_sub(phrases::MAX_LEN - 1)..=ns {
                for len in 2..=phrases::MAX_LEN {
                    if start + len <= ns {
                        continue;
                    }
                    if start + len > n {
                        break;
                    }
                    if phrases::contiguous(chars, start, start + len, assets, profile) {
                        cut = true;
                        break 'p3l;
                    }
                }
            }
            if cut {
                ns += 1;
            }
        }

        // P4：左外 + 左内 + 右内 + 右外的角组合，优先长词组。
        if !cut {
            'p4: for len in (2..=phrases::MAX_LEN).rev() {
                for j1 in 0..=len {
                    for j2 in 0..=len - j1 {
                        if j1 + j2 == 0 || j1 + j2 > ne - ns {
                            continue;
                        }
                        for i1 in 0..=len - j1 - j2 {
                            let i2 = len - j1 - j2 - i1;
                            if ns < i1 || ne + i2 > n {
                                continue;
                            }
                            let cut_ranges = [(ns, ns + j1), (ne - j2, ne)];
                            let cut_ok = cut_ranges.iter().flat_map(|&(a, b)| a..b).all(|p| {
                                ((0x4E00..=0x9FFF).contains(&(chars[p].orig as u32))
                                    || is_cjk_text_punct(chars[p].orig))
                                    && !region(p)
                            });
                            if !cut_ok {
                                continue;
                            }
                            let ranges =
                                [(ns - i1, ns), (ns, ns + j1), (ne - j2, ne), (ne, ne + i2)];
                            if phrases::parts(chars, &ranges, assets, profile) {
                                ns += j1;
                                ne -= j2;
                                cut = true;
                                break 'p4;
                            }
                        }
                    }
                }
            }
        }

        // C4b：右边缘语法字 + 外侧正常字，二字在常用组词表。
        if !cut
            && ne < n
            && ne > ns
            && matches!(chars[ne - 1].orig, '是' | '一' | '起')
            && is_normal_cjk(&chars[ne])
            && phrases::common_bigram(chars, ne - 1, assets, profile)
        {
            ne -= 1;
            cut = true;
        }

        // C5：边缘叠词整词切割。
        if !cut
            && ns + 1 < ne
            && !region(ns)
            && !region(ns + 1)
            && chars[ns].orig == chars[ns + 1].orig
            && han_strong_cls(&chars[ns])
            && phrases::contiguous(chars, ns, ns + 2, assets, profile)
            && (ns == 0 || is_cjk_text_punct(chars[ns - 1].orig) || is_normal_cjk(&chars[ns - 1]))
        {
            ns += 2;
            cut = true;
        }
        if !cut
            && ne >= ns + 2
            && !region(ne - 1)
            && !region(ne - 2)
            && chars[ne - 1].orig == chars[ne - 2].orig
            && han_strong_cls(&chars[ne - 1])
            && phrases::contiguous(chars, ne - 2, ne, assets, profile)
            && (ne >= n || is_cjk_text_punct(chars[ne].orig) || is_normal_cjk(&chars[ne]))
        {
            ne -= 2;
            cut = true;
        }

        // C4：句首虚词。
        if !cut
            && ns >= 1
            && !region(ns)
            && chars[ns].orig == '是'
            && is_cjk_text_punct(chars[ns - 1].orig)
            && ns + 1 < ne
            && is_normal_cjk(&chars[ns + 1])
        {
            ns += 1;
            cut = true;
        }

        if !cut {
            break;
        }
    }
    (ns, ne)
}

pub fn review(
    chars: &[Sch],
    spans: &[(usize, usize)],
    region_mask: &[bool],
    regions: &[(usize, usize)],
    ctx: AnnotateCtx<'_>,
    rejects_max: usize,
) -> (Vec<ReviewedSpan>, Vec<Reject>) {
    review::review_spans_with(
        chars,
        spans,
        region_mask,
        regions,
        rejects_max,
        ctx.cfg,
        |chars, s, e, mask| shrink(chars, s, e, mask, ctx.assets, ctx.profile, ctx.cfg),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::PhraseTable;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    fn assets_with(phrases: &[&str]) -> Assets {
        Assets {
            phrases: PhraseTable {
                p1: phrases.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn run(text: &str, s: usize, e: usize, assets: &Assets) -> (usize, usize) {
        let sh = Shadow::build(text, &tables());
        let mask = vec![false; sh.chars.len()];
        shrink(
            &sh.chars,
            s,
            e,
            &mask,
            assets,
            &Profile::default(),
            &AnnotateConfig::default(),
        )
    }

    #[test]
    fn p1l_cuts_normal_word_tail() {
        // 灵 是 SUPP；“激灵”为可信词，span 左缘的 灵 应被切出。
        let (s, e) = run("激灵①②③④⑤", 1, 7, &assets_with(&["激灵"]));
        assert_eq!((s, e), (2, 7));
    }

    #[test]
    fn cross_edge_phrase_cut_is_bounded() {
        // 左外“尤” + 左内“其” + 右内“是” = 尤其是。
        let (s, e) = run("尤其是①②③④⑤", 1, 3, &assets_with(&["尤其是"]));
        assert!(s >= 2 && e <= 3, "跨边缘词组字应被切出，得到 [{s},{e})");
    }

    #[test]
    fn c4b_cuts_grammar_char() {
        let (s, e) = run("①②③④⑤一起身", 0, 7, &assets_with(&["起身"]));
        assert_eq!((s, e), (0, 6));
    }
}
