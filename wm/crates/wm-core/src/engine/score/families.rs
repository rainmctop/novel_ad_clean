//! 正则族**手写扫描器**（禁止 `regex`/`fancy-regex`）。
//!
//! 全部族以「锚字查表定位 → 跳过 ≤4 个非字母非汉字 → 查目标字集」实现，
//! 与 `ad_scan.py` 的 REGEX_PATTERNS 语义对齐（P2 简化版：按 spec 归并为 8 族）。
//! 每命中计分 `min(len, SCORE_REGEX_MAX=3)`。
//!
//! 热路径**直接吃 `&[Sch]`**：`folded=false` 用 `Sch::orig`，`folded=true` 用
//! `Sch::folded_char()`，不再逐行 `collect::<Vec<char>>()`。

use crate::corpus::shadow::Sch;
use crate::engine::{RegexFamily, RegexHit, RegionStrength};

/// 单次正则命中计分上限（`SCORE_REGEX_MAX`）。
pub const SCORE_REGEX_MAX: u32 = 3;

// ---------------- 字符集（冻结表，禁止散落） ----------------

/// 品牌左字（ad_scan `YUE_CHARS`，**不含** `月`——`月` 为独立锚字 `YUE_CHAR`）。
pub const YUE_CHARS: &[char] = &[
    '玥', '越', '阅', '悦', '曰', '鈅', '钥', '悅', '枂', '栎', '曱', '岄', '閲',
];
/// 品牌主锚字（ad_scan `YUE_CHAR = 月`）。
pub const YUE_CHAR: char = '月';
/// 品牌右字。
pub const YI_CHARS: &[char] = &[
    '漪', '怡', '仪', '椅', '已', '乙', '以', '衣', '依', '亿', '医',
];
/// 灵梦左字。
pub const LING_CHARS: &[char] = &[
    '灵', '林', '靈', '玲', '令', '铃', '鈴', '凌', '零', '龄', '齡', '菱', '苓', '翎', '領', '领',
    '岭', '嶺', '伶', '泠', '綾', '绫',
];
/// 灵梦右字。
pub const MENG_CHARS: &[char] = &[
    '梦', '夢', '萌', '檬', '蒙', '猛', '孟', '盟', '懵', '锰', '錳', '朦', '艨', '蠓', '氋',
];
/// 群聊左字。
pub const QUN_CHARS: &[char] = &['群', '裙', '宭', '麇', '囷', '箘', '峮', '帬', '君'];
/// 群聊右字。
pub const LIAO_CHARS: &[char] = &[
    '聊', '廖', '翏', '僚', '燎', '潦', '缭', '憀', '療', '撩', '寥', '窷', '钌', '漻', '镽', '鹩',
    '蟟', '憭',
];

/// 站点词组（逐字容 sep(0..1)）。
pub const SITE_PHRASES: &[&str] = &["小说网", "最新章节", "月费群", ".com"];

/// 罗马数字核心（按首字母分派；需词边界）。
const ROMAN_I: &[&str] = &["iii", "ii", "iv", "ix", "i"];
const ROMAN_V: &[&str] = &["viii", "vii", "vi", "v"];

/// 词边界排除类：`a-zA-HJ-UWYZ`（即 ASCII 字母去掉 I/V）。
#[inline]
fn is_rn_cls(c: char) -> bool {
    c.is_ascii_alphabetic() && !matches!(c.to_ascii_uppercase(), 'I' | 'V')
}

/// 取第 `i` 个可见字符：`folded` 决定用折叠形还是原形。
#[inline(always)]
fn get(chars: &[Sch], i: usize, folded: bool) -> char {
    if folded {
        chars[i].folded_char()
    } else {
        chars[i].orig
    }
}

/// 词边界判定（照抄 ad_scan 语义）。
#[inline]
pub fn boundary_ok(chars: &[Sch], s: usize, e: usize, folded: bool) -> bool {
    let before = s == 0 || !is_rn_cls(get(chars, s - 1, folded));
    let after = e >= chars.len() || !is_rn_cls(get(chars, e, folded));
    before && after
}

/// `[^a-zA-Z\u4e00-\u9fff]`：分隔字符。
///
/// 按本轮裁决收紧为**完整 CJK 排除**（含 Ext-A / 假名 / 韩文），
/// 否则 `YUE_SEP` 会把「色/カ/한」当分隔符，使「月色已晚」类正常散文穿透。
#[inline]
fn is_sep_char(c: char) -> bool {
    !c.is_ascii_alphabetic() && !crate::engine::score::contrib::is_cjk(c)
}

/// 字集成员判定（`[u64; 1024]` BMP 位图，O(1)；越界 / 增补平面恒 false）。
///
/// 锚字族集合元素全为 BMP 汉字，热路径 `scan_pair` 逐位置查成员，故须避免线性扫描。
struct CharSet {
    bits: [u64; 1024],
}

