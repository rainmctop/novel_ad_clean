#![allow(dead_code)] // TODO(P5): remove

//! # wm-core
//!
//! 小说 TXT 混淆水印清除系统的核心库。设计铁律：
//!
//! - **UI / IO 无关**：不 `println!`、不读文件、不依赖任何 UI 库；一切副作用经 [`host::UiHost`] 回调。
//! - **零外部依赖**：`serde` / `tracing` 均为可选 feature，默认不编译。
//! - **契约先行**：本 crate 在 P0 阶段只定义 trait / DTO / error / config，业务逻辑以 `todo!()` 占位。
//! - **码点为规范单位**：所有 span 使用 Unicode 码点下标，边界处经 [`index`] 双向换算。
//!
//! 分层：L0 [`corpus`] → L1 [`profile`] → L2 [`router`] → L3 [`engine`] → L4 [`arbiter`]
//!       → L5 [`report`] → L6 [`host`]。横切：[`assets`] [`config`] [`index`] [`learn`] [`trace`]。

pub mod arbiter;
pub mod assets;
pub mod config;
pub mod corpus;
pub mod engine;
pub mod error;
pub mod host;
pub mod index;
pub mod interval;
pub mod learn;
pub mod profile;
pub mod report;
pub mod router;
pub mod trace;

pub use error::{Error, Result};
pub use report::{ItemDto, ItemId, MatchKind, ReportDto, Span, Stats, Tier};
