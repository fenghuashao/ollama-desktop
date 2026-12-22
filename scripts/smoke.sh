#!/usr/bin/env bash
# End-to-end smoke test: spins up a mock Ollama API, then exercises the CLI and the MCP server.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

BIN="${OLLAMA_DESKTOP_BIN:-$ROOT/target/release/ollama-desktop}"
if [[ ! -x "$BIN" ]]; then
  echo "building CLI (release)..."
  cargo build --release -p ollama-desktop-cli
  BIN="$ROOT/target/release/ollama-desktop"
fi

TMP="$(mktemp -d)"
export OLLAMA_DESKTOP_CONFIG_DIR="$TMP/config"
mkdir -p "$OLLAMA_DESKTOP_CONFIG_DIR"

python3 scripts/mock_ollama.py --port-file "$TMP/port" >/dev/null 2>&1 &
MOCK_PID=$!
trap 'kill $MOCK_PID 2>/dev/null || true; rm -rf "$TMP"' EXIT

for _ in $(seq 1 100); do
  [[ -s "$TMP/port" ]] && break
  sleep 0.1
done
PORT="$(cat "$TMP/port")"
HOST="http://127.0.0.1:$PORT"
CLI=("$BIN" --host "$HOST" --json)

check() {
  local desc="$1"
  local expr="$2"
  local payload
  payload="$(cat)"
  if ! python3 -c "import json,sys; d=json.loads(sys.stdin.read()); assert $expr, d" <<<"$payload"; then
    echo "FAIL: $desc"
    echo "$payload"
    exit 1
  fi
  echo "ok: $desc"
}

"${CLI[@]}" status | check "status reports a compatible Ollama" "d['ok'] and d['data']['running'] and d['data']['version']=='0.1.27'"
"${CLI[@]}" models list | check "models list" "d['ok'] and len(d['data'])==1 and d['data'][0]['name']=='llama3.2:latest'"
"${CLI[@]}" models ps | check "models ps" "d['ok'] and len(d['data'])==1"
"${CLI[@]}" models show llama3.2 | check "models show" "d['ok'] and d['data']['modelfile']=='FROM llama3.2'"
"${CLI[@]}" models pull testmodel | check "models pull" "d['ok'] and d['data']['status']=='pulled'"
"${CLI[@]}" models rm testmodel | check "models rm" "d['ok'] and d['data']['deleted']"
"${CLI[@]}" chat --model llama3.2 "hi" | check "chat" "d['ok'] and d['data']['content']=='Hello!'"
"${CLI[@]}" config set theme dark | check "config set" "d['ok'] and d['data']['theme']=='dark'"
"${CLI[@]}" config get | check "config get" "d['ok'] and d['data']['theme']=='dark'"

MCP_OUT="$(printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"1.0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"ollama_list_models","arguments":{}}}' \
  | "$BIN" --host "$HOST" mcp)"

python3 - "$MCP_OUT" <<'PY'
import json, sys

lines = [line for line in sys.argv[1].splitlines() if line.strip()]
assert len(lines) == 3, lines
init = json.loads(lines[0])
assert init["result"]["serverInfo"]["name"] == "ollama-desktop", init
tools = json.loads(lines[1])
names = {t["name"] for t in tools["result"]["tools"]}
assert {"ollama_chat", "ollama_list_models", "ollama_status"} <= names, names
call = json.loads(lines[2])
data = json.loads(call["result"]["content"][0]["text"])
assert data["models"][0]["name"] == "llama3.2:latest", data
print("ok: mcp initialize / tools/list / tools/call")
PY

echo "all smoke tests passed"
