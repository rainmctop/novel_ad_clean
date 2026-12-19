//! L5 学习层：群号/字形学习、汉明聚类、**按书隔离**。
//!
//! 存储：`<stem>.wm_learn.db`，零依赖文本格式（G/H/P 行）。
//! 报告只列**本次新增**（初始快照差集）；**禁止跨书共享默认库**。

use std::path::Path;

use crate::error::Result;
use crate::report::LearnDelta;

/// 学习库快照（用于差集）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LearnSnapshot {
    /// 可信群号。
    pub groups: Vec<u64>,
    /// 字形观察（字符 → 数字值）。
    pub glyphs: Vec<(char, u8)>,
}

/// 按书隔离的学习库句柄。
pub struct LearnStore {
    /// 数据库路径（`<stem>.wm_learn.db`）。
    pub path: std::path::PathBuf,
    snapshot: LearnSnapshot,
}

impl LearnStore {
    /// 打开/创建学习库。**按书名分库，禁止共享默认库**。
    pub fn open(_path: &Path) -> Result<Self> {
        todo!("P5: 解析 G/H/P 行文本格式")
    }

    /// 当前快照。
    pub fn snapshot(&self) -> LearnSnapshot {
        self.snapshot.clone()
    }

    /// 相对初始快照的增量（仅本次新增）。
    pub fn delta(&self, _base: &LearnSnapshot) -> LearnDelta {
        todo!("P5: 差集")
    }

    /// 提交增量并持久化。
    pub fn commit(&mut self, _delta: &LearnDelta) -> Result<()> {
        todo!("P5: 追加 G/H/P 行")
    }
}
