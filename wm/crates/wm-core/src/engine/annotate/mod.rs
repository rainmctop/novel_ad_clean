//! Annotate 引擎（边界精修）。**有否决权无发起权**。
//!
//! 本模块是 `ad_scan.py::_edge_word_shrink` / 后处理 2（扩展）/ `_absorb_edge_run`
//! 的**唯一移植实现**，逐条对照，不凭记忆增删规则。
//!
//! 流水线（与 ad_scan 同序）：
//! `收缩（14 规则，10 轮，命中即 restart） → 强字/长度复核 → 左右扩展（各≤2）
//!  → 尾吸收（左右各≤8） → 按起点合并重叠`。
//!
//! `no_regrow`：收缩切掉的位置全集，扩展阶段禁止回拉（跨 span 共享）。
//!
//! **P6 S2 有意偏离** `ad_scan` 一处：`NO_EXPAND_PUNCT` 的前后瞻不再跨越
//! 中文标点吸收**汉字**（`，一` / `。梦` 这类散文续写），仅放行非汉字
//! （`9,8`、`v.8`）与 region 内字符。证据与收益见 `tools/p6_b2a_triage.md`。

use std::collections::HashSet;

use crate::corpus::shadow::{Class, Sch};
use crate::engine::score::contrib::{
    is_cjk_text_punct, is_cutoff, is_edge_punct, is_foreign_alpha, is_normal_cjk, is_strong,
};
use crate::trace::{Reject, RejectReason};

/// 词组最大长度（`PHRASE_MAX_LEN`）。
pub const PHRASE_MAX_LEN: usize = 6;

/// 尾吸收每侧上限（`EDGE_ABSORB_CAP`）。
pub const ABSORB_CAP: usize = 8;

/// 收缩规则枚举（顺序即执行序；命中即 restart 回到 A）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShrinkRule {
    AGeneral,
    BPunctSpace,
    C2StackAdHead,
    P1L,
    P1R,
    P2R,
    P2L,
    P2LR,
    P3R,
    P3L,
    P4Corner,
    C4bGrammar,
    C5Redup,
    C4SentenceHead,
}

/// 固定执行序（供实现与测试比对）。
pub const SHRINK_ORDER: [ShrinkRule; 14] = [
    ShrinkRule::AGeneral,
    ShrinkRule::BPunctSpace,
    ShrinkRule::C2StackAdHead,
    ShrinkRule::P1L,
    ShrinkRule::P1R,
    ShrinkRule::P2R,
    ShrinkRule::P2L,
    ShrinkRule::P2LR,
    ShrinkRule::P3R,
    ShrinkRule::P3L,
    ShrinkRule::P4Corner,
    ShrinkRule::C4bGrammar,
    ShrinkRule::C5Redup,
    ShrinkRule::C4SentenceHead,
];

/// `SENTENCE_INITIAL_CUT`（句首虚词）。
const SENTENCE_INITIAL_CUT: &[char] = &['是'];
/// `GRAMMAR_RIGHT_CUT`（右边缘语法字）。
const GRAMMAR_RIGHT_CUT: &[char] = &['是', '一', '起'];

/// 行上下文（只读视图）。
pub(crate) struct Line<'a> {
    chars: &'a [Sch],
    /// 正则命中位置（`region_idx`）。
    ridx: &'a [bool],
    phrases: &'a HashSet<String>,
}

impl<'a> Line<'a> {
    #[inline]
    fn n(&self) -> usize {
        self.chars.len()
    }

    #[inline]
    fn ch(&self, i: usize) -> char {
        self.chars[i].orig
    }

    #[inline]
    fn in_region(&self, i: usize) -> bool {
        *self.ridx.get(i).unwrap_or(&false)
    }

    /// `line[a:b]` 原文。
    fn sub(&self, a: usize, b: usize) -> String {
        self.chars[a..b].iter().map(|s| s.orig).collect()
    }

    /// 精确词组命中。
    fn phrase(&self, a: usize, b: usize) -> bool {
        if a >= b || b > self.n() {
            return false;
        }
        self.phrases.contains(&self.sub(a, b))
    }

