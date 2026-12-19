//! L0/L3 共享资产：截断字 / 词组 / 同音 / 折叠 / 白名单 + 指纹校验。

pub mod fingerprint;
pub mod provider;

pub use fingerprint::Fingerprint;
pub use provider::{
    AssetProvider, Assets, CutoffSet, EmbeddedAssets, FileAssets, FoldTable, HomoTable,
    PhraseTable, RemoteAssets, SuppSet, WhiteList,
};
