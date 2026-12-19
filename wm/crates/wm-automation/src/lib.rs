//! L7 自动化层：批处理 / 监听 / 门禁 / 基准 / 资产流水线 / 自检。
//! 依赖方向：本 crate → `wm-core`(+`wm-testkit`)；**核心不得反向依赖本层**。

pub mod batch;
pub mod bench;
pub mod ci;
pub mod pipeline;
pub mod selftest;
pub mod watcher;
