//! Pass A 画像：注入密度 / 行号差分众数（周期强度）/ 品牌族 / 编码字母表 / ASCII·颜文字·技术符号浓度 / 群号谱。

use crate::config::Config;
use crate::corpus::line::LineIndex;
use crate::corpus::shadow::Shadow;
use crate::error::Result;
use crate::profile::{Profile, RunMode};

/// 执行 Pass A 画像分析（全书一次）。
pub fn analyze(
    _text: &str,
    _shadow: &Shadow,
    _lines: &LineIndex,
    _cfg: &Config,
) -> Result<Profile> {
    todo!("P4: 统计各维度 → 判定 RunMode 与调权参数")
}

/// 依据密度/周期/ASCII 浓度判定运行模式。
pub fn pick_mode(_density: f32, _period_ratio: f32, _ascii_ratio: f32, _cfg: &Config) -> RunMode {
    todo!("P4: Clean / Standard / Dense / Technical")
}