    /// 多段拼接后精确词组命中（`seg1 + seg2 [+ seg3]`）。
    fn phrase_cat(&self, segs: &[(usize, usize)]) -> bool {
        let mut s = String::new();
        for &(a, b) in segs {
            if a >= b || b > self.n() {
                return false;
            }
            for c in &self.chars[a..b] {
                s.push(c.orig);
            }
        }
        self.phrases.contains(&s)
    }
}

/// 强字符类（`CORE | SUPP`）。
#[inline]
fn strong_cls(sch: &Sch) -> bool {
    sch.cls.intersects(Class::CORE) || sch.cls.intersects(Class::SUPP)
}

/// `is_normal_cjk` 且为汉字范围（`\u4e00..=\u9fff`）。
#[inline]
fn is_han(sch: &Sch) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&sch.orig)
}

/// 可扩展字符（照抄 `is_expandable`，另补 `ad_scan` 的 `SPECIAL_SYMBOLS`）。
///
/// ad_scan 把 74 个特殊符号并入 `CORE`，故其扩展阶段能吸收 `〤 〆 〇 ♪` 这类边缘符号；
/// 本项目铁律不允许 `Sm/So` 进 `is_strong`（见 `contrib.rs` 顶部），故这里**只**在
/// 扩展判定补一份符号集，不改变计分/强度口径。
#[inline]
fn is_expandable(sch: &Sch) -> bool {
    let c = sch.orig;
    c.is_ascii_alphabetic()
        || sch.cls.contains(Class::INVISIBLE)
        || is_expand_punct(c)
        || is_strong(sch)
        || is_foreign_alpha(sch)
        || sch.cls.intersects(Class::ENCODED)
        || sch.cls.intersects(Class::EMOTICON)
        || sch.cls.intersects(Class::HARD_PUNCT)
        || is_special_symbol(c)
}

/// `ad_scan.py::SPECIAL_SYMBOLS` 中非 ASCII、非汉字的符号子集（扩展专用，不计分）。
pub const SPECIAL_SYMBOLS: &[char] = &[
    '∞', '∠', '〼', 'Ⴙ', 'ɘ', 'і', 'ṽ', '𝟁', 'ս', 'ᑎ', 'ꬲ', 'ᖇ', '𝘒', 'Ƨ', '⁤', '\u{200f}', '𝗡',
    '𐍇', '\u{200e}', 'ԛ', 'ɲ', '𐍅', '𝛆', 'Ꮕ', 'η', '𝙰', 'ↀ', '〫', '〬', '〶', 'ι', '⁣', '〓', '〃',
    '〜', '〾', '〟', '〭', '〇', '〽', '〆', '〠', '〄', '〰', '〈', '〉', '〯', '〞', '〮', '〚', '〛',
    '〖', '〗', '〘', '〙', '〔', '〕', 'Ⅹ', '∆', '『', '』', '⊖', '〤', '〧', '〨', 'ƻ',
    '\u{200d}', '𝖟', '〩', '々', '↗', '°', 'Ῠ', 'Ꮼ',
];

/// `SPECIAL_SYMBOLS` 的 O(1) 成员判定（BMP 位图；增补平面字符线性兜底）。
pub fn is_special_symbol(c: char) -> bool {
    // 先按 BMP 位图快判（绝大多数符号 < U+10000）。
    static BMP: std::sync::OnceLock<[u64; 1024]> = std::sync::OnceLock::new();
    let bits = BMP.get_or_init(|| {
        let mut b = [0u64; 1024];
        for &x in SPECIAL_SYMBOLS {
            let cp = x as usize;
            if cp < 0x10000 {
                b[cp >> 6] |= 1u64 << (cp & 63);
            }
        }
        b
    });
    let cp = c as usize;
    if cp < 0x10000 {
        (bits[cp >> 6] >> (cp & 63)) & 1 == 1
    } else {
        SPECIAL_SYMBOLS.contains(&c)
    }
}

/// 不可扩展标点（`NO_EXPAND_PUNCT`）。
#[inline]
pub fn is_no_expand_punct(c: char) -> bool {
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
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201c}'
            | '\u{201d}'
    )
}

