//! 行索引与行签名：构建影子串时**同步累积**每行 `Class` 的 OR，R1 筛选退化为每行一次位与。

use crate::corpus::shadow::{Class, Sch, Shadow};

/// 行结构索引。
pub struct LineIndex {
    /// 每行首个码点下标（含末尾哨兵 = 总码点数）。
    pub starts: Vec<u32>,
    /// 每行 `Class` OR 签名（长度 = 行数 = `starts.len() - 1`）。
    pub sigs: Vec<Class>,
    /// 每行首个字节偏移（含末尾哨兵 = 原文总字节数）。
    pub byte_starts: Vec<u32>,
}

impl LineIndex {
    /// 由影子串重建（`Shadow::build` 内部走 [`LineIndex::from_chars`]，二者结果一致）。
    pub fn build(text: &str, shadow: &Shadow) -> Self {
        Self::from_chars(text, &shadow.chars)
    }

    /// 由已构建的字符影子产出行索引/签名（单遍，行切分按 `\n`，保留 `\r` 归属）。
    pub(crate) fn from_chars(text: &str, chars: &[Sch]) -> Self {
        if chars.is_empty() {
            return Self {
                starts: vec![0],
                sigs: Vec::new(),
                byte_starts: vec![0],
            };
        }
        let mut starts: Vec<u32> = vec![0];
        let mut byte_starts: Vec<u32> = vec![0];
        let mut sigs: Vec<Class> = Vec::new();
        let mut cur = Class::NONE;
        for (i, sch) in chars.iter().enumerate() {
            if sch.orig == '\n' {
                // `\n` 作为行尾分隔符自身不计入签名；其归属行由 starts 区间体现。
                sigs.push(cur);
                cur = Class::NONE;
                starts.push(i as u32 + 1);
                byte_starts.push(sch.byte + 1); // '\n' 恒为 1 字节
            } else {
                cur |= sch.cls;
            }
        }
        // 收尾：最后一行 + 末尾哨兵。
        sigs.push(cur);
        starts.push(chars.len() as u32);
        byte_starts.push(text.len() as u32);
        Self {
            starts,
            sigs,
            byte_starts,
        }
    }

    pub fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 字节偏移 → 行号（`byte_starts` 单调不减，重复起点取首现行并夹取末行）。
    pub fn line_of_byte(&self, byte: u32) -> u32 {
        // lo = 第一个 > byte 的位置。
        let mut lo = 0usize;
        let mut hi = self.byte_starts.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.byte_starts[mid] <= byte {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let line = lo.saturating_sub(1) as u32;
        let max_line = self.len().saturating_sub(1) as u32;
        line.min(max_line)
    }
}
