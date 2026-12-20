//! 最小复核 + 加固闸门（P2.5）。
//!
//! 只移植 ad_scan `_edge_word_shrink` 的 **A（常规正常汉字收缩）/ B（边缘标点/空白剥离）**
//! 两规则，外加 `find_ad_spans` 的「后处理 1」强字复核。
//! **不做** P1L/P1R/P2/P3/P4 词组切割、边界扩展、尾吸收 —— 那些属 P3。
//!
//! 复核通过后再过 §2.3 加固闸门：满足 A（白名单群号）、B（digit_len≥5 且 exotic≥2 且
//! (brand_anchor 或 cjk_homophone≥3)）或 C（homo≥4、eff_len≥8、strong_ratio≥0.5）
//! 方进 `final_spans`；否则降为 [`Tier::C`] 人工队列。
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
    /// 连续空白折叠为 1 后的有效长度。
    pub eff_len: u32,
    /// 区间内强字符数（含 SUPP）。
    pub strong_count: u32,
    /// `strong_count / eff_len`。
    pub strong_ratio: f32,
    /// P6.0 S5：严格品牌成对（分隔符不含 CJK/ASCII 字母，对应 ad_scan `YUE_SEP`）。
    pub brand_pair: bool,
    /// 区间内常规正常汉字数（gate D 的散文岛限制）。
    pub normal_cjk: u32,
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
    // 前缀和缓冲跨行复用（零语义）：避免每行两次 `vec![0u32; n+1]` 堆分配。
    thread_local! {
        static PREFIX_SCRATCH: std::cell::RefCell<(Vec<u32>, Vec<u32>)> =
            const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
    }
    PREFIX_SCRATCH.with(|cell| {
        let mut guard = cell.borrow_mut();
        let (ad_prefix, foreign_prefix) = &mut *guard;
        ad_prefix.clear();
        ad_prefix.resize(n + 1, 0);
        foreign_prefix.clear();
        foreign_prefix.resize(n + 1, 0);
        for i in 0..n {
            ad_prefix[i + 1] = ad_prefix[i]
                + u32::from(is_strong(&chars[i]) || *region_mask.get(i).unwrap_or(&false));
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
    })
}

// ================ 闸门分析 ================