/// `EXPAND_PUNCT = (EDGE_PUNCT − NO_EXPAND_PUNCT) ∪ {^ & | \ `}`。
#[inline]
pub fn is_expand_punct(c: char) -> bool {
    (is_edge_punct(c) && !is_no_expand_punct(c)) || matches!(c, '^' | '&' | '|' | '\\' | '`')
}

/// `_is_dol`：数字/ASCII 字母/外文字母。
#[inline]
fn is_dol(sch: &Sch) -> bool {
    sch.orig.is_ascii_digit() || sch.orig.is_ascii_alphabetic() || is_foreign_alpha(sch)
}

/// `_absorbable`：ASCII 数字/字母、外文字母、隐形格式字符。
#[inline]
fn absorbable(sch: &Sch) -> bool {
    sch.orig.is_ascii_digit()
        || sch.orig.is_ascii_alphabetic()
        || is_foreign_alpha(sch)
        || sch.cls.contains(Class::INVISIBLE)
}

/// 左扩展拒绝：拉入字 `chars[ns-1]` 是某可信词组的**尾**。
fn expand_block_left(l: &Line<'_>, ns: usize) -> bool {
    for k in 2..=PHRASE_MAX_LEN {
        if k > ns {
            break;
        }
        if l.phrase(ns - k, ns) {
            return true;
        }
    }
    false
}

/// 右扩展拒绝：拉入字 `chars[ne]` 是某可信词组的**头**。
fn expand_block_right(l: &Line<'_>, ne: usize) -> bool {
    for k in 2..=PHRASE_MAX_LEN {
        if ne + k > l.n() {
            break;
        }
        if l.phrase(ne, ne + k) {
            return true;
        }
    }
    false
}

/// 扩展端 bigram 一致性拦截（`_edge_bigram_expand_block`）。
fn bigram_expand_block(l: &Line<'_>, pulled: &Sch, inner: &Sch, a: usize, b: usize) -> bool {
    if !strong_cls(pulled) {
        return false;
    }
    if is_strong(inner) || strong_cls(inner) {
        return false;
    }
    l.phrase(a, b)
}

