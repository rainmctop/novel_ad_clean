//! 正则族**手写扫描器**（禁止 `regex`/`fancy-regex`）。
//!
//! 全部族以「锚字查表定位 → 跳过 ≤4 个非字母非汉字 → 查目标字集」实现，
//! 与 `ad_scan.py` 的 REGEX_PATTERNS 语义对齐（P2 简化版：按 spec 归并为 8 族）。
//! 每命中计分 `min(len, SCORE_REGEX_MAX=3)`。

use crate::engine::{RegexFamily, RegexHit};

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
pub const YI_CHARS: &[char] = &['漪', '怡', '仪', '椅', '已', '乙', '以', '衣', '依', '亿', '医'];
/// 灵梦左字。
pub const LING_CHARS: &[char] = &[
    '灵', '林', '靈', '玲', '令', '铃', '鈴', '凌', '零', '龄', '齡', '菱', '苓', '翎',
    '領', '领', '岭', '嶺', '伶', '泠', '綾', '绫',
];
/// 灵梦右字。
pub const MENG_CHARS: &[char] = &[
    '梦', '夢', '萌', '檬', '蒙', '猛', '孟', '盟', '懵', '锰', '錳', '朦', '艨', '蠓', '氋',
];
/// 群聊左字。
pub const QUN_CHARS: &[char] = &['群', '裙', '宭', '麇', '囷', '箘', '峮', '帬', '君'];
/// 群聊右字。
pub const LIAO_CHARS: &[char] = &[
    '聊', '廖', '翏', '僚', '燎', '潦', '缭', '憀', '療', '撩', '寥', '窷', '钌', '漻',
    '镽', '鹩', '蟟', '憭',
];

/// 站点词组（逐字容 sep(0..1)）。
pub const SITE_PHRASES: &[&str] = &["小说网", "最新章节", "月费群", ".com"];

/// 拼音数字串（需词边界）。
const PY_DIGITS: &[&str] = &[
    "jiu", "liu", "qun", "liao", "san", "ling", "yue", "yi", "si", "wu", "qi", "ba", "er",
];

/// 罗马数字核心（按长度降序，需词边界）。
const ROMAN_CORES: &[&str] = &["viii", "vii", "iii", "ii", "vi", "iv", "ix", "v", "i"];

/// 词边界排除类：`a-zA-HJ-UWYZ`（即 ASCII 字母去掉 I/V）。
#[inline]
fn is_rn_cls(c: char) -> bool {
    c.is_ascii_alphabetic() && !matches!(c.to_ascii_uppercase(), 'I' | 'V')
}

/// 词边界判定（照抄 ad_scan 语义）。
#[inline]
pub fn boundary_ok(chars: &[char], s: usize, e: usize) -> bool {
    let before = s == 0 || !is_rn_cls(chars[s - 1]);
    let after = e >= chars.len() || !is_rn_cls(chars[e]);
    before && after
}

/// 是否 CJK 统一表意（`\u4e00-\u9fff`；`YUE_SEP` 的唯一 CJK 排除区）。
#[inline]
fn is_cjk_u(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF)
}

/// `[^a-zA-Z\u4e00-\u9fff]`：分隔字符。
#[inline]
fn is_sep_char(c: char) -> bool {
    !c.is_ascii_alphabetic() && !is_cjk_u(c)
}

#[inline]
fn in_set(c: char, set: &[char]) -> bool {
    set.contains(&c)
}

/// 大小写不敏感匹配字面量；返回结束下标。
#[inline]
fn match_lit(chars: &[char], i: usize, lit: &str) -> Option<usize> {
    let mut k = i;
    for lc in lit.chars() {
        if k >= chars.len() || chars[k].to_ascii_lowercase() != lc {
            return None;
        }
        k += 1;
    }
    Some(k)
}

/// 匹配「单元」：字集单字 **或** 拼音字面量（大小写不敏感）。空字面量视为「无此备选」。
#[inline]
fn match_unit(chars: &[char], i: usize, set: &[char], lit: &str) -> Option<usize> {
    if i < chars.len() && in_set(chars[i], set) {
        Some(i + 1)
    } else if lit.is_empty() {
        None
    } else {
        match_lit(chars, i, lit)
    }
}

#[inline]
fn push(out: &mut Vec<RegexHit>, family: RegexFamily, start: usize, end: usize, skeleton: bool) {
    let len = (end - start) as u32;
    out.push(RegexHit {
        family,
        start: start as u32,
        end: end as u32,
        points: len.min(SCORE_REGEX_MAX) as u8,
        via_skeleton: skeleton,
    });
}

