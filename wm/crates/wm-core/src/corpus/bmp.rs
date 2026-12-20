//! BMP 分类/数字查表：启动时构建一次（约 1ms），**禁止逐字符线性扫描字典**
//! （历史瓶颈：2.33M × 200 ≈ 4.7 亿次比较）。增补平面用小型 `HashMap`。
//!
//! # 裁决 1：Class 位宽 vs BMP 数组 —— 调色板压缩
//!
//! [`Class`] 是 `u32` 位域（公开类型不变），但 BMP 定长数组只存**调色板索引**：
//! `class_idx: [u8; 65536]`（64KB）指向 `palette: Vec<Class>`（≤256 个去重组合，常驻 L1）。
//! `cls(c) = palette[class_idx[c]]`：两次数组访问，无哈希、无字典扫描。
//! 去重组合 >256 时 `build()` 快速失败（[`Error::Asset`]）。
//!
//! 数字值按 `(st<<4)|v` 打包进 `digit: [u8; 65536]`，`0xFF` 表示非数字；
//! `Sys` 由 `Class` 标志位（[`Class::ROMAN`]/[`Class::HAN_STD`]…）推导，不单独占数组。

use std::collections::HashMap;

use crate::assets::{CutoffSet, FoldTable, HomoTable, SuppSet};
use crate::corpus::shadow::{Class, Dig, Sys};
use crate::error::{Error, Result};

/// 数字编码占位：非数字。
pub(crate) const DIGIT_NONE: u8 = 0xFF;
/// 调色板上限。
const PALETTE_MAX: usize = 256;
/// 折叠占位：恒等（`folded == orig`）。
const FOLD_NONE: u8 = 0;

/// 打包 `(强度, 值)`：低 4 位值(0–15)，高 4 位强度(0–3)。
#[inline]
const fn pack_digit(v: u8, st: u8) -> u8 {
    ((st & 0x0F) << 4) | (v & 0x0F)
}

/// 解包 `(值, 强度)`。
#[inline]
const fn unpack_digit(b: u8) -> (u8, u8) {
    (b & 0x0F, b >> 4)
}

/// 增补平面（> U+FFFF）条目兜底。
#[derive(Clone, Copy, Debug)]
pub struct SuppEntry {
    pub cls: Class,
    pub digit: Option<Dig>,
    /// 折叠目标（同形归一）；无映射时为 `orig` 自身。
    pub fold: char,
}

/// 双层查表：BMP 定长合并数组 + 增补平面哈希。
///
/// `bmp[cp]` 单次 4 字节载入即含全部分类/数字/折叠信息（**一条缓存行**），
/// 取代原先三张分离的 64KB 数组（逐字需触 ∈3 条缓存行）：
/// - 低 8 位：调色板索引 → [`Self::palette`]
/// - 次 8 位：打包数字 `(st<<4)|v`；[`DIGIT_NONE`] = 非数字
/// - 再次 8 位：折叠编码；`0` = 恒等，`1..=26` = `b'a' + (v-1)`
pub struct BmpTables {
    /// 合并查表：`(fold<<16) | (digit<<8) | palette_idx`。
    bmp: Box<[u32; 65536]>,
    /// 去重后的 `Class` 组合（首现序，确定性；≤256）。
    palette: Vec<Class>,
    /// Gate1 字级特征；与 `bmp` 同索引。
    gate: Box<[u16; 65536]>,
    /// 增补平面（> U+FFFF）兜底。
    supp: HashMap<char, SuppEntry>,
}

// ---------------- 内置常量表（禁止散落硬编码） ----------------

/// 标准汉字数词。
const HAN_STD: &str = "〇零一二三四五六七八九";
/// 异体/大写数词。
const HAN_VAR: &str = "壹贰叁肆伍陆柒捌玖貳參貮拾佰仟";
/// 品牌锚点族（如「月费群」「月 漪」；`月` 为关键锚字）。
const BRAND: &str = "月玥越阅悦鈅钥悅枂栎曱岄閲";
/// 颜文字构件（非汉字；不含 CORE）。
const EMOTICON: &str = "ωΩΣσδΔдДʘツシಠಥ◕◔°∀∇ᴗ･ᗜヘへლა";
/// 零宽/隐形码点。
const ZERO_WIDTH: &str = "\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}";
/// 中文标点（分隔符）。
const CJK_PUNCT: &str = "，。！？、；：…—·～";
/// 硬标点（括号/引号，参与对称闭合判定）。
const HARD_PUNCT: &str = "()[]{}<>\"'“”‘’（）〔〕【】《》〈〉「」『』〖〗〘〙〚〛";

