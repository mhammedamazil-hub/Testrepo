//! `marginalia-core` — Pure-Rust engine powering Marginalia on Android, iOS, Linux, and Windows.

pub mod ai;
pub mod artifacts;
pub mod context;
pub mod handwriting;
pub mod lab;
pub mod parsers;
pub mod sample;
pub mod skills;
pub mod storage;
pub mod types;
pub mod utils;

pub use storage::{AppData, SearchHit, SearchHitKind};
pub use types::*;
