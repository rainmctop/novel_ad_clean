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
#[derive(Clone, Debug, Default)]
pub struct SuppSet {
    /// 补充强字集合。
    pub chars: HashSet<char>,
}

impl SuppSet {
    /// 从 TSV 解析：`字<TAB>强度`。跳过空白行与 `#` 注释行；强度列当前不参与判定。
    pub fn parse_tsv(s: &str) -> Result<Self> {
        let mut chars = HashSet::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 2 {
                return Err(Error::Asset(format!(
                    "supp.tsv:{}: expected 2 tab-separated fields, got {}",
                    lineno + 1,
                    parts.len()
                )));
            }
            let ch = parts[0].chars().next().ok_or_else(|| {
                Error::Asset(format!("supp.tsv:{}: empty char field", lineno + 1))
            })?;
            chars.insert(ch);
        }
        Ok(Self { chars })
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

impl PhraseTable {
    /// 解析冻结的 `p1 = [...]` 等字符串数组；不引入 TOML 运行时依赖。
    pub fn parse_toml(s: &str) -> Result<Self> {
        let mut out = Self::default();
        let mut section = None;
        for (lineno, raw) in s.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line == "]" {
                if line == "]" {
                    section = None;
                }
                continue;
            }
            if let Some((name, rest)) = line.split_once('=') {
                let name = name.trim();
                let target = match name {
                    "p1" => &mut out.p1,
                    "p2" => &mut out.p2,
                    "p3" => &mut out.p3,
                    "p4" => &mut out.p4,
                    _ => {
                        return Err(Error::Asset(format!(
                            "phrases.toml:{}: unknown table {name}",
                            lineno + 1
                        )))
                    }
                };
                let rest = rest.trim();
                if rest == "[" {
                    section = Some(name);
                } else if rest != "[]" {
                    return Err(Error::Asset(format!(
                        "phrases.toml:{}: expected [..] or []",
                        lineno + 1
                    )));
                }
                let _ = target;
                continue;
            }
            let Some(name) = section else {
                continue;
            };
            let item = line.strip_suffix(',').unwrap_or(line);
            let value = item
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .ok_or_else(|| {
                    Error::Asset(format!(
                        "phrases.toml:{}: expected quoted string",
                        lineno + 1
                    ))
                })?;
            let target = match name {
                "p1" => &mut out.p1,
                "p2" => &mut out.p2,
                "p3" => &mut out.p3,
                "p4" => &mut out.p4,
                _ => unreachable!(),
            };
            target.insert(value.to_string());
        }
        Ok(out)
    }
}

/// 同音字与 CORE 资产：数字映射和仅 CORE 成员分开，避免虚构数字值。
#[derive(Clone, Debug, Default)]
pub struct HomoTable {
    /// 字符 → (数字值, 强度)；强度语义见 [`crate::corpus::shadow::Dig`]。
    pub map: HashMap<char, (u8, u8)>,
    /// `EXTRA_WORDS ∪ SPECIAL_SYMBOLS` 中无数字值的 CORE 字符。
    pub core_only: HashSet<char>,
}

impl HomoTable {
    /// 从 TSV 解析：`字<TAB>digit<TAB>强度`；digit `-` 表示仅 CORE。
    pub fn parse_tsv(s: &str) -> Result<Self> {
        let mut map = HashMap::new();
        let mut core_only = HashSet::new();
        for (lineno, raw) in s.lines().enumerate() {
            let line = raw.trim_end_matches('\r');
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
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
            if parts[1].trim() == "-" {
                core_only.insert(ch);
                continue;
            }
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
        Ok(Self { map, core_only })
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
