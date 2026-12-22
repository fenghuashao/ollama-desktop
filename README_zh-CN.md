# Ollama 桌面管理工具

一款轻量的 Ollama 桌面管理应用 + 命令行工具 + MCP Server，基于 **Rust** 构建（Tauri 2 桌面壳 + 共用核心库）。

> 本仓库已从 Electron / React 迁移到 Rust 技术栈。旧的 Electron 入口保留在 `legacy/electron/`，可随时参考或回退。

[English](./README.md) | [中文](./README_zh-CN.md)

## ✨ 特性

### 🖥️ 桌面应用（Tauri 2）

- **模型管理**：搜索 / 拉取 / 详情查看 / 启停 / 删除 / 复制，实时展示运行中的模型。
- **智能对话**：Markdown + 代码高亮，多会话管理，流式响应，中英双语界面。
- **系统状态**：一键检测 Ollama 版本、兼容性、服务进程状态，可启动 / 停止 `ollama serve`。
- **全面设置**：自定义 Ollama 地址、代理模式（直连 / 系统代理）、主题、字体大小。
- **轻量**：不再自带 Chromium —— 界面复用系统 WebView，核心逻辑全部由 Rust 实现。

### ⌨️ CLI（面向人和 Agent）

- 覆盖全部桌面端能力：`status` / `models` / `chat` / `service` / `config` / `sessions`。
- 全局 `--json` 输出 `{"ok":true,"data":...}`，出错时输出 `{"ok":false,"error":{"code","message"}}` 并使用非零退出码。
- 支持管道输入（`echo "你好" | ollama-desktop chat --model llama3.2`）与交互式 REPL。
- 不依赖桌面环境，可单独分发。

### 🤖 MCP Server（Model Context Protocol）

- `ollama-desktop mcp` 以 stdio 方式启动一个 MCP Server，可直接挂载到 Claude Desktop / Cursor / Claude Code 等支持 MCP 的 Agent。
- 暴露 13 个工具：`ollama_status`、`ollama_list_models`、`ollama_show_model`、`ollama_pull_model`、`ollama_delete_model`、`ollama_copy_model`、`ollama_list_running_models`、`ollama_start_model`、`ollama_stop_model`、`ollama_chat`、`ollama_service`、`ollama_config_get`、`ollama_config_set`。

## 🧱 架构

```
┌──────────────────────────┐      ┌──────────────────────────┐
│  桌面应用 (Tauri 2)      │      │  CLI / MCP Server        │
│  React UI (系统 WebView)  │      │  clap + stdio JSON-RPC   │
│         │ invoke         │      │         │                │
│         ▼                │      │         ▼                │
│  src-tauri 命令层        │      │  crates/ollama-cli       │
└──────────┬───────────────┘      └──────────┬───────────────┘
           │                                 │
           └──────────────┬──────────────────┘
                          ▼
             ┌──────────────────────────┐
             │   crates/ollama-core     │
             │  Ollama HTTP 客户端       │
             │  模型生命周期 / 流式对话   │
             │  配置 / 会话 / 服务进程    │
             └────────────┬─────────────┘
                          ▼
                 Ollama REST API (:11434)
```

## 🚀 快速开始

### 前置要求

- **Rust** stable（`rustup` 安装）
- **Node.js** 20+（仅构建桌面端前端需要）
- **Ollama** 已安装并运行（默认 `http://127.0.0.1:11434`）

### 开发桌面端

```bash
npm install
npm run tauri:dev
```

### 构建桌面端

```bash
npm run tauri:build
# 产物在 src-tauri/target/release/bundle/
```

Linux 需要先安装 Tauri 的系统依赖：

```bash
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf
```

### 构建 CLI

```bash
cargo build --release -p ollama-desktop-cli
# 产物：target/release/ollama-desktop
```

### 运行测试

```bash
cargo test -p ollama-core   # 核心库单测（内置 mock Ollama）
bash scripts/smoke.sh       # CLI + MCP 端到端冒烟测试
```

## ⌨️ CLI 速查

```bash
ollama-desktop status                              # 服务是否可达、版本、兼容性
ollama-desktop models list                         # 本地模型列表
ollama-desktop models list --json                  # 机器可读输出
ollama-desktop models show llama3.2                # 模型详情
ollama-desktop models pull qwen2.5:7b              # 拉取模型
ollama-desktop models rm qwen2.5:7b                # 删除模型
ollama-desktop models ps                           # 运行中的模型
ollama-desktop models start llama3.2               # 加载到内存
ollama-desktop models stop llama3.2                # 从内存卸载
ollama-desktop chat --model llama3.2 "介绍一下你自己"
echo "总结一下这个项目" | ollama-desktop chat --model llama3.2
ollama-desktop chat --session work --model llama3.2 "继续刚才的话题"
ollama-desktop service check|start|stop             # 管理 ollama 进程
ollama-desktop config get|set                      # 读取 / 修改设置
ollama-desktop mcp                                 # 启动 MCP stdio server
```

全局参数：`--host <url>`（覆盖配置）、`--json`（机器可读输出）、`--quiet`。

退出码：`0` 成功 / `1` 一般错误 / `3` 无法连接 Ollama。

更完整的命令与返回结构见 [docs/CLI.md](./docs/CLI.md)。

## 🤖 接入 MCP（示例）

在 Claude Desktop / Cursor 等客户端的 MCP 配置中加入：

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

可选：用 `--host http://127.0.0.1:11434` 指定 Ollama 地址，或在 `OLLAMA_DESKTOP_HOST` 环境变量中配置。

## 📂 项目结构

```
crates/
  ollama-core/        # 共用核心库：Ollama 客户端、模型、对话、配置、服务进程
  ollama-cli/         # 命令行工具 + MCP Server（二进制名 ollama-desktop）
src-tauri/            # Tauri 2 桌面壳：命令层、窗口配置、图标
src/renderer/         # React 前端（复用原有界面，仅 API 层改为 invoke）
legacy/electron/      # 迁移前的 Electron 主进程 / 预加载 / 构建配置
scripts/              # mock Ollama 服务与冒烟测试
docs/                 # CLI 与架构文档
```

## 🔄 从 Electron 迁移

| 方面 | Electron 版本 | Rust 版本 |
| --- | --- | --- |
| 运行时 | Chromium + Node.js | 系统 WebView + Rust |
| 安装包 | Windows 95.8MB / macOS 111MB | 仅 Rust 二进制 + 静态资源 |
| 核心逻辑 | 渲染进程 TypeScript + 主进程 IPC | `ollama-core`（Rust） |
| 命令行 | 无 | `ollama-desktop` CLI |
| Agent 集成 | 无 | MCP stdio server |

## 📄 许可证

MIT
