//! Gate1 硬保护：确定性规则，任一命中即否决候选/整行。
//!
//! 分三层：
//! 1. **行级豁免**：整行跳过（图片标签 / 致谢行 / 横幅）
//! 2. **段级保护**：版本号 / 计量 / 日期 / 物品计数 / 纯ASCII / 公式 / 日文 / 称谓 / 罗马标签
//! 3. **颜文字三联征**：括号配对 / 镜像重复 / 颜面语法
//!
//! 关键辅助量：`cjk_homophone_count`——区间内 CORE/SUPP 汉字个数。
//! 候选若 `cjk_homophone_count == 0` 且无品牌锚点 → 直接 Protected。

use crate::corpus::shadow::{Class, Sch};

/// 保护命中。
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ProtectHit {
    pub start: u32,
    pub end: u32,
    pub reason: ProtectReason,
}

/// 保护原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ProtectReason {
    /// 行级豁免（整行跳过）。
    LineExempt,
    /// 版本号（V1.0.32 / ver.2.333）。
    VersionNumber,
    /// 计量（23℃ / 500ml / 360px）。
    Measurement,
    /// 日期占位（X月X / XX年）。
    DatePlaceholder,
    /// 物品计数（X1 / ×2 / 10x10）。
    ItemCount,
    /// 纯 ASCII 词（无 CJK 同音字）。
    PureAscii,
    /// 数学公式（cos / sin / tan / log）。
    MathFormula,
    /// 日文（连续假名 ≥2 / 漢字+の+漢字）。
    Japanese,
    /// 称谓（Dr. / Mr. / Ms.）。
    Honorific,
    /// 罗马标签（partⅡ / Ⅲ型 / α药剂）。
    RomanLabel,
    /// 颜文字—括号配对。
    EmoticonParen,
    /// 颜文字—镜像重复。
    EmoticonMirror,
    /// 颜文字—颜面语法。
    EmoticonGrammar,
    /// CJK 同音字 = 0 且无品牌锚点。
    NoCjkHomophone,
}

/// Gate1 全行结果。
pub struct Gate1Result {
    /// 整行豁免（跳过所有处理）。
    pub line_exempt: bool,
    /// 豁免原因（用于报告）。
    pub line_exempt_reason: Option<&'static str>,
    /// 段级 / 颜文字保护命中。
    pub protected: Vec<ProtectHit>,
}

/// 某区间内 CORE/SUPP 汉字个数（CJK 同音字计数）。
#[inline]
pub fn cjk_homophone_count(chars: &[Sch], start: usize, end: usize) -> usize {
    chars[start..end]
        .iter()
        .filter(|sch| sch.cls.contains(Class::CORE) || sch.cls.contains(Class::SUPP))
        .count()
}

/// 是否品牌锚点字符。
#[inline]
fn is_brand(sch: &Sch) -> bool {
    sch.cls.contains(Class::BRAND)
}

/// 是否假名（平假名 / 片假名）。
#[inline]
fn is_kana(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF)
}

// ================ 行级豁免 ================

/// 行级豁免关键词（子串匹配，大小写不敏感）。
const LINE_EXEMPT_KEYWORDS: &[&str] = &[
    "<img",
    "http://",
    "https://",
];

/// 致谢行关键词。
const LINE_EXEMPT_THANKS: &[&str] = &[
    "作者的话",
    "月票",
    "打赏",
    "p站ID",
    "p站名称",
    "友情作画",
    "大触",
];

