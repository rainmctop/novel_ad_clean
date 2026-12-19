//! Score 引擎（嫌疑）。
//!
//! 做：正则族（6 族，每命中计分上限 3）+ 字符贡献计分（按字符全行去重）+ 候选枚举 + 保护扣分。
//! **不做**：决定边界、执行删除。
//!
//! 铁律：`is_strong` 只认 Unicode `No`/`Nl` 或显式数字码区；`Sm`/`So` 一律不算强字符
//! （使颜文字/音符/几何图形天然 0 分）。骨架折叠**单遍折叠后扫一次**，禁止 64 变体枚举。

use crate::assets::Assets;
use crate::engine::{Engine, EngineOut, LineCtx};
use crate::profile::Profile;

/// Score 引擎实现。
#[derive(Default)]
pub struct ScoreEngine {
    /// Clean 模式：必须命中正则方可产出。
    pub require_regex: bool,
    /// 分数阈值（随模式变化）。
    pub threshold: f32,
}

impl Engine for ScoreEngine {
    fn name(&self) -> &'static str {
        "score"
    }

    fn run(&mut self, _ctx: &LineCtx<'_>, _assets: &Assets, _profile: &Profile) -> EngineOut {
        todo!("P2: 正则族 + 字符贡献 + 候选枚举 + 保护扣分")
    }
}

/// 强字符判定：仅 Unicode `No`/`Nl` 或显式数字码区为真；`Sm`/`So` 恒假。
#[inline]
pub fn is_strong(_c: char) -> bool {
    todo!("P2: 严格白名单判定")
}
