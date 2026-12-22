use std::collections::BTreeMap;
use std::sync::Mutex;

use ollama_core::config::{self, Settings};
use ollama_core::service;
use ollama_core::{ChatMessage, Model, OllamaClient, RunningModel, SystemStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    settings: Mutex<Settings>,
}

impl AppState {
    fn host(&self) -> String {
        self.settings.lock().unwrap().ollama_host.clone()
    }

    fn client(&self) -> Result<OllamaClient, String> {
        OllamaClient::new(&self.host()).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ChunkPayload {
    stream_id: String,
    content: String,
}

#[derive(Serialize)]
struct ServiceResult {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Deserialize)]
struct UiMessage {
    role: String,
    content: String,
}

fn to_core_messages(messages: Vec<UiMessage>) -> Vec<ChatMessage> {
    messages
        .into_iter()
        .map(|m| ChatMessage {
            role: m.role,
            content: m.content,
            images: None,
        })
        .collect()
}

// ---------- settings ----------

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    config::save(&settings).map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn update_host(state: State<'_, AppState>, host: String) -> Result<(), String> {
    let mut guard = state.settings.lock().unwrap();
    guard.ollama_host = host.trim().trim_end_matches('/').to_string();
    config::save(&guard).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_proxy_mode(state: State<'_, AppState>, mode: String) -> Result<(), String> {
    let mut guard = state.settings.lock().unwrap();
    guard.proxy_mode = mode;
    config::save(&guard).map_err(|e| e.to_string())?;
    Ok(())
}

// ---------- status ----------

#[tauri::command]
async fn get_version(state: State<'_, AppState>) -> Result<String, String> {
    state.client()?.version().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_system_status(state: State<'_, AppState>) -> Result<SystemStatus, String> {
    Ok(state.client()?.status().await)
}

#[tauri::command]
fn get_cli_version() -> String {
    service::cli_version().unwrap_or_else(|| "unknown".to_string())
}

#[tauri::command]
fn check_process() -> bool {
    service::check_process()
}

#[tauri::command]
fn start_service() -> ServiceResult {
    if service::check_process() {
        return ServiceResult {
            success: true,
            error: None,
        };
    }
    match service::start_service() {
        Ok(()) => ServiceResult {
            success: true,
            error: None,
        },
        Err(e) => ServiceResult {
            success: false,
            error: Some(e.to_string()),
        },
    }
}

#[tauri::command]
fn stop_service() -> ServiceResult {
    match service::stop_service() {
        Ok(()) => ServiceResult {
            success: true,
            error: None,
        },
        Err(e) => ServiceResult {
            success: false,
            error: Some(e.to_string()),
        },
    }
}

// ---------- models ----------

#[tauri::command]
async fn get_models(state: State<'_, AppState>) -> Result<Vec<Model>, String> {
    state
        .client()?
        .list_models()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_running_models(state: State<'_, AppState>) -> Result<Vec<RunningModel>, String> {
    state
        .client()?
        .list_running()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn show_model(state: State<'_, AppState>, name: String) -> Result<Value, String> {
    state
        .client()?
        .show_model(&name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn pull_model(state: State<'_, AppState>, name: String) -> Result<(), String> {
    state
        .client()?
        .pull_model(&name, |_| {})
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_model(state: State<'_, AppState>, name: String) -> Result<(), String> {
    state
        .client()?
        .delete_model(&name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn copy_model(
    state: State<'_, AppState>,
    source: String,
    destination: String,
) -> Result<(), String> {
    state
        .client()?
        .copy_model(&source, &destination)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_model(state: State<'_, AppState>, name: String) -> Result<(), String> {
    state
        .client()?
        .start_model(&name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_model(state: State<'_, AppState>, name: String) -> Result<(), String> {
    state
        .client()?
        .stop_model(&name)
        .await
        .map_err(|e| e.to_string())
}

// ---------- chat ----------

#[tauri::command]
async fn chat_once(
    state: State<'_, AppState>,
    model: String,
    messages: Vec<UiMessage>,
) -> Result<String, String> {
    let client = state.client()?;
    let msgs = to_core_messages(messages);
    client
        .chat(&model, &msgs)
        .await
        .map(|r| r.message.content)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn chat_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    model: String,
    messages: Vec<UiMessage>,
    stream_id: String,
) -> Result<String, String> {
    let client = state.client()?;
    let msgs = to_core_messages(messages);
    let app_handle = app.clone();
    let sid = stream_id;
    client
        .chat_stream(&model, &msgs, move |chunk| {
            let _ = app_handle.emit(
                "chat://chunk",
                ChunkPayload {
                    stream_id: sid.clone(),
                    content: chunk.to_string(),
                },
            );
        })
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_app_versions(app: AppHandle) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("app".into(), app.package_info().version.to_string());
    map.insert("tauri".into(), tauri::VERSION.to_string());
    map
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = config::load();
    tauri::Builder::default()
        .manage(AppState {
            settings: Mutex::new(settings),
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            update_host,
            set_proxy_mode,
            get_version,
            check_system_status,
            get_cli_version,
            check_process,
            start_service,
            stop_service,
            get_models,
            list_running_models,
            show_model,
            pull_model,
            delete_model,
            copy_model,
            start_model,
            stop_model,
            chat_once,
            chat_stream,
            get_app_versions
        ])
        .run(tauri::generate_context!())
        .expect("error while running Ollama Desktop");
}