/// 检查行级豁免。
#[doc(hidden)]
pub fn check_line_exempt(text: &str, chars: &[Sch]) -> Option<&'static str> {
    let lower = text.to_lowercase();
    for kw in LINE_EXEMPT_KEYWORDS {
        if lower.contains(kw) {
            return Some("图片/URL标签行");
        }
    }
    // 致谢行：含「感谢」+ 月票/打赏，或含 p站ID/友情作画/大触
    if text.contains("感谢") && LINE_EXEMPT_THANKS.iter().any(|kw| text.contains(kw)) {
        return Some("致谢行");
    }
    if LINE_EXEMPT_THANKS[2..].iter().any(|kw| text.contains(kw)) {
        return Some("致谢行");
    }
    // 横幅：【】+群/免费/中转
    if text.contains('【') && text.contains('】') {
        if text.contains('群') || text.contains("免费") || text.contains("中转") {
            return Some("整行横幅");
        }
    }
    // 横幅：月漪+群+号
    if text.contains("月漪") && text.contains('群') && text.contains('号') {
        return Some("整行横幅");
    }
    // 纯颜文字行：括号对内有 emoticon 字符且无 CJK 同音字
    if let Some(reason) = check_pure_emoticon_line(chars) {
        return Some(reason);
    }
    None
}

/// 检查纯颜文字行（整行）。
///
/// 纯颜文字行 = 含 emoticon 构件，且**整行无正常汉字文本**（无普通 CJK 且无 CORE/SUPP）。
/// 避免「他笑了(◕‿◕)」类叙述行被整行豁免。
fn check_pure_emoticon_line(chars: &[Sch]) -> Option<&'static str> {
    if chars.is_empty() {
        return None;
    }
    let has_emoticon = chars.iter().any(|sch| sch.cls.contains(Class::EMOTICON));
    if !has_emoticon {
        return None;
    }
    let has_textual = chars.iter().any(|sch| {
        crate::engine::score::contrib::is_normal_cjk(sch)
            || sch.cls.contains(Class::CORE)
            || sch.cls.contains(Class::SUPP)
    });
    if has_textual {
        return None;
    }
    Some("纯颜文字行")
}

// ================ 段级保护 ================

/// 扫描段级保护模式，返回保护命中列表。
#[doc(hidden)]
pub fn scan_span_protects(chars: &[Sch]) -> Vec<ProtectHit> {
    let n = chars.len();
    let mut hits = Vec::new();

    // 各模式独立扫描，结果合并
    scan_version_numbers(chars, &mut hits);
    scan_measurements(chars, &mut hits);
    scan_dates(chars, &mut hits);
    scan_item_counts(chars, &mut hits);
    scan_math_formulas(chars, &mut hits);
    scan_japanese(chars, &mut hits);
    scan_honorifics(chars, &mut hits);
    scan_roman_labels(chars, &mut hits);
    scan_pure_ascii_words(chars, &mut hits);

    // 颜文字三联征
    scan_emoticon_triples(chars, &mut hits);

    let _ = n;
    hits
}

/// ASCII 字母数字判断。
#[inline]
fn is_ascii_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// 数字判断（含全角、CJK 数词等通过 Sch.digit）。
#[inline]
fn is_digit_char(sch: &Sch) -> bool {
    sch.digit != crate::corpus::bmp::DIGIT_NONE || sch.orig.is_ascii_digit()
}

/// 版本号：[Vv] 或 ver.? + 数字 + . + 数字（可多段）。
fn scan_version_numbers(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = chars[i].orig;
        // 匹配 V / v / ver. / ver
        let start = i;
        if c != 'V' && c != 'v' {
            continue;
        }
        let mut k = i + 1;
        // 可选 'er'
        if k + 1 < n
            && chars[k].orig.to_ascii_lowercase() == 'e'
            && chars[k + 1].orig.to_ascii_lowercase() == 'r'
        {
            k += 2;
        }
        // 可选 '.'
        if k < n && chars[k].orig == '.' {
            k += 1;
        }
        // 必须有数字
        if k >= n || !is_digit_char(&chars[k]) {
            continue;
        }
        // 消费数字
        while k < n && is_digit_char(&chars[k]) {
            k += 1;
        }
        // 必须 '.'
        if k >= n || chars[k].orig != '.' {
            continue;
        }
        k += 1;
        // 必须有数字
        if k >= n || !is_digit_char(&chars[k]) {
            continue;
        }
        while k < n && is_digit_char(&chars[k]) {
            k += 1;
        }
        // 额外 .数字 段
        while k + 1 < n && chars[k].orig == '.' && is_digit_char(&chars[k + 1]) {
            k += 2;
            while k < n && is_digit_char(&chars[k]) {
                k += 1;
            }
        }
        hits.push(ProtectHit {
            start: start as u32,
            end: k as u32,
            reason: ProtectReason::VersionNumber,
        });
        // 跳过已消费部分避免重复
    }
}

