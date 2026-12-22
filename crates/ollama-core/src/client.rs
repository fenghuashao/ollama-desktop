use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::types::*;
use crate::{compat, now_ms};

/// HTTP client for the Ollama REST API.
#[derive(Debug, Clone)]
pub struct OllamaClient {
    host: String,
    http: reqwest::Client,
}

fn is_local_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    lower.contains("localhost") || lower.contains("127.0.0.1") || lower.contains("[::1]")
}

#[derive(serde::Deserialize)]
struct ModelsEnvelope {
    #[serde(default)]
    models: Option<Vec<Model>>,
}

#[derive(serde::Deserialize)]
struct RunningEnvelope {
    #[serde(default)]
    models: Option<Vec<RunningModel>>,
}

impl OllamaClient {
    pub fn new(host: &str) -> Result<Self, CoreError> {
        let host = host.trim().trim_end_matches('/').to_string();
        if host.is_empty() {
            return Err(CoreError::InvalidInput("Ollama host is empty".into()));
        }
        let mut builder = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .user_agent(concat!("ollama-desktop/", env!("CARGO_PKG_VERSION")));
        // Local endpoints should never go through a system proxy.
        if is_local_host(&host) {
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|e| CoreError::Connection {
            host: host.clone(),
            detail: e.to_string(),
        })?;
        Ok(Self { host, http })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.host, path)
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<reqwest::Response, CoreError> {
        let mut req = self.http.request(method, self.url(path));
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.map_err(|e| CoreError::Connection {
            host: self.host.clone(),
            detail: e.to_string(),
        })?;
        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let text = resp.text().await.unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("error").and_then(Value::as_str).map(str::to_string))
                .filter(|s| !s.is_empty())
                .unwrap_or(text);
            return Err(CoreError::Api { status, body: msg });
        }
        Ok(resp)
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, CoreError> {
        let resp = self.send(method, path, body).await?;
        let text = resp
            .text()
            .await
            .map_err(|e| CoreError::Stream(e.to_string()))?;
        serde_json::from_str::<T>(&text)
            .map_err(|e| CoreError::Decode(format!("{e}: {}", truncate(&text, 200))))
    }

    /// GET /api/version
    pub async fn version(&self) -> Result<String, CoreError> {
        let v: Value = self.send_json(Method::GET, "/api/version", None).await?;
        Ok(v.get("version")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string())
    }

    /// GET /api/tags
    pub async fn list_models(&self) -> Result<Vec<Model>, CoreError> {
        let env: ModelsEnvelope = self.send_json(Method::GET, "/api/tags", None).await?;
        Ok(env.models.unwrap_or_default())
    }

    /// GET /api/ps
    pub async fn list_running(&self) -> Result<Vec<RunningModel>, CoreError> {
        let env: RunningEnvelope = self.send_json(Method::GET, "/api/ps", None).await?;
        Ok(env.models.unwrap_or_default())
    }

    /// POST /api/show
    pub async fn show_model(&self, name: &str) -> Result<Value, CoreError> {
        self.send_json(
            Method::POST,
            "/api/show",
            Some(json!({ "name": name, "verbose": false })),
        )
        .await
    }

    /// POST /api/pull streaming NDJSON progress.
    pub async fn pull_model<F>(&self, name: &str, mut on_progress: F) -> Result<(), CoreError>
    where
        F: FnMut(&PullProgress),
    {
        let resp = self
            .send(
                Method::POST,
                "/api/pull",
                Some(json!({ "name": name, "stream": true })),
            )
            .await?;
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| CoreError::Stream(e.to_string()))?;
            buf.extend_from_slice(&chunk);
            while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line).trim().to_string();
                if line.is_empty() {
                    continue;
                }
                let progress: PullProgress = serde_json::from_str(&line)
                    .map_err(|e| CoreError::Decode(format!("{e}: {}", truncate(&line, 200))))?;
                if let Some(err) = progress.error.as_deref() {
                    if !err.is_empty() {
                        return Err(CoreError::Api {
                            status: 200,
                            body: err.to_string(),
                        });
                    }
                }
                on_progress(&progress);
            }
        }
        Ok(())
    }

    /// DELETE /api/delete
    pub async fn delete_model(&self, name: &str) -> Result<(), CoreError> {
        self.send(Method::DELETE, "/api/delete", Some(json!({ "name": name })))
            .await?;
        Ok(())
    }

    /// POST /api/copy
    pub async fn copy_model(&self, source: &str, destination: &str) -> Result<(), CoreError> {
        self.send(
            Method::POST,
            "/api/copy",
            Some(json!({ "source": source, "destination": destination })),
        )
        .await?;
        Ok(())
    }

    /// POST /api/chat (non-streaming)
    pub async fn chat(
        &self,
        model: &str,
        messages: &[ChatMessage],
    ) -> Result<ChatResponse, CoreError> {
        self.chat_with(model, messages, None).await
    }

    /// POST /api/chat (non-streaming) with optional Ollama `options` (temperature, num_ctx, ...).
    pub async fn chat_with(
        &self,
        model: &str,
        messages: &[ChatMessage],
        options: Option<&serde_json::Value>,
    ) -> Result<ChatResponse, CoreError> {
        let mut body = json!({ "model": model, "messages": messages, "stream": false });
        if let Some(opts) = options {
            body["options"] = opts.clone();
        }
        self.send_json(Method::POST, "/api/chat", Some(body)).await
    }

    /// POST /api/chat (streaming). Returns the full assistant reply.
    pub async fn chat_stream<F>(
        &self,
        model: &str,
        messages: &[ChatMessage],
        on_chunk: F,
    ) -> Result<String, CoreError>
    where
        F: FnMut(&str),
    {
        self.chat_stream_with(model, messages, None, on_chunk).await
    }

    /// POST /api/chat (streaming) with optional Ollama `options`.
    pub async fn chat_stream_with<F>(
        &self,
        model: &str,
        messages: &[ChatMessage],
        options: Option<&serde_json::Value>,
        mut on_chunk: F,
    ) -> Result<String, CoreError>
    where
        F: FnMut(&str),
    {
        let mut body = json!({ "model": model, "messages": messages, "stream": true });
        if let Some(opts) = options {
            body["options"] = opts.clone();
        }
        let resp = self.send(Method::POST, "/api/chat", Some(body)).await?;
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        let mut out = String::new();
        'outer: while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| CoreError::Stream(e.to_string()))?;
            buf.extend_from_slice(&chunk);
            while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line).trim().to_string();
                if line.is_empty() {
                    continue;
                }
                let v: Value = serde_json::from_str(&line)
                    .map_err(|e| CoreError::Decode(format!("{e}: {}", truncate(&line, 200))))?;
                if let Some(err) = v.get("error").and_then(Value::as_str) {
                    return Err(CoreError::Api {
                        status: 200,
                        body: err.to_string(),
                    });
                }
                if let Some(content) = v.pointer("/message/content").and_then(Value::as_str) {
                    if !content.is_empty() {
                        out.push_str(content);
                        on_chunk(content);
                    }
                }
                if v.get("done").and_then(Value::as_bool).unwrap_or(false) {
                    break 'outer;
                }
            }
        }
        Ok(out)
    }

    /// Preload a model into memory (keep_alive = -1 means keep loaded).
    pub async fn start_model(&self, name: &str) -> Result<(), CoreError> {
        self.send(
            Method::POST,
            "/api/generate",
            Some(json!({ "model": name, "keep_alive": -1 })),
        )
        .await?;
        Ok(())
    }

    /// Unload a model from memory immediately (keep_alive = 0).
    pub async fn stop_model(&self, name: &str) -> Result<(), CoreError> {
        self.send(
            Method::POST,
            "/api/generate",
            Some(json!({ "model": name, "keep_alive": 0 })),
        )
        .await?;
        Ok(())
    }

    /// Combined readiness / compatibility status.
    pub async fn status(&self) -> SystemStatus {
        match self.version().await {
            Ok(version) => SystemStatus {
                is_running: true,
                compatibility: compat::check(&version),
                supported_features: compat::supported_features(&version),
                version,
                memory_usage: 0.0,
                cpu_usage: 0.0,
                last_checked: now_ms(),
            },
            Err(_) => SystemStatus {
                is_running: false,
                version: "unknown".to_string(),
                memory_usage: 0.0,
                cpu_usage: 0.0,
                last_checked: now_ms(),
                compatibility: CompatibilityLevel::Incompatible,
                supported_features: Vec::new(),
            },
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push_str("...");
        out
    }
}
