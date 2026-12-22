use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::config_dir;
use crate::now_ms;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub messages: Vec<StoredMessage>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SessionStore {
    #[serde(default)]
    pub sessions: Vec<Session>,
}

pub fn sessions_path() -> PathBuf {
    config_dir().join("sessions.json")
}

impl SessionStore {
    pub fn load() -> Self {
        std::fs::read_to_string(sessions_path())
            .ok()
            .and_then(|s| serde_json::from_str::<SessionStore>(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), std::io::Error> {
        let dir = config_dir();
        std::fs::create_dir_all(&dir)?;
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(sessions_path(), json)
    }

    pub fn find(&self, id: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn get_or_create(&mut self, id: &str, model: &str) -> &mut Session {
        if let Some(idx) = self.sessions.iter().position(|s| s.id == id) {
            let s = &mut self.sessions[idx];
            if !model.is_empty() && s.model != model {
                s.model = model.to_string();
            }
            s.updated_at = now_ms();
            return s;
        }
        let now = now_ms();
        self.sessions.push(Session {
            id: id.to_string(),
            model: model.to_string(),
            title: id.to_string(),
            messages: Vec::new(),
            created_at: now,
            updated_at: now,
        });
        let idx = self.sessions.len() - 1;
        &mut self.sessions[idx]
    }

    pub fn push_message(
        &mut self,
        id: &str,
        model: &str,
        role: &str,
        content: &str,
    ) -> &mut Session {
        let s = self.get_or_create(id, model);
        s.messages.push(StoredMessage {
            role: role.to_string(),
            content: content.to_string(),
            timestamp: now_ms(),
        });
        if s.title == id {
            if let Some(first) = s.messages.iter().find(|m| m.role == "user") {
                let mut t: String = first.content.chars().take(40).collect();
                if first.content.chars().count() > 40 {
                    t.push_str("...");
                }
                s.title = t;
            }
        }
        s.updated_at = now_ms();
        s
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.sessions.len();
        self.sessions.retain(|s| s.id != id);
        self.sessions.len() != before
    }
}
