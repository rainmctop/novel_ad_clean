//! 区间收集与**一次性重建**（`core/interval`）。
//!
//! 契约：
//! - 所有 pass 只 `push` 码点区间，不触碰字符串；
//! - `sort_merge` 按 `lo` 排序并合并重叠/相邻区间，保留 tier 最高者；
//! - `apply_once` 只做**一次** String 分配，按 `Sch.byte` 换算回原文字节偏移切片拼接，
//!   未删除区域**逐字节保留**（含行尾 `\r\n`、BOM、隐形字符）。
//!
//! 接缝修复：删除后若两侧同为同一标点（`。，！？、；：` 等），折叠为一个。

use crate::corpus::shadow::Sch;
use crate::report::Tier;

/// 待处理区间（全书码点坐标）。
#[derive(Clone, Debug)]
pub struct SpanRec {
    pub lo: u32,
    pub hi: u32,
    pub tier: Tier,
    /// 归因（`水印/群号`、Gate1 reason 等）。
    pub reason: String,
    /// 解码数字串。
    pub decode: String,
}

impl SpanRec {
    fn rank(&self) -> u8 {
        match self.tier {
            Tier::A => 3,
            Tier::B => 2,
            Tier::C => 1,
            Tier::P | Tier::Skip => 0,
        }
    }
}

/// 排序 + 合并重叠/相邻区间（`next.lo <= cur.hi`），保留 tier 最高者的归因与解码。
pub fn sort_merge(mut spans: Vec<SpanRec>) -> Vec<SpanRec> {
    spans.retain(|s| s.hi > s.lo);
    spans.sort_by_key(|s| (s.lo, s.hi));
    let mut out: Vec<SpanRec> = Vec::with_capacity(spans.len());
    for s in spans {
        if let Some(last) = out.last_mut() {
            if s.lo <= last.hi {
                if s.rank() > last.rank() {
                    last.tier = s.tier;
                    last.reason = s.reason.clone();
                    last.decode = s.decode.clone();
                }
                last.hi = last.hi.max(s.hi);
                continue;
            }
        }
        out.push(s);
    }
    out
}

/// 接缝折叠字符集（仅同字符相邻折叠，不做其它改写）。
#[inline]
fn is_seam_punct(c: char) -> bool {
    matches!(
        c,
        '。' | '，' | '！' | '？' | '、' | '；' | '：' | ',' | '.' | '!' | '?' | ';' | ':'
    )
}

/// 一次性重建：删除 `delete(tier)==true` 的区间，其余逐字节保留。
///
/// `chars` 与 `text` 必须同源（`Sch.byte` 为原文偏移）。
pub fn apply_once(
    text: &str,
    chars: &[Sch],
    spans: &[SpanRec],
    delete: impl Fn(Tier) -> bool,
) -> String {
    // 码点 → 字节，并合并为字节区间。
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for s in spans {
        if !delete(s.tier) {
            continue;
        }
        let lo = s.lo as usize;
        let hi = (s.hi as usize).min(chars.len());
        if lo >= hi {
            continue;
        }
        let bs = chars[lo].byte as usize;
        let be = if hi < chars.len() {
            chars[hi].byte as usize
        } else {
            text.len()
        };
        if be > bs {
            ranges.push((bs, be));
        }
    }
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (s, e) in ranges {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }

    let mut out = String::with_capacity(text.len());
    let mut prev = 0usize;
    let mut seam: Option<char> = None;
    for (s, e) in merged {
        if s < prev {
            continue;
        }
        out.push_str(&text[prev..s]);
        // 接缝左侧末字符。
        seam = out.chars().next_back();
        prev = e;
        // 接缝折叠：删除点右侧首字符若与左侧相同且为标点，跳过一个字符。
        if let Some(c) = seam {
            if let Some(nc) = text[prev..].chars().next() {
                if nc == c && is_seam_punct(c) {
                    prev += nc.len_utf8();
                }
            }
        }
    }
    out.push_str(&text[prev.min(text.len())..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::shadow::Shadow;

    fn tables() -> crate::corpus::bmp::BmpTables {
        crate::corpus::bmp::BmpTables::build(
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
        )
        .expect("tables")
    }

    fn rec(lo: u32, hi: u32, tier: Tier) -> SpanRec {
        SpanRec {
            lo,
            hi,
            tier,
            reason: String::new(),
            decode: String::new(),
        }
    }

    #[test]
    fn merge_keeps_highest_tier() {
        let v = vec![
            rec(2, 5, Tier::C),
            rec(4, 7, Tier::B),
            rec(10, 12, Tier::A),
            rec(12, 14, Tier::C),
        ];
        let m = sort_merge(v);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].lo, m[0].hi), (2, 7));
        assert_eq!(m[0].tier, Tier::B);
        assert_eq!((m[1].lo, m[1].hi), (10, 14));
        assert_eq!(m[1].tier, Tier::A);
    }

    #[test]
    fn apply_preserves_untouched_bytes() {
        let text = "甲乙丙丁\r\n戊己";
        let sh = Shadow::build(text, &tables());
        let out = apply_once(text, &sh.chars, &[rec(1, 3, Tier::A)], |t| t == Tier::A);
        assert_eq!(out, "甲丁\r\n戊己");
    }

    #[test]
    fn seam_collapses_duplicate_punct() {
        let text = "他说。水印乱码。然后";
        let sh = Shadow::build(text, &tables());
        // 删除「水印乱码」，两侧均为「。」
        let out = apply_once(text, &sh.chars, &[rec(3, 7, Tier::A)], |t| t == Tier::A);
        assert_eq!(out, "他说。然后");
    }
}
