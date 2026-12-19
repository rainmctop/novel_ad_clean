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
    /// 全书预处理：探测 → 解码 → 清除隐形 → BMP 建表 → 影子串/行索引（全书一次）。
    pub fn prepare(bytes: &[u8], assets: &Assets, cfg: &Config) -> Result<Self> {
        // 1. 编码探测 + 严格解码（非法字节报错，不静默丢字）。
        let encoding = detect::detect(bytes)?;
        let mut text = detect::decode(bytes, encoding)?;

        // 2. 隐形字符清除（唯一允许的全局改写）。
        let invisible_removed = invisible::strip_invisible(&mut text, &cfg.corpus);

        // 3. BMP 分类/数字/折叠查表（启动一次）。
        let tables = BmpTables::build(&assets.homo, &assets.cutoff, &assets.fold, &assets.supp)?;

        // 4. 影子串 + 行索引（单遍构建）。关闭折叠时强制恒等。
        let mut shadow = Shadow::build(&text, &tables);
        if !cfg.corpus.fold_enabled {
            for sch in shadow.chars.iter_mut() {
                sch.folded = 0;
            }
        }
        let lines = LineIndex::from_chars(&text, &shadow.chars);

        Ok(Self {
            text,
            tables,
            shadow,
            lines,
            encoding,
            invisible_removed,
        })
    }
}
