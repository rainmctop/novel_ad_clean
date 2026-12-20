//! 编码探测：UTF-8 BOM / UTF-8 / GBK。非法 UTF-8 **明确报错、不静默丢字**。

use crate::error::{Error, Result};

/// 探测结果的编码枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8Bom,
    Utf8,
    Gbk,
}

/// UTF-8 BOM 字节序。
const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// GBK 双字节映射表（`include_bytes!` 冻结表，零依赖）。
///
/// 布局：`LEAD` 取 `0x81..=0xFE`（126 项），`TRAIL` 取 `0x40..=0x7E` 与 `0x80..=0xFE`（190 项）。
/// 平铺 `u16`（小端），`0` 表示非法/无映射。查表 = 两次下标计算，无哈希。
const GBK_TABLE: &[u8] = include_bytes!("../../data/gbk.bin");

/// GBK 前导字节下限。
const GBK_LEAD_MIN: u32 = 0x81;
/// GBK 前导字节上限。
const GBK_LEAD_MAX: u32 = 0xFE;
/// GBK 后继字节数量（`0x40..=0x7E` ∪ `0x80..=0xFE`）。
const GBK_TRAIL_COUNT: u32 = 190;

/// 去除 UTF-8 BOM（若存在）。
pub fn strip_bom(bytes: &[u8]) -> &[u8] {
    if bytes.starts_with(BOM) {
        &bytes[BOM.len()..]
    } else {
        bytes
    }
}

/// 探测编码。
pub fn detect(bytes: &[u8]) -> Result<Encoding> {
    if bytes.starts_with(BOM) {
        return Ok(Encoding::Utf8Bom);
    }
    if core::str::from_utf8(bytes).is_ok() {
        Ok(Encoding::Utf8)
    } else {
        Ok(Encoding::Gbk)
    }
}

/// 校验并转换字节为 UTF-8 字符串；非法序列必须返回 [`Error::Encoding`]。
pub fn validate_utf8(bytes: &[u8]) -> Result<&str> {
    core::str::from_utf8(bytes).map_err(|e| Error::Encoding {
        offset: e.valid_up_to(),
        detail: format!("invalid UTF-8 sequence: {e}"),
    })
}

/// 探测并解码，有效 UTF-8 只校验一次；BOM 路径仍严格失败而不回退 GBK。
pub(crate) fn decode_auto(bytes: &[u8]) -> Result<(Encoding, String)> {
    if bytes.starts_with(BOM) {
        let text = validate_utf8(strip_bom(bytes))?.to_owned();
        return Ok((Encoding::Utf8Bom, text));
    }
    match core::str::from_utf8(bytes) {
        Ok(text) => Ok((Encoding::Utf8, text.to_owned())),
        Err(_) => Ok((Encoding::Gbk, decode_gbk(bytes)?)),
    }
}

/// 依据编码解码为 `String`；非法序列必须返回 [`Error::Encoding`]。
pub fn decode(bytes: &[u8], enc: Encoding) -> Result<String> {
    match enc {
        Encoding::Utf8Bom => Ok(validate_utf8(strip_bom(bytes))?.to_owned()),
        Encoding::Utf8 => Ok(validate_utf8(bytes)?.to_owned()),
        Encoding::Gbk => decode_gbk(bytes),
    }
}

/// GBK 解码：ASCII 直通，双字节经冻结表查表；非法字节报错不丢弃。
fn decode_gbk(bytes: &[u8]) -> Result<String> {
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            out.push(b as char);
            i += 1;
            continue;
        }
        // 双字节：前导 + 后继。
        let lead = b as u32;
        if !(GBK_LEAD_MIN..=GBK_LEAD_MAX).contains(&lead) {
            return Err(Error::Encoding {
                offset: i,
                detail: format!("invalid GBK lead byte 0x{b:02X}"),
            });
        }
        let Some(&trail_b) = bytes.get(i + 1) else {
            return Err(Error::Encoding {
                offset: i,
                detail: "truncated GBK double-byte sequence".into(),
            });
        };
        let trail = trail_b as u32;
        let ti = gbk_trail_index(trail);
        let cp = match ti {
            Some(ti) => {
                let li = lead - GBK_LEAD_MIN;
                let idx = (li * GBK_TRAIL_COUNT + ti) as usize;
                read_u16(idx)
            }
            None => 0,
        };
        let Some(ch) = char::from_u32(cp).filter(|_| cp != 0) else {
            return Err(Error::Encoding {
                offset: i,
                detail: format!("invalid GBK sequence 0x{lead:02X}{trail:02X}"),
            });
        };
        out.push(ch);
        i += 2;
    }
    Ok(out)
}

/// 后继字节 → 表内下标（`0..190`）；非法返回 `None`。
#[inline]
fn gbk_trail_index(trail: u32) -> Option<u32> {
    match trail {
        0x40..=0x7E => Some(trail - 0x40),
        0x80..=0xFE => Some(63 + (trail - 0x80)),
        _ => None,
    }
}

/// 读取小端 `u16` 表项。
#[inline]
fn read_u16(idx: usize) -> u32 {
    let o = idx * 2;
    u16::from_le_bytes([GBK_TABLE[o], GBK_TABLE[o + 1]]) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_stripped() {
        let bytes = [0xEF, 0xBB, 0xBF, b'a', b'b'];
        assert_eq!(strip_bom(&bytes), b"ab");
        assert_eq!(strip_bom(b"ab"), b"ab");
    }

    #[test]
    fn detect_utf8_and_bom() {
        assert_eq!(detect("中文".as_bytes()).unwrap(), Encoding::Utf8);
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice("中文".as_bytes());
        assert_eq!(detect(&bom).unwrap(), Encoding::Utf8Bom);
    }

    #[test]
    fn detect_gbk() {
        // "中文" 的 GBK 编码：D6 D0 CE C4，不是合法 UTF-8。
        let gbk = [0xD6u8, 0xD0, 0xCE, 0xC4];
        assert_eq!(detect(&gbk).unwrap(), Encoding::Gbk);
    }

    #[test]
    fn gbk_roundtrip() {
        let gbk = [0xD6u8, 0xD0, 0xCE, 0xC4];
        let s = decode(&gbk, Encoding::Gbk).unwrap();
        assert_eq!(s, "中文");
    }

    #[test]
    fn gbk_ascii_passthrough() {
        let mut bytes = b"ab".to_vec();
        bytes.extend_from_slice(&[0xD6, 0xD0]);
        let s = decode(&bytes, Encoding::Gbk).unwrap();
        assert_eq!(s, "ab中");
    }

    #[test]
    fn invalid_utf8_errors() {
        let bytes = [0xFFu8, 0xFE];
        assert!(matches!(validate_utf8(&bytes), Err(Error::Encoding { .. })));
    }

    #[test]
    fn invalid_gbk_errors() {
        // 0x81 0x20：0x20 不是合法后继字节。
        let bytes = [0x81u8, 0x20];
        assert!(matches!(
            decode(&bytes, Encoding::Gbk),
            Err(Error::Encoding { .. })
        ));
    }
}
