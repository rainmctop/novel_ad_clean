//! Decode 引擎（真值）。
//!
//! 做：六轴记号化、白名单 Exact/Subseq/Repair 匹配、真值对齐定最短段、自举学习。
//! **不做**：判定「是否广告」、无真值时兜底删除。
//!
//! 关键约束：拼音/罗马 token 需词边界（前后非 `a-zA-HJ-UWYZ`，排除 I/V）；
//! Rust std 无 lookaround，**手写边界检查**，禁止引入 fancy-regex；
//! 拼音可被分隔符劈开后重组（`l|ηg → ling`）。

use crate::assets::Assets;
use crate::engine::{Engine, EngineOut, LineCtx};
use crate::profile::Profile;

/// Decode 引擎实现。
#[derive(Default)]
pub struct DecodeEngine {
    /// 是否启用自举学习（**仅锚点在场时**才可学新群号）。
    pub bootstrap: bool,
}

impl Engine for DecodeEngine {
    fn name(&self) -> &'static str {
        "decode"
    }

    fn run(&mut self, _ctx: &LineCtx<'_>, _assets: &Assets, _profile: &Profile) -> EngineOut {
        todo!("P2: 六轴记号化 + Exact>Subseq>Repair 匹配 + 真值对齐 + 自举")
    }
}

/// 拼音/罗马词边界检查：返回 `true` 表示 `c` 可作边界字符（非拼音字母）。
/// 排除集合：`a-zA-HJ-UWYZ`（即去掉 I/V 的 ASCII 字母）。
#[inline]
pub fn is_word_boundary(_c: char) -> bool {
    todo!("P2: 手写边界判定，禁止 lookaround")
}
