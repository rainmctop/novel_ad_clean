//! 编码探测：UTF-8 BOM / UTF-8 / GBK。非法 UTF-8 **明确报错、不静默丢字**。

use crate::error::{Error, Result};

/// 探测结果的编码枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8Bom,
    Utf8,
    Gbk,
}

/// 探测编码。
pub fn detect(_bytes: &[u8]) -> Result<Encoding> {
    todo!("P1: BOM → Utf8Bom；合法 UTF-8 → Utf8；否则按字节分布判定 GBK")
}

/// 依据编码解码为 `String`；非法序列必须返回 [`Error::Encoding`]。
pub fn decode(_bytes: &[u8], _enc: Encoding) -> Result<String> {
    todo!("P1: 严格解码；GBK 走内置映射表（零依赖），非法字节报错不丢弃")
}

/// 去除 UTF-8 BOM（若存在）。
pub fn strip_bom(_bytes: &[u8]) -> &[u8] {
    todo!("P1: 去除前导 EF BB BF")
}

/// 校验并转换字节为 UTF-8 字符串。
pub fn validate_utf8(_bytes: &[u8]) -> Result<&str> {
    Err(Error::Unsupported("P1: 待实现".into()))
}
