//! 字符贡献计分 + 强字符判定（`is_strong`）。
//!
//! 铁律：`is_strong` 只认 `No`/`Nl` 类或数字区码位；`Sm`/`So` 一律不算强字符。
//! Unicode 类别判定通过 BMP 冻结表（`Class` 标志位）+ `NUM_RANGES` 码区检查实现，
//! 禁止引入 unicode 类别 crate。

use crate::config::ScoreConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::CharContrib;

// ================ 强字符判定 ================

/// 强字符判定（照抄 ad_scan `is_strong`）：
/// - CJK：仅当命中 CORE/SUPP（即同音字表）才为强
/// - 非 CJK：仅在数字区码位或 Unicode `No`/`Nl` 类
///
/// **铁律**：`Sm`/`So`（如 ⊙ ∞ ° ω △）一律不算强字符——这是颜文字/音符/几何图形免疫的根本。
/// `is_cjk()` 已覆盖 U+4E00..U+9FFF（CJK Unified Ideographs），其内普通汉字（视/一/了…）
/// 不在 CORE/SUPP → 返回 false。
#[inline]
pub fn is_strong(sch: &Sch) -> bool {
    sch.cls.contains(Class::STRONG)
}

/// 是否在数字区码位内。
#[inline]
pub fn is_in_num_range(c: char) -> bool {
    crate::corpus::bmp::is_in_num_range(c)
}

// ================ 字符类别谓词 ================

/// 是否 CJK（含扩展 A / 假名 / 韩文）。
#[inline]
pub fn is_cjk(c: char) -> bool {
    crate::corpus::bmp::is_cjk(c)
}

/// 是否普通 CJK（CJK 且非 CORE/SUPP/PLAIN_NUMERAL）。
#[inline]
pub fn is_normal_cjk(sch: &Sch) -> bool {
    sch.cls.contains(Class::NORMAL_CJK)
}

/// 是否普通数字（ASCII 数字 / 全角数字 / CJK 数词）。
#[inline]
pub fn is_plain_numeral(c: char) -> bool {
    crate::corpus::bmp::is_plain_numeral(c)
}

/// 是否外文字母（非 CJK / 非 ASCII / 在折叠表中即 `EXOTIC`）。
#[inline]
pub fn is_foreign_alpha(sch: &Sch) -> bool {
    sch.cls.contains(Class::FOREIGN)
}

/// 是否边缘标点（照抄 ad_scan `EDGE_PUNCT`）。
#[inline]
pub fn is_edge_punct(c: char) -> bool {
    crate::corpus::bmp::is_edge_punct(c)
}

/// 是否 CJK 文本标点（照抄 ad_scan `CJK_TEXT_PUNCT`）。
#[inline]
pub fn is_cjk_text_punct(c: char) -> bool {
    crate::corpus::bmp::is_cjk_text_punct(c)
}

/// 是否截断字（`CUTOFF` 且非 `CORE`/`SUPP`，照抄 ad_scan `CUTOFF_SET = ... - CORE - SUPP`）。
#[inline]
pub fn is_cutoff(sch: &Sch) -> bool {
    sch.cls.contains(Class::CUTOFF)
        && !sch.cls.contains(Class::CORE)
        && !sch.cls.contains(Class::SUPP)
}

// ================ 字符贡献计分 ================

/// 字符贡献输出。
#[derive(Default)]
pub struct ContribOut {
    pub char_contrib: Vec<CharContrib>,
    pub char_pts: f32,
    pub plain_pts: f32,
    pub punct_pts: f32,
}

/// 字符贡献计分（每字全行只计一次，正则区间内跳过）。
///
/// 顺序：`PLAIN_NUMERAL` → `CORE` → `SUPP` → `is_strong` → `EDGE_PUNCT`。
/// `seen` 去重：首次出现即入集，即使未实际计分（如超上限）也不再重复检查。
pub fn char_contributions(chars: &[Sch], region_mask: &[bool], cfg: &ScoreConfig) -> ContribOut {
    if region_mask.is_empty() {
        char_contributions_impl::<false>(chars, region_mask, cfg)
    } else {
        char_contributions_impl::<true>(chars, region_mask, cfg)
    }
}

