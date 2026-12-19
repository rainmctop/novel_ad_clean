//! wm-tui（预留）：ratatui 骨架。列表 / 预览 / 逐条决策 / 撤销栈。
//! 依赖方向：本 crate → `wm-core`，实现 [`wm_core::host::UiHost`]。

/// 撤销栈条目。
pub struct UndoEntry {
    pub id: wm_core::report::ItemId,
    pub prev: wm_core::host::Decision,
}

/// TUI 宿主状态骨架。
#[derive(Default)]
pub struct TuiHost {
    pub cursor: usize,
    pub undo: Vec<UndoEntry>,
}

/// 启动 TUI（预留）。
pub fn run() -> wm_core::Result<()> {
    todo!("P7: 初始化 ratatui 终端循环")
}
