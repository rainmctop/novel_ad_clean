//! 资产加载。内置 / 文件 / 远程三种来源，统一经 [`AssetProvider`] 抽象。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::assets::fingerprint::Fingerprint;
use crate::error::{Error, Result};
use crate::profile::cohesion::FastSet;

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

/// 词长 ≤6 的定长码点索引；每个码点占 21 位，精确且无分配。
#[derive(Clone, Debug)]
pub struct PhraseIndex {
    by_len: [FastSet<u128>; 7],
    common: FastSet<(char, char)>,
}

impl Default for PhraseIndex {
    fn default() -> Self {
        Self {
            by_len: std::array::from_fn(|_| FastSet::default()),
            common: FastSet::default(),
        }
    }
}

/// 词组表：P1..P4 分级，用于形态句法精确匹配与强边收束/扩展拦截。
#[derive(Clone, Debug, Default)]
pub struct PhraseTable {
    /// 手写可信词组，同时作为 EDGE_COMMON_BIGRAMS 种子。
    pub p1: HashSet<String>,
    pub p2: HashSet<String>,
    pub p3: HashSet<String>,
    pub p4: HashSet<String>,
    /// 首次匹配时构建；资产加载后只读。
    #[doc(hidden)]
    pub index: OnceLock<PhraseIndex>,
}

impl PhraseTable {
    /// 解析资产用的极小 TOML 子集：`p1 = [ "词组", ... ]`，其余三级同理。
    pub fn parse_toml(s: &str) -> Result<Self> {
        let mut out = Self::default();
        let mut section = 0usize;
        for (lineno, raw) in s.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "]" {
                section = 0;
                continue;
            }
            if matches!(line, "p1 = []" | "p2 = []" | "p3 = []" | "p4 = []") {
                continue;
            }
            if let Some(rest) = line.strip_suffix('[') {
                section = match rest.trim() {
                    "p1 =" => 1,
                    "p2 =" => 2,
                    "p3 =" => 3,
                    "p4 =" => 4,
                    _ => return Err(Error::Asset(format!("phrases.toml:{}: 未知段", lineno + 1))),
                };
                continue;
            }
            let target = match section {
                1 => &mut out.p1,
                2 => &mut out.p2,
                3 => &mut out.p3,
                4 => &mut out.p4,
                _ => {
                    return Err(Error::Asset(format!(
                        "phrases.toml:{}: 条目不在段内",
                        lineno + 1
                    )))
                }
            };
            let literal = line.strip_suffix(',').unwrap_or(line);
            let inner = literal
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .ok_or_else(|| Error::Asset(format!("phrases.toml:{}: 需要字符串", lineno + 1)))?;
            let mut phrase = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c != '\\' {
                    phrase.push(c);
                    continue;
                }
                match chars.next() {
                    Some('"') => phrase.push('"'),
                    Some('\\') => phrase.push('\\'),
                    Some('n') => phrase.push('\n'),
                    Some('r') => phrase.push('\r'),
                    Some('t') => phrase.push('\t'),
                    _ => {
                        return Err(Error::Asset(format!(
                            "phrases.toml:{}: 非法转义",
                            lineno + 1
                        )))
                    }
                }
            }
            target.insert(phrase);
        }
        Ok(out)
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        [&self.p1, &self.p2, &self.p3, &self.p4]
            .into_iter()
            .flat_map(|set| set.iter().map(String::as_str))
    }

    pub(crate) fn index(&self) -> &PhraseIndex {
        self.index.get_or_init(|| {
            let mut index = PhraseIndex::default();
            for phrase in self.iter() {
                let mut len = 0usize;
                let mut key = 0u128;
                for c in phrase.chars() {
                    if len < 6 {
                        key |= (c as u128) << (len * 21);
                    }
                    len += 1;
                }
                if (2..=6).contains(&len) {
                    index.by_len[len].insert(key);
                }
            }
            for phrase in &self.p1 {
                let mut chars = phrase.chars();
                if let (Some(a), Some(b), None) = (chars.next(), chars.next(), chars.next()) {
                    index.common.insert((a, b));
                }
            }
            index
        })
    }

    pub(crate) fn matches_packed(&self, len: usize, key: u128) -> bool {
        self.index().by_len[len].contains(&key)
    }

    pub(crate) fn is_common_bigram(&self, a: char, b: char) -> bool {
        self.index().common.contains(&(a, b))
    }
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