/// 数字区码位（照抄 ad_scan `NUM_RANGES`）。
const NUM_RANGES: &[(u32, u32)] = &[
    (0x2460, 0x24FF),
    (0x2776, 0x2793),
    (0x2070, 0x2079),
    (0x2160, 0x217F),
    (0xFF10, 0xFF19),
    (0x00B2, 0x00B3),
    (0x00B9, 0x00B9),
    (0x1D400, 0x1D7FF),
];

/// Unicode `No` / `Nl` 类码位区（Unicode 16.0 冻结表）。
const NO_NL_RANGES: &[(u32, u32)] = &[
    (0x00B2, 0x00B3),
    (0x00B9, 0x00B9),
    (0x00BC, 0x00BE),
    (0x09F4, 0x09F9),
    (0x0B72, 0x0B77),
    (0x0BF0, 0x0BF2),
    (0x0C78, 0x0C7E),
    (0x0D58, 0x0D5E),
    (0x0D70, 0x0D78),
    (0x0F2A, 0x0F33),
    (0x1369, 0x137C),
    (0x16EE, 0x16F0),
    (0x17F0, 0x17F9),
    (0x19DA, 0x19DA),
    (0x2070, 0x2070),
    (0x2074, 0x2079),
    (0x2080, 0x2089),
    (0x2150, 0x2182),
    (0x2185, 0x2189),
    (0x2460, 0x249B),
    (0x24EA, 0x24FF),
    (0x2776, 0x2793),
    (0x2CFD, 0x2CFD),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303A),
    (0x3192, 0x3195),
    (0x3220, 0x3229),
    (0x3248, 0x324F),
    (0x3251, 0x325F),
    (0x3280, 0x3289),
    (0x32B1, 0x32BF),
    (0xA6E6, 0xA6EF),
    (0xA830, 0xA835),
    (0x10107, 0x10133),
    (0x10140, 0x10178),
    (0x1018A, 0x1018B),
    (0x102E1, 0x102FB),
    (0x10320, 0x10323),
    (0x10341, 0x10341),
    (0x1034A, 0x1034A),
    (0x103D1, 0x103D5),
    (0x10858, 0x1085F),
    (0x10879, 0x1087F),
    (0x108A7, 0x108AF),
    (0x108FB, 0x108FF),
    (0x10916, 0x1091B),
    (0x109BC, 0x109BD),
    (0x109C0, 0x109CF),
    (0x109D2, 0x109FF),
    (0x10A40, 0x10A48),
    (0x10A7D, 0x10A7E),
    (0x10A9D, 0x10A9F),
    (0x10AEB, 0x10AEF),
    (0x10B58, 0x10B5F),
    (0x10B78, 0x10B7F),
    (0x10BA9, 0x10BAF),
    (0x10CFA, 0x10CFF),
    (0x10E60, 0x10E7E),
    (0x10F1D, 0x10F26),
    (0x10F51, 0x10F54),
    (0x10FC5, 0x10FCB),
    (0x11052, 0x11065),
    (0x111E1, 0x111F4),
    (0x1173A, 0x1173B),
    (0x118EA, 0x118F2),
    (0x11C5A, 0x11C6C),
    (0x11FC0, 0x11FD4),
    (0x12400, 0x1246E),
    (0x16B5B, 0x16B61),
    (0x16E80, 0x16E96),
    (0x1D2C0, 0x1D2D3),
    (0x1D2E0, 0x1D2F3),
    (0x1D360, 0x1D378),
    (0x1E8C7, 0x1E8CF),
    (0x1EC71, 0x1ECAB),
    (0x1ECAD, 0x1ECAF),
    (0x1ECB1, 0x1ECB4),
    (0x1ED01, 0x1ED2D),
    (0x1ED2F, 0x1ED3D),
    (0x1F100, 0x1F10C),
];

