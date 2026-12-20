//! 字符贡献计分 + 强字符判定（`is_strong`）。
//!
//! 铁律：`is_strong` 只认 `No`/`Nl` 类或数字区码位；`Sm`/`So` 一律不算强字符。
//! Unicode 类别判定通过 BMP 冻结表（`Class` 标志位）+ `NUM_RANGES` 码区检查实现，
//! 禁止引入 unicode 类别 crate。

use crate::config::ScoreConfig;
use crate::corpus::shadow::{Class, Sch};
use crate::engine::CharContrib;

/// 数字区码位（照抄 ad_scan `NUM_RANGES`）：落入此区的 `ENCODED` 字符视为强字符。
/// 不在此区的 `ENCODED` 符号（如 ⊙ U+2299 / ○ U+25CB）恒非强字符。
const NUM_RANGES: &[(u32, u32)] = &[
    (0x2460, 0x24FF),   // Enclosed Alphanumerics ①②③
    (0x2776, 0x2793),   // Dingbats ❶❷
    (0x2070, 0x2079),   // Superscripts ⁰¹²
    (0x2160, 0x217F),   // Roman Numerals ⅠⅡⅢ
    (0xFF10, 0xFF19),   // Fullwidth digits ０１２
    (0x00B2, 0x00B3),   // Superscript ²³
    (0x00B9, 0x00B9),   // Superscript ¹
    (0x1D400, 0x1D7FF), // Mathematical Alphanumeric Symbols
];

// ================ 强字符判定 ================

/// Unicode `No` / `Nl` 类码位区（冻结表；禁止引入 unicode 类别 crate）。
/// 照抄 ad_scan `unicodedata.category(ch) in ('No','Nl')` 的常见码位 + [`NUM_RANGES`]。
const NO_NL_RANGES: &[(u32, u32)] = &[
    (0x00B2, 0x00B3), // ²³ (No)
    (0x00B9, 0x00B9), // ¹ (No)
    (0x00BC, 0x00BE), // ¼½¾ (No)
    (0x0660, 0x0669), // 阿拉伯-印度数字 (Nd→不计) — 略
    (0x06F0, 0x06F9),
    (0x0966, 0x096F),   // Devanagari 数字
    (0x09E6, 0x09EF),   // Bengali 数字
    (0x0A66, 0x0A6F),   // Gurmukhi 数字
    (0x0AE6, 0x0AEF),   // Gujarati 数字
    (0x0B66, 0x0B6F),   // Oriya 数字
    (0x0BE6, 0x0BEF),   // Tamil 数字
    (0x0C66, 0x0C6F),   // Telugu 数字
    (0x0CE6, 0x0CEF),   // Kannada 数字
    (0x0D66, 0x0D6F),   // Malayalam 数字
    (0x0DE6, 0x0DEF),   // Sinhala 数字
    (0x0E50, 0x0E59),   // Thai 数字
    (0x0ED0, 0x0ED9),   // Lao 数字
    (0x0F20, 0x0F29),   // Tibetan 数字
    (0x1040, 0x1049),   // Myanmar 数字
    (0x17E0, 0x17E9),   // Khmer 数字
    (0x1810, 0x1819),   // Mongolian 数字
    (0x1C40, 0x1C49),   // Lepcha 数字
    (0x1C50, 0x1C59),   // Ol Chiki 数字
    (0xA620, 0xA629),   // Vai 数字
    (0xFB50, 0xFBFB),   // Arabic Letter Forms (部分 Lo/Lm) — 保守排除
    (0xFF10, 0xFF19),   // Fullwidth digits (Nd)
    (0x104A0, 0x104A9), // Osmanya 数字
    (0x11066, 0x1106F), // Brahmi 数字
    (0x110F0, 0x110F9), // Sora Sompeng 数字
    (0x11136, 0x1113F), // Chakma 数字
    (0x111D0, 0x111D9), // Sharada 数字
    (0x112F0, 0x112F9), // Khudawadi 数字
    (0x11450, 0x11459), // Newa 数字
    (0x114D0, 0x114D9), // Tirhuta 数字
    (0x11650, 0x11659), // Modi 数字
    (0x116C0, 0x116C9), // Takri 数字
    (0x11730, 0x11739), // Ahom 数字
    (0x118E0, 0x118EA), // Warang Citi 数字
    (0x11C50, 0x11C59), // Bhaiksuki 数字
    (0x16B30, 0x16B36), // Pahawh Hmong 数字
    (0x16AC0, 0x16AC9), // Tangsa 数字
    (0x1D7CE, 0x1D7FF), // Mathematical Alphanumeric Symbols (No)
    (0x1F100, 0x1F10A), // Enclosed Alphanumeric Supplement (No)
    (0x1FBF0, 0x1FBF9), // Segmented digits (No)
];

