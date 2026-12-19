//! 手写错误类型：不使用 `unwrap`/`expect` 于非测试路径。

use core::fmt;

/// 全局错误类型。
#[derive(Debug)]
pub enum Error {
    /// 编码探测/解码失败。**禁止静默吞掉非法字节**，必须携带偏移与原因。
    Encoding { offset: usize, detail: String },
    /// 资产加载失败（缺文件、格式非法、校验和错）。
    Asset(String),
    /// 资产指纹失配：拒绝加载并给出明确期望/实际值。
    FingerprintMismatch { expected: String, actual: String },
    /// 配置非法或分层覆盖冲突。
    Config(String),
    /// 宿主环境的 IO 错误（核心不自持 IO，仅承载宿主上报）。
    Io(String),
    /// 传入参数不满足契约（如 span 越界、码点非法）。
    Invalid(String),
    /// 明确不支持的能力（预留/未实现），区别于 `todo!()` 的开发期占位。
    Unsupported(String),
    /// 内部不变式被破坏（应为 bug，不用于用户输入）。
    Internal(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Encoding { offset, detail } => {
                write!(f, "encoding error at byte {offset}: {detail}")
            }
            Error::Asset(m) => write!(f, "asset error: {m}"),
            Error::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "fingerprint mismatch: expected={expected} actual={actual}"
                )
            }
            Error::Config(m) => write!(f, "config error: {m}"),
            Error::Io(m) => write!(f, "io error: {m}"),
            Error::Invalid(m) => write!(f, "invalid argument: {m}"),
            Error::Unsupported(m) => write!(f, "unsupported: {m}"),
            Error::Internal(m) => write!(f, "internal error: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// 核心结果别名。
pub type Result<T> = core::result::Result<T, Error>;
