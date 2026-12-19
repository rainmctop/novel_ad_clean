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

/// 判定单个码点是否为隐形字符（区间表二分查找；表已按升序排列）。
#[inline]
pub fn is_invisible(cp: u32) -> bool {
    in_ranges(cp, INVISIBLE_RANGES)
}

/// 在某区间表（升序、互不重叠）内二分查找 `cp`。
#[inline]
fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    let mut lo = 0usize;
    let mut hi = ranges.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        let (a, b) = ranges[mid];
        if cp < a {
            hi = mid;
        } else if cp > b {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

/// 就地清除隐形字符，返回清除数量。`cfg.strip_invisible=false` 时直接返回 0。
pub fn strip_invisible(text: &mut String, cfg: &CorpusConfig) -> u64 {
    if !cfg.strip_invisible {
        return 0;
    }
    // 单遍过滤：无隐形字符时不重建（零改写）。
    if !text
        .chars()
        .any(|c| in_ranges(c as u32, &cfg.zero_width_ranges))
    {
        return 0;
    }
    let mut out = String::with_capacity(text.len());
    let mut removed = 0u64;
    for c in text.chars() {
        if in_ranges(c as u32, &cfg.zero_width_ranges) {
            removed += 1;
        } else {
            out.push(c);
        }
    }
    *text = out;
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_invisibles() {
        assert!(is_invisible(0x200B), "零宽空格");
        assert!(is_invisible(0xFEFF), "BOM/ZWNBSP");
        assert!(is_invisible(0x00AD), "软连字符");
        assert!(!is_invisible('中' as u32));
        assert!(!is_invisible(' ' as u32));
    }

    #[test]
    fn strip_counts() {
        let mut text = "中\u{200b}文\u{feff}测试".to_string();
        let cfg = CorpusConfig::default();
        let n = strip_invisible(&mut text, &cfg);
        assert_eq!(n, 2);
        assert_eq!(text, "中文测试");
    }

    #[test]
    fn strip_disabled() {
        let mut text = "中\u{200b}文".to_string();
        let cfg = CorpusConfig {
            strip_invisible: false,
            ..Default::default()
        };
        assert_eq!(strip_invisible(&mut text, &cfg), 0);
        assert_eq!(text, "中\u{200b}文");
    }
}
