//! AssetPipeline：调用 `tools/` 重建资产 + 指纹 + 版本戳。

use std::path::PathBuf;

/// 资产重建结果。
#[derive(Clone, Debug, Default)]
pub struct AssetBuild {
    pub data_version: String,
    pub fingerprint: wm_core::assets::Fingerprint,
    pub out_dir: PathBuf,
}

/// 重建资产（骨架）。
pub fn build(_tools_dir: &std::path::Path, _out: &std::path::Path) -> wm_core::Result<AssetBuild> {
    todo!("P6: 调 build_assets.py → 冻结表 → 指纹 → 版本戳")
}
