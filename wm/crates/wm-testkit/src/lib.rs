//! wm-testkit：验证资产与共享 schema。**不参与生产路径**，仅被测试与 `wm-automation` 消费。
//!
//! 提供：黄金向量加载器（逐位特征）、FP 语料表、属性测试（任意插入已知群号必被召回）、
//! 增补平面索引往返测试。

pub mod fp;
pub mod golden;
pub mod prop;

pub use fp::{FpCase, FpCategory, FpCorpus};
pub use golden::{FeatureVec, GoldenExpect, GoldenSpan, GoldenVector};