impl CharSet {
    fn new(chars: &[char]) -> Self {
        let mut bits = [0u64; 1024];
        for &c in chars {
            let cp = c as usize;
            if cp < 0x10000 {
                bits[cp >> 6] |= 1u64 << (cp & 63);
            }
        }
        Self { bits }
    }

    #[inline(always)]
    fn contains(&self, c: char) -> bool {
        let cp = c as usize;
        cp < 0x10000 && (self.bits[cp >> 6] >> (cp & 63)) & 1 == 1
    }
}

use std::sync::OnceLock;

/// 各锚字族的 O(1) 字集（懒建一次）。
fn set_yue() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(YUE_CHARS))
}
fn set_yue_char() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(&[YUE_CHAR]))
}
fn set_yi() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(YI_CHARS))
}
fn set_ling() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(LING_CHARS))
}
fn set_meng() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(MENG_CHARS))
}
fn set_qun() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(QUN_CHARS))
}
fn set_liao() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(LIAO_CHARS))
}
fn set_shou() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(&['首']))
}
fn set_fa() -> &'static CharSet {
    static C: OnceLock<CharSet> = OnceLock::new();
    C.get_or_init(|| CharSet::new(&['发']))
}

/// 大小写不敏感匹配字面量；返回结束下标。
#[inline]
fn match_lit(chars: &[Sch], i: usize, lit: &str, folded: bool) -> Option<usize> {
    let mut k = i;
    for lc in lit.chars() {
        if k >= chars.len() || get(chars, k, folded).to_ascii_lowercase() != lc {
            return None;
        }
        k += 1;
    }
    Some(k)
}

/// 匹配「单元」：字集单字 **或** 拼音字面量（大小写不敏感）。空字面量视为「无此备选」。
#[inline]
fn match_unit(chars: &[Sch], i: usize, set: &CharSet, lit: &str, folded: bool) -> Option<usize> {
    if i < chars.len() && set.contains(get(chars, i, folded)) {
        Some(i + 1)
    } else if lit.is_empty() {
        None
    } else {
        match_lit(chars, i, lit, folded)
    }
}

#[inline]
fn push(
    out: &mut Vec<RegexHit>,
    family: RegexFamily,
    start: usize,
    end: usize,
    strength: RegionStrength,
) {
    let len = (end - start) as u32;
    out.push(RegexHit {
        family,
        start: start as u32,
        end: end as u32,
        points: len.min(SCORE_REGEX_MAX) as u8,
        via_skeleton: false,
        strength,
    });
}

/// 「左单元 + sep(0..4) + 右单元」扫描（Brand/Lingmeng/Qunliao/Shoufa 共用）。
#[allow(clippy::too_many_arguments)] // 左/右单元各需「字集 + 字面量」，族间参数差异大，拆结构体反而低可读。
fn scan_pair(
    chars: &[Sch],
    left_set: &CharSet,
    left_lit: &str,
    right_set: &CharSet,
    right_lit: &str,
    family: RegexFamily,
    folded: bool,
    out: &mut Vec<RegexHit>,
) {
    let n = chars.len();
    for i in 0..n {
        let Some(mut k) = match_unit(chars, i, left_set, left_lit, folded) else {
            continue;
        };
        let mut seps = 0;
        loop {
            if let Some(end) = match_unit(chars, k, right_set, right_lit, folded) {
                push(out, family, i, end, RegionStrength::Strong);
                break;
            }
            if k < n && seps < 4 && is_sep_char(get(chars, k, folded)) {
                k += 1;
                seps += 1;
            } else {
                break;
            }
        }
    }
}

/// Site 族：词组逐字容 sep(0..1)。
fn scan_site(chars: &[Sch], folded: bool, out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for phrase in SITE_PHRASES {
        let p: Vec<char> = phrase.chars().collect();
        for i in 0..n {
            if get(chars, i, folded) != p[0] {
                continue;
            }
            let mut k = i + 1;
            let mut ok = true;
            for &pc in &p[1..] {
                if k < n && get(chars, k, folded) == pc {
                    k += 1;
                } else if k + 1 < n
                    && is_sep_char(get(chars, k, folded))
                    && get(chars, k + 1, folded) == pc
                {
                    k += 2;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                push(out, RegexFamily::Site, i, k, RegionStrength::Strong);
            }
        }
    }
}

/// PinyinDigit 族：字面量 + 词边界（首字母分派，避免逐位置扫全部拼音）。
fn scan_pinyin(chars: &[Sch], folded: bool, out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = get(chars, i, folded).to_ascii_lowercase();
        let cands: &[&str] = match c {
            'j' => &["jiu"],
            'l' => &["liu", "liao", "ling"],
            'q' => &["qun", "qi"],
            's' => &["san", "si"],
            'y' => &["yue", "yi"],
            'w' => &["wu"],
            'b' => &["ba"],
            'e' => &["er"],
            _ => &[],
        };
        for py in cands {
            if let Some(end) = match_lit(chars, i, py, folded) {
                if boundary_ok(chars, i, end, folded) {
                    // 裸 `er` 无词边界语义（her/very/water），不计入 strong_region。
                    let strength = if *py == "er" {
                        RegionStrength::Weak
                    } else {
                        RegionStrength::Strong
                    };
                    push(out, RegexFamily::PinyinDigit, i, end, strength);
                }
            }
        }
    }
}

