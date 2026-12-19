//! 最小复核 + 加固闸门（P2.5）。
//!
//! 只移植 ad_scan `_edge_word_shrink` 的 **A（常规正常汉字收缩）/ B（边缘标点/空白剥离）**
//! 两规则，外加 `find_ad_spans` 的「后处理 1」强字复核。
//! **不做** P1L/P1R/P2/P3/P4 词组切割、边界扩展、尾吸收 —— 那些属 P3。
//!
//! 复核通过后再过 §2.3 加固闸门：满足 A（白名单群号）或 B（digit_len≥5 且 exotic≥2 且
//! (brand_anchor 或 cjk_homophone≥3)）方进 `final_spans`；否则降为 [`Tier::C`] 人工队列。
//!
//! 目标（硬指标）：干净书 `final_spans` = 0。

use std::collections::HashSet;

use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{
    is_cjk_text_punct, is_foreign_alpha, is_normal_cjk, is_strong,
};
use crate::engine::score::families::{
    LIAO_CHARS, LING_CHARS, MENG_CHARS, QUN_CHARS, YI_CHARS, YUE_CHAR, YUE_CHARS,
};
use crate::report::Tier;
use crate::trace::{Reject, RejectReason};

/// 复核记录的片段结果。
#[derive(Clone, Copy, Debug)]
pub struct ReviewedSpan {
    /// 收缩后起点（码点）。
    pub ns: usize,
    /// 收缩后终点（码点，开区间）。
    pub ne: usize,
    /// 收缩前起点。
    pub os: usize,
    /// 收缩前终点。
    pub oe: usize,
}

/// 闸门分析信号。
#[derive(Clone, Debug, Default)]
pub struct SpanSignals {
    /// 可解码数字记号个数（编码/罗马/拼音/汉字同音/ASCII）。
    pub digit_len: u32,
    /// 异质信号：非 ASCII 异体字母 + 编码数字(No/Nl) + 罗马字形 + 拼音字形（EMOTICON 不计）。
    pub exotic: u32,
    /// 区间内 CORE/SUPP 汉字个数。
    pub cjk_homo: u32,
    /// 是否命中品牌锚点（Brand/Lingmeng/Qunliao 族）。
    pub brand: bool,
    /// 解码得到的数字串（用于白名单比对）。
    pub digits: String,
}

// ================ A/B 收缩 ================

/// `adish(c) = is_strong(c) || is_foreign_alpha(c) || c.is_ascii_alphabetic()`。
#[inline]
fn adish(sch: &Sch) -> bool {
    is_strong(sch) || is_foreign_alpha(sch) || sch.orig.is_ascii_alphabetic()
}

