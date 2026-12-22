//! Core library shared by the Ollama Desktop GUI (Tauri) and the `ollama-desktop` CLI.

pub mod compat;
pub mod config;
pub mod error;
pub mod service;
pub mod session;
pub mod types;

mod client;

pub use client::OllamaClient;
pub use error::CoreError;
pub use session::{Session, SessionStore, StoredMessage};
pub use types::*;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
