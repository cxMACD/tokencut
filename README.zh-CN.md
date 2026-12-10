# tokencut

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md)

**零依赖 Rust 桌面端 & MCP 上下文瘦身网关 —— 帮 AI 编程助手砍掉 82%–99.6% 的冗余 Token 消耗。**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Desktop%20%2B%202.9MB%20CLI-emerald.svg)](#)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#)

**Claude Code**、**Cursor**、**Antigravity**、**Codex** 等 AI 编程工具在跑 `cargo test` / `pytest`、调用 GitHub / Playwright MCP 或查看长 Diff 时，动辄把数万字垃圾日志塞进上下文，导致额度迅速耗尽、响应变慢、推理变笨。

**`tokencut`** 提供 **后台无感自动瘦身** + **多语言（中 / 英）桌面可视化控制台**：
1. **一键安装后台 Skill 与 Hook**：一键将 `PreToolUse` 钩子与 `SKILL.md` 写入 Claude Code、Antigravity、Cursor 与 Codex，跑测试/构建/Diff 时后台自动压扁噪音。
2. **透明 MCP 代理（`tokencut-cli proxy -- <cmd>`）**：直接套在任意已有 MCP Server（GitHub、Postgres、Playwright 等）外面，无需修改任何代码，自动兼容 Windows `npx.cmd`。
3. **SQLite FTS5 BM25 原文回溯**：完整原文启用 WAL 并发归档于本地；AI 可按需调用 `tokencut_search` / `tokencut_read_chunk` 秒级查回细节。

---

## 为什么选择 `tokencut`？

| 对比维度 | `context-mode` | `tokencut` |
| :--- | :--- | :--- |
| **运行依赖** | 强依赖 Node.js ≥ 24.15 + Git Bash (Windows) | **纯原生 Rust 二进制**（`11MB` 桌面端 + `2.9MB` CLI），零外部依赖 |
| **桌面可视化** | 无（仅 CLI/MCP） | **原生 Tauri v2 桌面软件**（支持中/英切换、实时压测、MCP 一键接管、FTS5 检索） |
| **透明 MCP 代理** | 仅自带沙盒 | **一键包裹任意第三方 MCP**（`tokencut-cli proxy -- <cmd>`） |
| **后台自动省流** | Claude / Gemini CLI | **一键安装器**，支持 Claude Code (`PreToolUse`)、Antigravity、Cursor 与 Codex |
| **Windows 编码** | 默认 UTF-8 | **自动识别 UTF-8 + Windows GBK/CP936** 中文转码 |
| **开源协议** | ELv2（限制商业托管） | **MIT**（100% 纯开源，商业友好） |

---

## 实测压测数据（Benchmark）

于 Windows x64（`tokencut` Release 版）实测：

| 负载场景 | 原始体积 | 瘦身后 | 节省比例 | 耗时 |
| :--- | ---: | ---: | ---: | ---: |
| Cargo 构建与测试日志 | 8.7 KB | 526 B | **94.1%** | 54 µs |
| GitHub Issues 大型 JSON（180 条） | 165.3 KB | 720 B | **99.6%** | 458 µs |
| 多文件 Git Diff（18 个文件） | 36.5 KB | 6.4 KB | **82.5%** | 42 µs |
| 高频重复告警 + 报错堆栈 | 5.0 KB | 182 B | **96.5%** | 6 µs |
| **总计** | **215.5 KB** | **7.8 KB** | **96.4%** | **< 0.6 ms** |

---

## 快速上手

### 方式 A：桌面端软件（推荐）
1. 前往 [Releases](https://github.com/cxMACD/tokencut/releases) 下载对应系统压缩包，解压后双击打开 `tokencut.exe`。
2. 切换到 **后台自动接管**：
   - 点击 **Claude Code / Antigravity / Cursor / Codex** 卡片上的 **开启后台省流**，一键完成后台 Hook 与 Skill 写入；
   - 点击下方已扫描到的 MCP 服务旁的 **开启瘦身接管**（修改前自动生成 `.tokencut.bak` 备份）。

### 方式 B：极速 CLI & MCP 代理（`tokencut-cli`）
```json
{
  "mcpServers": {
    "github": {
      "command": "tokencut-cli",
      "args": ["proxy", "--", "npx", "-y", "@modelcontextprotocol/server-github"]
    }
  }
}
```

```bash
tokencut-cli exec -- cargo test --workspace
tokencut-cli search "E0502"
tokencut-cli stats
```

---

## 从源码构建

```bash
cd frontend && npm install && npm run build && cd ..
cargo test --workspace
cargo build --release -p tokencut-desktop
# 产物：target/release/tokencut(.exe) 与 target/release/tokencut-cli(.exe)
```

## 问题反馈与建议

遇到任何 Bug 或有改进建议，欢迎随时联系：
- **GitHub Issues**：https://github.com/cxMACD/tokencut/issues
- **联系邮箱**：[342175320@qq.com](mailto:342175320@qq.com)

## 开源协议

MIT © 2026 tokencut contributors
