//! 资产加载。内置 / 文件 / 远程三种来源，统一经 [`AssetProvider`] 抽象。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::assets::fingerprint::Fingerprint;
use crate::error::Result;

/// 截断字表：候选枚举遇之立即 break。
#[derive(Clone, Debug, Default)]
pub struct CutoffSet {
    pub chars: HashSet<char>,
}

/// 词组表：P1..P4 分级，用于形态句法精确匹配与强边收束/扩展拦截。
#[derive(Clone, Debug, Default)]
pub struct PhraseTable {
    pub p1: HashSet<String>,
    pub p2: HashSet<String>,
    pub p3: HashSet<String>,
    pub p4: HashSet<String>,
}

/// 同音字表：常用同音字（st=1，不可锚）与标准/异体数词。
#[derive(Clone, Debug, Default)]
pub struct HomoTable {
    /// 字符 → (数字值, 强度)；强度语义见 [`crate::corpus::shadow::Dig`]。
    pub map: HashMap<char, (u8, u8)>,
}

/// 折叠影子表：同形归一映射。
#[derive(Clone, Debug, Default)]
pub struct FoldTable {
    pub map: HashMap<char, char>,
}

/// 白名单：Exact/Subseq/Repair 匹配的已知记号。
#[derive(Clone, Debug, Default)]
pub struct WhiteList {
    pub entries: HashSet<String>,
}

/// 全部资产聚合。
#[derive(Clone, Debug, Default)]
pub struct Assets {
    pub fingerprint: Fingerprint,
    pub cutoff: CutoffSet,
    pub phrases: PhraseTable,
    pub homo: HomoTable,
    pub fold: FoldTable,
    pub whitelist: WhiteList,
}

/// 资产提供者契约。
pub trait AssetProvider {
    fn load(&self) -> Result<Assets>;
    /// 先行取指纹（用于版本比对，避免全量加载）。
    fn fingerprint(&self) -> Fingerprint;
}

/// 内置资产（`include_bytes!`）。
#[derive(Clone, Debug, Default)]
pub struct EmbeddedAssets {
    /// 打包数据字节。
    pub bytes: &'static [u8],
}

impl AssetProvider for EmbeddedAssets {
    fn load(&self) -> Result<Assets> {
        todo!("P1: 解包内置资产 + 校验指纹")
    }
    fn fingerprint(&self) -> Fingerprint {
        todo!("P1: 读内置指纹头")
    }
}

/// 文件资产（开发/自定义）。
#[derive(Clone, Debug)]
pub struct FileAssets {
    pub dir: PathBuf,
}

impl AssetProvider for FileAssets {
    fn load(&self) -> Result<Assets> {
        todo!("P1: 读取目录下 cutoff/phrases/homo/fold/whitelist")
    }
    fn fingerprint(&self) -> Fingerprint {
        todo!("P1: 读取 fingerprint 文件")
    }
}

/// 远程资产（预留）。
#[derive(Clone, Debug)]
pub struct RemoteAssets {
    pub url: String,
}

impl AssetProvider for RemoteAssets {
    fn load(&self) -> Result<Assets> {
        todo!("预留：远程拉取（宿主注入取数器，核心不持 IO）")
    }
    fn fingerprint(&self) -> Fingerprint {
        todo!("预留")
    }
}