fn char_contributions_impl<const HAS_REGION: bool>(
    chars: &[Sch],
    region_mask: &[bool],
    cfg: &ScoreConfig,
) -> ContribOut {
    let mut char_contrib: Vec<CharContrib> = Vec::new();
    let mut char_pts = 0.0f32;
    let mut plain_pts = 0.0f32;
    let mut punct_pts = 0.0f32;
    let mut plain_hits = 0u32;
    let mut edge_punct_hits = 0u32;
    // `seen`：BMP 定长位图（65536 bit，栈上），增补平面走小 Vec 兜底。
    let mut seen = [0u64; 1024];
    let mut seen_hi: Vec<char> = Vec::new();
    for (i, sch) in chars.iter().enumerate() {
        if HAS_REGION && *region_mask.get(i).unwrap_or(&false) {
            continue;
        }
        let c = sch.orig;
        let dup = if (c as usize) < 0x1_0000 {
            let cp = c as usize;
            let w = cp >> 6;
            let b = 1u64 << (cp & 63);
            let was = seen[w] & b != 0;
            seen[w] |= b;
            was
        } else {
            let was = seen_hi.contains(&c);
            if !was {
                seen_hi.push(c);
            }
            was
        };
        if dup {
            continue;
        }
        if sch.cls.contains(Class::PLAIN_NUMERAL) {
            plain_hits += 1;
            if plain_hits <= cfg.digit_kind_cap {
                plain_pts += cfg.digit_weight;
                char_contrib.push(CharContrib {
                    cp: c as u32,
                    cls: sch.cls,
                    weight: cfg.digit_weight,
                });
            }
        } else if sch.cls.contains(Class::CORE) {
            char_pts += cfg.strong_core;
            char_contrib.push(CharContrib {
                cp: c as u32,
                cls: sch.cls,
                weight: cfg.strong_core,
            });
        } else if sch.cls.contains(Class::SUPP) {
            // S2：SUPP 只进 is_strong（候选枚举边缘锚点/强字统计 `ws`），**计分权重 0**。
            // 保留本分支作为拦截点，防止 SUPP 字符落到下方 `is_strong`（会加 `strong_other`）。
            // 这样普通散文（灵/五/衣/依…）不因补充强字表而普涨越过怀疑阈值。
        } else if is_strong(sch) {
            char_pts += cfg.strong_other;
            char_contrib.push(CharContrib {
                cp: c as u32,
                cls: sch.cls,
                weight: cfg.strong_other,
            });
        } else if sch.cls.contains(Class::EDGE_PUNCT) {
            edge_punct_hits += 1;
            if edge_punct_hits <= cfg.punct_cap {
                punct_pts += cfg.punct_weight;
                char_contrib.push(CharContrib {
                    cp: c as u32,
                    cls: sch.cls,
                    weight: cfg.punct_weight,
                });
            }
        }
    }

    ContribOut {
        char_contrib,
        char_pts,
        plain_pts,
        punct_pts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    fn sch(text: &str, idx: usize) -> Sch {
        let sh = Shadow::build(text, &tables());
        sh.chars[idx]
    }

    #[test]
    fn emoticon_not_strong() {
        // ⊙ 在 homo.tsv (value=0, st=2) → ENCODED，但 U+2299 不在 NUM_RANGES → 非强字符
        let s = sch("⊙", 0);
        assert!(!is_strong(&s), "⊙ 不应为强字符");
    }

    #[test]
    fn encoded_digit_in_num_range_is_strong() {
        // ① U+2460 在 NUM_RANGES → 强字符
        let s = sch("①", 0);
        assert!(is_strong(&s), "① 应为强字符");
    }

    #[test]
    fn roman_is_strong() {
        let s = sch("Ⅵ", 0);
        assert!(is_strong(&s), "Ⅵ 应为强字符");
    }

    #[test]
    fn cjk_homophone_is_strong() {
        let s = sch("吴", 0);
        assert!(is_strong(&s), "吴 应为强字符（CORE）");
    }

    #[test]
    fn supp_char_strong_but_zero_score() {
        // 氵 在 supp.tsv（不在 homo.tsv）→ 应为强字符（SUPP），但字符贡献权重 0（S2）。
        let s = sch("氵", 0);
        assert!(s.cls.contains(Class::SUPP), "氵 应打 SUPP 标志");
        assert!(is_strong(&s), "氵 应为强字符（SUPP）");
        let out = char_contributions(&[s], &[false], &ScoreConfig::default());
        assert_eq!(out.char_pts, 0.0, "SUPP 计分权重应为 0");
        assert!(out.char_contrib.is_empty(), "SUPP 不应产生 char_contrib");
    }

    #[test]
    fn normal_cjk_not_strong() {
        let s = sch("视", 0);
        assert!(!is_strong(&s), "视 不应为强字符");
        assert!(is_normal_cjk(&s), "视 应为普通 CJK");
    }

    #[test]
    fn plain_numeral_check() {
        assert!(is_plain_numeral('0'));
        assert!(is_plain_numeral('９'));
        assert!(is_plain_numeral('三'));
        assert!(!is_plain_numeral('A'));
    }

    #[test]
    fn edge_punct_check() {
        assert!(is_edge_punct('*'));
        assert!(is_edge_punct('('));
        assert!(is_edge_punct('《'));
        assert!(!is_edge_punct('a'));
        assert!(!is_edge_punct('，'));
    }

    #[test]
    fn char_contrib_dedup() {
        let t = tables();
        let text = "吴吴吴视视";
        let sh = Shadow::build(text, &t);
        let mask = vec![false; sh.chars.len()];
        let out = char_contributions(&sh.chars, &mask, &ScoreConfig::default());
        // 吴 只计一次（CORE = 1.0），视 不计分（普通 CJK）
        assert_eq!(out.char_pts, 1.0);
        assert_eq!(out.char_contrib.len(), 1);
    }

    #[test]
    fn char_contrib_dedup_overflow_is_exact() {
        let t = tables();
        let text: String = (0x1D400..0x1D400 + 300)
            .filter_map(char::from_u32)
            .chain((0x1D400..0x1D400 + 300).rev().filter_map(char::from_u32))
            .collect();
        let sh = Shadow::build(&text, &t);
        let mask = vec![false; sh.chars.len()];
        let out = char_contributions(&sh.chars, &mask, &ScoreConfig::default());
        assert_eq!(out.char_contrib.len(), 300);
        assert_eq!(out.char_pts, 300.0);
    }

    /// H3：`is_foreign_alpha` 不得把 ASCII 算成外文；西里尔 `і` 应算外文；CJK `月` 不算。
    #[test]
    fn h3_foreign_alpha_ascii_excluded() {
        assert!(!is_foreign_alpha(&sch("a", 0)), "ASCII 'a' 不是外文");
        assert!(!is_foreign_alpha(&sch("Z", 0)), "ASCII 'Z' 不是外文");
        assert!(is_foreign_alpha(&sch("і", 0)), "西里尔 і 应为外文");
        assert!(!is_foreign_alpha(&sch("月", 0)), "CJK 月 不是外文");
    }

    #[test]
    fn no_nl_excludes_nd_and_symbols() {
        assert!(!is_strong(&sch("٣", 0)), "Nd 阿拉伯数字不应算强");
        assert!(is_strong(&sch("¼", 0)), "No 分数数字应算强");
        assert!(!is_strong(&sch("∞", 0)), "Sm 符号不应算强");
        assert!(!is_strong(&sch("⊙", 0)), "So 符号不应算强");
    }
}
