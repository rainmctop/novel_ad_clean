//! 索引换算：**规范单位 = Unicode 码点下标**。
//! 所有 span 使用码点；字节/UTF-16 仅在边界处换算。增补平面字符（𝝇𐌍Ꮕᖇ𝛴…）必须有专项测试。

/// 纯函数换算工具集。无状态，便于单测与跨层复用。
pub struct Index;

impl Index {
    /// 码点下标 → 该字符起始字节偏移。`cp == cp_len` 时返回 `text.len()`（末尾哨兵）。
    pub fn cp_to_byte(text: &str, cp: u32) -> Option<usize> {
        let mut i = 0u32;
        for (byte, _) in text.char_indices() {
            if i == cp {
                return Some(byte);
            }
            i += 1;
        }
        // cp == cp_len → 末尾字节偏移
        if cp == i {
            Some(text.len())
        } else {
            None
        }
    }

    /// 字节偏移 → 所属码点下标。非 char boundary 返回 `None`。
    pub fn byte_to_cp(text: &str, byte: usize) -> Option<u32> {
        if byte > text.len() || !text.is_char_boundary(byte) {
            return None;
        }
        let mut cp = 0u32;
        for (b, _) in text.char_indices() {
            if b >= byte {
                return Some(cp);
            }
            cp += 1;
        }
        // byte == text.len()
        Some(cp)
    }

    /// 码点下标 → UTF-16 单元偏移（供 WASM/FFI 宿主）。增补平面字符占 2 单元。
    pub fn cp_to_utf16(text: &str, cp: u32) -> Option<u32> {
        let mut u16off = 0u32;
        let mut i = 0u32;
        for (_, ch) in text.char_indices() {
            if i == cp {
                return Some(u16off);
            }
            u16off += if (ch as u32) > 0xFFFF { 2 } else { 1 };
            i += 1;
        }
        // cp == cp_len → 末尾 UTF-16 偏移
        if cp == i {
            Some(u16off)
        } else {
            None
        }
    }

    /// UTF-16 单元偏移 → 码点下标。
    pub fn utf16_to_cp(text: &str, utf16: u32) -> Option<u32> {
        let mut cp = 0u32;
        let mut u16off = 0u32;
        for (_, ch) in text.char_indices() {
            if u16off == utf16 {
                return Some(cp);
            }
            u16off += if (ch as u32) > 0xFFFF { 2 } else { 1 };
            cp += 1;
        }
        // utf16 == 总 UTF-16 长度
        if utf16 == u16off {
            Some(cp)
        } else {
            None
        }
    }

    /// 文本的码点总数。
    #[inline]
    pub fn cp_len(text: &str) -> u32 {
        text.chars().count() as u32
    }
}
