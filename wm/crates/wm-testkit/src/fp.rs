//! FP 语料表 schema（G1）：§1.2 全部类别与 §1.3 边界过吞历史案例，均须**不被删除**。

use std::path::Path;

use wm_core::Result;

/// FP 类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpCategory {
    /// 颜文字。
    Emoticon,
    /// 版本号 V1.0.32 等。
    Version,
    /// 日期占位 X月X / XX年X月。
    DatePlaceholder,
    /// 捐赠者 ID（XXX702 / wsxrfvyni …）。
    DonorId,
    /// 数学公式。
    MathFormula,
    /// 计量 360px / 500ml / 23℃。
    Unit,
    /// 人物名 Dr.X / 音溟月。
    PersonName,
    /// 希腊标签 药剂α / β。
    GreekLabel,
    /// 章节标记 partⅡ / Ⅲ。
    ChapterMark,
    /// 游戏术语 MAX / ProMax / EXP。
    GameTerm,
    /// 网络用语 getdaze√ / X1get√。
    NetSlang,
    /// 物品计数 10x10x10 / X1 / ×2。
    ItemCount,
    /// 音符/性别 ♪♫♬ / ♂♀。
    MusicGender,
    /// 日文 の / スサノオ。
    JapaneseText,
    /// URL 完整 `<img src="…">`。
    Url,
    /// 屏蔽字 傻X / xxx / xx路xxx。
    MaskedChar,
    /// §1.3 边界过吞历史案例（如 `视线`/`一抹`/`物皮肤`）。
    BoundaryOverEat,
}

/// 单条 FP 用例。
#[derive(Clone, Debug)]
pub struct FpCase {
    pub id: String,
    pub category: FpCategory,
    /// 待验证文本。
    pub text: String,
    /// 该文本内必须完整保留的关键字（供断言「未被删除」）。
    pub must_keep: Vec<String>,
}

/// FP 语料集合。
#[derive(Clone, Debug, Default)]
pub struct FpCorpus {
    pub cases: Vec<FpCase>,
}

impl FpCorpus {
    /// 按类别筛选。
    pub fn by_category(&self, cat: FpCategory) -> Vec<&FpCase> {
        self.cases.iter().filter(|c| c.category == cat).collect()
    }
}

/// 加载 FP 语料表。
pub fn load(_path: &Path) -> Result<FpCorpus> {
    todo!("G1: 解析 FP 清单（每行：id<TAB>category<TAB>text<TAB>must_keep,..）")
}

/// 内置边界过吞回归清单（§1.3）。
pub fn boundary_overeat_manifest() -> Vec<&'static str> {
    vec![
        "视线",
        "一抹",
        "物皮肤",
        "尤拉莉亚赶紧转移",
        "排斥任何植物",
        "魔力流动",
        "还是一点",
        "当务之急",
        "靠谱",
        "条件",
        "易事",
        "仙船",
        "buff",
        "五荤五素",
        "转变",
        "络腮胡",
        "一边",
        "义务加",
        "怕灾难而灾兽就是",
        "养一奇养山",
        "植物红花莲灵",
        "攀升竟是依化龙",
    ]
}
