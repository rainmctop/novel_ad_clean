//! L6 宿主契约：核心经 [`UiHost`] 回调，**不假设交互形态**。
//! CLI / TUI / WASM / FFI 各自实现；核心不得直接 `println!` / 读文件 / 依赖 UI 库。

use crate::report::{ItemDto, ItemId, ReportDto};

/// 进度上报。
#[derive(Clone, Debug)]
pub struct Progress {
    /// 完成量（阶段相关单位）。
    pub done: u64,
    /// 总量（0 表示未知）。
    pub total: u64,
    /// 阶段名，如 "corpus" / "profile" / "decide"。
    pub phase: String,
}

/// 宿主决策。
#[derive(Clone, Debug)]
pub enum Decision {
    /// 允许删除。
    Allow,
    /// 拒绝（保留原文）。
    Reject,
    /// 调整区间（码点下标）。
    Adjust { start: u32, end: u32 },
    /// 以指定文本替换。
    Replace(String),
}

/// UI 宿主回调契约。
pub trait UiHost {
    fn on_progress(&mut self, p: Progress);
    /// 分级后的候选批次。
    fn on_batch(&mut self, items: &[ItemDto]);
    fn on_report(&mut self, r: &ReportDto);
    /// 请求对单条候选的决策（阻塞式；批处理下由 [`HeadlessHost`] 自动应答）。
    fn request_decision(&mut self, id: ItemId) -> Decision;
}

/// 自动策略宿主：A/B 允许、C 拒绝、P 记录。供批处理与 CI 使用。
#[derive(Default)]
pub struct HeadlessHost {
    /// 是否允许 B 级自动通过（CI 干净书门禁下应为 false）。
    pub allow_b: bool,
}

impl UiHost for HeadlessHost {
    fn on_progress(&mut self, _p: Progress) {
        // headless：静默。
    }

    fn on_batch(&mut self, _items: &[ItemDto]) {
        // headless：静默。
    }

    fn on_report(&mut self, _r: &ReportDto) {
        // headless：静默。
    }

    fn request_decision(&mut self, _id: ItemId) -> Decision {
        todo!("P5: 依据分级自动应答（A 允许；B 视 allow_b；C 拒绝；P 记录）")
    }
}
