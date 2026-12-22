# Ollama Desktop

A lightweight desktop manager, CLI and MCP server for Ollama — built in **Rust** (Tauri 2 desktop shell + shared core crate).

> This repository migrated from Electron / React to a Rust stack. The old Electron entry points are kept in `legacy/electron/`.

[English](./README.md) | [中文](./README_zh-CN.md)

## ✨ Features

### 🖥️ Desktop app (Tauri 2)

- **Model management**: search / pull / inspect / load / unload / delete / copy, with live running-model status.
- **Chat**: Markdown + syntax highlighting, multiple sessions, streaming responses, English/Chinese UI.
- **System status**: Ollama version, compatibility, service process state, start/stop `ollama serve`.
- **Settings**: custom Ollama host, proxy mode, theme, font size.
- **Small**: no bundled Chromium — the UI reuses the system WebView and all logic lives in Rust.

### ⌨️ CLI (human- and agent-friendly)

- Full feature parity: `status` / `models` / `chat` / `service` / `config` / `sessions`.
- Global `--json` flag prints `{"ok":true,"data":...}` or `{"ok":false,"error":{"code","message"}}` with non-zero exit codes.
- Pipes and interactive REPL supported.
- Works headless — no desktop environment required.

### 🤖 MCP server

- `ollama-desktop mcp` runs a stdio MCP server ready for Claude Desktop / Cursor / Claude Code.
- Exposes 13 tools: `ollama_status`, `ollama_list_models`, `ollama_show_model`, `ollama_pull_model`, `ollama_delete_model`, `ollama_copy_model`, `ollama_list_running_models`, `ollama_start_model`, `ollama_stop_model`, `ollama_chat`, `ollama_service`, `ollama_config_get`, `ollama_config_set`.

## 🧱 Architecture

```
Desktop app (Tauri 2)                 CLI / MCP server
React UI (system WebView)             clap + stdio JSON-RPC
        │ invoke                              │
        ▼                                     ▼
   src-tauri commands              crates/ollama-cli
        └───────────────┬─────────────────────┘
                        ▼
              crates/ollama-core
     Ollama HTTP client · model lifecycle
     streaming chat · config · sessions · service
                        ▼
              Ollama REST API (:11434)
```

## 🚀 Quick start

Requirements: Rust stable, Node.js 20+ (desktop frontend only), Ollama running on `http://127.0.0.1:11434`.

```bash
# desktop app
npm install
npm run tauri:dev
npm run tauri:build

# CLI
cargo build --release -p ollama-desktop-cli   # -> target/release/ollama-desktop

# tests
cargo test -p ollama-core
bash scripts/smoke.sh
```

## ⌨️ CLI cheat sheet

```bash
ollama-desktop status
ollama-desktop models list --json
ollama-desktop models show llama3.2
ollama-desktop models pull qwen2.5:7b
ollama-desktop chat --model llama3.2 "hello"
echo "summarise this repo" | ollama-desktop chat --model llama3.2
ollama-desktop mcp
```

See [docs/CLI.md](./docs/CLI.md) for the complete reference.

## 🤖 MCP setup

```json
{
  "mcpServers": {
    "ollama-desktop": {
      "command": "/path/to/ollama-desktop",
      "args": ["mcp"]
    }
  }
}
```

## 📄 License

MIT
