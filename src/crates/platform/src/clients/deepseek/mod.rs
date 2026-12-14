//! DeepSeek Harness's native channels: the questions its older web hosts ask
//! (`agents::deepseek::QUESTIONS`), and the home patch Agent HUD adds its
//! blocks to (HUD tools, and the plugin in `deepseek_plugin`), in every home
//! Harness runs in (`homes`).
pub(crate) mod homes;
pub(crate) mod patch;
pub(crate) mod questions;