/// 计量单位。
const UNITS: &[&str] = &["℃", "ml", "px", "μg", "%", "cm", "kg", "m3", "PM"];

/// 计量：数字 + 单位。
fn scan_measurements(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let origs: Vec<char> = chars.iter().map(|s| s.orig).collect();
    for i in 0..n {
        if !is_digit_char(&chars[i]) {
            continue;
        }
        let start = i;
        let mut k = i;
        while k < n && is_digit_char(&chars[k]) {
            k += 1;
        }
        // 可选小数点+数字
        if k < n && chars[k].orig == '.' && k + 1 < n && is_digit_char(&chars[k + 1]) {
            k += 1;
            while k < n && is_digit_char(&chars[k]) {
                k += 1;
            }
        }
        // 可选空格
        if k < n && chars[k].orig == ' ' {
            k += 1;
        }
        // 可选 /
        if k < n && chars[k].orig == '/' && k + 1 < n {
            // 检查后面是否跟着数字+单位（如 224μg/m3）
        }
        // 匹配单位
        let rest: String = origs[k..].iter().take(4).collect();
        for unit in UNITS {
            if rest.starts_with(unit) {
                let end = k + unit.chars().count();
                hits.push(ProtectHit {
                    start: start as u32,
                    end: end as u32,
                    reason: ProtectReason::Measurement,
                });
                break;
            }
        }
    }
}

/// 日期占位：X月X / XX年 / X年X月 / XX科研XX。
fn scan_dates(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = chars[i].orig;
        if c != 'X' && c != 'x' {
            continue;
        }
        // X月X / X年X月 / XX年 / XX科研XX
        // 尝试匹配连续 X/x 后跟 月/年
        let start = i;
        let mut k = i;
        while k < n && (chars[k].orig == 'X' || chars[k].orig == 'x') {
            k += 1;
        }
        if k < n && chars[k].orig == '月' {
            k += 1;
            // 可选 X 后缀
            while k < n && (chars[k].orig == 'X' || chars[k].orig == 'x') {
                k += 1;
            }
            // 可选 日
            if k < n && chars[k].orig == '日' {
                k += 1;
            }
            hits.push(ProtectHit {
                start: start as u32,
                end: k as u32,
                reason: ProtectReason::DatePlaceholder,
            });
            continue;
        }
        if k < n && chars[k].orig == '年' {
            k += 1;
            // 可选 X月
            let mut k2 = k;
            while k2 < n && (chars[k2].orig == 'X' || chars[k2].orig == 'x') {
                k2 += 1;
            }
            if k2 < n && chars[k2].orig == '月' {
                k = k2 + 1;
            }
            hits.push(ProtectHit {
                start: start as u32,
                end: k as u32,
                reason: ProtectReason::DatePlaceholder,
            });
            continue;
        }
        // XX科研XX
        if k < n && chars[k].orig == '科' && k + 1 < n && chars[k + 1].orig == '研' {
            k += 2;
            while k < n && (chars[k].orig == 'X' || chars[k].orig == 'x') {
                k += 1;
            }
            hits.push(ProtectHit {
                start: start as u32,
                end: k as u32,
                reason: ProtectReason::DatePlaceholder,
            });
        }
    }
}

