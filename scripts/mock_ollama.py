#!/usr/bin/env python3
"""Tiny mock of the Ollama HTTP API used by scripts/smoke.sh and local development."""
import argparse
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse

MODELS = [
    {
        "name": "llama3.2:latest",
        "model": "llama3.2:latest",
        "size": 2019393189,
        "digest": "sha256:abc",
        "modified_at": "2026-03-13T10:00:00Z",
        "details": {
            "format": "gguf",
            "family": "llama",
            "families": ["llama"],
            "parameter_size": "3.2B",
            "quantization_level": "Q4_K_M",
        },
    }
]

RUNNING = [
    {
        "name": "llama3.2:latest",
        "model": "llama3.2:latest",
        "size": 2019393189,
        "size_vram": 1000000000,
        "digest": "sha256:abc",
        "expires_at": "2026-03-14T10:00:00Z",
        "details": {"format": "gguf", "family": "llama", "parameter_size": "3.2B", "quantization_level": "Q4_K_M"},
    }
]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):  # keep test output clean
        pass

    def _send_json(self, obj, code=200):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _send_ndjson(self, rows):
        self.send_response(200)
        self.send_header("Content-Type", "application/x-ndjson")
        self.end_headers()
        for row in rows:
            self.wfile.write((json.dumps(row) + "\n").encode())
            self.wfile.flush()

    def _read_body(self):
        length = int(self.headers.get("Content-Length", 0))
        if length <= 0:
            return {}
        return json.loads(self.rfile.read(length) or b"{}")

    def do_GET(self):
        path = urlparse(self.path).path
        if path == "/api/version":
            self._send_json({"version": "0.1.27"})
        elif path == "/api/tags":
            self._send_json({"models": MODELS})
        elif path == "/api/ps":
            self._send_json({"models": RUNNING})
        else:
            self._send_json({"error": "not found"}, 404)

    def do_POST(self):
        path = urlparse(self.path).path
        body = self._read_body()
        if path == "/api/chat":
            if body.get("stream"):
                self._send_ndjson([
                    {"model": body.get("model", ""), "message": {"role": "assistant", "content": "Hel"}, "done": False},
                    {"model": body.get("model", ""), "message": {"role": "assistant", "content": "lo!"}, "done": False},
                    {"model": body.get("model", ""), "message": {"role": "assistant", "content": ""}, "done": True},
                ])
            else:
                self._send_json({
                    "model": body.get("model", ""),
                    "message": {"role": "assistant", "content": "Hello!"},
                    "done": True,
                    "eval_count": 3,
                })
        elif path == "/api/pull":
            self._send_ndjson([
                {"status": "pulling manifest"},
                {"status": "pulling abc", "digest": "sha256:abc", "total": 100, "completed": 50},
                {"status": "success"},
            ])
        elif path == "/api/show":
            self._send_json({"modelfile": "FROM llama3.2", "template": "{{ .Prompt }}", "details": {"family": "llama"}})
        elif path in ("/api/copy", "/api/generate"):
            self._send_json({"status": "ok"})
        else:
            self._send_json({"error": "not found"}, 404)

    def do_DELETE(self):
        self._read_body()
        self._send_json({"status": "ok"})


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--port-file")
    args = parser.parse_args()

    server = ThreadingHTTPServer((args.host, args.port), Handler)
    port = server.server_address[1]
    if args.port_file:
        tmp = args.port_file + ".tmp"
        with open(tmp, "w") as fh:
            fh.write(str(port))
        os.replace(tmp, args.port_file)
    print(f"mock ollama listening on http://{args.host}:{port}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
