//! Minimal Model Context Protocol (MCP) server over stdio.
//!
//! Speaks newline-delimited JSON-RPC 2.0, which is what MCP clients such as
//! Claude Desktop / Cursor / Claude Code expect when they launch a stdio server.

use std::io::{BufRead, Write};

use ollama_core::{config, service, ChatMessage, CoreError, OllamaClient};
use serde_json::{json, Value};

pub struct McpServer {
    host: String,
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn ok_json(v: &Value) -> Value {
    text_result(
        serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()),
        false,
    )
}

fn arg_str(args: &Value, key: &str) -> Result<String, CoreError> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| CoreError::InvalidInput(format!("missing required argument: {key}")))
}

impl McpServer {
    pub fn new(host: String) -> Self {
        Self { host }
    }

    pub fn run(&self) -> std::io::Result<()> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let stdin = std::io::stdin();
        let mut reader = stdin.lock();
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let req: Value = match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(_) => {
                    write_json(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"parse error"}}),
                    )?;
                    continue;
                }
            };

            let id = req.get("id").cloned();
            let method = req.get("method").and_then(Value::as_str).unwrap_or("");

            // Notifications never get a response.
            if id.is_none() {
                continue;
            }

            let response = match method {
                "initialize" => json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": {
                        "name": "ollama-desktop",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Manage a local Ollama installation: inspect status, list/pull/delete/copy models, load/unload models, chat with models, and control the ollama service process."
                }),
                "ping" => json!({}),
                "tools/list" => json!({ "tools": tool_definitions() }),
                "tools/call" => {
                    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
                    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                    let args = params
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| json!({}));
                    match rt.block_on(self.dispatch(name, &args)) {
                        Ok(v) => ok_json(&v),
                        Err(e) => text_result(format!("error ({}): {}", e.code(), e), true),
                    }
                }
                other => {
                    write_json(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("method not found: {other}")}}),
                    )?;
                    continue;
                }
            };

            write_json(&mut out, json!({"jsonrpc":"2.0","id":id,"result":response}))?;
        }
        Ok(())
    }

    async fn dispatch(&self, name: &str, args: &Value) -> Result<Value, CoreError> {
        let client = OllamaClient::new(&self.host)?;
        match name {
            "ollama_status" => {
                let st = client.status().await;
                Ok(json!({
                    "running": st.is_running,
                    "version": st.version,
                    "compatibility": st.compatibility,
                    "supportedFeatures": st.supported_features,
                    "processRunning": service::check_process(),
                    "host": self.host,
                }))
            }
            "ollama_list_models" => {
                let models = client.list_models().await?;
                Ok(json!({ "models": models }))
            }
            "ollama_list_running_models" => {
                let models = client.list_running().await?;
                Ok(json!({ "models": models }))
            }
            "ollama_show_model" => {
                let model = arg_str(args, "name")?;
                client.show_model(&model).await
            }
            "ollama_pull_model" => {
                let model = arg_str(args, "name")?;
                client.pull_model(&model, |_| {}).await?;
                Ok(json!({ "name": model, "status": "pulled" }))
            }
            "ollama_delete_model" => {
                let model = arg_str(args, "name")?;
                client.delete_model(&model).await?;
                Ok(json!({ "name": model, "deleted": true }))
            }
            "ollama_copy_model" => {
                let source = arg_str(args, "source")?;
                let destination = arg_str(args, "destination")?;
                client.copy_model(&source, &destination).await?;
                Ok(json!({ "source": source, "destination": destination, "copied": true }))
            }
            "ollama_start_model" => {
                let model = arg_str(args, "name")?;
                client.start_model(&model).await?;
                Ok(json!({ "name": model, "loaded": true }))
            }
            "ollama_stop_model" => {
                let model = arg_str(args, "name")?;
                client.stop_model(&model).await?;
                Ok(json!({ "name": model, "unloaded": true }))
            }
            "ollama_chat" => {
                let model = arg_str(args, "model")?;
                let mut messages: Vec<ChatMessage> = Vec::new();
                if let Some(sys) = args.get("system").and_then(Value::as_str) {
                    messages.push(ChatMessage::system(sys));
                }
                if let Some(arr) = args.get("messages").and_then(Value::as_array) {
                    for m in arr {
                        let role = m.get("role").and_then(Value::as_str).unwrap_or("user");
                        let content = m.get("content").and_then(Value::as_str).unwrap_or("");
                        messages.push(ChatMessage {
                            role: role.to_string(),
                            content: content.to_string(),
                            images: None,
                        });
                    }
                }
                if let Some(prompt) = args.get("prompt").and_then(Value::as_str) {
                    messages.push(ChatMessage::user(prompt));
                }
                if messages.is_empty() {
                    return Err(CoreError::InvalidInput(
                        "provide either \"prompt\" or a non-empty \"messages\" array".into(),
                    ));
                }
                let options = chat_options_from(args);
                let resp = client
                    .chat_with(&model, &messages, options.as_ref())
                    .await?;
                Ok(json!({
                    "model": if resp.model.is_empty() { model } else { resp.model },
                    "content": resp.message.content,
                    "eval_count": resp.eval_count,
                    "done": resp.done,
                }))
            }
            "ollama_service" => match arg_str(args, "action")?.as_str() {
                "check" => Ok(json!({ "processRunning": service::check_process() })),
                "start" => {
                    service::start_service()?;
                    Ok(json!({ "started": true }))
                }
                "stop" => {
                    service::stop_service()?;
                    Ok(json!({ "stopped": true }))
                }
                other => Err(CoreError::InvalidInput(format!(
                    "unknown action: {other} (expected check|start|stop)"
                ))),
            },
            "ollama_config_get" => Ok(serde_json::to_value(config::load()).unwrap_or(Value::Null)),
            "ollama_config_set" => {
                let key = arg_str(args, "key")?;
                let value = arg_str(args, "value")?;
                let mut settings = config::load();
                config::apply_setting(&mut settings, &key, &value)?;
                config::save(&settings).map_err(CoreError::Io)?;
                Ok(serde_json::to_value(settings).unwrap_or(Value::Null))
            }
            other => Err(CoreError::InvalidInput(format!("unknown tool: {other}"))),
        }
    }
}