/// 物品计数：[Xx×] + 数字 或 数字 + [Xx×] + 数字。
fn scan_item_counts(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = chars[i].orig;
        if c == 'X' || c == 'x' || c == '×' {
            // X + 数字
            if i + 1 < n && is_digit_char(&chars[i + 1]) {
                let mut k = i + 1;
                while k < n && is_digit_char(&chars[k]) {
                    k += 1;
                }
                hits.push(ProtectHit {
                    start: i as u32,
                    end: k as u32,
                    reason: ProtectReason::ItemCount,
                });
            }
        }
        if is_digit_char(&chars[i]) {
            // 数字 + X/x/× + 数字
            let start = i;
            let mut k = i;
            while k < n && is_digit_char(&chars[k]) {
                k += 1;
            }
            if k < n {
                let c2 = chars[k].orig;
                if c2 == 'X' || c2 == 'x' || c2 == '×' {
                    k += 1;
                    if k < n && is_digit_char(&chars[k]) {
                        while k < n && is_digit_char(&chars[k]) {
                            k += 1;
                        }
                        hits.push(ProtectHit {
                            start: start as u32,
                            end: k as u32,
                            reason: ProtectReason::ItemCount,
                        });
                    }
                }
            }
        }
    }
}

/// 数学公式：cos / sin / tan / log + 变量数字串。
fn scan_math_formulas(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let origs: Vec<char> = chars.iter().map(|s| s.orig).collect();
    let lower: Vec<char> = origs.iter().map(|c| c.to_ascii_lowercase()).collect();
    for prefix in &["cos", "sin", "tan", "log", "lim", "dy", "dx"] {
        let pchars: Vec<char> = prefix.chars().collect();
        let plen = pchars.len();
        if n < plen {
            continue;
        }
        for i in 0..=(n - plen) {
            if lower[i..i + plen] == pchars[..] {
                let start = i;
                let mut k = i + plen;
                // 消费后续变量/数字/运算符串
                while k < n {
                    let c = origs[k];
                    if is_digit_char(&chars[k])
                        || c.is_ascii_alphabetic()
                        || c == '/'
                        || c == '+'
                        || c == '-'
                        || c == '*'
                        || c == '('
                        || c == ')'
                        || c == '²'
                        || c == '√'
                        || c == '∞'
                        || c == '→'
                        || c == '='
                        || c == ' '
                        || c == 'α'
                        || c == 'β'
                    {
                        k += 1;
                    } else {
                        break;
                    }
                }
                if k > start + plen {
                    hits.push(ProtectHit {
                        start: start as u32,
                        end: k as u32,
                        reason: ProtectReason::MathFormula,
                    });
                }
            }
        }
    }
}

/// 日文：连续假名 ≥2 或 汉字+の+汉字。
fn scan_japanese(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    // 连续假名 ≥2
    let mut i = 0;
    while i < n {
        if is_kana(chars[i].orig) {
            let start = i;
            while i < n && is_kana(chars[i].orig) {
                i += 1;
            }
            if i - start >= 2 {
                hits.push(ProtectHit {
                    start: start as u32,
                    end: i as u32,
                    reason: ProtectReason::Japanese,
                });
            }
        } else {
            i += 1;
        }
    }
    // 汉字+の+汉字
    for i in 0..n.saturating_sub(2) {
        let c0 = chars[i].orig;
        let c1 = chars[i + 1].orig;
        let c2 = chars[i + 2].orig;
        if crate::engine::score::contrib::is_cjk(c0) && c1 == 'の' && crate::engine::score::contrib::is_cjk(c2) {
            hits.push(ProtectHit {
                start: i as u32,
                end: (i + 3) as u32,
                reason: ProtectReason::Japanese,
            });
        }
    }
}

/// 称谓：Dr. / Mr. / Ms. + 字母。
fn scan_honorifics(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let origs: Vec<char> = chars.iter().map(|s| s.orig).collect();
    for prefix in &["Dr.", "Mr.", "Ms.", "Dr", "Mr", "Ms"] {
        let pchars: Vec<char> = prefix.chars().collect();
        let plen = pchars.len();
        if n < plen {
            continue;
        }
        for i in 0..=(n - plen) {
            if origs[i..i + plen] == pchars[..] {
                let mut k = i + plen;
                // 可选 '.'
                if k < n && origs[k] == '.' {
                    k += 1;
                }
                // 跟字母
                if k < n && origs[k].is_ascii_alphabetic() {
                    while k < n && origs[k].is_ascii_alphabetic() {
                        k += 1;
                    }
                    hits.push(ProtectHit {
                        start: i as u32,
                        end: k as u32,
                        reason: ProtectReason::Honorific,
                    });
                }
            }
        }
    }
}