/// A/B 两规则迭代收缩（不做词组切割）。返回 `(ns, ne)`。
pub fn shrink_ab(chars: &[Sch], s: usize, e: usize, region_mask: &[bool]) -> (usize, usize) {
    let mut ns = s;
    let mut ne = e;
    let in_region = |i: usize| *region_mask.get(i).unwrap_or(&false);
    loop {
        let mut changed = false;
        // ---- A. 常规正常汉字收缩 ----
        while ne - ns > 1 && is_normal_cjk(&chars[ns]) && !in_region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 1 && is_normal_cjk(&chars[ne - 1]) && !in_region(ne - 1) {
            ne -= 1;
            changed = true;
        }
        // ---- B. 边缘中文标点 / 空白剥离 ----
        while ne - ns > 2 && is_cjk_text_punct(chars[ne - 1].orig) && !in_region(ne - 1) {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && is_cjk_text_punct(chars[ns].orig) && !in_region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 2
            && chars[ne - 1].orig.is_whitespace()
            && ne - 2 >= ns
            && adish(&chars[ne - 2])
        {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && chars[ns].orig.is_whitespace() && ns + 1 < ne && adish(&chars[ns + 1])
        {
            ns += 1;
            changed = true;
        }
        if !changed {
            break;
        }
    }
    (ns, ne)
}

/// 复核收缩后的候选：不足强字/长度者丢弃并记 [`Reject`]。
///
/// `ad_count`（收缩后区间）＝ `is_strong` 或落在正则区内的字符数；`foreign_count` 同理。
/// 均就地重算（前缀和，O(n) 单遍），避免跨模块传参。
pub fn review_spans(
    chars: &[Sch],
    spans: &[(usize, usize)],
    region_mask: &[bool],
    regions: &[(usize, usize)],
    rejects_max: usize,
) -> (Vec<ReviewedSpan>, Vec<Reject>) {
    let n = chars.len();
    // 快路径：无候选可复核时，直接返回（省去每行两条 O(n) 前缀和的构建）。
    if spans.is_empty() {
        return (Vec::new(), Vec::new());
    }
    // ad_prefix：is_strong || region 覆盖；foreign_prefix：外文字母。
    let mut ad_prefix = vec![0u32; n + 1];
    let mut foreign_prefix = vec![0u32; n + 1];
    for i in 0..n {
        ad_prefix[i + 1] =
            ad_prefix[i] + u32::from(is_strong(&chars[i]) || *region_mask.get(i).unwrap_or(&false));
        foreign_prefix[i + 1] = foreign_prefix[i] + u32::from(is_foreign_alpha(&chars[i]));
    }

    let mut kept: Vec<ReviewedSpan> = Vec::with_capacity(spans.len());
    let mut rejects: Vec<Reject> = Vec::new();
    for &(s, e) in spans {
        let (ns, ne) = shrink_ab(chars, s, e, region_mask);
        let has_regex_in_span = regions.iter().any(|&(rs, re)| ns <= rs && ne >= re);
        let foreign = foreign_prefix[ne] - foreign_prefix[ns];
        let special_in_span = has_regex_in_span || foreign >= 3;
        let ws = ad_prefix[ne] - ad_prefix[ns];
        let (keep, reason) = if !special_in_span && ws < 3 {
            (
                false,
                Some((
                    RejectReason::LowStrong,
                    format!("强字复核: 收缩后仅{ws}个强字(<3)且无正则/外文证据"),
                )),
            )
        } else {
            let min_keep = if has_regex_in_span { 2 } else { 5 };
            if ne - ns >= min_keep {
                (true, None)
            } else {
                (
                    false,
                    Some((
                        RejectReason::TooShort,
                        format!("长度复核: 收缩后剩余{}字<最少保留{min_keep}", ne - ns),
                    )),
                )
            }
        };
        if keep {
            kept.push(ReviewedSpan {
                ns,
                ne,
                os: s,
                oe: e,
            });
        } else if rejects.len() < rejects_max {
            let (rr, detail) = reason.unwrap();
            let mut rej = Reject::new(s as u32, e as u32, rr);
            rej.detail = Some(format!("after=[{ns}..{ne}] {detail}"));
            rejects.push(rej);
        }
    }
    (kept, rejects)
}

// ================ 闸门分析 ================

/// 是否品牌锚点字符（Brand/Lingmeng/Qunliao 族，或 `Class::BRAND`）。
#[inline]
fn is_brand_anchor(sch: &Sch) -> bool {
    if sch.cls.contains(Class::BRAND) {
        return true;
    }
    let c = sch.orig;
    c == YUE_CHAR
        || YUE_CHARS.contains(&c)
        || YI_CHARS.contains(&c)
        || LING_CHARS.contains(&c)
        || MENG_CHARS.contains(&c)
        || QUN_CHARS.contains(&c)
        || LIAO_CHARS.contains(&c)
}

/// 拼音 token（值，`None` 表示非数字型拼音如 qun/yue/liao）。
const PY_VALUES: &[(&str, Option<u8>)] = &[
    ("jiu", Some(9)),
    ("liu", Some(6)),
    ("san", Some(3)),
    ("ling", Some(0)),
    ("yi", Some(1)),
    ("si", Some(4)),
    ("wu", Some(5)),
    ("qi", Some(7)),
    ("ba", Some(8)),
    ("er", Some(2)),
    ("qun", None),
    ("yue", None),
    ("liao", None),
];

/// 罗马核心（值）。
const ROMAN_VALUES: &[(&str, u8)] = &[
    ("viii", 8),
    ("vii", 7),
    ("iii", 3),
    ("ii", 2),
    ("ix", 9),
    ("xi", 1),
    ("vi", 6),
    ("iv", 4),
    ("v", 5),
    ("x", 0),
    ("i", 1),
];

/// 词边界（照抄 families `boundary_ok` 语义）。
#[inline]
fn boundary_ok(chars: &[Sch], s: usize, e: usize) -> bool {
    let rn = |c: char| c.is_ascii_alphabetic() && !matches!(c.to_ascii_uppercase(), 'I' | 'V');
    let before = s == 0 || !rn(chars[s - 1].orig);
    let after = e >= chars.len() || !rn(chars[e].orig);
    before && after
}

#[inline]
fn match_lit(chars: &[Sch], i: usize, lit: &str) -> Option<usize> {
    let mut k = i;
    for lc in lit.chars() {
        if k >= chars.len() || chars[k].orig.to_ascii_lowercase() != lc {
            return None;
        }
        k += 1;
    }
    Some(k)
}

/// 分析区间 [s, e) 的闸门信号。
pub fn analyze_span(chars: &[Sch], s: usize, e: usize) -> SpanSignals {
    let mut sig = SpanSignals::default();
    let mut dig = String::new();
    let mut i = s;
    while i < e {
        let sch = &chars[i];
        let c = sch.orig;
        // 1. 表内数字（编码/罗马/汉字同音/全角/ASCII 入表者）。
        if let Some(d) = sch.digit() {
            sig.digit_len += 1;
            dig.push((b'0' + (d.v % 10)) as char);
            if is_brand_anchor(sch) {
                sig.brand = true;
            }
            if cls_nonscii_signal(sch) {
                sig.exotic += 1;
            }
            i += 1;
            continue;
        }
        // 2. ASCII / 全角数字（未入表者）。
        if c.is_ascii_digit() || (0xFF10..=0xFF19).contains(&(c as u32)) {
            sig.digit_len += 1;
            let v = if c.is_ascii_digit() {
                (c as u8 - b'0') as u32
            } else {
                c as u32 - 0xFF10
            };
            dig.push((b'0' + (v % 10) as u8) as char);
            i += 1;
            continue;
        }
        // 3. ASCII 字母：拼音 / 罗马 token。
        if c.is_ascii_alphabetic() {
            let mut matched = false;
            for &(py, val) in PY_VALUES {
                if let Some(end) = match_lit(chars, i, py) {
                    if boundary_ok(chars, i, end) && end <= e {
                        sig.digit_len += 1;
                        sig.exotic += 1; // 拼音字形
                        if let Some(v) = val {
                            dig.push((b'0' + v) as char);
                        }
                        i = end;
                        matched = true;
                        break;
                    }
                }
            }
            if matched {
                continue;
            }
            for &(rc, val) in ROMAN_VALUES {
                if let Some(end) = match_lit(chars, i, rc) {
                    if boundary_ok(chars, i, end) && end <= e {
                        sig.digit_len += 1;
                        sig.exotic += 1; // 罗马字形
                        dig.push((b'0' + (val % 10)) as char);
                        i = end;
                        matched = true;
                        break;
                    }
                }
            }
            if matched {
                continue;
            }
            i += 1;
            continue;
        }
        // 4. 非 ASCII 外文字母 / 编码符号。
        if is_brand_anchor(sch) {
            sig.brand = true;
        }
        if cls_nonscii_signal(sch) {
            sig.exotic += 1;
            sig.digit_len += 1;
        }
        i += 1;
    }
    sig.digits = dig;
    sig.cjk_homo = crate::arbiter::gate1::cjk_homophone_count(chars, s, e) as u32;
    sig
}

/// 非 ASCII 异质信号字符（排除 EMOTICON 类）：编码数字 / 异体字母 / 罗马字形。
#[inline]
fn cls_nonscii_signal(sch: &Sch) -> bool {
    if sch.orig.is_ascii() {
        return false;
    }
    if sch.cls.contains(Class::EMOTICON) {
        return false;
    }
    sch.cls.contains(Class::ENCODED)
        || sch.cls.contains(Class::ROMAN)
        || sch.cls.contains(Class::EXOTIC)
}

/// 加固闸门判定（§2.3），返回 `(tier, signals)`。
///
/// - A 分支：数字流命中白名单群号（Exact / Subseq 诱饵≤3 / Repair 汉明≤1）。
/// - B 分支：`digit_len≥5` 且 `exotic≥2` 且 (`brand` 或 `cjk_homo≥3`)。
pub fn gate(
    chars: &[Sch],
    ns: usize,
    ne: usize,
    whitelist: &HashSet<String>,
) -> (Tier, SpanSignals) {
    let sig = analyze_span(chars, ns, ne);
    if whitelist.iter().any(|w| whitelist_match(&sig.digits, w)) {
        return (Tier::B, sig);
    }
    if sig.digit_len >= 5 && sig.exotic >= 2 && (sig.brand || sig.cjk_homo >= 3) {
        return (Tier::B, sig);
    }
    (Tier::C, sig)
}

/// 数字流 vs 白名单群号：Exact / Subseq（诱饵 ≤3）/ Repair（等长汉明 ≤1）。
pub fn whitelist_match(digits: &str, pat: &str) -> bool {
    if pat.is_empty() || !pat.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let a: Vec<u8> = digits.bytes().collect();
    let b: Vec<u8> = pat.bytes().collect();
    if a == b {
        return true;
    }
    // Subseq：pat 为 digits 的子序列，去掉的诱饵位数 ≤3。
    if b.len() <= a.len() && b.len() + 3 >= a.len() {
        let mut j = 0;
        for &ca in &a {
            if j < b.len() && ca == b[j] {
                j += 1;
            }
        }
        if j == b.len() {
            return true;
        }
    }
    // Repair：等长且汉明 ≤1。
    if a.len() == b.len() {
        let d = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
        if d <= 1 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    fn build(text: &str) -> Vec<Sch> {
        Shadow::build(text, &tables()).chars
    }

    fn empty_wl() -> HashSet<String> {
        HashSet::new()
    }

    #[test]
    fn shrink_strips_normal_cjk_and_punct() {
        let chars = build("少年的旅途，");
        let mask = vec![false; chars.len()];
        let (ns, ne) = shrink_ab(&chars, 0, chars.len(), &mask);
        // 普通汉字与中文标点应被剥净，最多剩 1 个边缘字符（收缩保留下界 1）。
        assert!(ne - ns <= 1, "普通汉字/标点应被剥空, got [{ns},{ne})");
    }

    #[test]
    fn gate_rejects_clean_number() {
        // 2023年07月25日：digit_len=8 但 exotic=0 → 拒。
        let chars = build("2023年07月25日");
        let (t, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.digit_len, 8, "digits={}", sig.digits);
        assert_eq!(sig.exotic, 0);
        assert_eq!(t, Tier::C);
    }

    #[test]
    fn gate_rejects_clean_prose_tail() {
        // 「, 就已」：digit_len=2、exotic=0 → 拒。
        let chars = build(", 就已");
        let (t, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.digit_len, 2, "digits={}", sig.digits);
        assert_eq!(sig.exotic, 0);
        assert_eq!(t, Tier::C);
    }

    #[test]
    fn gate_rejects_ascii_version() {
        // V1.0.32：无 exotic → 拒。
        let chars = build("V1.0.32");
        let (t, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.exotic, 0, "ASCII 版本号不应有 exotic");
        assert_eq!(t, Tier::C);
    }

    #[test]
    fn gate_accepts_dense_watermark() {
        // 令斯IX祁san司 = 049734：digit_len=6、exotic=2、cjk_homo=4 → 过。
        let chars = build("令斯IX祁san司");
        let (t, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.digit_len, 6, "digits={}", sig.digits);
        assert_eq!(sig.exotic, 2, "exotic={}", sig.exotic);
        assert_eq!(sig.cjk_homo, 4);
        assert_eq!(t, Tier::B);
    }

    #[test]
    #[ignore = "临时诊断"]
    fn tmp_gate_line549() {
        let cases: &[(&str, usize, usize)] = &[
            ("芭删O氿令qi蹴午罢", 0, 10),
            ("依陵异气似(五)(九)司咎吧", 0, 14),
            ("灵壹淋一企似午疚斯韭八一", 0, 12),
            ("熘淋二弍彡⒋拔拔④", 0, 9),
            ("七)弍珊另是九鳍厁丝灵", 0, 11),
            ("妻貳氵邻师玖起三(四", 0, 10),
            ("气弍叁@另事疚鳍彡咝裠", 0, 11),
            ("二磷爸焐磷IXsan柳揪", 0, 12),
            (" 宭流巴蹴物(八)⊙斯磷呜 ", 0, 13),
            ("企迩三林俬玖奇厁肆", 0, 10),
        ];
        for &(text, s, e) in cases {
            let chars = build(text);
            let e = e.min(chars.len());
            let mask = vec![false; chars.len()];
            let regions: Vec<(usize, usize)> = Vec::new();
            let (kept, rej) = review_spans(&chars, &[(s, e)], &mask, &regions, 64);
            println!("=== {text:?} span=[{s}..{e}) kept={} rej={}", kept.len(), rej.len());
            for r in &kept {
                let sig = analyze_span(&chars, r.ns, r.ne);
                let (t, _) = gate(&chars, r.ns, r.ne, &empty_wl());
                println!(
                    "   kept=[{}..{}] digit_len={} exotic={} cjk_homo={} brand={} digits={:?} tier={:?}",
                    r.ns, r.ne, sig.digit_len, sig.exotic, sig.cjk_homo, sig.brand, sig.digits, t
                );
            }
            if !kept.is_empty() {
                let r = kept[0];
                for i in r.ns..r.ne {
                    let sch = &chars[i];
                    println!(
                        "     {i} {:?} digit={:?} cls={:?}",
                        sch.orig,
                        sch.digit(),
                        sch.cls
                    );
                }
            }
        }
    }

    #[test]
    fn whitelist_match_kinds() {
        assert!(whitelist_match("049734", "049734"));
        assert!(whitelist_match("049734", "04734")); // subseq 诱饵 1
        assert!(whitelist_match("049734", "049735")); // repair 汉明 1
        assert!(!whitelist_match("049734", "123456"));
        assert!(!whitelist_match("049734", "月漪")); // 非数字白名单条目不匹配
    }
}
