# CLI reference — `ollama-desktop`

The CLI ships the same Rust core as the desktop app, so anything you can do in the GUI you can do from a shell or an agent.

## Global flags

| Flag | Description |
| --- | --- |
| `--host <url>` | Ollama API base URL. Overrides `OLLAMA_DESKTOP_HOST` and `config.json`. |
| `--json` | Machine-readable output. Success: `{"ok":true,"data":...}`, failure: `{"ok":false,"error":{"code":"...","message":"..."}}`. |
| `--quiet`, `-q` | Suppress human-readable progress output. |
| `--help` / `-V` | Help / version. |

Exit codes: `0` success, `1` general error, `2` invalid CLI usage, `3` Ollama unreachable.

## Commands

### `status`

Show whether Ollama is reachable, the running version, compatibility level and the service process state.

```json
{
  "ok": true,
  "data": {
    "running": true,
    "processRunning": true,
    "version": "0.1.27",
    "compatibility": "compatible",
    "supportedFeatures": ["streaming", "json_mode", "function_calling", "create_model", "pull_model", "delete_model"],
    "host": "http://127.0.0.1:11434",
    "lastChecked": 1770000000000
  }
}
```

### `models`

| Command | Description |
| --- | --- |
| `models list` | List local models (`name`, `size`, `details`). |
| `models show <name>` | Raw `/api/show` payload: modelfile, template, parameters, license, details. |
| `models pull <name>` | Pull from the Ollama registry (progress on stderr). |
| `models rm <name>` (alias `delete`) | Delete a local model. |
| `models cp <src> <dst>` | Copy a model. |
| `models ps` | Models currently loaded in memory. |
| `models start <name>` | Preload a model into memory. |
| `models stop <name>` | Unload a model from memory immediately. |

### `chat`

```bash
ollama-desktop chat --model llama3.2 "hello"
echo "prompt from stdin" | ollama-desktop chat --model llama3.2
ollama-desktop chat --model llama3.2 --json "hello"        # single JSON object with the final answer
ollama-desktop chat --session daily --model llama3.2 "..."  # persisted multi-turn session
ollama-desktop chat --model llama3.2                        # interactive REPL
```

Flags: `--model/-m`, `--session/-s`, `--system`, `--no-stream`, `--temperature`, `--num-ctx`.

JSON result: `{"model":"...","content":"...","session":null}`.

Sessions are stored in `<config-dir>/sessions.json`:

```bash
ollama-desktop sessions list
ollama-desktop sessions show <id>
ollama-desktop sessions rm <id>
```

### `service`

```bash
ollama-desktop service check   # {"processRunning": true}
ollama-desktop service start   # spawns "ollama serve"
ollama-desktop service stop
```

### `config`

```bash
ollama-desktop config get
ollama-desktop config set ollamaHost http://127.0.0.1:11434
ollama-desktop config set theme dark            # light | dark | system
ollama-desktop config set proxyMode direct      # direct | system
ollama-desktop config set fontSize large        # small | medium | large
ollama-desktop config path
```

Config file location: `$XDG_CONFIG_HOME/ollama-desktop/config.json` (Linux), `~/Library/Application Support/ollama-desktop/config.json` (macOS), `%APPDATA%\ollama-desktop\config.json` (Windows). Override with `OLLAMA_DESKTOP_CONFIG_DIR`.

### `mcp`

Starts a Model Context Protocol server on stdio (newline-delimited JSON-RPC 2.0).

```bash
ollama-desktop mcp
```

Supported methods: `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`.

## MCP tools

| Tool | Arguments | Result |
| --- | --- | --- |
| `ollama_status` | — | running, version, compatibility, features, process state |
| `ollama_list_models` | — | `{"models":[...]}` |
| `ollama_list_running_models` | — | `{"models":[...]}` |
| `ollama_show_model` | `name` | modelfile / template / parameters |
| `ollama_pull_model` | `name` | blocks until pulled |
| `ollama_delete_model` | `name` | `{"deleted":true}` |
| `ollama_copy_model` | `source`, `destination` | `{"copied":true}` |
| `ollama_start_model` | `name` | `{"loaded":true}` |
| `ollama_stop_model` | `name` | `{"unloaded":true}` |
| `ollama_chat` | `model`, `prompt` or `messages` | `{"content":"...","model":"...","done":true}` |
| `ollama_service` | `action`: check \| start \| stop | process state |
| `ollama_config_get` | — | current settings |
| `ollama_config_set` | `key`, `value` | updated settings |

Every tool returns its JSON payload as a text content block. Tool-level failures set `"isError": true` and include `error (<code>): <message>`.
