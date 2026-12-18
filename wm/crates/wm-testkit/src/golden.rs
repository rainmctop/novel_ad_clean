//! 黄金向量 schema（G3）：逐位特征与 Python 训练侧一致（含增补平面/颜文字/日文/版本号）。
//!
//! 文件格式：`tests/golden/<id>.json`（`feature = "serde"` 时经 serde 反序列化）。

use std::path::Path;

use wm_core::report::Tier;
use wm_core::Result;

/// 黄金向量条目。
#[derive(Clone, Debug)]
pub struct GoldenVector {
    /// 唯一 id。
    pub id: String,
    /// 说明（用途/来源）。
    pub note: String,
    /// 输入文本。
    pub input: String,
    /// 期望结果。
    pub expect: GoldenExpect,
}

/// 期望结果。
#[derive(Clone, Debug)]
pub struct GoldenExpect {
    /// 期望被删区间（码点下标）。
    pub spans: Vec<GoldenSpan>,
    /// 与 spans 对应的分级。
    pub tiers: Vec<Tier>,
    /// 期望保护区间。
    pub protected: Vec<GoldenSpan>,
    /// 逐位特征向量（与 Python 侧逐位对齐）。
    pub features: Vec<FeatureVec>,
}

/// 期望区间（码点下标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoldenSpan {
    pub start: u32,
    pub end: u32,
}

/// 单字符特征向量。
#[derive(Clone, Copy, Debug)]
pub struct FeatureVec {
    /// 码点。
    pub cp: u32,
    /// `Class` 位标志。
    pub cls_bits: u32,
    /// 折叠字符。
    pub folded: char,
    /// 数字值（若为数字系统字符）。
    pub digit: Option<u8>,
    /// 是否强字符（`is_strong`）。
    pub strong: bool,
}

impl GoldenVector {
    /// 加载单个向量文件。
    pub fn load(_path: &Path) -> Result<Self> {
        todo!("G3: serde 反序列化（feature=serde）")
    }

    /// 逐位比对：返回不一致的码点位置。
    pub fn diff_features(&self, _actual: &[FeatureVec]) -> Vec<u32> {
        todo!("G3")
    }
}

/// 加载目录下全部向量。
pub fn load_dir(_dir: &Path) -> Result<Vec<GoldenVector>> {
    todo!("G3: 遍历 *.json")
}