/// 迭代收缩。返回 `(ns, ne, cutpos)`。
///
/// 规则序固定：`A → B → C2 → P1L → P1R → P2R → P2L → P2LR → P3R → P3L → P4`
/// `→ C4b → C5 → C4`；任一规则命中即 restart（最多 10 轮）。
#[allow(clippy::int_plus_one, clippy::mut_range_bound)] // 保留与 ad_scan 逐行对齐的边界写法
pub(crate) fn shrink(l: &Line<'_>, s: usize, e: usize) -> (usize, usize, Vec<usize>) {
    let n = l.n();
    let mut ns = s;
    let mut ne = e;

    for _round in 0..10 {
        let mut changed = false;

        // ---- A. 常规正常汉字收缩 ----
        while ne - ns > 1 && is_normal_cjk(&l.chars[ns]) && !l.in_region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 1 && is_normal_cjk(&l.chars[ne - 1]) && !l.in_region(ne - 1) {
            ne -= 1;
            changed = true;
        }

        // ---- B. 边缘中文标点 / 空白剥离 ----
        while ne - ns > 2 && is_cjk_text_punct(l.ch(ne - 1)) && !l.in_region(ne - 1) {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && is_cjk_text_punct(l.ch(ns)) && !l.in_region(ns) {
            ns += 1;
            changed = true;
        }
        while ne - ns > 2 && l.ch(ne - 1).is_whitespace() && ne >= ns + 2 && adish(&l.chars[ne - 2])
        {
            ne -= 1;
            changed = true;
        }
        while ne - ns > 2 && l.ch(ns).is_whitespace() && ns + 1 < ne && adish(&l.chars[ns + 1]) {
            ns += 1;
            changed = true;
        }
        if changed {
            continue;
        }

        let mut cut = false;

        // ---- C2. 叠字广告头（外侧字须在原始 span 之外）----
        if !cut
            && ns >= 2
            && !l.in_region(ns)
            && ns - 1 < s
            && strong_cls(&l.chars[ns])
            && l.ch(ns - 1) == l.ch(ns)
            && ns + 1 < ne
            && !is_strong(&l.chars[ns + 1])
            && l.phrase(ns - 2, ns)
        {
            ns += 1;
            cut = true;
        }
        if !cut
            && ne < n - 1
            && !l.in_region(ne - 1)
            && ne - 1 >= e
            && strong_cls(&l.chars[ne - 1])
            && l.ch(ne) == l.ch(ne - 1)
            && ne >= ns + 2
            && !is_strong(&l.chars[ne - 2])
            && l.phrase(ne + 1, ne + 3)
        {
            ne -= 1;
            cut = true;
        }

        // ---- P1L. 跨词组切割（左）：可信词组以边缘字结尾 ----
        if !cut && ns >= 1 && strong_cls(&l.chars[ns]) && is_han(&l.chars[ns]) {
            for k in 2..=PHRASE_MAX_LEN {
                if k > ns + 1 {
                    break;
                }
                if l.phrase(ns + 1 - k, ns + 1) {
                    ns += 1;
                    cut = true;
                    break;
                }
            }
        }

        // ---- P1R. 跨词组切割（右）：可信词组以边缘字开头 ----
        if !cut && ne < n && strong_cls(&l.chars[ne - 1]) && is_han(&l.chars[ne - 1]) {
            for k in 2..=PHRASE_MAX_LEN {
                if ne - 1 + k > n {
                    break;
                }
                if l.phrase(ne - 1, ne - 1 + k) {
                    ne -= 1;
                    cut = true;
                    break;
                }
            }
        }

        // ---- P2R. 跨广告词组切割（右）：外侧前缀 | 内侧后缀 ----
        if !cut && ne - ns > 1 {
            let mut hit = 0usize;
            'p2r: for len in (2..=PHRASE_MAX_LEN).rev() {
                for i in 1..len {
                    let j = len - i;
                    if i > ns || ne < j + 1 || ne - j <= ns {
                        continue;
                    }
                    let seg_ok =
                        (ne - j..ne).all(|p| is_han(&l.chars[p]) && strong_cls(&l.chars[p]));
                    if !seg_ok {
                        continue;
                    }
                    if l.phrase_cat(&[(ns - i, ns), (ne - j, ne)]) {
                        hit = j;
                        break 'p2r;
                    }
                }
            }
            if hit > 0 {
                ne -= hit;
                cut = true;
            }
        }

        // ---- P2L. 跨广告词组切割（左）：内侧前缀 | 外侧后缀 ----
        if !cut && ne - ns > 1 {
            let mut hit = 0usize;
            'p2l: for len in (2..=PHRASE_MAX_LEN).rev() {
                for i in 1..len {
                    let j = len - i;
                    if ne + i > n || ns + j >= ne {
                        continue;
                    }
                    let seg_ok =
                        (ns..ns + j).all(|p| is_han(&l.chars[p]) && strong_cls(&l.chars[p]));
                    if !seg_ok {
                        continue;
                    }
                    if l.phrase_cat(&[(ns, ns + j), (ne, ne + i)]) {
                        hit = j;
                        break 'p2l;
                    }
                }
            }
            if hit > 0 {
                ns += hit;
                cut = true;
            }
        }

        // ---- P2LR. 跨广告整词切割：内侧头 | 内侧尾 ----
        if !cut && ne - ns > 2 {
            let mut hit = (0usize, 0usize);
            'p2lr: for len in (2..=PHRASE_MAX_LEN).rev() {
                for jl in 1..len {
                    let jr = len - jl;
                    if ns + jl + jr >= ne {
                        continue;
                    }
                    let head = &l.chars[ns..ns + jl];
                    let tail = &l.chars[ne - jr..ne];
                    if !head
                        .iter()
                        .chain(tail.iter())
                        .all(|c| is_han(c) && strong_cls(c))
                    {
                        continue;
                    }
                    if (ns..ns + jl).any(|p| l.in_region(p))
                        || (ne - jr..ne).any(|p| l.in_region(p))
                    {
                        continue;
                    }
                    if l.phrase_cat(&[(ns, ns + jl), (ne - jr, ne)]) {
                        hit = (jl, jr);
                        break 'p2lr;
                    }
                }
            }
            if hit != (0, 0) {
                ns += hit.0;
                ne -= hit.1;
                cut = true;
            }
        }

        // ---- P3R. 完整词组跨右边缘切割 ----
        if !cut
            && ns < ne
            && !l.in_region(ne - 1)
            && strong_cls(&l.chars[ne - 1])
            && is_han(&l.chars[ne - 1])
        {
            let start_lo = ns.max(ne.saturating_sub(PHRASE_MAX_LEN - 1));
            'p3r: for start in start_lo..ne {
                for len in 2..=PHRASE_MAX_LEN {
                    if start + len <= ne - 1 {
                        continue;
                    }
                    if start + len > n {
                        break;
                    }
                    if l.phrase(start, start + len) {
                        ne -= 1;
                        cut = true;
                        break 'p3r;
                    }
                }
            }
        }

        // ---- P3L. 完整词组跨左边缘切割 ----
        if !cut && ns < ne && !l.in_region(ns) && strong_cls(&l.chars[ns]) && is_han(&l.chars[ns]) {
            let start_lo = ns.saturating_sub(PHRASE_MAX_LEN - 1);
            'p3l: for start in start_lo..=ns {
                for len in 2..=PHRASE_MAX_LEN {
                    if start + len <= ns {
                        continue;
                    }
                    if start + len > n {
                        break;
                    }
                    if l.phrase(start, start + len) {
                        ns += 1;
                        cut = true;
                        break 'p3l;
                    }
                }
            }
        }

        // ---- P4. 角组合切割 ----
        if !cut {
            let mut hit: Option<(usize, usize)> = None;
            'p4: for len in (2..=PHRASE_MAX_LEN).rev() {
                for j1 in 0..=len {
                    for j2 in 0..=(len - j1) {
                        if j1 + j2 < 1 || j1 + j2 > ne - ns {
                            continue;
                        }
                        for i1 in 0..=(len - j1 - j2) {
                            let i2 = len - j1 - j2 - i1;
                            if i1 > ns || ne + i2 > n {
                                continue;
                            }
                            let seg_ok = (ns..ns + j1)
                                .chain(ne - j2..ne)
                                .all(|p| is_han(&l.chars[p]) || is_cjk_text_punct(l.ch(p)));
                            if !seg_ok {
                                continue;
                            }
                            if (ns..ns + j1).any(|p| l.in_region(p))
                                || (ne - j2..ne).any(|p| l.in_region(p))
                            {
                                continue;
                            }
                            if l.phrase_cat(&[
                                (ns - i1, ns),
                                (ns, ns + j1),
                                (ne - j2, ne),
                                (ne, ne + i2),
                            ]) {
                                hit = Some((j1, j2));
                                break 'p4;
                            }
                        }
                    }
                }
            }
            if let Some((j1, j2)) = hit {
                ns += j1;
                ne -= j2;
                cut = true;
            }
        }

        // ---- C4b. 右边缘语法字 ----
        if !cut
            && ne < n
            && GRAMMAR_RIGHT_CUT.contains(&l.ch(ne - 1))
            && is_normal_cjk(&l.chars[ne])
            && l.phrase(ne - 1, ne + 1)
        {
            ne -= 1;
            cut = true;
        }

        // ---- C5. 边缘叠词整词切割 ----
        if !cut
            && ns + 1 < ne
            && !l.in_region(ns)
            && !l.in_region(ns + 1)
            && l.ch(ns) == l.ch(ns + 1)
            && is_han(&l.chars[ns])
            && strong_cls(&l.chars[ns])
            && l.phrase(ns, ns + 2)
            && (ns == 0 || is_cjk_text_punct(l.ch(ns - 1)) || is_normal_cjk(&l.chars[ns - 1]))
        {
            ns += 2;
            cut = true;
        }
        if !cut
            && ne >= ns + 2
            && !l.in_region(ne - 1)
            && !l.in_region(ne - 2)
            && l.ch(ne - 1) == l.ch(ne - 2)
            && is_han(&l.chars[ne - 1])
            && strong_cls(&l.chars[ne - 1])
            && l.phrase(ne - 2, ne)
            && (ne >= n || is_cjk_text_punct(l.ch(ne)) || is_normal_cjk(&l.chars[ne]))
        {
            ne -= 2;
            cut = true;
        }

        // ---- C4. 句首虚词 ----
        if !cut
            && ns >= 1
            && !l.in_region(ns)
            && SENTENCE_INITIAL_CUT.contains(&l.ch(ns))
            && is_cjk_text_punct(l.ch(ns - 1))
            && ns + 1 < ne
            && is_normal_cjk(&l.chars[ns + 1])
        {
            ns += 1;
            cut = true;
        }

        if !cut {
            break;
        }
    }

    let mut cutpos = Vec::new();
    cutpos.extend(s..ns);
    cutpos.extend(ne..e);
    (ns, ne, cutpos)
}