/// Roman 族：字面量（大小写不敏感）+ 词边界（首字母分派）。
fn scan_roman(chars: &[Sch], folded: bool, out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        let cands: &[&str] = match get(chars, i, folded).to_ascii_lowercase() {
            'i' => ROMAN_I,
            'v' => ROMAN_V,
            _ => &[],
        };
        for core in cands {
            if let Some(end) = match_lit(chars, i, core, folded) {
                if boundary_ok(chars, i, end, folded) {
                    // 多字符罗马核心才算强；裸 I/V 不计入。
                    let strength = if core.chars().count() >= 2 {
                        RegionStrength::Strong
                    } else {
                        RegionStrength::Weak
                    };
                    push(out, RegexFamily::Roman, i, end, strength);
                }
            }
        }
    }
}

/// Whitespace 族：单/双空格（开启时）。照抄两条 lookaround 语义。
fn scan_whitespace(chars: &[Sch], folded: bool, out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        if get(chars, i, folded) != ' ' {
            continue;
        }
        let before = if i == 0 {
            None
        } else {
            Some(get(chars, i - 1, folded))
        };
        let after = if i + 1 < n {
            Some(get(chars, i + 1, folded))
        } else {
            None
        };
        let before_ws = before.is_some_and(|c| c.is_whitespace());
        let after_ws = after.is_some_and(|c| c.is_whitespace());
        // `(?<!\s) (?!\s)`
        let p2 = !before_ws && !after_ws;
        // `(?<![\sa-zA-Z]) (?![\sa-zA-Z])`
        let p1 = !before.is_some_and(|c| c.is_whitespace() || c.is_ascii_alphabetic())
            && !after.is_some_and(|c| c.is_whitespace() || c.is_ascii_alphabetic());
        if p1 || p2 {
            push(out, RegexFamily::Whitespace, i, i + 1, RegionStrength::Weak);
        }
    }
}

/// 扫描全部族（`whitespace` 由配置开关控制，`folded` 选择折叠形）。
pub fn scan_all(chars: &[Sch], folded: bool, whitespace: bool, out: &mut Vec<RegexHit>) {
    // Brand p1: YUE_CHARS + sep(0..4) + YI_CHARS
    scan_pair(
        chars,
        set_yue(),
        "yue",
        set_yi(),
        "yi",
        RegexFamily::Brand,
        folded,
        out,
    );
    // Brand p2: YUE_CHAR（月，独立主锚）+ sep(0..4) + YI_CHARS
    scan_pair(
        chars,
        set_yue_char(),
        "yue",
        set_yi(),
        "yi",
        RegexFamily::Brand,
        folded,
        out,
    );
    scan_pair(
        chars,
        set_ling(),
        "ling",
        set_meng(),
        "meng",
        RegexFamily::Lingmeng,
        folded,
        out,
    );
    scan_pair(
        chars,
        set_qun(),
        "qun",
        set_liao(),
        "liao",
        RegexFamily::Qunliao,
        folded,
        out,
    );
    scan_pair(
        chars,
        set_shou(),
        "",
        set_fa(),
        "",
        RegexFamily::Shoufa,
        folded,
        out,
    );
    scan_site(chars, folded, out);
    scan_pinyin(chars, folded, out);
    scan_roman(chars, folded, out);
    if whitespace {
        scan_whitespace(chars, folded, out);
    }
}

#[cfg(test)]
mod tests {
    use super::is_sep_char;

    /// H4：`YUE_SEP` 必须排除完整 CJK，否则「月色已晚」会穿透（`色` 被当分隔符）。
    #[test]
    fn h4_sep_excludes_cjk_keeps_punct() {
        assert!(!is_sep_char('色'), "CJK 汉字不是分隔符");
        assert!(!is_sep_char('カ'), "假名不是分隔符");
        assert!(!is_sep_char('a'), "ASCII 字母不是分隔符");
        assert!(is_sep_char('-'), "'-' 是分隔符");
        assert!(is_sep_char(' '), "空格是分隔符");
    }
}
