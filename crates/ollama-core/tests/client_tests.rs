use axum::body::Body;
use axum::response::Response;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use ollama_core::compat;
use ollama_core::types::CompatibilityLevel;
use ollama_core::{ChatMessage, OllamaClient};
use serde_json::{json, Value};

fn ndjson_body(lines: Vec<&str>) -> Response {
    let items: Vec<Result<String, std::io::Error>> =
        lines.into_iter().map(|l| Ok(format!("{l}\n"))).collect();
    let stream = futures_util::stream::iter(items);
    Response::builder()
        .header("content-type", "application/x-ndjson")
        .body(Body::from_stream(stream))
        .unwrap()
}

async fn mock_version() -> Json<Value> {
    Json(json!({ "version": "0.1.27" }))
}

async fn mock_tags() -> Json<Value> {
    Json(json!({
        "models": [{
            "name": "llama3.2:latest",
            "model": "llama3.2:latest",
            "size": 2019393189u64,
            "digest": "sha256:abc",
            "modified_at": "2026-03-13T10:00:00Z",
            "details": { "format": "gguf", "family": "llama", "parameter_size": "3.2B", "quantization_level": "Q4_K_M" }
        }]
    }))
}

async fn mock_ps() -> Json<Value> {
    Json(json!({
        "models": [{
            "name": "llama3.2:latest",
            "model": "llama3.2:latest",
            "size": 2019393189u64,
            "size_vram": 1000000000u64,
            "digest": "sha256:abc",
            "expires_at": "2026-03-14T10:00:00Z"
        }]
    }))
}

async fn mock_show() -> Json<Value> {
    Json(
        json!({ "modelfile": "FROM llama3.2", "template": "{{ .Prompt }}", "details": { "family": "llama" } }),
    )
}

async fn mock_pull() -> Response {
    ndjson_body(vec![
        r#"{"status":"pulling manifest"}"#,
        r#"{"status":"pulling abc","digest":"sha256:abc","total":100,"completed":50}"#,
        r#"{"status":"success"}"#,
    ])
}

async fn mock_chat(Json(body): Json<Value>) -> Response {
    let stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);
    if stream {
        ndjson_body(vec![
            r#"{"model":"llama3.2","message":{"role":"assistant","content":"Hel"},"done":false}"#,
            r#"{"model":"llama3.2","message":{"role":"assistant","content":"lo!"},"done":false}"#,
            r#"{"model":"llama3.2","message":{"role":"assistant","content":""},"done":true}"#,
        ])
    } else {
        Json(json!({
            "model": "llama3.2",
            "message": { "role": "assistant", "content": "Hello!" },
            "done": true,
            "eval_count": 3
        }))
        .into_response()
    }
}

use axum::response::IntoResponse;

async fn mock_ok() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn spawn_mock() -> String {
    let app = Router::new()
        .route("/api/version", get(mock_version))
        .route("/api/tags", get(mock_tags))
        .route("/api/ps", get(mock_ps))
        .route("/api/show", post(mock_show))
        .route("/api/pull", post(mock_pull))
        .route("/api/chat", post(mock_chat))
        .route("/api/delete", delete(mock_ok))
        .route("/api/copy", post(mock_ok))
        .route("/api/generate", post(mock_ok));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn version_and_models() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    assert_eq!(client.version().await.unwrap(), "0.1.27");
    let models = client.list_models().await.unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].name, "llama3.2:latest");
    assert_eq!(models[0].size, 2019393189);
    assert_eq!(models[0].details.parameter_size, "3.2B");
}

#[tokio::test]
async fn running_models() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let running = client.list_running().await.unwrap();
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].name, "llama3.2:latest");
    assert_eq!(running[0].size_vram, 1000000000);
}

#[tokio::test]
async fn show_model_returns_raw_details() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let info = client.show_model("llama3.2").await.unwrap();
    assert_eq!(info["modelfile"], "FROM llama3.2");
}

#[tokio::test]
async fn pull_stream_reports_progress() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let mut statuses: Vec<String> = Vec::new();
    let mut last_completed = 0u64;
    client
        .pull_model("llama3.2", |p| {
            statuses.push(p.status.clone());
            if let Some(c) = p.completed {
                last_completed = c;
            }
        })
        .await
        .unwrap();
    assert_eq!(statuses, vec!["pulling manifest", "pulling abc", "success"]);
    assert_eq!(last_completed, 50);
}

#[tokio::test]
async fn delete_copy_start_stop_ok() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    client.delete_model("x").await.unwrap();
    client.copy_model("a", "b").await.unwrap();
    client.start_model("a").await.unwrap();
    client.stop_model("a").await.unwrap();
}

#[tokio::test]
async fn chat_stream_accumulates_chunks() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let messages = vec![ChatMessage::user("hi")];
    let mut chunks: Vec<String> = Vec::new();
    let full = client
        .chat_stream("llama3.2", &messages, |c| chunks.push(c.to_string()))
        .await
        .unwrap();
    assert_eq!(full, "Hello!");
    assert_eq!(chunks, vec!["Hel", "lo!"]);
}

#[tokio::test]
async fn chat_non_streaming() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let resp = client
        .chat("llama3.2", &[ChatMessage::user("hi")])
        .await
        .unwrap();
    assert_eq!(resp.message.content, "Hello!");
    assert!(resp.done);
}

#[tokio::test]
async fn status_is_compatible() {
    let host = spawn_mock().await;
    let client = OllamaClient::new(&host).unwrap();
    let st = client.status().await;
    assert!(st.is_running);
    assert_eq!(st.version, "0.1.27");
    assert_eq!(st.compatibility, CompatibilityLevel::Compatible);
    assert!(st.supported_features.contains(&"streaming".to_string()));
    assert!(st.supported_features.contains(&"json_mode".to_string()));
    // function_calling requires 0.2.0, the mock reports 0.1.27
    assert!(!st
        .supported_features
        .contains(&"function_calling".to_string()));
}

#[tokio::test]
async fn unreachable_host_yields_connection_error() {
    // Port 1 on localhost is never listening.
    let client = OllamaClient::new("http://127.0.0.1:1").unwrap();
    let err = client.version().await.unwrap_err();
    assert_eq!(err.code(), "connection");
    let st = client.status().await;
    assert!(!st.is_running);
    assert_eq!(st.compatibility, CompatibilityLevel::Incompatible);
}

#[test]
fn compat_boundaries() {
    assert_eq!(compat::check("0.0.9"), CompatibilityLevel::Incompatible);
    assert_eq!(compat::check("0.1.0"), CompatibilityLevel::Outdated);
    assert_eq!(compat::check("0.1.19"), CompatibilityLevel::Outdated);
    assert_eq!(compat::check("0.1.20"), CompatibilityLevel::Compatible);
    assert_eq!(compat::check("dev-build"), CompatibilityLevel::Outdated);
    let feats = compat::supported_features("0.1.10");
    assert!(feats.contains(&"streaming".to_string()));
    assert!(!feats.contains(&"json_mode".to_string()));
}
