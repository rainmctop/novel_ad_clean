//! `find_ad_spans` 后处理 2：双向扩展与尾吸收。
//! 直接消费 [`Sch`]，不构造逐行 `Vec<char>` 或匹配用 `String`。

use crate::assets::Assets;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{is_cutoff, is_edge_punct, is_foreign_alpha, is_strong};
use crate::profile::Profile;

use super::phrases;
use super::unicode_tables::{is_format, is_symbol};
use super::AnnotateCtx;

#[inline]
fn is_zero_width(c: char) -> bool {
    matches!(
        c,
        '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{2060}' | '\u{feff}'
    )
}

#[inline]
fn is_no_expand_punct(c: char) -> bool {
    matches!(
        c,
        '!' | '！'
            | ','
            | '，'
            | '.'
            | '。'
            | '?'
            | '？'
            | ';'
            | '；'
            | '\''
            | '"'
            | '‘'
            | '’'
            | '“'
            | '”'
    )
}

#[inline]
fn is_expand_punct(c: char) -> bool {
    (is_edge_punct(c) && !is_no_expand_punct(c)) || matches!(c, '^' | '&' | '|' | '\\' | '`')
}

#[inline]
fn is_dol(sch: &Sch) -> bool {
    sch.orig.is_ascii_alphanumeric() || is_foreign_alpha(sch)
}

#[inline]
fn is_absorbable(sch: &Sch) -> bool {
    is_dol(sch) || is_zero_width(sch.orig) || is_format(sch.orig)
}

#[inline]
fn is_expandable(sch: &Sch) -> bool {
    let c = sch.orig;
    c.is_ascii_alphabetic()
        || is_zero_width(c)
        || is_expand_punct(c)
        || is_strong(sch)
        || is_foreign_alpha(sch)
        || is_format(c)
        || is_symbol(c)
}

#[inline]
fn is_strong_cls(sch: &Sch) -> bool {
    sch.cls.intersects(Class::CORE | Class::SUPP)
}

fn expand_block_left(chars: &[Sch], ns: usize, assets: &Assets, profile: &Profile) -> bool {
    for k in 2..=phrases::MAX_LEN.min(ns) {
        if phrases::contiguous(chars, ns - k, ns, assets, profile) {
            return true;
        }
    }
    false
}

fn expand_block_right(chars: &[Sch], ne: usize, assets: &Assets, profile: &Profile) -> bool {
    for k in 2..=phrases::MAX_LEN.min(chars.len() - ne) {
        if phrases::contiguous(chars, ne, ne + k, assets, profile) {
            return true;
        }
    }
    false
}

fn edge_bigram_expand_block(
    ch: &Sch,
    inner: &Sch,
    bigram_start: usize,
    chars: &[Sch],
    assets: &Assets,
    profile: &Profile,
) -> bool {
    is_strong_cls(ch)
        && !is_strong(inner)
        && !is_strong_cls(inner)
        && phrases::common_bigram(chars, bigram_start, assets, profile)
}

/// 单个复核幸存 span 的双向扩展 + 尾吸收。
pub fn expand_span(
    chars: &[Sch],
    mut ns: usize,
    mut ne: usize,
    region_mask: &[bool],
    no_regrow: &[bool],
    ctx: AnnotateCtx<'_>,
) -> (usize, usize) {
    let AnnotateCtx {
        assets,
        profile,
        cfg,
    } = ctx;
    let n = chars.len();
    let in_region = |i: usize| region_mask.get(i).copied().unwrap_or(false);
    let blocked = |i: usize| no_regrow.get(i).copied().unwrap_or(false);

    for _ in 0..cfg.expand_side_max {
        if ns == 0 || is_cutoff(&chars[ns - 1]) {
            break;
        }
        let ch = &chars[ns - 1];
        if in_region(ns - 1) {
            ns -= 1;
            continue;
        }
        if blocked(ns - 1) || expand_block_left(chars, ns, assets, profile) {
            break;
        }
        if is_dol(ch) {
            if ns >= 2 && is_dol(&chars[ns - 2]) {
                break;
            }
            ns -= 1;
            continue;
        }
        if is_no_expand_punct(ch.orig) {
            if ns >= 2 && !is_cutoff(&chars[ns - 2]) {
                let next = &chars[ns - 2];
                if in_region(ns - 2) || is_expandable(next) {
                    if is_dol(next) && !in_region(ns - 2) && ns >= 3 && is_dol(&chars[ns - 3]) {
                        break;
                    }
                    ns -= 2;
                    continue;
                }
            }
            break;
        }
        if is_expandable(ch) {
            if is_strong_cls(ch)
                && ns < ne
                && edge_bigram_expand_block(ch, &chars[ns], ns - 1, chars, assets, profile)
            {
                break;
            }
            ns -= 1;
        } else {
            break;
        }
    }

    for _ in 0..cfg.expand_side_max {
        if ne >= n || is_cutoff(&chars[ne]) {
            break;
        }
        let ch = &chars[ne];
        if in_region(ne) {
            ne += 1;
            continue;
        }
        if blocked(ne) || expand_block_right(chars, ne, assets, profile) {
            break;
        }
        if is_dol(ch) {
            if ne + 1 < n && is_dol(&chars[ne + 1]) {
                break;
            }
            ne += 1;
            continue;
        }
        if is_no_expand_punct(ch.orig) {
            if ne + 1 < n && !is_cutoff(&chars[ne + 1]) {
                let next = &chars[ne + 1];
                if in_region(ne + 1) || is_expandable(next) {
                    if is_dol(next) && !in_region(ne + 1) && ne + 2 < n && is_dol(&chars[ne + 2]) {
                        break;
                    }
                    ne += 2;
                    continue;
                }
            }
            break;
        }
        if is_expandable(ch) {
            if is_strong_cls(ch)
                && ne > ns
                && edge_bigram_expand_block(ch, &chars[ne - 1], ne - 1, chars, assets, profile)
            {
                break;
            }
            ne += 1;
        } else {
            break;
        }
    }

    ns = absorb_left(chars, ns, no_regrow, cfg.tail_absorb_side_max as usize);
    ne = absorb_right(chars, ne, no_regrow, cfg.tail_absorb_side_max as usize);
    (ns, ne)
}

