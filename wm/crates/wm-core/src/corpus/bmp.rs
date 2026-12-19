//! BMP 分类/数字查表：启动时构建一次（约 1ms），**禁止逐字符线性扫描字典**
//! （历史瓶颈：2.33M × 200 ≈ 4.7 亿次比较）。增补平面用小型 `HashMap`。

use std::collections::HashMap;

use crate::corpus::shadow::{Class, Dig};

/// 增补平面（> U+FFFF）条目。
#[derive(Clone, Copy, Debug)]
pub struct SuppEntry {
    pub cls: Class,
    pub digit: Option<Dig>,
}

/// 双层查表：BMP 定长数组 + 增补平面哈希。
pub struct BmpTables {
    /// `[u8; 65536]` 分类位标志（低 8 位；高位类别经 [`BmpTables::class_of`] 组装）。
    pub class: Box<[u8; 65536]>,
    /// `[u8; 65536]` 数字值编码（0 = 非数字；其余为 v+1 之类编码，具体位方案见实现）。
    pub digit: Box<[u8; 65536]>,
    /// 增补平面条目。
    pub supp: HashMap<char, SuppEntry>,
}

impl BmpTables {
    /// 构建查表（启动一次）。
    pub fn build() -> Self {
        todo!("P1: 依据冻结表初始化 BMP 分类/数字数组与 supp 映射")
    }

    /// 取字符分类。
    #[inline]
    pub fn class_of(&self, _c: char) -> Class {
        todo!("P1: BMP 走数组，增补平面走 supp")
    }

    /// 取字符数字值。
    #[inline]
    pub fn digit_of(&self, _c: char) -> Option<Dig> {
        todo!("P1: BMP 走数组，增补平面走 supp")
    }
}
