//! Watcher：目录监听增量处理。预留 trait，默认轮询实现。

use std::path::{Path, PathBuf};

/// 变更事件。
#[derive(Clone, Debug)]
pub struct ChangeEvent {
    pub path: PathBuf,
    pub kind: ChangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Created,
    Modified,
    Removed,
}

/// 监听器契约（默认轮询实现；可替换为平台原生）。
pub trait Watcher {
    fn watch(&mut self, dir: &Path) -> wm_core::Result<()>;
    /// 轮询一次，返回自上次以来的变更。
    fn poll(&mut self) -> wm_core::Result<Vec<ChangeEvent>>;
}

/// 轮询实现（预留）。
#[derive(Default)]
pub struct PollingWatcher {
    pub dir: Option<PathBuf>,
    pub interval_ms: u64,
}

impl Watcher for PollingWatcher {
    fn watch(&mut self, _dir: &Path) -> wm_core::Result<()> {
        todo!("P6")
    }
    fn poll(&mut self) -> wm_core::Result<Vec<ChangeEvent>> {
        todo!("P6")
    }
}
