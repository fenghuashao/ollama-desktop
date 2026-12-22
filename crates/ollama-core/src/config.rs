use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const DEFAULT_HOST: &str = "http://127.0.0.1:11434";

/// Application settings persisted as JSON (camelCase to stay compatible with the React store).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub ollama_host: String,
    pub theme: String,
    pub font_size: String,
    pub auto_check_updates: bool,
    pub show_timestamp: bool,
    pub compatibility_check_interval: u32,
    pub proxy_mode: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ollama_host: DEFAULT_HOST.to_string(),
            theme: "system".to_string(),
            font_size: "medium".to_string(),
            auto_check_updates: true,
            show_timestamp: true,
            compatibility_check_interval: 60,
            proxy_mode: "direct".to_string(),
        }
    }
}

/// Directory that holds config.json and sessions.json.
/// Override with OLLAMA_DESKTOP_CONFIG_DIR (useful for agents and tests).
pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("OLLAMA_DESKTOP_CONFIG_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    directories::ProjectDirs::from("", "", "ollama-desktop")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".ollama-desktop"))
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) -> Result<(), std::io::Error> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
    let tmp = dir.join("config.json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(tmp, dir.join("config.json"))
}

fn normalize_key(key: &str) -> String {
    let mut out = String::new();
    for (i, ch) in key.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch == '-' || ch == ' ' {
            out.push('_');
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

fn parse_bool(raw: &str) -> Result<bool, crate::CoreError> {
    match raw.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        _ => Err(crate::CoreError::InvalidInput(format!(
            "expected boolean, got {raw}"
        ))),
    }
}

/// Apply a single `key=value` setting (accepts camelCase or snake_case keys).
pub fn apply_setting(
    settings: &mut Settings,
    key: &str,
    value: &str,
) -> Result<(), crate::CoreError> {
    use crate::CoreError;
    match normalize_key(key).as_str() {
        "ollama_host" | "host" => {
            settings.ollama_host = value.trim().trim_end_matches('/').to_string()
        }
        "theme" => {
            if !["light", "dark", "system"].contains(&value) {
                return Err(CoreError::InvalidInput(
                    "theme must be light|dark|system".into(),
                ));
            }
            settings.theme = value.to_string();
        }
        "font_size" => {
            if !["small", "medium", "large"].contains(&value) {
                return Err(CoreError::InvalidInput(
                    "fontSize must be small|medium|large".into(),
                ));
            }
            settings.font_size = value.to_string();
        }
        "auto_check_updates" => settings.auto_check_updates = parse_bool(value)?,
        "show_timestamp" => settings.show_timestamp = parse_bool(value)?,
        "compatibility_check_interval" => {
            settings.compatibility_check_interval = value
                .parse::<u32>()
                .map_err(|_| CoreError::InvalidInput(format!("expected a number, got {value}")))?;
        }
        "proxy_mode" => {
            if !["direct", "system"].contains(&value) {
                return Err(CoreError::InvalidInput(
                    "proxyMode must be direct|system".into(),
                ));
            }
            settings.proxy_mode = value.to_string();
        }
        other => return Err(CoreError::InvalidInput(format!("unknown setting: {other}"))),
    }
    Ok(())
}

/// Priority: explicit CLI flag > OLLAMA_DESKTOP_HOST env > config.json > default.
pub fn resolve_host(cli_host: Option<&str>) -> String {
    if let Some(h) = cli_host {
        if !h.trim().is_empty() {
            return h.trim().trim_end_matches('/').to_string();
        }
    }
    if let Ok(h) = std::env::var("OLLAMA_DESKTOP_HOST") {
        if !h.trim().is_empty() {
            return h.trim().trim_end_matches('/').to_string();
        }
    }
    let host = load().ollama_host;
    if host.trim().is_empty() {
        DEFAULT_HOST.to_string()
    } else {
        host.trim().trim_end_matches('/').to_string()
    }
}
