//! 资产加载。内置 / 文件 / 远程三种来源，统一经 [`AssetProvider`] 抽象。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::assets::fingerprint::Fingerprint;
use crate::error::{Error, Result};

/// 截断字表：候选枚举遇之立即 break。
#[derive(Clone, Debug, Default)]
pub struct CutoffSet {
    pub chars: HashSet<char>,
}

impl CutoffSet {
    /// 从纯文本解析：每行可含多字，跳过空白与 `#` 注释行。
    pub fn parse_txt(s: &str) -> Self {
        let mut chars = HashSet::new();
        for line in s.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            for c in line.chars() {
                if !c.is_whitespace() {
                    chars.insert(c);
                }
            }
        }
        Self { chars }
    }
}

/// 补充强字表：照抄 ad_scan `SUPPLEMENT_STR`。
///
/// 语义特殊（S2）：**只进 `is_strong`**（使候选枚举的边缘锚点/强字统计 `ws` 纳入），
/// 但在 `char_contributions` 中**权重 0**（不加分），以免普通散文普涨越过怀疑阈值。
///
/// `digits`：其中属数字同音字者（另/零/五/伊/衣/依/散/叁/伞/六/柳/溜/榴/爸/笆…）的
/// 数字值，**仅用于闸门 A 分支的数字流解码**，不改 `is_strong` 成员、不参与计分。
#[derive(Clone, Debug, Default)]
pub struct SuppSet {
    /// 补充强字集合。
    pub chars: HashSet<char>,
    /// 补充强字中的数字同音字 → 数字值（st 固定 1）。
    pub digits: HashMap<char, u8>,
}

impl SuppSet {
    /// 从 TSV 解析：`字<TAB>强度[<TAB>数字]`。第三列缺省或 `-` 表示无数字值。
    /// 跳过空白行与 `#` 注释行；强度列当前不参与判定。
    pub fn parse_tsv(s: &str) -> Result<Self> {
        let mut chars = HashSet::new();
        let mut digits = HashMap::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 2 && parts.len() != 3 {
                return Err(Error::Asset(format!(
                    "supp.tsv:{}: expected 2 or 3 tab-separated fields, got {}",
                    lineno + 1,
                    parts.len()
                )));
            }
            let ch = parts[0].chars().next().ok_or_else(|| {
                Error::Asset(format!("supp.tsv:{}: empty char field", lineno + 1))
            })?;
            chars.insert(ch);
            if let Some(&d) = parts.get(2) {
                let d = d.trim();
                if d != "-" && !d.is_empty() {
                    let v: u8 = d.parse().map_err(|_| {
                        Error::Asset(format!(
                            "supp.tsv:{}: invalid digit value '{}'",
                            lineno + 1,
                            d
                        ))
                    })?;
                    digits.insert(ch, v);
                }
            }
        }
        Ok(Self { chars, digits })
    }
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

impl HomoTable {
    /// 从 TSV 解析：`字<TAB>digit<TAB>强度`。跳过空白行与 `#` 注释行。
    pub fn parse_tsv(s: &str) -> Result<Self> {
        let mut map = HashMap::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 3 {
                return Err(Error::Asset(format!(
                    "homo.tsv:{}: expected 3 tab-separated fields, got {}",
                    lineno + 1,
                    parts.len()
                )));
            }
            let ch = parts[0].chars().next().ok_or_else(|| {
                Error::Asset(format!("homo.tsv:{}: empty char field", lineno + 1))
            })?;
            let v: u8 = parts[1].trim().parse().map_err(|_| {
                Error::Asset(format!(
                    "homo.tsv:{}: invalid digit value '{}'",
                    lineno + 1,
                    parts[1]
                ))
            })?;
            let st: u8 = parts[2].trim().parse().map_err(|_| {
                Error::Asset(format!(
                    "homo.tsv:{}: invalid strength '{}'",
                    lineno + 1,
                    parts[2]
                ))
            })?;
            map.insert(ch, (v, st));
        }
        Ok(Self { map })
    }
}

/// 折叠影子表：同形归一映射。
#[derive(Clone, Debug, Default)]
pub struct FoldTable {
    pub map: HashMap<char, char>,
}

impl FoldTable {
    /// 从 TSV 解析：`源字<TAB>目标字母`。重复源字后写覆盖。
    pub fn parse_tsv(s: &str) -> Result<Self> {
        let mut map = HashMap::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 2 {
                return Err(Error::Asset(format!(
                    "fold.tsv:{}: expected 2 tab-separated fields, got {}",
                    lineno + 1,
                    parts.len()
                )));
            }
            let src = parts[0].chars().next().ok_or_else(|| {
                Error::Asset(format!("fold.tsv:{}: empty source field", lineno + 1))
            })?;
            let tgt = parts[1].chars().next().ok_or_else(|| {
                Error::Asset(format!("fold.tsv:{}: empty target field", lineno + 1))
            })?;
            map.insert(src, tgt);
        }
        Ok(Self { map })
    }
}

/// 白名单：Exact/Subseq/Repair 匹配的已知记号。
#[derive(Clone, Debug, Default)]
pub struct WhiteList {
    pub entries: HashSet<String>,
}

impl WhiteList {
    /// 从纯文本解析：整行即为一个条目，跳过空白行与 `#` 注释行。
    pub fn parse_txt(s: &str) -> Self {
        let mut entries = HashSet::new();
        for line in s.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            entries.insert(line.to_string());
        }
        Self { entries }
    }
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
    pub supp: SuppSet,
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
