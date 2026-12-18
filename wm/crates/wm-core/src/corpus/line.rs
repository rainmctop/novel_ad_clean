//! 行索引与行签名：构建影子串时**同步累积**每行 `Class` 的 OR，R1 筛选退化为每行一次位与。

use crate::corpus::shadow::{Class, Shadow};

/// 行结构索引。
pub struct LineIndex {
    /// 每行首个码点下标（含末尾哨兵）。
    pub starts: Vec<u32>,
    /// 每行 `Class` OR 签名。
    pub sigs: Vec<Class>,
    /// 每行首个字节偏移。
    pub byte_starts: Vec<u32>,
}

impl LineIndex {
    /// 由影子串构建。
    pub fn build(_text: &str, _shadow: &Shadow) -> Self {
        todo!("P1: 汇总 line_starts → starts/byte_starts，并逐行 OR 出 sigs")
    }

    pub fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 字节偏移 → 行号。
    pub fn line_of_byte(&self, _byte: u32) -> u32 {
        todo!("P1: byte_starts 二分")
    }
}
