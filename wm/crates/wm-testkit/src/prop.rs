//! 属性测试支撑：任意插入已知群号 → 必被召回；增补平面索引往返不变。

use wm_core::Result;

/// 已知群号样本（9–10 位）。
pub const SAMPLE_GROUPS: &[u64] = &[517880761, 100200300, 123456789];

/// 生成一条「干净句 + 已知群号」的注入样本。
///
/// 要求：同一群号多次注入，**字面应不同但解码值相同**（最重要判别特征）。
pub fn inject_sample(_group: u64, _seed: u64) -> String {
    todo!("G4: 六轴随机编码注入；属性测试断言必被召回")
}

/// 增补平面索引往返测试：`cp → byte → cp`、`cp → utf16 → cp` 恒等。
pub fn roundtrip_index(_text: &str) -> Result<()> {
    todo!("G3: 覆盖 𝝇𐌍Ꮕᖇ𝛴 等增补平面字符")
}