#[inline]
fn in_ordered_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    let mut lo = 0;
    let mut hi = ranges.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let (start, end) = ranges[mid];
        if cp < start {
            hi = mid;
        } else if cp > end {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

#[inline]
pub(crate) fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

#[inline]
pub(crate) fn is_plain_numeral(c: char) -> bool {
    c.is_ascii_digit()
        || (0xFF10..=0xFF19).contains(&(c as u32))
        || matches!(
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

#[inline]
pub(crate) fn is_in_num_range(c: char) -> bool {
    in_ordered_ranges(NUM_RANGES, c as u32)
}

#[inline]
pub(crate) fn is_edge_punct(c: char) -> bool {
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

#[inline]
pub(crate) fn is_cjk_text_punct(c: char) -> bool {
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

#[inline]
fn is_line_exempt_anchor(c: char) -> bool {
    matches!(
        c,
        '<' | 'h'
            | 'H'
            | '感'
            | '月'
            | '打'
            | 'p'
            | '友'
            | '大'
            | '【'
            | '】'
            | '群'
            | '免'
            | '中'
            | '漪'
            | '号'
    )
}

#[inline]
fn gate_flags(c: char, cls: Class, digit: u8) -> u16 {
    use crate::corpus::shadow::gate_bits as g;
    let mut bits = 0u16;
    if c.is_ascii_alphabetic() {
        bits |= g::ASCII_ALPHA | g::ASCII_ALNUM;
    } else if c.is_ascii_digit() {
        bits |= g::ASCII_ALNUM;
    }
    if digit != DIGIT_NONE || c.is_ascii_digit() {
        bits |= g::DIGIT;
    }
    if matches!(c, '℃' | 'm' | 'p' | 'μ' | '%' | 'c' | 'k' | 'P') {
        bits |= g::UNIT;
    }
    if c == 'V' || c == 'v' {
        bits |= g::VERSION;
    }
    if matches!(c.to_ascii_lowercase(), 'c' | 's' | 't' | 'l' | 'd') {
        bits |= g::MATH;
    }
    if c == 'D' || c == 'M' {
        bits |= g::HONORIFIC;
    }
    if c == 'p' || c == 'P' {
        bits |= g::ROMAN_PREFIX;
    }
    if c == 'X' || c == 'x' {
        bits |= g::X;
    }
    if c == '×' {
        bits |= g::TIMES;
    }
    if matches!(c as u32, 0x3040..=0x30FF) {
        bits |= g::KANA;
    }
    if cls.contains(Class::ROMAN) || c == 'α' || c == 'β' {
        bits |= g::LABEL;
    }
    if cls.contains(Class::EMOTICON) {
        bits |= g::EMOTICON;
    }
    if c == '(' || c == '（' || c == '[' {
        bits |= g::PAREN;
    }
    if !c.is_ascii_alphanumeric() && !is_cjk(c) && !cls.contains(Class::SEP) {
        bits |= g::MIRROR;
    }
    bits
}

#[inline]
fn strong_parts(c: char, cls: Class) -> bool {
    if is_cjk(c) {
        cls.intersects(Class::CORE | Class::SUPP)
    } else {
        in_ordered_ranges(NUM_RANGES, c as u32) || in_ordered_ranges(NO_NL_RANGES, c as u32)
    }
}

#[inline]
fn normal_cjk_parts(c: char, cls: Class) -> bool {
    is_cjk(c) && !cls.intersects(Class::CORE | Class::SUPP) && !is_plain_numeral(c)
}

#[inline]
fn foreign_parts(c: char, cls: Class) -> bool {
    !c.is_ascii_alphabetic() && !is_cjk(c) && cls.contains(Class::EXOTIC)
}

/// 是否 CJK 汉字（含扩展 A / 兼容区）。
#[inline]
fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

/// 罗马数字（U+2160–U+216B / U+2170–U+217B）→ 数值。
#[inline]
fn roman_digit(c: char) -> Option<u8> {
    let cp = c as u32;
    if (0x2160..=0x216B).contains(&cp) {
        Some((cp - 0x2160 + 1) as u8)
    } else if (0x2170..=0x217B).contains(&cp) {
        Some((cp - 0x2170 + 1) as u8)
    } else {
        None
    }
}

/// 数学字母数字符号中的十进制数字（U+1D7CE–U+1D7FF，增补平面）→ 数值。
#[inline]
fn math_digit(c: char) -> Option<u8> {
    let cp = c as u32;
    if (0x1D7CE..=0x1D7FF).contains(&cp) {
        Some(((cp - 0x1D7CE) % 10) as u8)
    } else {
        None
    }
}

/// 圈号/括号/上下标等**编码数字**（`NUM_RANGES` 内的 `No` 数字形）→ 数值。
///
/// 照抄 ad_scan `unicodedata.numeric()` 语义：`⒐`(U+2490) 等未列入 `DIGIT_HOMO` 的
/// 编码数字同样参与解码与 `exotic_signal` 统计。仅覆盖**明确数字形**（不含 `Ⓐ` 类
/// `So` 圈字母，避免污染 `exotic`）。
#[inline]
fn enclosed_digit(c: char) -> Option<u8> {
    let cp = c as u32;
    let v = match cp {
        0x2460..=0x2473 => 1 + (cp - 0x2460), // ①..⑳
        0x2474..=0x2487 => 1 + (cp - 0x2474), // ⑴..⒇
        0x2488..=0x249B => 1 + (cp - 0x2488), // ⒈..⒛
        0x24EA | 0x24FF => 0,                 // ⓪ ⓿
        0x2776..=0x277F => 1 + (cp - 0x2776), // ❶..❿
        0x2780..=0x2789 => 1 + (cp - 0x2780), // ➀..➉
        0x278A..=0x2793 => 1 + (cp - 0x278A), // ➊..➓
        0x2070 => 0,                          // ⁰
        0x2074..=0x2079 => 4 + (cp - 0x2074), // ⁴..⁹
        0x00B9 => 1,                          // ¹
        0x00B2 => 2,                          // ²
        0x00B3 => 3,                          // ³
        0xFF10..=0xFF19 => cp - 0xFF10,       // ０..９
        _ => return None,
    };
    Some(v as u8)
}

impl BmpTables {
    /// 构建查表（启动一次）。`homo` 提供字符→(值,强度)，`cutoff` 截断字，`fold` 折叠映射，
    /// `supp_set` 补充强字（S2：只打 [`Class::SUPP`] 标志，语义见 [`SuppSet`]）。
    pub fn build(
        homo: &HomoTable,
        cutoff: &CutoffSet,
        fold: &FoldTable,
        supp_set: &SuppSet,
    ) -> Result<Self> {
        const F_ZERO: u16 = 1 << 0;
        const F_HARD: u16 = 1 << 1;
        const F_CJK_PUNCT: u16 = 1 << 2;
        const F_SUPP: u16 = 1 << 3;
        const F_CUTOFF: u16 = 1 << 4;
        const F_BRAND: u16 = 1 << 5;
        const F_EMOTICON: u16 = 1 << 6;
        const F_FOLD: u16 = 1 << 7;
        const F_HOMO: u16 = 1 << 8;
        let mut fixed = Box::new([0u16; 65536]);
        for (s, flag) in [
            (ZERO_WIDTH, F_ZERO),
            (HARD_PUNCT, F_HARD),
            (CJK_PUNCT, F_CJK_PUNCT),
            (BRAND, F_BRAND),
            (EMOTICON, F_EMOTICON),
        ] {
            for c in s.chars() {
                fixed[c as usize] |= flag;
            }
        }
        for &c in &supp_set.chars {
            fixed[c as usize] |= F_SUPP;
        }
        for &c in &cutoff.chars {
            fixed[c as usize] |= F_CUTOFF;
        }
        let mut homo_v = Box::new([0u8; 65536]);
        let mut homo_st = Box::new([0u8; 65536]);
        for (&c, &(v, st)) in &homo.map {
            let cp = c as usize;
            if cp < 0x10000 {
                fixed[cp] |= F_HOMO;
                homo_v[cp] = v;
                homo_st[cp] = st;
            }
        }
        let mut fold_bmp = Box::new([0u8; 65536]);
        for (&src, &tgt) in &fold.map {
            let cp = src as usize;
            if cp < 0x10000 {
                fixed[cp] |= F_FOLD;
                if tgt.is_ascii_lowercase() {
                    fold_bmp[cp] = 1 + (tgt as u8 - b'a');
                }
            }
        }

        let mut bmp: Box<[u32; 65536]> = Box::new([0u32; 65536]);
        let mut palette: Vec<Class> = vec![Class::NONE];
        // 仅低 16 位参与调色板；派生热谓词在条目高 8 位独立存储。
        let mut pal_index = vec![u8::MAX; 1 << 16].into_boxed_slice();
        pal_index[Class::NONE.0 as usize] = 0;
        let mut supp: HashMap<char, SuppEntry> = HashMap::new();

        for cp in 0u32..=0xFFFF {
            let c = match char::from_u32(cp) {
                Some(c) => c,
                // 代理区（非法标量）：归零类，不会被查询。
                None => continue,
            };

            // ---- 基础标志：ASCII / 分隔 / 隐形 / 硬标点 ----
            let mut cls = Class::NONE;
            let mut packed = DIGIT_NONE;
            let f = fixed[cp as usize];

            if cp < 0x80 {
                cls |= Class::ASCII;
            }
            if f & F_ZERO != 0 {
                cls |= Class::INVISIBLE;
            }
            if f & F_HARD != 0 {
                cls |= Class::SEP | Class::HARD_PUNCT;
            } else if c.is_whitespace() || c.is_ascii_punctuation() || f & F_CJK_PUNCT != 0 {
                cls |= Class::SEP;
            }

            // ---- 同音/数字表 ----
            if f & F_HOMO != 0 {
                let v = homo_v[cp as usize];
                let st = homo_st[cp as usize];
                if is_han(c) {
                    cls |= Class::CORE;
                    if HAN_STD.contains(c) {
                        cls |= Class::HAN_STD;
                    } else if HAN_VAR.contains(c) {
                        cls |= Class::HAN_VAR;
                    } else {
                        cls |= Class::HAN_COMMON;
                    }
                } else {
                    cls |= Class::ENCODED;
                }
                if v <= 15 {
                    packed = pack_digit(v, st.min(3));
                }
            }

            // ---- 补充强字（S2：只打 SUPP 标志；仅进 is_strong，不参与计分权重）----
            if f & F_SUPP != 0 {
                cls |= Class::SUPP;
            }

            // ---- 编码数字兜底（`NUM_RANGES` 内未列入 `DIGIT_HOMO` 的数字形，如 `⒐`）----
            if packed == DIGIT_NONE {
                if let Some(v) = enclosed_digit(c) {
                    cls |= Class::ENCODED;
                    if v <= 15 {
                        packed = pack_digit(v, 2);
                    }
                }
            }

            // ---- 罗马数字（未进同音表）----
            if packed == DIGIT_NONE {
                if let Some(v) = roman_digit(c) {
                    cls |= Class::ROMAN;
                    packed = pack_digit(v, 2);
                }
            }

            // ---- 截断字 ----
            if f & F_CUTOFF != 0 {
                cls |= Class::CUTOFF;
            }

            // ---- 折叠（异形字母）：仅 BMP a..z 目标进表 ----
            let fold_u8 = if f & F_FOLD != 0 {
                cls |= Class::EXOTIC;
                fold_bmp[cp as usize]
            } else {
                FOLD_NONE
            };

            // ---- 颜文字 / 品牌锚点 ----
            if f & F_EMOTICON != 0 {
                cls |= Class::EMOTICON;
            }
            if f & F_BRAND != 0 {
                cls |= Class::BRAND;
            }
            if strong_parts(c, cls) {
                cls |= Class::STRONG;
            }
            if normal_cjk_parts(c, cls) {
                cls |= Class::NORMAL_CJK;
            }
            if foreign_parts(c, cls) {
                cls |= Class::FOREIGN;
            }
            if is_plain_numeral(c) {
                cls |= Class::PLAIN_NUMERAL;
            }
            if is_edge_punct(c) {
                cls |= Class::EDGE_PUNCT;
            }
            if is_line_exempt_anchor(c) {
                cls |= Class::EXEMPT_ANCHOR;
            }
            if is_cjk_text_punct(c) {
                cls |= Class::CJK_TEXT_PUNCT;
            }
            if c.is_whitespace() {
                cls |= Class::WHITESPACE;
            }
            // 原临时分类位已消费，复用同一数组保存 Gate1 字级特征。
            fixed[cp as usize] = gate_flags(c, cls, packed);

            // 低 16 位进调色板；8 个热谓词直接存入条目高 8 位，避免调色板随派生位膨胀。
            let base = Class(cls.0 & 0xFFFF);
            let base_key = base.0 as usize;
            // ---- 调色板入位（首现序）----
            let idx = if pal_index[base_key] != u8::MAX {
                pal_index[base_key]
            } else {
                if palette.len() >= PALETTE_MAX {
                    return Err(Error::Asset("class palette overflow".into()));
                }
                let i = palette.len() as u8;
                palette.push(base);
                pal_index[base_key] = i;
                i
            };
            // 单字一条 4 字节：调色板索引 | 数字 | 折叠 | 热谓词。
            bmp[cp as usize] = idx as u32
                | ((packed as u32) << 8)
                | ((fold_u8 as u32) << 16)
                | ((cls.0 & 0x00FF_0000) << 8);
        }

        // ---- 增补平面兜底：数学数字 + 折叠映射 ----
        for cp in 0x1D7CEu32..=0x1D7FF {
            if let Some(c) = char::from_u32(cp) {
                if let Some(v) = math_digit(c) {
                    supp.insert(
                        c,
                        SuppEntry {
                            cls: Class::ENCODED,
                            digit: Some(Dig {
                                v,
                                sys: Sys::Encoded,
                                st: 2,
                            }),
                            fold: c,
                        },
                    );
                }
            }
        }
        for (&src, &tgt) in fold.map.iter() {
            if (src as u32) > 0xFFFF {
                let e = supp.entry(src).or_insert(SuppEntry {
                    cls: Class::NONE,
                    digit: None,
                    fold: src,
                });
                e.cls |= Class::EXOTIC;
                e.fold = tgt;
            }
        }
        // 原实现会对任意增补平面码点执行 NUM_RANGES/No/Nl 判定；固化位标志前补齐这些条目。
        for &(lo, hi) in NUM_RANGES.iter().chain(NO_NL_RANGES) {
            for cp in lo.max(0x10000)..=hi {
                if let Some(c) = char::from_u32(cp) {
                    supp.entry(c).or_insert(SuppEntry {
                        cls: Class::NONE,
                        digit: None,
                        fold: c,
                    });
                }
            }
        }
        for (&c, entry) in &mut supp {
            let mut cls = entry.cls;
            if strong_parts(c, cls) {
                cls |= Class::STRONG;
            }
            if normal_cjk_parts(c, cls) {
                cls |= Class::NORMAL_CJK;
            }
            if foreign_parts(c, cls) {
                cls |= Class::FOREIGN;
            }
            if is_plain_numeral(c) {
                cls |= Class::PLAIN_NUMERAL;
            }
            if is_edge_punct(c) {
                cls |= Class::EDGE_PUNCT;
            }
            if is_line_exempt_anchor(c) {
                cls |= Class::EXEMPT_ANCHOR;
            }
            if is_cjk_text_punct(c) {
                cls |= Class::CJK_TEXT_PUNCT;
            }
            if c.is_whitespace() {
                cls |= Class::WHITESPACE;
            }
            entry.cls = cls;
        }

        Ok(Self {
            bmp,
            palette,
            gate: fixed,
            supp,
        })
    }

    /// 单次载入分类、数字、折叠及 Gate1 字级特征。
    #[inline(always)]
    pub fn lookup_with_gate(&self, c: char) -> (Class, u8, u8, u16) {
        let (cls, digit, fold) = self.lookup(c);
        let gate = if (c as u32) <= 0xFFFF {
            self.gate[c as usize]
        } else {
            gate_flags(c, cls, digit)
        };
        (cls, digit, fold, gate)
    }

    /// 单次载入取全部分类/数字/折叠（热路径：`Shadow::build` 逐字一次表查）。
    ///
    /// 返回 `(cls, digit_u8, fold_u8)`。
    #[inline(always)]
    pub fn lookup(&self, c: char) -> (Class, u8, u8) {
        let cp = c as u32;
        if cp <= 0xFFFF {
            let w = self.bmp[cp as usize];
            (
                Class(self.palette[(w & 0xFF) as usize].0 | ((w >> 8) & 0x00FF_0000)),
                (w >> 8) as u8,
                (w >> 16) as u8,
            )
        } else {
            let e = self.supp.get(&c);
            let cls = e.map_or(Class::NONE, |e| e.cls);
            let digit = e
                .and_then(|e| e.digit)
                .map_or(DIGIT_NONE, |d| pack_digit(d.v, d.st));
            let fold = match e {
                Some(e) if e.fold.is_ascii_lowercase() => 1 + (e.fold as u8 - b'a'),
                _ => FOLD_NONE,
            };
            (cls, digit, fold)
        }
    }

    /// 取字符分类。BMP 走调色板数组，增补平面走 `supp`。
    #[inline(always)]
    pub fn cls(&self, c: char) -> Class {
        let cp = c as u32;
        if cp <= 0xFFFF {
            // ASCII（<128）即数组前缀，同样走两次数组访问，无哈希。
            let w = self.bmp[cp as usize];
            Class(self.palette[(w & 0xFF) as usize].0 | ((w >> 8) & 0x00FF_0000))
        } else {
            self.supp.get(&c).map_or(Class::NONE, |e| e.cls)
        }
    }

    /// 取字符数字值。BMP 走打包数组，增补平面走 `supp`。
    #[inline(always)]
    pub fn digit(&self, c: char) -> Option<Dig> {
        let b = self.digit_u8(c);
        if b == DIGIT_NONE {
            return None;
        }
        let (v, st) = unpack_digit(b);
        Some(Dig {
            v,
            sys: sys_of(self.cls(c)),
            st,
        })
    }

    /// 取字符数字**打包字节** `(st<<4)|v`；[`DIGIT_NONE`] = 非数字。热路径用（避免构造 `Dig`）。
    #[inline(always)]
    pub fn digit_u8(&self, c: char) -> u8 {
        let cp = c as u32;
        if cp <= 0xFFFF {
            (self.bmp[cp as usize] >> 8) as u8
        } else {
            self.supp
                .get(&c)
                .and_then(|e| e.digit)
                .map_or(DIGIT_NONE, |d| pack_digit(d.v, d.st))
        }
    }

    /// 取折叠**编码** `0` = 恒等；`1..=26` = `b'a' + (v-1)`。热路径用。
    #[inline(always)]
    pub fn fold_u8(&self, c: char) -> u8 {
        let cp = c as u32;
        if cp <= 0xFFFF {
            (self.bmp[cp as usize] >> 16) as u8
        } else {
            match self.supp.get(&c) {
                Some(e) if e.fold.is_ascii_lowercase() => 1 + (e.fold as u8 - b'a'),
                _ => FOLD_NONE,
            }
        }
    }

    /// 取折叠字符（同形归一）。无映射时返回自身。
    #[inline(always)]
    pub fn fold(&self, c: char) -> char {
        let v = self.fold_u8(c);
        if v == FOLD_NONE {
            c
        } else {
            (b'a' + (v - 1)) as char
        }
    }

    /// 调色板长度（诊断/测试用）。
    pub fn palette_len(&self) -> usize {
        self.palette.len()
    }
}

/// 由 `Class` 标志位推导数字系统。
#[inline]
pub(crate) fn sys_of(cls: Class) -> Sys {
    if cls.contains(Class::ROMAN) {
        Sys::Roman
    } else if cls.contains(Class::HAN_STD) {
        Sys::HanStd
    } else if cls.contains(Class::HAN_VAR) {
        Sys::HanVar
    } else if cls.contains(Class::HAN_COMMON) {
        Sys::HanCommon
    } else if cls.contains(Class::ENCODED) {
        Sys::Encoded
    } else {
        Sys::Ascii
    }
}

/// 真实内置数据构建的查表（跨模块单测共用）。
#[cfg(test)]
pub(crate) mod testdata {
    use super::*;

    const HOMO_TSV: &str = include_str!("../../../wm-assets/data/homo.tsv");
    const CUTOFF_TXT: &str = include_str!("../../../wm-assets/data/cutoff.txt");
    const FOLD_TSV: &str = include_str!("../../../wm-assets/data/fold.tsv");
    const SUPP_TSV: &str = include_str!("../../../wm-assets/data/supp.tsv");

    pub(crate) fn tables() -> BmpTables {
        let homo = HomoTable::parse_tsv(HOMO_TSV).expect("homo.tsv");
        let cutoff = CutoffSet::parse_txt(CUTOFF_TXT);
        let fold = FoldTable::parse_tsv(FOLD_TSV).expect("fold.tsv");
        let supp = SuppSet::parse_tsv(SUPP_TSV).expect("supp.tsv");
        BmpTables::build(&homo, &cutoff, &fold, &supp).expect("build")
    }
}

#[cfg(test)]
mod tests {
    use super::testdata::tables;
    use super::*;

    #[test]
    fn encoded_symbol_is_encoded() {
        let t = tables();
        assert!(t.cls('⊙').contains(Class::ENCODED), "⊙ 应为 ENCODED");
        assert_eq!(t.digit('⊙').map(|d| d.v), Some(0));
    }

    #[test]
    fn han_homophone_is_core() {
        let t = tables();
        assert!(t.cls('鸸').contains(Class::CORE), "鸸 应为 CORE");
        assert_eq!(t.digit('鸸').map(|d| d.v), Some(2));
    }

    #[test]
    fn extra_words_are_core_without_digit_values() {
        let t = tables();
        for c in "群裙宭麇囷箘峮君聊翏陾".chars() {
            assert!(t.cls(c).contains(Class::CORE), "{c} 应为 CORE");
            assert_eq!(t.digit(c), None, "{c} 不应携带数字值");
        }
        for c in "丩乆倭冥冷引悦栎梦猛球绫羊羣萌虾诌踆逡霓".chars() {
            assert!(t.cls(c).contains(Class::CORE), "{c} 应为 CORE");
            assert_eq!(t.digit(c), None, "{c} 不应携带数字值");
        }
    }

    #[test]
    fn cutoff_char() {
        let t = tables();
        assert!(t.cls('冥').contains(Class::CUTOFF), "冥 应为 CUTOFF");
    }

    /// H1：`CUTOFF_EXTRA` 的「了/也/说」必须在截断字表内（曾经 cutoff.txt 为空导致缺失）。
    #[test]
    fn h1_cutoff_extra_present() {
        use crate::corpus::shadow::Sch as SchChar;
        use crate::engine::score::contrib::is_cutoff;
        let t = tables();
        for c in ['了', '也', '说', '小', '它', '难'] {
            let s = SchChar {
                orig: c,
                byte: 0,
                cls: t.cls(c),
                folded: t.fold_u8(c),
                digit: t.digit_u8(c),
                gate: t.gate[c as usize],
            };
            assert!(is_cutoff(&s), "{c:?} 应为截断字（CUTOFF_EXTRA）");
        }
    }

    #[test]
    fn emoticon_not_core() {
        let t = tables();
        let cls = t.cls('ω');
        assert!(cls.contains(Class::EMOTICON), "ω 应为 EMOTICON");
        assert!(!cls.contains(Class::CORE), "ω 不应为 CORE");
    }

    #[test]
    fn brand_char() {
        let t = tables();
        assert!(t.cls('月').contains(Class::BRAND), "月 应为 BRAND");
    }

    #[test]
    fn digit_values() {
        let t = tables();
        assert_eq!(t.digit('⑦').map(|d| d.v), Some(7));
        assert_eq!(t.digit('Ⅸ').map(|d| d.v), Some(9));
        // 𝟔 (U+1D7D4) 超出 BMP，必须经 supp 兜底。
        assert_eq!(t.digit('𝟔').map(|d| d.v), Some(6));
    }

    #[test]
    fn fold_mappings() {
        let t = tables();
        assert_eq!(t.fold('і'), 'i');
        // ӏ 在 _FOLD_GROUPS 中被 i 与 l 两组命中，后者覆盖 → l。
        assert_eq!(t.fold('ӏ'), 'l');
        assert_eq!(t.fold('ω'), 'ω');
    }

    #[test]
    fn palette_within_limit() {
        let t = tables();
        assert!(
            t.palette_len() <= PALETTE_MAX,
            "palette={}",
            t.palette_len()
        );
    }

    #[test]
    fn build_is_deterministic() {
        let a = tables();
        let b = tables();
        assert_eq!(a.palette, b.palette);
        assert_eq!(a.bmp.as_ref(), b.bmp.as_ref());
    }

    #[test]
    fn digit_pack_roundtrip() {
        for v in 0u8..=9 {
            for st in 0u8..=3 {
                let b = pack_digit(v, st);
                assert_ne!(b, DIGIT_NONE);
                assert_eq!(unpack_digit(b), (v, st));
            }
        }
    }

    /// FP 数据级守卫：哈气血姬报告中的全部误删项，其字符**字符分类层不得含 CORE**。
    /// 注：`⊙` 单独看是 ENCODED（非 CORE）；`(⊙.⊙)` 的结构判定留后续轮次。
    #[test]
    fn fp_chars_not_core() {
        let t = tables();
        let fp = "?!Σ(  !(;OдO)  д  (` へ ×3  !!×2  (⊙.⊙)ა";
        for c in fp.chars() {
            if c.is_whitespace() {
                continue;
            }
            assert!(
                !t.cls(c).contains(Class::CORE),
                "误标 CORE: {c:?} (U+{:04X})",
                c as u32
            );
        }
    }
}
