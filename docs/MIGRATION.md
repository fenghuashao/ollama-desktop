# Migration notes (Electron -> Rust)

## 变更概览

| 项 | Electron 版本 | Rust 版本 |
| --- | --- | --- |
| 运行时 | Chromium + Node.js | 系统 WebView + Rust |
| 核心逻辑 | 渲染进程 TypeScript + 主进程 IPC | `crates/ollama-core` |
| 桌面壳 | Electron main + preload | `src-tauri` (Tauri 2) |
| 命令行 | 无 | `crates/ollama-cli` (bin: `ollama-desktop`) |
| Agent 集成 | 无 | `ollama-desktop mcp` (stdio MCP server) |

## 配置与数据

- `config.json` / `sessions.json` 在系统配置目录 `ollama-desktop/` 下
- `OLLAMA_DESKTOP_CONFIG_DIR` 可覆盖配置目录
- `OLLAMA_DESKTOP_HOST` 可覆盖 Ollama 地址(优先级: `--host` > 环境变量 > config.json)

## 被移除的文件

- `src/main/**`, `src/preload/**`(Electron 入口,git 历史可查)
- `electron.vite.config.ts`, `electron-builder.yml`
- `tsconfig.web.json`, `tsconfig.node.json`
