//! BatchRunner：多文件并行，每文件独立画像与学习库。
//! `rayon` 为可选 feature（`--features rayon`）。

use std::path::PathBuf;

/// 单文件处理产物摘要。
#[derive(Clone, Debug)]
pub struct FileOutcome {
    pub path: PathBuf,
    pub removed_cp: u64,
    pub items: u64,
    pub elapsed_us: u64,
}

/// 批处理运行器。
#[derive(Default)]
pub struct BatchRunner {
    pub paths: Vec<PathBuf>,
    pub dry_run: bool,
}

impl BatchRunner {
    /// 运行批处理。每文件**独立画像 + 独立学习库（按书隔离）**。
    pub fn run(&self) -> wm_core::Result<Vec<FileOutcome>> {
        todo!("P6: 可选 rayon 并行；每文件隔离上下文")
    }
}