/// 是否品牌主锚点字符。
///
/// 灵梦/群聊字集的孤立常见字（尤其 `林`）不构成品牌证据；ASCII 品牌词在 token 分支标记。
#[inline]
fn is_brand_anchor(sch: &Sch) -> bool {
    sch.cls.contains(Class::BRAND)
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

/// 品牌族**成对**判定（Lingmeng / Qunliao / Brand）。
///
/// 只认成对出现的品牌字（间隔 ≤5，对应族匹配的 `sep(0..4)`），
/// 避免散文里的孤立常见字（如 `林`）被当作品牌锚点。
fn has_brand_pair(chars: &[Sch]) -> bool {
    let mut ling: Option<usize> = None;
    let mut qun: Option<usize> = None;
    let mut yue: Option<usize> = None;
    for (i, s) in chars.iter().enumerate() {
        let c = s.orig;
        if LING_CHARS.contains(&c) {
            ling = Some(i);
        }
        if QUN_CHARS.contains(&c) {
            qun = Some(i);
        }
        if c == YUE_CHAR || YUE_CHARS.contains(&c) {
            yue = Some(i);
        }
        let near = |p: Option<usize>| p.is_some_and(|p| i - p <= 5);
        if MENG_CHARS.contains(&c) && near(ling) {
            return true;
        }
        if LIAO_CHARS.contains(&c) && near(qun) {
            return true;
        }
        if YI_CHARS.contains(&c) && near(yue) {
            return true;
        }
    }
    false
}

/// gate D 的横幅锚字（不计入散文岛 `normal_cjk`）。
#[inline]
fn is_banner_anchor(c: char) -> bool {
    c == YUE_CHAR
        || YUE_CHARS.contains(&c)
        || c == '漪'
        || c == '灵'
        || c == '靈'
        || MENG_CHARS.contains(&c)
        || QUN_CHARS.contains(&c)
        || LIAO_CHARS.contains(&c)
        || matches!(c, '首' | '发' | '発')
}

/// P6.0 S5：严格品牌成对。
///
/// 分隔符语义照抄 ad_scan `YUE_SEP = [^a-zA-Z\u4e00-\u9fff]{0,4}`：
/// 中间**不得出现 CJK 或 ASCII 字母**，且长度 ≤4。因此「心灵的梦想」「灵感与梦想」
/// 里的 灵→梦 被 `的`/`与` 阻断，**不成对**；「月漪首发」空分隔成对。
/// 品牌成对规则：`(左锚字判定, 右锚字判定)`。
type AnchorPair = (fn(char) -> bool, fn(char) -> bool);

fn strict_brand_pair(chars: &[Sch]) -> bool {
    if chars.is_empty() {
        return false;
    }
    // 注意：YI 只取书名锚字「漪」。ad_scan 的 YI_CHARS 还含 以/已/衣/医 等常用字，
    // 实测会让 clean 书「月以」这类普通片段被 D 捞起（clean 行 1886 破线），故 D 收紧到漪。
    const YI: &str = "漪";
    const LM: &str = "灵靈";
    let sep_ok = |c: char| !c.is_ascii_alphabetic() && !(0x4E00..=0x9FFF).contains(&(c as u32));
    let pairs: [AnchorPair; 3] = [
        (
            |c| c == YUE_CHAR || YUE_CHARS.contains(&c),
            |c| YI.contains(c),
        ),
        (|c| LM.contains(c), |c| MENG_CHARS.contains(&c)),
        (|c| QUN_CHARS.contains(&c), |c| LIAO_CHARS.contains(&c)),
    ];
    for (left, right) in pairs {
        for (i, s) in chars.iter().enumerate() {
            if !left(s.orig) {
                continue;
            }
            let hi = (i + 5).min(chars.len() - 1);
            for j in (i + 1)..=hi {
                if j > i + 1 && !sep_ok(chars[j - 1].orig) {
                    break; // 分隔符被 CJK/ASCII 字母阻断
                }
                if right(chars[j].orig) {
                    return true;
                }
            }
        }
    }
    false
}

/// 分析区间 [s, e) 的闸门信号（无 region 证据；诊断兼容入口）。
pub fn analyze_span(chars: &[Sch], s: usize, e: usize) -> SpanSignals {
    analyze_span_with_region(chars, s, e, &[])
}

/// 分析区间 [s, e) 的闸门信号（P5.9 S2：仅 **Strong** region 计入 `strong_ratio` 分子）。
///
/// `strong_region[i]` 为真表示第 i 个码点落在强证据区间（品牌/群聊/首发/站点/
/// 带边界拼音/多字符罗马核心）；空白、裸 `er`、裸 `I`/`V` 一律为假。
pub fn analyze_span_with_region(
    chars: &[Sch],
    s: usize,
    e: usize,
    strong_region: &[bool],
) -> SpanSignals {
    let mut sig = SpanSignals {
        brand: has_brand_pair(&chars[s..e]),
        brand_pair: strict_brand_pair(&chars[s..e]),
        ..Default::default()
    };
    let mut prev_ws = false;
    for (k, sch) in chars[s..e].iter().enumerate() {
        let ws = sch.orig.is_whitespace();
        if !ws || !prev_ws {
            sig.eff_len += 1;
        }
        prev_ws = ws;
        let in_strong = strong_region.get(s + k).copied().unwrap_or(false);
        if is_strong(sch) || in_strong {
            sig.strong_count += 1;
        }
        if is_normal_cjk(sch) && !is_banner_anchor(sch.orig) {
            sig.normal_cjk += 1;
        }
    }
    sig.strong_ratio = sig.strong_count as f32 / sig.eff_len.max(1) as f32;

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
                        // P5.5：拼音 token 是解码来源，**不计 exotic**（仅罗马/异体字母/编码数字计）。
                        if matches!(py, "qun" | "yue" | "liao") {
                            sig.brand = true;
                        }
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
    // P5.5：`digit_len` 与解码流同源（同一路径，避免 4 位信号 vs 2 位流）。
    sig.digit_len = sig.digits.chars().count() as u32;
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
/// - C 分支：`homo≥4`、`eff_len≥8`、`strong_ratio≥0.5`；保护检查由调用方先行完成。
pub fn gate(
    chars: &[Sch],
    ns: usize,
    ne: usize,
    whitelist: &HashSet<String>,
) -> (Tier, SpanSignals) {
    let sig = analyze_span(chars, ns, ne);
    (tier_for(&sig, whitelist), sig)
}

/// 白名单匹配种类（S3：Repair 不再享有 A 级短路）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WlKind {
    /// 未命中。
    None,
    /// 精确相等。
    Exact,
    /// 群号为数字流子序列（诱饵 ≤3）。
    Subseq,
    /// 等长汉明 ≤1（len ≥8）。
    RepairSame,
    /// 流比群号恰缺 1 位（群号 ≥7 位）。
    RepairMissing,
}

/// 对已就最终区间计算的信号执行 A/B/C 三分支。
pub fn tier_for(sig: &SpanSignals, whitelist: &HashSet<String>) -> Tier {
    let mut best = WlKind::None;
    for w in whitelist {
        let k = whitelist_kind(&sig.digits, w);
        best = match (best, k) {
            (WlKind::Exact, _) | (_, WlKind::Exact) => WlKind::Exact,
            (WlKind::Subseq, _) | (_, WlKind::Subseq) => WlKind::Subseq,
            (WlKind::RepairSame, _) | (_, WlKind::RepairSame) => WlKind::RepairSame,
            (WlKind::RepairMissing, _) | (_, WlKind::RepairMissing) => WlKind::RepairMissing,
            _ => WlKind::None,
        };
    }
    // A 级仅限 Exact / Subseq；Repair 降为 B 级且要求 homo≥3。
    if matches!(best, WlKind::Exact | WlKind::Subseq) {
        return Tier::A;
    }
    if matches!(best, WlKind::RepairSame | WlKind::RepairMissing) && sig.cjk_homo >= 3 {
        return Tier::B;
    }
    if sig.digit_len >= 5 && sig.exotic >= 2 && (sig.brand || sig.cjk_homo >= 3) {
        return Tier::B;
    }
    // C 分支（P2.9 单项调整：strong_ratio 0.5 → 0.4，其余条件不变）。
    if sig.cjk_homo >= 4 && sig.eff_len >= 8 && sig.strong_ratio >= 0.4 {
        return Tier::B;
    }
    // D 分支（P6.0 S5）：品牌横幅。严格成对 + 散文岛 ≤2 + 短横幅 ≤20。
    // 注：本函数只在 Gate1 未保护的候选上调用，保护位由调用方先行 veto。
    if sig.brand_pair && sig.normal_cjk <= 2 && sig.eff_len <= 20 {
        return Tier::B;
    }
    Tier::C
}

/// 数字流 vs 白名单群号：Exact / Subseq（诱饵 ≤3）/ Repair（等长汉明 ≤1 / 缺 1 位）。
pub fn whitelist_kind(digits: &str, pat: &str) -> WlKind {
    if pat.is_empty() || !pat.bytes().all(|b| b.is_ascii_digit()) {
        return WlKind::None;
    }
    let a: Vec<u8> = digits.bytes().collect();
    let b: Vec<u8> = pat.bytes().collect();
    if a == b {
        return WlKind::Exact;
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
            return WlKind::Subseq;
        }
    }
    // Repair-等长：汉明 ≤1（len ≥8）。
    if a.len() == b.len() && a.len() >= 8 {
        let d = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
        if d <= 1 {
            return WlKind::RepairSame;
        }
    }
    // Repair-缺位：流 ⊂ 群号且恰缺 1 位（群号 ≥7 位）。
    if a.len() + 1 == b.len() && b.len() >= 7 {
        let mut j = 0;
        for &cb in &b {
            if j < a.len() && a[j] == cb {
                j += 1;
            }
        }
        if j == a.len() {
            return WlKind::RepairMissing;
        }
    }
    WlKind::None
}

