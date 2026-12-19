//! L0 语料层：编码探测 → 隐形清除 → 影子串构建 → BMP 分类 → 行签名（全书一次）。

pub mod bmp;
pub mod detect;
pub mod invisible;
pub mod line;
pub mod shadow;

pub use bmp::BmpTables;
pub use detect::{decode, detect, Encoding};
pub use line::LineIndex;
pub use shadow::{Class, Dig, Sch, Shadow, Sys};

use crate::assets::Assets;
use crate::config::Config;
use crate::error::Result;

/// 语料预处理产物（全书级，引擎共享）。
pub struct Corpus {
    /// 规范化后的原文（已清隐形）。
    pub text: String,
    pub tables: BmpTables,
    pub shadow: Shadow,
    pub lines: LineIndex,
    pub encoding: Encoding,
    /// 隐形字符清除计数。
    pub invisible_removed: u64,
}

impl Corpus {
    /// 全书预处理：探测 → 清除 → 建影子串/行索引。
    pub fn prepare(_bytes: &[u8], _assets: &Assets, _cfg: &Config) -> Result<Self> {
        todo!("P1: 编排 L0 流水线，影子串仅构建一次")
    }
}
