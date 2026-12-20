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
    /// `EXTRA_WORDS` 字（ad_scan 群/聊/人 三族）：**只标 CORE，不赋数字**。
    pub core_chars: HashSet<char>,
    /// T1 专用数字（苏州码）：只补解码，不改 Class/计分。
    pub digits: std::collections::HashMap<char, (u8, u8)>,
}

impl SuppSet {
    /// 解析 EXTRA_WORDS 表：`字<TAB>词族`（词族仅作可读标注，不参与判定）。
    pub fn parse_extra_words_tsv(s: &str) -> Result<HashSet<char>> {
        let mut chars = HashSet::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let ch = line
                .split('\t')
                .next()
                .and_then(|f| f.trim().chars().next())
                .ok_or_else(|| {
                    Error::Asset(format!("extra_words.tsv:{}: empty char field", lineno + 1))
                })?;
            chars.insert(ch);
        }
        Ok(chars)
    }

    /// 解析 T1 数字表：`字符<TAB>值<TAB>系统`。
    pub fn parse_digit_tsv(s: &str) -> Result<std::collections::HashMap<char, (u8, u8)>> {
        let mut map = std::collections::HashMap::new();
        for (lineno, line) in s.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 3 {
                return Err(Error::Asset(format!(
                    "digit_t1.tsv:{}: expected 3 fields, got {}",
                    lineno + 1,
                    parts.len()
                )));
            }
            let ch = parts[0].chars().next().unwrap_or('\0');
            let v: u8 = parts[1].trim().parse().unwrap_or(0);
            let st: u8 = parts[2].trim().parse().unwrap_or(3);
            map.insert(ch, (v, st));
        }
        Ok(map)
    }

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
        Ok(Self {
            chars,
            core_chars: HashSet::new(),
            digits: std::collections::HashMap::new(),
        })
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
    /// 解析 `phrases.toml`：`[p1]..[p4]` 分段，每行 `"词" = true` 或 `词 = true`。
    ///
    /// 只取键，忽略值；跳过空行与 `#` 注释。未知分段报 [`Error::Asset`]。
    pub fn parse_toml(s: &str) -> Result<Self> {
        let mut t = Self::default();
        let mut cur: Option<u8> = None;
        for (lineno, raw) in s.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(seg) = line.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
                cur = match seg.trim() {
                    "p1" => Some(1),
                    "p2" => Some(2),
                    "p3" => Some(3),
                    "p4" => Some(4),
                    other => {
                        return Err(Error::Asset(format!(
                            "phrases.toml:{}: 未知分段 `{other}`",
                            lineno + 1
                        )))
                    }
                };
                continue;
            }
            let Some(sec) = cur else {
                return Err(Error::Asset(format!(
                    "phrases.toml:{}: 键出现在分段之前",
                    lineno + 1
                )));
            };
            let Some((key, _)) = line.split_once('=') else {
                return Err(Error::Asset(format!(
                    "phrases.toml:{}: 缺少 `=`",
                    lineno + 1
                )));
            };
            let key = key.trim().trim_matches('"');
            if key.is_empty() {
                continue;
            }
            match sec {
                1 => t.p1.insert(key.to_string()),
                2 => t.p2.insert(key.to_string()),
                3 => t.p3.insert(key.to_string()),
                _ => t.p4.insert(key.to_string()),
            };
        }
        Ok(t)
    }

    /// 是否命中任一级词组。
    #[inline]
    pub fn contains(&self, ph: &str) -> bool {
        self.p1.contains(ph) || self.p2.contains(ph) || self.p3.contains(ph) || self.p4.contains(ph)
    }

    /// 全部词组（去重后的并集，供 Annotate 扩展拦截使用）。
    pub fn all(&self) -> HashSet<String> {
        let mut s = self.p1.clone();
        s.extend(self.p2.iter().cloned());
        s.extend(self.p3.iter().cloned());
        s.extend(self.p4.iter().cloned());
        s
    }

    /// 并集条目数。
    pub fn len(&self) -> usize {
        self.all().len()
    }

    /// 是否为空表。
    pub fn is_empty(&self) -> bool {
        self.p1.is_empty() && self.p2.is_empty() && self.p3.is_empty() && self.p4.is_empty()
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
