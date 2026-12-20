//! 影子字符模型：[`Sch`] 为全书**一次构建**、所有引擎复用的中间表示。
//!
//! 构建铁律：**不删除任何字符**。零宽/隐形字符仅打 [`Class::INVISIBLE`] 标志，
//! 删除留给后续区间收集；`Sch.byte` 是**原文字节偏移**（增补平面必须正确）。

use crate::corpus::bmp::{sys_of, BmpTables, DIGIT_NONE};

/// `Class` 位标志。以 `u32` 位域实现（核心零依赖，不引入 bitflags）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Class(pub u32);

impl Class {
    pub const NONE: Class = Class(0);
    /// 核心水印字符（编码数字/异体字母等强信号）。
    pub const CORE: Class = Class(1 << 0);
    /// 补充强字符（补充强信号字，非 BMP 兜底）。
    pub const SUPP: Class = Class(1 << 1);
    /// 截断字（候选枚举遇之立即 break）。
    pub const CUTOFF: Class = Class(1 << 2);
    /// 编码数字（①②Ⅲ 等）。
    pub const ENCODED: Class = Class(1 << 3);
    /// 异体/异形字母（西里尔/希腊/切罗基/数学字母…）。
    pub const EXOTIC: Class = Class(1 << 4);
    /// ASCII。
    pub const ASCII: Class = Class(1 << 5);
    /// 分隔符（标点/空白）。
    pub const SEP: Class = Class(1 << 6);
    /// 颜文字构件。
    pub const EMOTICON: Class = Class(1 << 7);
    /// 品牌锚点族。
    pub const BRAND: Class = Class(1 << 8);
    /// 硬标点（括号/引号等，参与对称闭合判定）。
    pub const HARD_PUNCT: Class = Class(1 << 9);
    /// 零宽/隐形字符（仅标记，不删除）。
    pub const INVISIBLE: Class = Class(1 << 10);
    /// 标准汉字数词（〇零一二三…）。
    pub const HAN_STD: Class = Class(1 << 11);
    /// 异体数词（壹贰叁…）。
    pub const HAN_VAR: Class = Class(1 << 12);
    /// 常用同音字（st=1，**不可作边界锚点**）。
    pub const HAN_COMMON: Class = Class(1 << 13);
    /// 罗马数字（需词边界）。
    pub const ROMAN: Class = Class(1 << 14);
    /// 拼音（jiu/liu…，需词边界）。
    pub const PINYIN: Class = Class(1 << 15);
    /// 建表时固化的强字符判定（与 Score 的 NUM_RANGES/No/Nl 规则一致）。
    pub const STRONG: Class = Class(1 << 16);
    /// 普通 CJK（非 CORE/SUPP/PLAIN_NUMERAL）。
    pub const NORMAL_CJK: Class = Class(1 << 17);
    /// 非 ASCII、非 CJK 的折叠外文字母。
    pub const FOREIGN: Class = Class(1 << 18);
    /// 普通数字（ASCII/全角/CJK 数词）。
    pub const PLAIN_NUMERAL: Class = Class(1 << 19);
    /// Score 的边缘标点集合。
    pub const EDGE_PUNCT: Class = Class(1 << 20);
    /// Gate1 行级豁免扫描所需的锚字。
    pub const EXEMPT_ANCHOR: Class = Class(1 << 21);
    /// CJK 文本标点。
    pub const CJK_TEXT_PUNCT: Class = Class(1 << 22);
    /// Unicode 空白（与 `char::is_whitespace` 一致）。
    pub const WHITESPACE: Class = Class(1 << 23);

    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 是否包含 `other` 的全部位。
    #[inline]
    pub const fn contains(self, other: Class) -> bool {
        (self.0 & other.0) == other.0
    }

    /// 是否与 `other` 有任意交集。
    #[inline]
    pub const fn intersects(self, other: Class) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Class) -> Class {
        Class(self.0 | other.0)
    }

    #[inline]
    pub fn insert(&mut self, other: Class) {
        self.0 |= other.0;
    }
}

impl core::ops::BitOr for Class {
    type Output = Class;
    #[inline]
    fn bitor(self, rhs: Class) -> Class {
        Class(self.0 | rhs.0)
    }
}

impl core::ops::BitOrAssign for Class {
    #[inline]
    fn bitor_assign(&mut self, rhs: Class) {
        self.0 |= rhs.0;
    }
}