/// 强字符判定（照抄 ad_scan `is_strong`）：
/// - CJK 汉字：仅当命中 CORE/SUPP（即同音字表）才为强
/// - 非 CJK：`CORE`/`SUPP`/`ROMAN`/`ENCODED` 或在数字区码位或 Unicode `No`/`Nl` 类
///
/// 非 CORE/SUPP 的 `Sm`/`So`（如 ω △）不会仅因图形类别算强；`⊙` 等 CORE 成员按上式为强。
/// `is_cjk()` 已覆盖 U+4E00..U+9FFF（CJK Unified Ideographs），其内普通汉字（视/一/了…）
/// 不在 CORE/SUPP → 返回 false。
#[inline]
pub fn is_strong(sch: &Sch) -> bool {
    let cls = sch.cls;
    // CJK 汉字（U+4E00..9FFF）只看 CORE/SUPP；非 CJK 同理 CORE/SUPP 即强。
    if cls.contains(Class::CORE) || cls.contains(Class::SUPP) {
        return true;
    }
    // 快路径：CJK（含 Ext-A/假名/韩文）非 CORE/SUPP 者恒非强字符——`NUM_RANGES`/`NO_NL_RANGES`
    // 内不含任何 CJK 码位，故可 O(1) 直接否决，省去约 48 次区间比较（热路径）。
    if is_cjk(sch.orig) {
        return false;
    }
    // 注意：**不得**仅因 `ENCODED`/`ROMAN` 标志位判强——非 CORE 的 So/Sm 符号
    // 若不在 `NUM_RANGES` 且非 `No`/`Nl`，照抄 ad_scan 必须为非强字符。
    if is_in_num_range(sch.orig) {
        return true;
    }
    is_no_nl_class(sch.orig)
}

/// 是否 Unicode `No`/`Nl` 类（查冻结表；不引入 crate）。
#[inline]
fn is_no_nl_class(c: char) -> bool {
    let cp = c as u32;
    NO_NL_RANGES.iter().any(|&(lo, hi)| cp >= lo && cp <= hi)
}

/// 是否在数字区码位内。
#[inline]
pub fn is_in_num_range(c: char) -> bool {
    let cp = c as u32;
    NUM_RANGES.iter().any(|&(lo, hi)| cp >= lo && cp <= hi)
}

// ================ 字符类别谓词 ================

/// 是否 CJK（含扩展 A / 假名 / 韩文）。
#[inline]
pub fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

/// 是否普通 CJK（CJK 且非 CORE/SUPP/PLAIN_NUMERAL）。
#[inline]
pub fn is_normal_cjk(sch: &Sch) -> bool {
    if !is_cjk(sch.orig) {
        return false;
    }
    if sch.cls.contains(Class::CORE) || sch.cls.contains(Class::SUPP) {
        return false;
    }
    !is_plain_numeral(sch.orig)
}

