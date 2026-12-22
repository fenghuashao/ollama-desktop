# Architecture

## Goals

1. **One core, two front doors** — the desktop GUI (Tauri) and the CLI/MCP server both call the same `ollama-core` crate.
2. **Small footprint** — no bundled Chromium; Rust does all network/process work.
3. **Agent-friendly** — every operation is available as a CLI command with stable JSON output, and as an MCP tool.

## Crates

### `crates/ollama-core`

| Module | Responsibility |
| --- | --- |
| `client.rs` | `OllamaClient`: `/api/version`, `/api/tags`, `/api/ps`, `/api/show`, `/api/pull` (NDJSON), `/api/delete`, `/api/copy`, `/api/chat` (stream + non-stream), `/api/generate` (load / unload) |
| `types.rs` | `Model`, `RunningModel`, `ChatMessage`, `ChatResponse`, `PullProgress`, `SystemStatus`, `CompatibilityLevel` |
| `compat.rs` | Ollama version compatibility rules and feature matrix |
| `config.rs` | `Settings` load/save, host resolution (flag → env → config → default), key/value setters |
| `session.rs` | Persisted chat sessions (`sessions.json`) |
| `service.rs` | `ollama` process detection / start / stop, CLI version parsing |
| `error.rs` | `CoreError` with stable machine codes and CLI exit codes |

Local hosts (`localhost`, `127.0.0.1`, `[::1]`) bypass system proxies automatically.

### `crates/ollama-cli`

- Binary name: `ollama-desktop`.
- `clap` command tree, JSON/human output helpers.
- `mcp.rs`: stdio JSON-RPC 2.0 server (newline-delimited), 13 tools.

### `src-tauri/`

- `lib.rs` exposes 21 Tauri commands that wrap `ollama-core` and hold the current `Settings` in state.
- Streaming chat: `chat_stream` emits `chat://chunk` events with `{ streamId, content }`; the frontend filters by stream id.
- Capabilities: only `core:default` + `core:event:default` are granted.

### `src/renderer/`

- The React UI is carried over from the Electron version.
- `api/ollama.ts` is a thin facade over `invoke()`; `useStatusStore` and `useSettingsStore` call Tauri commands directly.
- No `axios`, no Electron APIs, no CORS workarounds (all HTTP happens in Rust).

## Request flow (streaming chat)

```
ChatPage.tsx
  └─ ollamaAPI.streamChat(model, messages, onChunk)
       ├─ listen("chat://chunk", filter by streamId)
       └─ invoke("chat_stream", { model, messages, streamId })
            └─ src-tauri chat_stream
                 └─ ollama-core OllamaClient::chat_stream  →  POST /api/chat (stream: true)
                      └─ chunk → app.emit("chat://chunk", { streamId, content })
```

## Config & data locations

| Purpose | Path |
| --- | --- |
| Settings | `<config-dir>/config.json` |
| Chat sessions | `<config-dir>/sessions.json` |
| Override config dir | `OLLAMA_DESKTOP_CONFIG_DIR` |
| Override host | `OLLAMA_DESKTOP_HOST` |

## Testing

- `crates/ollama-core/tests/client_tests.rs` — spins up an axum mock of the Ollama API and exercises every endpoint, streaming paths, error handling and compatibility boundaries.
- `scripts/smoke.sh` — runs the built binary against `scripts/mock_ollama.py`, asserting CLI JSON output and a full MCP initialize → tools/list → tools/call round trip.
