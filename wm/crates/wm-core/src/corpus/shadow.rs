//! 影子字符模型：[`Sch`] 为全书**一次构建**、所有引擎复用的中间表示。

/// `Class` 位标志。以 `u32` 位域实现（核心零依赖，不引入 bitflags）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Class(pub u32);

impl Class {
    pub const NONE: Class = Class(0);
    /// 核心水印字符（编码数字/异体字母等强信号）。
    pub const CORE: Class = Class(1 << 0);
    /// 增补字符（强信号）。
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

/// 影子字符：原文一个码点对应一项。
#[derive(Clone, Copy, Debug)]
pub struct Sch {
    /// 原字符。
    pub orig: char,
    /// 折叠后字符（同形归一）。
    pub folded: char,
    /// 原文字节偏移。
    pub byte: u32,
    /// 位标志分类。
    pub cls: Class,
    /// 数字值（若为数字系统字符）。
    pub digit: Option<Dig>,
}

/// 全书影子串 + 行边界（BE 建议：`include` 于一次遍历产出）。
pub struct Shadow {
    /// 全文字符影子（码点序）。
    pub chars: Vec<Sch>,
    /// 每行起始码点下标（含末尾哨兵 = 总长）。
    pub line_starts: Vec<u32>,
}

impl Shadow {
    /// 构建影子串（**全书仅一次**）。需 BMP 查表 + 截断字表。
    pub fn build(
        _text: &str,
        _tables: &crate::corpus::bmp::BmpTables,
        _cutoffs: &std::collections::HashSet<char>,
    ) -> Self {
        todo!("P1: 单遍遍历产出 Sch（含折叠/分类/数字），并同步累积 line_starts")
    }
}