/// 数字系统。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Sys {
    /// ASCII 数字。
    Ascii,
    /// 编码数字（①⑵Ⅵ〩𝟔…）。
    Encoded,
    /// 罗马数字（需词边界）。
    Roman,
    /// 拼音（jiu/liu…，需词边界）。
    Pinyin,
    /// 标准汉字数词（〇零一二三四五六七八九）。
    HanStd,
    /// 异体数词（壹贰叁…）。
    HanVar,
    /// 常用同音字（st=1，**不可作边界锚点**）。
    HanCommon,
}

/// 数字值 + 系统 + 强度。`st`：0=弱，1=常用同音（不可锚），2=强变体（可锚）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Dig {
    pub v: u8,
    pub sys: Sys,
    pub st: u8,
}

/// Gate1 行特征的字级位；建表时固化，行内仅做 OR 聚合。
pub(crate) mod gate_bits {
    pub const ASCII_ALPHA: u16 = 1 << 0;
    pub const ASCII_ALNUM: u16 = 1 << 1;
    pub const DIGIT: u16 = 1 << 2;
    pub const UNIT: u16 = 1 << 3;
    pub const VERSION: u16 = 1 << 4;
    pub const MATH: u16 = 1 << 5;
    pub const HONORIFIC: u16 = 1 << 6;
    pub const ROMAN_PREFIX: u16 = 1 << 7;
    pub const X: u16 = 1 << 8;
    pub const TIMES: u16 = 1 << 9;
    pub const KANA: u16 = 1 << 10;
    pub const LABEL: u16 = 1 << 11;
    pub const EMOTICON: u16 = 1 << 12;
    pub const PAREN: u16 = 1 << 13;
    pub const MIRROR: u16 = 1 << 14;
}

/// 影子字符：原文一个码点对应一项。
///
/// 紧凑布局（16B）：`folded`/`digit` 存编码字节，`gate` 利用对齐字节，热路径无哈希。
#[derive(Clone, Copy, Debug)]
pub struct Sch {
    /// 原字符。
    pub orig: char,
    /// 原文字节偏移。
    pub byte: u32,
    /// 位标志分类。
    pub cls: Class,
    /// 折叠编码：`0` = 恒等；`1..=26` = `b'a' + (v-1)`。
    pub folded: u8,
    /// 数字打包 `(st<<4)|v`；[`DIGIT_NONE`] 表示非数字。
    pub digit: u8,
    /// Gate1 行特征的字级位（见 `gate_bits`）。
    #[doc(hidden)]
    pub gate: u16,
}

impl Sch {
    /// 折叠后字符（同形归一）；恒等时返回 `orig`。
    #[inline(always)]
    pub const fn folded_char(&self) -> char {
        if self.folded == 0 {
            self.orig
        } else {
            (b'a' + (self.folded - 1)) as char
        }
    }

    /// 数字值（若为数字系统字符）。`Sys` 由 `cls` 标志位推导。
    #[inline(always)]
    pub fn digit(&self) -> Option<Dig> {
        if self.digit == DIGIT_NONE {
            None
        } else {
            Some(Dig {
                v: self.digit & 0x0F,
                sys: sys_of(self.cls),
                st: self.digit >> 4,
            })
        }
    }
}

/// 全书影子串（**全书仅一次**构建，行索引由 [`crate::corpus::LineIndex`] 另行承载）。
pub struct Shadow {
    /// 全文字符影子（码点序）。
    pub chars: Vec<Sch>,
}

impl Shadow {
    /// 构建影子串（**全书仅一次**）。截断字已随 `tables` 构建入表，无需单独传入。
    pub fn build(text: &str, tables: &BmpTables) -> Self {
        Self::build_impl::<false>(text, tables).0
    }

    /// 同一次 UTF-8 遍历同步生成行索引，避免 Corpus 再扫一遍 `Sch`。
    pub(crate) fn build_indexed(
        text: &str,
        tables: &BmpTables,
    ) -> (Self, crate::corpus::LineIndex) {
        let (shadow, lines) = Self::build_impl::<true>(text, tables);
        (
            shadow,
            lines.expect("indexed shadow always has a line index"),
        )
    }

