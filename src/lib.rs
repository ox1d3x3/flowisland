//! FlowIsland: platform-independent logic lives in `core`, Windows code in `win`.
pub mod core;
#[cfg(windows)]
pub mod win;
