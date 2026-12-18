//! wm-ffi：C ABI 边界。**所有权约定**：所有返回的指针由调用方经 `wm_string_free` 释放。

use core::ffi::c_char;

/// 库版本（静态，不需释放）。
#[no_mangle]
pub extern "C" fn wm_version() -> *const c_char {
    todo!("P7: 返回 C 字符串版本")
}

/// 清洗入口（骨架）。
///
/// 约定：返回值为堆分配 C 字符串，调用方**必须**用 [`wm_string_free`] 释放。
#[no_mangle]
pub extern "C" fn wm_clean(_text: *const c_char, _aggressive: bool) -> *mut c_char {
    todo!("P7: 复制入参 → 运行核心 → 转 C 字符串所有转移给调用方")
}

/// 释放由 FFI 返回的字符串。
#[no_mangle]
pub extern "C" fn wm_string_free(_ptr: *mut c_char) {
    todo!("P7: 依据 CString 所有权回收")
}
