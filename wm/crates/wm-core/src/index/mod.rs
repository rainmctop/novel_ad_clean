//! 索引换算：**规范单位 = Unicode 码点下标**。
//! 所有 span 使用码点；字节/UTF-16 仅在边界处换算。增补平面字符（𝝇𐌍Ꮕᖇ𝛴…）必须有专项测试。

/// 纯函数换算工具集。无状态，便于单测与跨层复用。
pub struct Index;

impl Index {
    /// 码点下标 → 该字符起始字节偏移。
    pub fn cp_to_byte(_text: &str, _cp: u32) -> Option<usize> {
        todo!("P1: 码点→字节映射（含增补平面）")
    }

    /// 字节偏移 → 所属码点下标。
    pub fn byte_to_cp(_text: &str, _byte: usize) -> Option<u32> {
        todo!("P1: 字节→码点映射")
    }

    /// 码点下标 → UTF-16 单元偏移（供 WASM/FFI 宿主）。
    pub fn cp_to_utf16(_text: &str, _cp: u32) -> Option<u32> {
        todo!("P1: 码点→UTF-16 映射（增补平面占 2 单元）")
    }

    /// UTF-16 单元偏移 → 码点下标。
    pub fn utf16_to_cp(_text: &str, _utf16: u32) -> Option<u32> {
        todo!("P1: UTF-16→码点映射")
    }

    /// 文本的码点总数。
    pub fn cp_len(_text: &str) -> u32 {
        todo!("P1: 码点长度")
    }
}