/// `_adish`：强字符 / 外文字母 / ASCII 字母。
#[inline]
fn adish(sch: &Sch) -> bool {
    is_strong(sch) || is_foreign_alpha(sch) || sch.orig.is_ascii_alphabetic()
}

/// 左右扩展（各 ≤2），返回新 `(ns, ne)`。
#[allow(clippy::collapsible_if)] // 保留两级条件以对应 ad_scan 的短路语义
pub(crate) fn expand(
    l: &Line<'_>,
    ns0: usize,
    ne0: usize,
    no_regrow: &HashSet<usize>,
) -> (usize, usize) {
    let n = l.n();
    let mut ns = ns0;
    let mut ne = ne0;

    // ---- 左扩展 ----
    for _ in 0..2 {
        if ns == 0 || is_cutoff(&l.chars[ns - 1]) {
            break;
        }
        let ch = &l.chars[ns - 1];
        if l.in_region(ns - 1) {
            ns -= 1;
            continue;
        }
        if no_regrow.contains(&(ns - 1)) {
            break;
        }
        if expand_block_left(l, ns) {
            break;
        }
        if is_dol(ch) {
            if ns >= 2 && is_dol(&l.chars[ns - 2]) {
                break;
            }
            ns -= 1;
            continue;
        }
        if is_no_expand_punct(ch.orig) {
            if ns >= 2 && !is_cutoff(&l.chars[ns - 2]) {
                let next = &l.chars[ns - 2];
                // P6 S2：不跨越中文标点吸收汉字（散文逗号/句号），仅放行非汉字的
                // 数字/字母/符号（`9,8`、`v.8` 这类连通写法）。region 内字符不受限。
                if is_han(next) && !l.in_region(ns - 2) {
                    break;
                }
                if l.in_region(ns - 2) || is_expandable(next) {
                    if is_dol(next) && !l.in_region(ns - 2) {
                        if ns >= 3 && is_dol(&l.chars[ns - 3]) {
                            break;
                        }
                    }
                    ns -= 2;
                    continue;
                }
            }
            break;
        }
        if is_expandable(ch) {
            if strong_cls(ch) && ns < ne {
                let inner = &l.chars[ns];
                if bigram_expand_block(l, ch, inner, ns - 1, ns + 1) {
                    break;
                }
            }
            ns -= 1;
        } else {
            break;
        }
    }

    // ---- 右扩展 ----
    for _ in 0..2 {
        if ne >= n || is_cutoff(&l.chars[ne]) {
            break;
        }
        let ch = &l.chars[ne];
        if l.in_region(ne) {
            ne += 1;
            continue;
        }
        if no_regrow.contains(&ne) {
            break;
        }
        if expand_block_right(l, ne) {
            break;
        }
        if is_dol(ch) {
            if ne + 1 < n && is_dol(&l.chars[ne + 1]) {
                break;
            }
            ne += 1;
            continue;
        }
        if is_no_expand_punct(ch.orig) {
            if ne + 1 < n && !is_cutoff(&l.chars[ne + 1]) {
                let next = &l.chars[ne + 1];
                // P6 S2：同左，跨中文标点不吸收汉字。
                if is_han(next) && !l.in_region(ne + 1) {
                    break;
                }
                if l.in_region(ne + 1) || is_expandable(next) {
                    if is_dol(next) && !l.in_region(ne + 1) {
                        if ne + 2 < n && is_dol(&l.chars[ne + 2]) {
                            break;
                        }
                    }
                    ne += 2;
                    continue;
                }
            }
            break;
        }
        if is_expandable(ch) {
            if strong_cls(ch) && ne > ns {
                let inner = &l.chars[ne - 1];
                if bigram_expand_block(l, ch, inner, ne - 1, ne + 1) {
                    break;
                }
            }
            ne += 1;
        } else {
            break;
        }
    }

    (ns, ne)
}

