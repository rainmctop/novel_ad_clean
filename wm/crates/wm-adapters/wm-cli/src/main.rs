//! wm-cli：命令行宿主骨架。
//!
//! 边界：**只做 IO 与展示**，判定全部委托 `wm-core`；本 crate 实现 [`wm_core::host::UiHost`]。

use wm_core::host::{Decision, HeadlessHost, Progress, UiHost};
use wm_core::report::{ItemDto, ItemId, ReportDto};

/// 交互式宿主（进度条 + 分级清单 + dry-run）。
struct CliHost {
    dry_run: bool,
}

impl UiHost for CliHost {
    fn on_progress(&mut self, _p: Progress) {
        todo!("P5: 进度条")
    }
    fn on_batch(&mut self, _items: &[ItemDto]) {
        todo!("P5: 打印分级清单")
    }
    fn on_report(&mut self, _r: &ReportDto) {
        todo!("P5: 汇总输出")
    }
    fn request_decision(&mut self, _id: ItemId) -> Decision {
        let _ = self.dry_run; // dry-run 下不落盘
        todo!("P5: 交互决策；dry-run 下不落盘")
    }
}

fn main() {
    // 参数解析 → 装配 provider/cfg → 运行核心 → 落盘/预览
    let _auto = HeadlessHost { allow_b: false };
    let _cli = CliHost { dry_run: true };
    todo!("P5: 装配并运行")
}