/// 「左单元 + sep(0..4) + 右单元」扫描（Brand/Lingmeng/Qunliao/Shoufa 共用）。
fn scan_pair(
    chars: &[char],
    left_set: &[char],
    left_lit: &str,
    right_set: &[char],
    right_lit: &str,
    family: RegexFamily,
    out: &mut Vec<RegexHit>,
) {
    let n = chars.len();
    for i in 0..n {
        let Some(mut k) = match_unit(chars, i, left_set, left_lit) else {
            continue;
        };
        let mut seps = 0;
        loop {
            if let Some(end) = match_unit(chars, k, right_set, right_lit) {
                push(out, family, i, end, false);
                break;
            }
            if k < n && seps < 4 && is_sep_char(chars[k]) {
                k += 1;
                seps += 1;
            } else {
                break;
            }
        }
    }
}

/// Site 族：词组逐字容 sep(0..1)。
fn scan_site(chars: &[char], out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for phrase in SITE_PHRASES {
        let p: Vec<char> = phrase.chars().collect();
        for i in 0..n {
            if chars[i] != p[0] {
                continue;
            }
            let mut k = i + 1;
            let mut ok = true;
            for &pc in &p[1..] {
                if k < n && chars[k] == pc {
                    k += 1;
                } else if k + 1 < n && is_sep_char(chars[k]) && chars[k + 1] == pc {
                    k += 2;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                push(out, RegexFamily::Site, i, k, false);
            }
        }
    }
}

/// PinyinDigit 族：字面量 + 词边界（首字母分派，避免逐位置扫全部拼音）。
fn scan_pinyin(chars: &[char], out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = chars[i].to_ascii_lowercase();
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
            if let Some(end) = match_lit(chars, i, py) {
                if boundary_ok(chars, i, end) {
                    push(out, RegexFamily::PinyinDigit, i, end, false);
                }
            }
        }
    }
}

/// Roman 族：字面量（大小写不敏感）+ 词边界。
fn scan_roman(chars: &[char], out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        for core in ROMAN_CORES {
            if let Some(end) = match_lit(chars, i, core) {
                if boundary_ok(chars, i, end) {
                    push(out, RegexFamily::Roman, i, end, false);
                }
            }
        }
    }
}

/// Whitespace 族：单/双空格（开启时）。照抄两条 lookaround 语义。
fn scan_whitespace(chars: &[char], out: &mut Vec<RegexHit>) {
    let n = chars.len();
    for i in 0..n {
        if chars[i] != ' ' {
            continue;
        }
        let before = if i == 0 { None } else { Some(chars[i - 1]) };
        let after = chars.get(i + 1).copied();
        let before_ws = before.map_or(false, |c| c.is_whitespace());
        let after_ws = after.map_or(false, |c| c.is_whitespace());
        // `(?<!\s) (?!\s)`
        let p2 = !before_ws && !after_ws;
        // `(?<![\sa-zA-Z]) (?![\sa-zA-Z])`
        let p1 = !before.map_or(false, |c| c.is_whitespace() || c.is_ascii_alphabetic())
            && !after.map_or(false, |c| c.is_whitespace() || c.is_ascii_alphabetic());
        if p1 || p2 {
            push(out, RegexFamily::Whitespace, i, i + 1, false);
        }
    }
}

/// 扫描全部族（`whitespace` 由配置开关控制）。
pub fn scan_all(chars: &[char], whitespace: bool, out: &mut Vec<RegexHit>) {
    scan_pair(
        chars, YUE_CHARS, "yue", YI_CHARS, "yi", RegexFamily::Brand, out,
    );
    scan_pair(
        chars,
        LING_CHARS,
        "ling",
        MENG_CHARS,
        "meng",
        RegexFamily::Lingmeng,
        out,
    );
    scan_pair(
        chars,
        QUN_CHARS,
        "qun",
        LIAO_CHARS,
        "liao",
        RegexFamily::Qunliao,
        out,
    );
    scan_pair(
        chars,
        &['首'],
        "",
        &['发'],
        "",
        RegexFamily::Shoufa,
        out,
    );
    scan_site(chars, out);
    scan_pinyin(chars, out);
    scan_roman(chars, out);
    if whitespace {
        scan_whitespace(chars, out);
    }
}
