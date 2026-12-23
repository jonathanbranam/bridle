//! Bridle daemon API: wire types shared by the daemon and every client, plus
//! an async HTTP/SSE client and daemon discovery. See docs/design/agent-host/api.md.

pub mod address;
pub mod client;
pub mod config_warn;
pub mod discovery;
pub mod machines;
pub mod probe;
pub mod types;
pub mod ui_version;

pub use client::{Client, ClientError};
pub use types::*;
