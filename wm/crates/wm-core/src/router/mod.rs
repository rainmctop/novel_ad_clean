//! L2 路由层：R0..R4 四路由，先硬豁免、再引擎分流、再分层回写。

use crate::engine::LineCtx;
use crate::profile::Profile;

/// 路由决策。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// R0：整行跳过（无任何疑似信号）。
    R0Skip,
    /// R1：硬豁免（命中保护清单/技术语境），整行不处理。
    R1HardExempt,
    /// R2：分流至 Decode/Score 引擎。
    R2EngineRoute,
    /// R3：进入六维仲裁。
    R3Arbitrate,
    /// R4：分级回写。
    R4TieredWriteback,
}

/// 路由契约。
pub trait Router {
    fn route(&mut self, ctx: &LineCtx<'_>, profile: &Profile) -> Route;
}

/// 默认路由实现。
#[derive(Default)]
pub struct RouterImpl;

impl Router for RouterImpl {
    fn route(&mut self, _ctx: &LineCtx<'_>, _profile: &Profile) -> Route {
        todo!("P4: R1 位与快筛 → R2 引擎分流 → R3/R4")
    }
}