/// 罗马标签：part / 型 / 号 / 药剂 + Ⅰ Ⅱ Ⅲ Ⅳ Ⅴ α β。
fn scan_roman_labels(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let label_chars: &[char] = &['Ⅰ', 'Ⅱ', 'Ⅲ', 'Ⅳ', 'Ⅴ', 'Ⅵ', 'Ⅶ', 'Ⅷ', 'Ⅸ', 'Ⅹ', 'α', 'β', 'ⅰ', 'ⅱ', 'ⅲ', 'ⅳ', 'ⅴ'];

    // 前缀词 + 罗马标签
    let origs: Vec<char> = chars.iter().map(|s| s.orig).collect();
    for prefix in &["part", "Part", "PART"] {
        let pchars: Vec<char> = prefix.chars().collect();
        let plen = pchars.len();
        if n < plen {
            continue;
        }
        for i in 0..=(n - plen) {
            if origs[i..i + plen] == pchars[..] {
                let mut k = i + plen;
                if k < n && label_chars.contains(&origs[k]) {
                    k += 1;
                    hits.push(ProtectHit {
                        start: i as u32,
                        end: k as u32,
                        reason: ProtectReason::RomanLabel,
                    });
                }
            }
        }
    }
    // 汉字标签 + 罗马标签
    for i in 0..n {
        let c = chars[i].orig;
        if c == '型' || c == '号' {
            // 前面找罗马标签
            if i > 0 && label_chars.contains(&chars[i - 1].orig) {
                // 已由前面的扫描覆盖或此处标记
                let start = (i - 1) as u32;
                hits.push(ProtectHit {
                    start,
                    end: (i + 1) as u32,
                    reason: ProtectReason::RomanLabel,
                });
            }
        }
        if c == '药' && i + 1 < n && chars[i + 1].orig == '剂' {
            // 后面找罗马标签
            if i + 2 < n && label_chars.contains(&chars[i + 2].orig) {
                hits.push(ProtectHit {
                    start: i as u32,
                    end: (i + 3) as u32,
                    reason: ProtectReason::RomanLabel,
                });
            }
        }
    }
}

/// 纯 ASCII 词：连续 ASCII 字母数字且区间内无 CJK 同音字。
fn scan_pure_ascii_words(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let mut i = 0;
    while i < n {
        if !chars[i].orig.is_ascii_alphanumeric() {
            i += 1;
            continue;
        }
        let start = i;
        // 可含 . 和 - （如 user10086 / wsxrfvyni / V1.0.02）
        while i < n {
            let c = chars[i].orig;
            if c.is_ascii_alphanumeric() || (c == '.' && i + 1 < n && chars[i + 1].orig.is_ascii_alphanumeric())
            {
                i += 1;
            } else {
                break;
            }
        }
        let end = i;
        // 长度 ≥3 才考虑
        if end - start >= 3 {
            let homo = cjk_homophone_count(chars, start, end);
            if homo == 0 {
                hits.push(ProtectHit {
                    start: start as u32,
                    end: end as u32,
                    reason: ProtectReason::PureAscii,
                });
            }
        }
    }
}

// ================ 颜文字三联征 ================

/// 颜文字三联征扫描。
fn scan_emoticon_triples(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    // 1. 括号配对：() （） [] 且区间长度 ≤20
    scan_paren_pairs(chars, hits);
    // 2. 镜像重复：相同字符左右对称
    scan_mirror(chars, hits);
    // 3. 颜面语法：全为非普通CJK 且 CJK同音字=0 且含EMOTICON/HARD_PUNCT
    scan_emoticon_grammar(chars, hits);
    let _ = n;
}