/// 尾吸收（`_absorb_edge_run`）。`side`：`true` = 左，`false` = 右。
pub(crate) fn absorb(
    l: &Line<'_>,
    ns0: usize,
    ne0: usize,
    no_regrow: &HashSet<usize>,
    left: bool,
) -> (usize, usize) {
    let n = l.n();
    let mut ns = ns0;
    let mut ne = ne0;
    let mut pulled = 0usize;

    if !left {
        let mut i = ne;
        while pulled < ABSORB_CAP && i < n {
            let ch = &l.chars[i];
            if ch.orig.is_whitespace() {
                let mut j = i + 1;
                while j < n && l.chars[j].orig.is_whitespace() {
                    j += 1;
                }
                if j < n
                    && absorbable(&l.chars[j])
                    && !is_cutoff(&l.chars[j])
                    && !no_regrow.contains(&j)
                {
                    pulled += 1;
                    i = j;
                    continue;
                }
                break;
            }
            if absorbable(ch) && !is_cutoff(ch) && !no_regrow.contains(&i) {
                pulled += 1;
                i += 1;
                continue;
            }
            break;
        }
        ne = i;
    } else {
        let mut i = ns;
        while pulled < ABSORB_CAP && i > 0 {
            let ch = &l.chars[i - 1];
            if ch.orig.is_whitespace() {
                let mut j = i - 1;
                while j > 0 && l.chars[j - 1].orig.is_whitespace() {
                    j -= 1;
                }
                if j > 0
                    && absorbable(&l.chars[j - 1])
                    && !is_cutoff(&l.chars[j - 1])
                    && !no_regrow.contains(&(j - 1))
                {
                    pulled += 1;
                    i = j;
                    continue;
                }
                break;
            }
            if absorbable(ch) && !is_cutoff(ch) && !no_regrow.contains(&(i - 1)) {
                pulled += 1;
                i -= 1;
                continue;
            }
            break;
        }
        ns = i;
    }
    (ns, ne)
}

