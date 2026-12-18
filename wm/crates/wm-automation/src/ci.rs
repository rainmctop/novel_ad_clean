//! CiGate：干净书零删除门禁 + FP 回归 + 黄金向量比对，任一失败非零退出。

use std::path::PathBuf;

/// 门禁结果。
#[derive(Clone, Debug, Default)]
pub struct GateReport {
    pub passed: bool,
    pub failures: Vec<String>,
}

/// CI 门禁配置。
#[derive(Clone, Debug)]
pub struct CiGate {
    /// 干净书语料目录（G0：删除数必须 = 0）。
    pub clean_corpus: PathBuf,
    /// FP 回归清单（G1）。
    pub fp_manifest: PathBuf,
    /// 黄金向量目录（G3）。
    pub golden_dir: PathBuf,
}

impl CiGate {
    /// 运行全部门禁；返回汇总，调用方据此决定退出码。
    pub fn run(&self) -> wm_core::Result<GateReport> {
        todo!("P6: G0/G1/G3 一票否决优先")
    }
}
