//! SelfTest：单行命令跑全部回归。**stdout 仅一行 PASS/FAIL**，详情落盘。

/// 自检结果。
#[derive(Clone, Debug)]
pub struct SelfTestResult {
    pub passed: bool,
    /// 详情落盘路径。
    pub detail_path: std::path::PathBuf,
}

/// 运行自检（骨架）。
pub fn run(_workspace_root: &std::path::Path) -> wm_core::Result<SelfTestResult> {
    todo!("P5/P6: 汇总门禁 → 仅一行 PASS/FAIL")
}

/// 便捷：按退出码运行（供 CI 直接调用）。
pub fn run_or_exit(workspace_root: &std::path::Path) -> i32 {
    match run(workspace_root) {
        Ok(r) if r.passed => 0,
        _ => 1,
    }
}