/// 是否命中白名单（任意级别）。
pub fn whitelist_match(digits: &str, pat: &str) -> bool {
    whitelist_kind(digits, pat) != WlKind::None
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
        // 令斯IX祁san司 = 049734：digit_len=6、exotic=1（P5.5 起拼音不计 exotic）、homo=4 → 过。
        let chars = build("令斯IX祁san司");
        let (t, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.digit_len, 6, "digits={}", sig.digits);
        assert_eq!(sig.exotic, 1, "exotic={}", sig.exotic);
        assert_eq!(sig.cjk_homo, 4);
        assert_eq!(t, Tier::B);
    }

    #[test]
    fn gate_c_branch_accepts_dense_homophones_without_exotic() {
        let chars = build("吴吾泗韭扒甲乙丙丁");
        let (tier, sig) = gate(&chars, 0, chars.len(), &empty_wl());
        assert_eq!(sig.cjk_homo, 5);
        assert_eq!(sig.exotic, 0);
        assert_eq!(sig.eff_len, 9);
        assert!(sig.strong_ratio >= 0.5);
        assert_eq!(tier, Tier::B);
    }

    #[test]
    fn gate_a_branch_returns_tier_a() {
        let chars = build("290538713");
        let wl = HashSet::from(["290538713".to_string()]);
        let (tier, _) = gate(&chars, 0, chars.len(), &wl);
        assert_eq!(tier, Tier::A);
    }

    #[test]
    fn whitelist_match_kinds() {
        assert!(whitelist_match("049734", "049734"));
        assert!(whitelist_match("049734", "04734")); // subseq 诱饵 1
                                                     // RepairSame 要求等长且 len≥8（S3 裁决），用 8 位样本验证汉明 1。
        assert!(whitelist_match("04973400", "04973500"));
        assert!(!whitelist_match("049734", "049735")); // len<8 不走 Repair
        assert!(!whitelist_match("049734", "123456"));
        assert!(!whitelist_match("049734", "月漪")); // 非数字白名单条目不匹配
    }

    // ================ P5.9 S2：Strong region 口径断言 ================

    fn strong_mask(chars: &[Sch]) -> Vec<bool> {
        let mut hits = Vec::new();
        crate::engine::score::families::scan_all(chars, false, true, &mut hits);
        let mut m = vec![false; chars.len()];
        for h in hits {
            if h.strength == crate::engine::RegionStrength::Strong {
                for x in m
                    .iter_mut()
                    .take((h.end as usize).min(chars.len()))
                    .skip((h.start as usize).min(chars.len()))
                {
                    *x = true;
                }
            }
        }
        m
    }

    /// 返回 (无 region 口径 ratio, Strong region 口径 ratio)。
    fn ratios(text: &str) -> (f32, f32) {
        let chars = build(text);
        let mask = strong_mask(&chars);
        let plain = analyze_span(&chars, 0, chars.len());
        let strong = analyze_span_with_region(&chars, 0, chars.len(), &mask);
        (plain.strong_ratio, strong.strong_ratio)
    }

    #[test]
    fn s2_ratio_liu_roman_all_strong() {
        // 5 个强字 + liu(3) + VIII(4) = 12/12。
        let (_, r) = ratios("liu芭镹邬VIII另私");
        assert!((r - 1.0).abs() < 1e-6, "strong_ratio={r}");
    }

    #[test]
    fn s2_ratio_extra_words_span_ge_080() {
        // 7 强字（霖覇物揪瘤裙聊）+ ling(4) + san(3) = 14/16。
        let (_, r) = ratios("霖覇?物ling揪san瘤裙〆聊");
        assert!(r >= 0.80, "strong_ratio={r} 应 ≥0.80");
    }

    #[test]
    fn s2_whitespace_does_not_lift_prose() {
        // 纯散文单空格：Whitespace 是 Weak，不得抬高 ratio。
        let text = "少年 独自 走在 山间 的小路上";
        let (plain, strong) = ratios(text);
        assert!(
            (plain - strong).abs() < 1e-6,
            "plain={plain} strong={strong}"
        );
    }

    #[test]
    fn s2_bare_er_does_not_lift() {
        // her/very/water/other 不得因裸 er 抬高（本串实际不命中，ratio 亦不变）。
        let (plain, strong) = ratios("her very water other");
        assert!(
            (plain - strong).abs() < 1e-6,
            "plain={plain} strong={strong}"
        );
        // 显式构造带词边界的裸 er，仍必须是 Weak。
        let chars = build("er 的 er 的");
        let mask = strong_mask(&chars);
        assert!(mask.iter().all(|&b| !b), "裸 er 不得进 strong_region");
    }

    #[test]
    fn s2_version_and_formula_still_rejected() {
        for text in ["V1.0.32", "cos2acos2a-sin2a"] {
            let chars = build(text);
            let mask = strong_mask(&chars);
            let sig = analyze_span_with_region(&chars, 0, chars.len(), &mask);
            assert_eq!(sig.cjk_homo, 0, "{text} homo 必须为 0");
            assert_eq!(tier_for(&sig, &empty_wl()), Tier::C, "{text} 仍须被拒");
        }
    }

    #[test]
    fn s2_clean_line_ratio_below_040() {
        // S1 唯一 clean 破线行 span：「死! 呜呜呜......  」。
        let chars = build("死! 呜呜呜...... ");
        let mask = strong_mask(&chars);
        let sig = analyze_span_with_region(&chars, 0, chars.len(), &mask);
        assert_eq!(sig.cjk_homo, 4);
        assert_eq!(sig.eff_len, 13);
        assert!(
            sig.strong_ratio < 0.4,
            "Strong 口径下 clean 行 ratio={} 必须 <0.4",
            sig.strong_ratio
        );
    }

    // ================ P6.0 S5：gate D 品牌横幅 ================

    fn brand_pair_of(text: &str) -> bool {
        let chars = build(text);
        analyze_span(&chars, 0, chars.len()).brand_pair
    }

    #[test]
    fn p60_gate_d_brand_pair_semantics() {
        assert!(brand_pair_of("月漪首发"), "月漪 空分隔应成对");
        assert!(!brand_pair_of("心灵的梦想"), "灵→梦 被 CJK「的」阻断");
        assert!(!brand_pair_of("灵感与梦想"), "灵→梦 被 CJK「与」阻断");
        // 分隔符含 ASCII 字母同样阻断（YUE_SEP 排除 a-zA-Z）。
        assert!(!brand_pair_of("月abc漪"), "ASCII 字母不在 YUE_SEP 内");
    }

    #[test]
    fn p60_gate_d_tier_b_for_brand_banner() {
        // 纯品牌横幅：无数字、无 homo，A/B/C 均不满足，只有 D 能捞起。
        let chars = build("月漪首发");
        let sig = analyze_span(&chars, 0, chars.len());
        assert_eq!(sig.cjk_homo, 0);
        assert_eq!(tier_for(&sig, &empty_wl()), Tier::B);
        // 散文岛 >2 时不进 D。
        let chars = build("月漪首发然后他又说了一句话");
        let sig = analyze_span(&chars, 0, chars.len());
        assert!(sig.normal_cjk > 2);
        assert_ne!(tier_for(&sig, &empty_wl()), Tier::B);
    }
}