/// 完整精修：收缩 → 复核 → 扩展 → 尾吸收 → 合并。
///
/// 返回 `(最终区间列表, 拒因列表)`。`spans` 为复核前候选（码点区间）。
pub fn refine(
    chars: &[Sch],
    spans: &[(usize, usize)],
    ridx: &[bool],
    regions: &[(usize, usize)],
    phrases: &HashSet<String>,
    rejects_max: usize,
) -> (Vec<(usize, usize)>, Vec<Reject>) {
    let n = chars.len();
    if spans.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let l = Line {
        chars,
        ridx,
        phrases,
    };
    // 前缀和：难字（强字或 region 覆盖）与外文字母。
    let mut ad_prefix = vec![0u32; n + 1];
    let mut foreign_prefix = vec![0u32; n + 1];
    for i in 0..n {
        ad_prefix[i + 1] = ad_prefix[i] + u32::from(is_strong(&chars[i]) || l.in_region(i));
        foreign_prefix[i + 1] = foreign_prefix[i] + u32::from(is_foreign_alpha(&chars[i]));
    }

    let mut kept: Vec<(usize, usize)> = Vec::new();
    let mut rejects: Vec<Reject> = Vec::new();
    let mut no_regrow: HashSet<usize> = HashSet::new();
    let mut kept_orig: Vec<(usize, usize)> = Vec::new();

    for &(s, e) in spans {
        let (ns, ne, cutpos) = shrink(&l, s, e);
        no_regrow.extend(cutpos);
        let has_regex_in_span = regions.iter().any(|&(rs, re)| ns <= rs && ne >= re);
        let special = has_regex_in_span || foreign_prefix[ne] - foreign_prefix[ns] >= 3;
        let ws = ad_prefix[ne] - ad_prefix[ns];
        let (keep, reason) = if !special && ws < 3 {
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
            kept.push((ns, ne));
            kept_orig.push((s, e));
        } else if rejects.len() < rejects_max {
            let (rr, detail) = reason.unwrap();
            let mut rej = Reject::new(s as u32, e as u32, rr);
            rej.detail = Some(format!("after=[{ns}..{ne}] {detail}"));
            rejects.push(rej);
        }
    }

    if kept.is_empty() {
        return (Vec::new(), rejects);
    }

    // 扩展 + 尾吸收
    let mut expanded: Vec<(usize, usize)> = Vec::with_capacity(kept.len());
    for &(s, e) in &kept {
        let (mut ns, mut ne) = expand(&l, s, e, &no_regrow);
        let (ns2, ne2) = absorb(&l, ns, ne, &no_regrow, true);
        ns = ns2;
        ne = ne2;
        let (ns2, ne2) = absorb(&l, ns, ne, &no_regrow, false);
        ns = ns2;
        ne = ne2;
        expanded.push((ns, ne));
    }

    // 按起点排序后合并重叠（`cs <= pe` 合并）
    expanded.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(expanded.len());
    for (cs, ce) in expanded {
        if let Some(last) = merged.last_mut() {
            if cs <= last.1 {
                last.1 = last.1.max(ce);
                continue;
            }
        }
        merged.push((cs, ce));
    }

    // 兜底：未被覆盖的正则区并入（死区不再回填，此处只在无死区记录时并）
    for &(rs, re) in regions {
        if !merged.iter().any(|&(s, e)| s <= rs && e >= re) {
            let overlaps_dead = kept_orig.iter().any(|&(s, e)| s <= rs && re <= e);
            if !overlaps_dead {
                merged.push((rs, re));
            }
        }
    }
    merged.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(merged.len());
    for (cs, ce) in merged {
        if let Some(last) = out.last_mut() {
            if cs <= last.1 {
                last.1 = last.1.max(ce);
                continue;
            }
        }
        out.push((cs, ce));
    }
    (out, rejects)
}

