//! 内置资产 crate：以 `include_bytes!` 打包冻结数据，向 [`wm_core::assets::EmbeddedAssets`] 提供字节。
//!
//! 所有语义**数据化**：运行时禁止调用 Unicode 库 / pypinyin / unidecode。
//! Python 训练侧与 Rust 推理侧共用**冻结表**（见 `tools/build_assets.py`）。

use wm_core::assets::{
    AssetProvider, Assets, CutoffSet, EmbeddedAssets, Fingerprint, FoldTable, HomoTable,
    PhraseTable, SuppSet, WhiteList,
};
use wm_core::error::Error;

/// 冻结数据字节。
pub static CUTOFF: &[u8] = include_bytes!("../data/cutoff.txt");
pub static PHRASES: &[u8] = include_bytes!("../data/phrases.toml");
pub static HOMO: &[u8] = include_bytes!("../data/homo.tsv");
pub static FOLD: &[u8] = include_bytes!("../data/fold.tsv");
pub static WHITELIST: &[u8] = include_bytes!("../data/whitelist.txt");
pub static SUPP: &[u8] = include_bytes!("../data/supp.tsv");
pub static EXTRA_WORDS: &[u8] = include_bytes!("../data/extra_words.tsv");
pub static DIGIT_T1: &[u8] = include_bytes!("../data/digit_t1.tsv");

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

/// 由内置 `include_bytes!` 冻结表直接构建 [`Assets`]（P2 打分引擎所需字段）。
///
/// 与 [`provider`] 的打包格式解耦：本函数按数据文件格式解析，供 CLI/测试直用。
pub fn load_assets() -> wm_core::Result<Assets> {
    let cutoff = CutoffSet::parse_txt(str_of(CUTOFF)?);
    let homo = HomoTable::parse_tsv(str_of(HOMO)?)?;
    let fold = FoldTable::parse_tsv(str_of(FOLD)?)?;
    let whitelist = WhiteList::parse_txt(str_of(WHITELIST)?);
    let mut supp = SuppSet::parse_tsv(str_of(SUPP)?)?;
    supp.core_chars = SuppSet::parse_extra_words_tsv(str_of(EXTRA_WORDS)?)?;
    supp.digits = SuppSet::parse_digit_tsv(str_of(DIGIT_T1)?)?;
    let phrases = PhraseTable::parse_toml(str_of(PHRASES)?)?;
    Ok(Assets {
        fingerprint: Fingerprint::default(),
        cutoff,
        phrases,
        homo,
        fold,
        whitelist,
        supp,
    })
}

/// 冻结字节 → UTF-8 字符串（非法即 [`Error::Asset`]）。
fn str_of(bytes: &'static [u8]) -> wm_core::Result<&'static str> {
    core::str::from_utf8(bytes).map_err(|e| Error::Asset(format!("内置资产非 UTF-8：{e}")))
}