    fn build_impl<const INDEX: bool>(
        text: &str,
        tables: &BmpTables,
    ) -> (Self, Option<crate::corpus::LineIndex>) {
        // 容量估算：`len/2` 起步，避免为精确码点数额外做一次 UTF-8 解码。
        let mut chars: Vec<Sch> = Vec::with_capacity(text.len() / 2 + 16);
        let mut lines = INDEX.then(|| crate::corpus::LineIndex {
            starts: vec![0],
            sigs: Vec::new(),
            byte_starts: vec![0],
        });
        let mut sig = Class::NONE;
        for (byte, ch) in text.char_indices() {
            let (cls, digit, folded, gate) = tables.lookup_with_gate(ch);
            chars.push(Sch {
                orig: ch,
                byte: byte as u32,
                cls,
                folded,
                digit,
                gate,
            });
            if INDEX {
                let index = lines.as_mut().expect("line index initialized");
                if ch == '\n' {
                    index.sigs.push(sig);
                    sig = Class::NONE;
                    index.starts.push(chars.len() as u32);
                    index.byte_starts.push(byte as u32 + 1);
                } else {
                    sig |= cls;
                }
            }
        }
        if INDEX && !chars.is_empty() {
            let index = lines.as_mut().expect("line index initialized");
            index.sigs.push(sig);
            index.starts.push(chars.len() as u32);
            index.byte_starts.push(text.len() as u32);
        }
        (Shadow { chars }, lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::bmp::testdata::tables;
    use crate::index::Index;

    /// 混合文本：增补平面字符（𝝇 U+1D747 / 𐌍 U+1030D）字节偏移必须正确。
    #[test]
    fn mixed_text_byte_offsets() {
        let text = "a𝝇中𐌍b";
        let sh = Shadow::build(text, &tables());
        assert_eq!(sh.chars.len(), text.chars().count());
        for (sch, (byte, ch)) in sh.chars.iter().zip(text.char_indices()) {
            assert_eq!(sch.orig, ch);
            assert_eq!(sch.byte as usize, byte, "字符 {ch:?} 字节偏移不符");
        }
    }

    #[test]
    fn four_way_index_roundtrip() {
        let text = "a𝝇中𐌍b😀"; // 含增补平面（𝝇/𐌍/😀）
        let n = Index::cp_len(text);
        for cp in 0..n {
            let byte = Index::cp_to_byte(text, cp).unwrap();
            assert_eq!(Index::byte_to_cp(text, byte), Some(cp));
            let u16off = Index::cp_to_utf16(text, cp).unwrap();
            assert_eq!(Index::utf16_to_cp(text, u16off), Some(cp));
        }
    }

    #[test]
    fn zero_width_marked_not_removed() {
        let text = "中\u{200b}文";
        let sh = Shadow::build(text, &tables());
        assert_eq!(sh.chars.len(), 3, "零宽字符不得被删除");
        assert!(sh.chars[1].cls.contains(Class::INVISIBLE));
    }

    #[test]
    fn line_starts_and_signatures() {
        let text = "a\nb\nc";
        let sh = Shadow::build(text, &tables());
        let lines = crate::corpus::LineIndex::from_chars(text, &sh.chars);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines.starts.len(), 4); // 3 行 + 末尾哨兵
        assert_eq!(lines.sigs.len(), 3);
        // sig[i] == 该行所有 cls 的 OR
        let or_of = |c: char| tables().cls(c);
        assert_eq!(lines.sigs[0], or_of('a'));
    }

    #[test]
    fn sig_is_or_of_line() {
        let text = "aΣb\n月";
        let sh = Shadow::build(text, &tables());
        let lines = crate::corpus::LineIndex::from_chars(text, &sh.chars);
        let expect0 = tables().cls('a') | tables().cls('Σ') | tables().cls('b');
        assert_eq!(lines.sigs[0], expect0);
    }

    #[test]
    fn boundary_no_panic() {
        let t = tables();
        for text in ["", "\n", "a", "中", "\n\n\n", "𐌍"] {
            let sh = Shadow::build(text, &t);
            let lines = crate::corpus::LineIndex::from_chars(text, &sh.chars);
            if text.is_empty() {
                assert_eq!(lines.len(), 0);
            } else {
                // starts 含哨兵 → lines.len() + 1
                assert_eq!(lines.starts.len(), lines.len() + 1);
            }
        }
    }

    /// 性能冒烟（不进 CI 门禁）：1MB 文本 `Shadow::build` 计时。
    #[test]
    #[ignore = "性能冒烟：手动运行 cargo test -- --ignored"]
    fn perf_smoke_1mb() {
        use std::time::Instant;
        let unit = "在一个遥远的魔法大陆上，少年林夜独自踏上了寻找身世之谜的旅途。";
        let mut text = String::with_capacity(1 << 20);
        while text.len() < (1 << 20) {
            text.push_str(unit);
        }
        let t = tables();
        let t0 = Instant::now();
        let sh = Shadow::build(&text, &t);
        let dt = t0.elapsed();
        eprintln!("1MB Shadow::build: {:?} (chars={})", dt, sh.chars.len(),);
    }
}
