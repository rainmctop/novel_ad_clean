//! wm-wasm：浏览器/Worker 宿主。**无阻塞 IO**，学习库经参数注入。
//!
//! 暴露签名（P0 仅 Rust 侧骨架，`wasm-bindgen` 绑定在 P7 落地）：
//! `clean(text, aggressive, learn_db) -> WmResult`，
//! 字段 `output / report / learn / stats`。

use wm_core::report::{LearnDelta, ReportDto, Stats};

/// 清洗结果 DTO（WASM 边界可序列化）。
#[derive(Clone, Debug)]
pub struct WmResult {
    pub output: String,
    pub report: ReportDto,
    pub learn: LearnDelta,
    pub stats: Stats,
}

/// 清洗入口（骨架）。
pub fn clean(_text: &str, _aggressive: bool, _learn_db: Option<&str>) -> WmResult {
    todo!("P7: wasm-bindgen 导出；内部复用核心流水线")
}
