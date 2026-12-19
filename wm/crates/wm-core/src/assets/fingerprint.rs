//! 资产指纹：`data_version` + 拼音清单摘要 + 字池摘要。失配即拒绝加载。

use crate::error::{Error, Result};

/// 资产指纹（确定性摘要）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Fingerprint {
    /// 数据版本戳（构建时注入）。
    pub data_version: String,
    /// 拼音清单摘要。
    pub pinyin_digest: u64,
    /// 字池摘要。
    pub glyph_digest: u64,
}

impl Fingerprint {
    /// 与新指纹比对；不一致返回 [`Error::FingerprintMismatch`]。
    pub fn verify(&self, _other: &Fingerprint) -> Result<()> {
        if *self != *_other {
            return Err(Error::FingerprintMismatch {
                expected: format!("{self:?}"),
                actual: format!("{_other:?}"),
            });
        }
        Ok(())
    }

    /// 人类可读短串（用于报告头）。
    pub fn short(&self) -> String {
        format!(
            "{}:{:016x}:{:016x}",
            self.data_version, self.pinyin_digest, self.glyph_digest
        )
    }
}