fn chat_options_from(args: &Value) -> Option<Value> {
    let mut map = serde_json::Map::new();
    if let Some(t) = args.get("temperature").and_then(Value::as_f64) {
        map.insert("temperature".into(), json!(t));
    }
    if let Some(c) = args.get("num_ctx").and_then(Value::as_u64) {
        map.insert("num_ctx".into(), json!(c));
    }
    if map.is_empty() {
        None
    } else {
        Some(Value::Object(map))
    }
}

fn write_json<W: Write>(out: &mut W, value: Value) -> std::io::Result<()> {
    serde_json::to_writer(&mut *out, &value)?;
    out.write_all(b"\n")?;
    out.flush()
}

fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "ollama_status",
            "description": "Check whether the local Ollama service is reachable, its version, compatibility level and supported features.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "ollama_list_models",
            "description": "List models stored locally by Ollama (name, size, parameter size, quantization).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "ollama_list_running_models",
            "description": "List models currently loaded in memory (equivalent to `ollama ps`).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "ollama_show_model",
            "description": "Show detailed information about a model: modelfile, template, parameters, license and model details.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string", "description": "Model name, e.g. llama3.2:latest" } },
                "required": ["name"]
            }
        }),
        json!({
            "name": "ollama_pull_model",
            "description": "Download a model from the Ollama registry. Blocks until the download completes.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string", "description": "Model name to pull" } },
                "required": ["name"]
            }
        }),
        json!({
            "name": "ollama_delete_model",
            "description": "Delete a model from local disk.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }
        }),
        json!({
            "name": "ollama_copy_model",
            "description": "Copy an existing model to a new name.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string" },
                    "destination": { "type": "string" }
                },
                "required": ["source", "destination"]
            }
        }),
        json!({
            "name": "ollama_start_model",
            "description": "Load a model into memory (preload it so the first request is fast).",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }
        }),
        json!({
            "name": "ollama_stop_model",
            "description": "Unload a model from memory immediately.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }
        }),
        json!({
            "name": "ollama_chat",
            "description": "Send a chat request to a local model and return the assistant reply (non-streaming).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "model": { "type": "string", "description": "Model name, e.g. llama3.2:latest" },
                    "prompt": { "type": "string", "description": "Single user prompt (shortcut for messages)" },
                    "messages": {
                        "type": "array",
                        "description": "Full conversation history",
                        "items": {
                            "type": "object",
                            "properties": {
                                "role": { "type": "string", "enum": ["system", "user", "assistant"] },
                                "content": { "type": "string" }
                            },
                            "required": ["role", "content"]
                        }
                    },
                    "system": { "type": "string", "description": "Optional system prompt" },
                    "temperature": { "type": "number" },
                    "num_ctx": { "type": "integer" }
                },
                "required": ["model"]
            }
        }),
        json!({
            "name": "ollama_service",
            "description": "Check, start or stop the local `ollama` service process.",
            "inputSchema": {
                "type": "object",
                "properties": { "action": { "type": "string", "enum": ["check", "start", "stop"] } },
                "required": ["action"]
            }
        }),
        json!({
            "name": "ollama_config_get",
            "description": "Read the saved Ollama Desktop settings (host, theme, proxy mode, ...).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "ollama_config_set",
            "description": "Update one setting. Keys: ollamaHost, theme, fontSize, autoCheckUpdates, showTimestamp, compatibilityCheckInterval, proxyMode.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "value": { "type": "string" }
                },
                "required": ["key", "value"]
            }
        }),
    ]
}