fn absorb_right(chars: &[Sch], ne: usize, no_regrow: &[bool], cap: usize) -> usize {
    let n = chars.len();
    let mut i = ne;
    let mut pulled = 0usize;
    while pulled < cap && i < n {
        let sch = &chars[i];
        if sch.orig.is_whitespace() {
            let mut j = i + 1;
            while j < n && chars[j].orig.is_whitespace() {
                j += 1;
            }
            if j < n
                && is_absorbable(&chars[j])
                && !is_cutoff(&chars[j])
                && !no_regrow.get(j).copied().unwrap_or(false)
            {
                pulled += 1;
                i = j;
                continue;
            }
            break;
        }
        if is_absorbable(sch) && !is_cutoff(sch) && !no_regrow.get(i).copied().unwrap_or(false) {
            pulled += 1;
            i += 1;
            continue;
        }
        break;
    }
    i
}

fn absorb_left(chars: &[Sch], ns: usize, no_regrow: &[bool], cap: usize) -> usize {
    let mut i = ns;
    let mut pulled = 0usize;
    while pulled < cap && i > 0 {
        let sch = &chars[i - 1];
        if sch.orig.is_whitespace() {
            let mut j = i - 1;
            while j > 0 && chars[j - 1].orig.is_whitespace() {
                j -= 1;
            }
            if j > 0
                && is_absorbable(&chars[j - 1])
                && !is_cutoff(&chars[j - 1])
                && !no_regrow.get(j - 1).copied().unwrap_or(false)
            {
                pulled += 1;
                i = j;
                continue;
            }
            break;
        }
        if is_absorbable(sch) && !is_cutoff(sch) && !no_regrow.get(i - 1).copied().unwrap_or(false)
        {
            pulled += 1;
            i -= 1;
            continue;
        }
        break;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AnnotateConfig;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;
    use crate::engine::score::contrib::is_normal_cjk;

    fn build(text: &str) -> Vec<Sch> {
        Shadow::build(text, &tables()).chars
    }

    #[test]
    fn expands_punct_and_absorbs_ascii_run() {
        let chars = build("甲(吴斯)abc");
        let assets = Assets::default();
        let cfg = AnnotateConfig::default();
        let mask = vec![false; chars.len()];
        let (s, e) = expand_span(
            &chars,
            2,
            4,
            &mask,
            &mask,
            AnnotateCtx {
                assets: &assets,
                profile: &Profile::default(),
                cfg: &cfg,
            },
        );
        assert_eq!(
            (&chars[s..e].iter().map(|c| c.orig).collect::<String>()),
            "(吴斯)abc"
        );
    }

    #[test]
    fn no_regrow_and_double_dol_stop_expansion() {
        let chars = build("abc吴斯");
        let assets = Assets::default();
        let cfg = AnnotateConfig {
            tail_absorb_side_max: 0,
            ..Default::default()
        };
        let mask = vec![false; chars.len()];
        let (s, _) = expand_span(
            &chars,
            3,
            5,
            &mask,
            &mask,
            AnnotateCtx {
                assets: &assets,
                profile: &Profile::default(),
                cfg: &cfg,
            },
        );
        assert_eq!(s, 3, "连续两个字母数字不得由普通左扩展回拉");
        let mut blocked = vec![false; chars.len()];
        blocked[2] = true;
        let (s, _) = expand_span(
            &chars,
            3,
            5,
            &mask,
            &blocked,
            AnnotateCtx {
                assets: &assets,
                profile: &Profile::default(),
                cfg: &cfg,
            },
        );
        assert_eq!(s, 3);
    }

    #[test]
    fn left_expansion_can_take_punct_then_strong_cjk() {
        let chars = build("  箘(二)韭");
        let mask = vec![false; chars.len()];
        let (s, _) = expand_span(
            &chars,
            4,
            5,
            &mask,
            &mask,
            AnnotateCtx {
                assets: &Assets::default(),
                profile: &Profile::default(),
                cfg: &AnnotateConfig::default(),
            },
        );
        assert_eq!(s, 2, "应依次拉入 '(' 和 SUPP 箘");
    }

    #[test]
    fn normal_cjk_is_not_expandable() {
        let chars = build("正文吴斯");
        assert!(is_normal_cjk(&chars[0]));
        let (s, e) = expand_span(
            &chars,
            2,
            4,
            &vec![false; chars.len()],
            &vec![false; chars.len()],
            AnnotateCtx {
                assets: &Assets::default(),
                profile: &Profile::default(),
                cfg: &AnnotateConfig::default(),
            },
        );
        assert_eq!((s, e), (2, 4));
    }
}