/// 是否普通数字（ASCII 数字 / 全角数字 / CJK 数词）。
#[inline]
pub fn is_plain_numeral(c: char) -> bool {
    if c.is_ascii_digit() {
        return true;
    }
    let cp = c as u32;
    if (0xFF10..=0xFF19).contains(&cp) {
        return true;
    }
    matches!(
        c,
        '零' | '一'
            | '二'
            | '三'
            | '四'
            | '五'
            | '六'
            | '七'
            | '八'
            | '九'
            | '十'
            | '百'
            | '千'
            | '万'
            | '俩'
            | '两'
    )
}

/// 是否外文字母（非 CJK / 非 ASCII / 在折叠表中即 `EXOTIC`）。
#[inline]
pub fn is_foreign_alpha(sch: &Sch) -> bool {
    if sch.orig.is_ascii_alphabetic() {
        return false;
    }
    if is_cjk(sch.orig) {
        return false;
    }
    sch.cls.contains(Class::EXOTIC)
}

/// 是否边缘标点（照抄 ad_scan `EDGE_PUNCT`）。
#[inline]
pub fn is_edge_punct(c: char) -> bool {
    matches!(
        c,
        '*' | '.'
            | ','
            | ';'
            | '~'
            | '$'
            | '('
            | ')'
            | '/'
            | '_'
            | '!'
            | '?'
            | ':'
            | '#'
            | '@'
            | '&'
            | '+'
            | '='
            | '<'
            | '>'
            | '['
            | ']'
            | '{'
            | '}'
            | '\\'
            | '|'
            | '-'
            | '%'
            | '\''
            | '"'
            | '\u{00b7}'
            | '\u{30fb}'
            | '\u{ffe5}'
            | '\u{00a5}'
            | '\u{ff01}'
            | '\u{ff1f}'
            | '\u{ff08}'
            | '\u{ff09}'
            | '\u{300a}'
            | '\u{300b}'
    )
}

/// 是否 CJK 文本标点（照抄 ad_scan `CJK_TEXT_PUNCT`）。
#[inline]
pub fn is_cjk_text_punct(c: char) -> bool {
    matches!(
        c,
        '，' | '。'
            | '！'
            | '？'
            | '、'
            | '；'
            | '：'
            | '…'
            | '—'
            | '·'
            | '～'
            | '\u{201c}'
            | '\u{201d}'
            | '\u{2018}'
            | '\u{2019}'
    )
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
    let mut char_contrib: Vec<CharContrib> = Vec::with_capacity(chars.len());
    let mut char_pts = 0.0f32;
    let mut plain_pts = 0.0f32;
    let mut punct_pts = 0.0f32;
    let mut plain_hits = 0u32;
    let mut edge_punct_hits = 0u32;
    // `seen`：BMP 定长位图（65536 bit，栈上），增补平面走小 Vec 兜底。
    let mut seen = [0u64; 1024];
    let mut seen_hi: Vec<char> = Vec::new();

    for (i, sch) in chars.iter().enumerate() {
        if *region_mask.get(i).unwrap_or(&false) {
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
        if is_plain_numeral(c) {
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
        } else if is_edge_punct(c) {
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
    fn symbol_strength_matches_core_membership() {
        let emoticon = sch("ω", 0);
        assert!(!is_strong(&emoticon), "非 CORE 颜文字 ω 不应为强字符");
        // ad_scan.is_strong：非 CJK 字符命中 CORE/SUPP 即为强字符。
        let special_core = sch("⊙", 0);
        assert!(is_strong(&special_core), "CORE 符号 ⊙ 应为强字符");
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

    /// H3：`is_foreign_alpha` 不得把 ASCII 算成外文；西里尔 `і` 应算外文；CJK `月` 不算。
    #[test]
    fn h3_foreign_alpha_ascii_excluded() {
        assert!(!is_foreign_alpha(&sch("a", 0)), "ASCII 'a' 不是外文");
        assert!(!is_foreign_alpha(&sch("Z", 0)), "ASCII 'Z' 不是外文");
        assert!(is_foreign_alpha(&sch("і", 0)), "西里尔 і 应为外文");
        assert!(!is_foreign_alpha(&sch("月", 0)), "CJK 月 不是外文");
    }
}