/// 括号配对扫描。
fn scan_paren_pairs(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    let open_chars: &[char] = &['(', '（', '['];
    let close_chars: &[char] = &[')', '）', ']'];

    for i in 0..n {
        let open = chars[i].orig;
        let open_idx = open_chars.iter().position(|&c| c == open);
        if open_idx.is_none() {
            continue;
        }
        let open_idx = open_idx.unwrap();
        let close = close_chars[open_idx];
        // 向后搜索匹配的闭括号，长度 ≤20
        let max_j = (i + 21).min(n);
        for j in (i + 1)..max_j {
            if chars[j].orig == close {
                let homo = cjk_homophone_count(chars, i, j + 1);
                if homo == 0 {
                    hits.push(ProtectHit {
                        start: i as u32,
                        end: (j + 1) as u32,
                        reason: ProtectReason::EmoticonParen,
                    });
                }
                break;
            }
        }
    }
}

/// 镜像重复扫描：相同字符左右对称分布（⊙…⊙ / ≧…≦ / °…°）。
fn scan_mirror(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    for i in 0..n {
        let c = chars[i].orig;
        if c.is_ascii_alphanumeric() || crate::engine::score::contrib::is_cjk(c) {
            continue;
        }
        // 向后搜索相同字符
        let max_j = (i + 21).min(n);
        for j in (i + 2)..max_j {
            if chars[j].orig == c {
                // 检查 [i, j+1] 区间
                let homo = cjk_homophone_count(chars, i, j + 1);
                if homo == 0 {
                    hits.push(ProtectHit {
                        start: i as u32,
                        end: (j + 1) as u32,
                        reason: ProtectReason::EmoticonMirror,
                    });
                }
                break;
            }
        }
    }
}

/// 颜面语法扫描：区间全为非普通CJK 且 CJK同音字=0 且含EMOTICON/HARD_PUNCT。
fn scan_emoticon_grammar(chars: &[Sch], hits: &mut Vec<ProtectHit>) {
    let n = chars.len();
    if n < 2 {
        return;
    }
    // 扫描连续的「非普通CJK、非ASCII字母数字」区间
    let mut i = 0;
    while i < n {
        let sch = &chars[i];
        if crate::engine::score::contrib::is_normal_cjk(sch)
            || sch.orig.is_ascii_alphanumeric()
        {
            i += 1;
            continue;
        }
        let start = i;
        while i < n {
            let s = &chars[i];
            if crate::engine::score::contrib::is_normal_cjk(s) || s.orig.is_ascii_alphanumeric()
            {
                break;
            }
            i += 1;
        }
        let end = i;
        if end - start < 2 {
            continue;
        }
        let homo = cjk_homophone_count(chars, start, end);
        let has_emoticon_or_punct = chars[start..end]
            .iter()
            .any(|s| s.cls.contains(Class::EMOTICON) || s.cls.contains(Class::HARD_PUNCT));
        if homo == 0 && has_emoticon_or_punct {
            hits.push(ProtectHit {
                start: start as u32,
                end: end as u32,
                reason: ProtectReason::EmoticonGrammar,
            });
        }
    }
}

// ================ 候选级检查 ================

/// 检查候选是否应被保护。
///
/// 返回 `Some(reason)` 表示该候选应标记为 Protected（不删除）。
pub fn check_candidate(
    chars: &[Sch],
    start: usize,
    end: usize,
    has_brand: bool,
) -> Option<ProtectReason> {
    let homo = cjk_homophone_count(chars, start, end);
    // 候选若 cjk_homophone_count == 0 且无品牌锚点 → Protected
    if homo == 0 && !has_brand {
        return Some(ProtectReason::NoCjkHomophone);
    }
    None
}

// ================ 入口 ================