#[cfg(test)]
mod p6_tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::corpus::shadow::Shadow;

    /// P6.0 S2.3 断言：EXTRA_WORDS 补入 CORE 后，边缘扩展必须能纳入 麇/囷。
    #[test]
    fn p6_expand_extra_words_core() {
        let t = tables();
        let sh = Shadow::build("ba彡另⑼⊙qi究巫芭麇", &t);
        assert!(
            is_expandable(&sh.chars[sh.chars.len() - 1]),
            "麇 必须可扩展"
        );
        assert!(
            is_expandable(&{
                let s2 = Shadow::build("囷", &t);
                s2.chars[0]
            }),
            "囷 必须可扩展"
        );
    }

    #[test]
    fn p6_expand_right_includes_jun() {
        let t = tables();
        let sh = Shadow::build("ba彡另⑼⊙qi究巫芭麇", &t);
        let ridx = vec![false; sh.chars.len()];
        let phrases = HashSet::new();
        let line = Line {
            chars: &sh.chars,
            ridx: &ridx,
            phrases: &phrases,
        };
        let (ns, ne) = expand(&line, 0, sh.chars.len() - 1, &HashSet::new());
        assert_eq!((ns, ne), (0, sh.chars.len()), "右扩展应纳入 麇");
    }

    #[test]
    fn p6_expand_left_includes_qun() {
        let t = tables();
        let sh = Shadow::build("囷伊弍零删児令齐斯ba,", &t);
        let ridx = vec![false; sh.chars.len()];
        let phrases = HashSet::new();
        let line = Line {
            chars: &sh.chars,
            ridx: &ridx,
            phrases: &phrases,
        };
        let (ns, ne) = expand(&line, 1, sh.chars.len(), &HashSet::new());
        assert_eq!((ns, ne), (0, sh.chars.len()), "左扩展应纳入 囷");
    }
}
