//! 内置资产 crate：以 `include_bytes!` 打包冻结数据，向 [`wm_core::assets::EmbeddedAssets`] 提供字节。
//!
//! 所有语义**数据化**：运行时禁止调用 Unicode 库 / pypinyin / unidecode。
//! Python 训练侧与 Rust 推理侧共用**冻结表**（见 `tools/build_assets.py`）。

use wm_core::assets::{AssetProvider, Assets, EmbeddedAssets};

/// 冻结数据字节。
pub static CUTOFF: &[u8] = include_bytes!("../data/cutoff.txt");
pub static PHRASES: &[u8] = include_bytes!("../data/phrases.toml");
pub static HOMO: &[u8] = include_bytes!("../data/homo.tsv");
pub static FOLD: &[u8] = include_bytes!("../data/fold.tsv");
pub static WHITELIST: &[u8] = include_bytes!("../data/whitelist.txt");

/// 打包为一个字节块（序列化格式见 AssetPipeline）。
pub fn bundled() -> Vec<u8> {
    todo!("P6: AssetPipeline 产出的 artifact 格式")
}

/// 取内置资产提供者。
pub fn provider() -> EmbeddedAssets {
    EmbeddedAssets { bytes: &[] }
}

/// 便捷：直接加载内置资产。
pub fn load() -> wm_core::Result<Assets> {
    provider().load()
}