/// 运行 Gate1 全行检查。
pub fn run_gate1(text: &str, chars: &[Sch]) -> Gate1Result {
    let line_exempt_reason = check_line_exempt(text, chars);
    let line_exempt = line_exempt_reason.is_some();

    let protected = if line_exempt {
        // 整行豁免：不产出段级保护（整行已跳过）
        Vec::new()
    } else {
        scan_span_protects(chars)
    };

    Gate1Result {
        line_exempt,
        line_exempt_reason,
        protected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    fn run(text: &str) -> Gate1Result {
        let sh = Shadow::build(text, &tables());
        run_gate1(text, &sh.chars)
    }

    #[test]
    fn img_line_exempt() {
        let r = run(r#"<img src="https://example.com/x.jpg">"#);
        assert!(r.line_exempt);
    }

    #[test]
    fn thanks_line_exempt() {
        let r = run("感谢XXX702的月票支持");
        assert!(r.line_exempt, "致谢行应豁免");
    }

    #[test]
    fn version_number_protected() {
        let r = run("当前版本V1.0.32已发布");
        assert!(r.protected.iter().any(|p| p.reason == ProtectReason::VersionNumber));
    }

    #[test]
    fn measurement_protected() {
        let r = run("温度23℃湿度500ml");
        assert!(r.protected.iter().any(|p| p.reason == ProtectReason::Measurement));
    }

    #[test]
    fn date_placeholder_protected() {
        let r = run("XX年5月28日更新");
        assert!(r.protected.iter().any(|p| p.reason == ProtectReason::DatePlaceholder));
    }

    #[test]
    fn emoticon_paren_protected() {
        let r = run("(⊙.⊙)ა好可爱");
        assert!(
            r.protected.iter().any(|p| p.reason == ProtectReason::EmoticonParen),
            "括号配对应保护"
        );
    }

    #[test]
    fn clean_line_not_exempt() {
        let r = run("少年林夜独自踏上了旅途");
        assert!(!r.line_exempt);
        assert!(r.protected.is_empty());
    }

    #[test]
    fn cjk_homophone_count_watermark() {
        let sh = Shadow::build("冥吴yi⑺巴拔令", &tables());
        let count = cjk_homophone_count(&sh.chars, 0, sh.chars.len());
        assert!(count >= 3, "水印行应有 ≥3 个 CJK 同音字，实际 {}", count);
    }

    #[test]
    fn cjk_homophone_count_emoticon_zero() {
        let sh = Shadow::build("(◕‿◕)★", &tables());
        let count = cjk_homophone_count(&sh.chars, 0, sh.chars.len());
        assert_eq!(count, 0, "颜文字行 CJK 同音字应为 0");
    }

    #[test]
    #[ignore = "临时诊断"]
    fn tmp_scan_breakdown() {
        use std::time::Instant;
        let text = "少年独自走在山间的小路上，风声掠过耳畔。";
        let sh = Shadow::build(text, &tables());
        let c = &sh.chars;
        let n = 200_000;
        macro_rules! t {
            ($name:expr, $body:expr) => {{
                let t0 = Instant::now();
                for _ in 0..n {
                    let mut h = Vec::new();
                    #[allow(clippy::redundant_closure_call)]
                    ($body)(&mut h);
                    std::hint::black_box(&h);
                }
                println!("{:<20} {:?}  {:.3} us", $name, t0.elapsed(), t0.elapsed().as_secs_f64() * 1e6 / n as f64);
            }};
        }
        t!("version", |h: &mut Vec<ProtectHit>| scan_version_numbers(c, h));
        t!("measure", |h: &mut Vec<ProtectHit>| scan_measurements(c, h));
        t!("dates", |h: &mut Vec<ProtectHit>| scan_dates(c, h));
        t!("itemcount", |h: &mut Vec<ProtectHit>| scan_item_counts(c, h));
        t!("math", |h: &mut Vec<ProtectHit>| scan_math_formulas(c, h));
        t!("japanese", |h: &mut Vec<ProtectHit>| scan_japanese(c, h));
        t!("honorifics", |h: &mut Vec<ProtectHit>| scan_honorifics(c, h));
        t!("romanlabels", |h: &mut Vec<ProtectHit>| scan_roman_labels(c, h));
        t!("pureascii", |h: &mut Vec<ProtectHit>| scan_pure_ascii_words(c, h));
        t!("emoticon", |h: &mut Vec<ProtectHit>| scan_emoticon_triples(c, h));
        t!("all", |h: &mut Vec<ProtectHit>| { let _ = scan_span_protects(c); });
    }
}
