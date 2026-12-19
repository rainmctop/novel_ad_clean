//! 隐形字符清除：**唯一允许的全局改写**，返回清除计数。

use crate::config::CorpusConfig;

/// 待清除的隐形码点区间（见领域知识 §1.1 隐形控制轴）。
/// 包含：U+200B–200F / 202A–202E / 2060–2064 / FEFF / 00AD / 034F / 0300–036F
///       / FE00–FE0F / 302A–302F / E0000–E007F。
pub const INVISIBLE_RANGES: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0300, 0x036F),
    (0x034F, 0x034F),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x302A, 0x302F),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xE0000, 0xE007F),
];

/// 判定单个码点是否为隐形字符。
#[inline]
pub fn is_invisible(_cp: u32) -> bool {
    todo!("P1: 区间二分/查表判定")
}

/// 就地清除隐形字符，返回清除数量。`cfg.strip_invisible=false` 时直接返回 0。
pub fn strip_invisible(_text: &mut String, _cfg: &CorpusConfig) -> u64 {
    todo!("P1: 单遍过滤；返回清除计数")
}
