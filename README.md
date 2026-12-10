# tokencut

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md)

**Zero-dependency Rust Desktop App & MCP Context-Slimming Gateway that cuts AI coding agent token waste by 82%–99.6%.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Desktop%20%2B%202.9MB%20CLI-emerald.svg)](#)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#)

AI coding agents (**Claude Code**, **Cursor**, **Antigravity**, **Codex**) routinely burn tens of thousands of tokens on raw `cargo test` / `pytest` logs, huge JSON payloads from GitHub/Playwright MCPs, and repetitive retry warnings.

**`tokencut`** gives you **background auto-slimming** + a **bilingual (`EN / 中文`) native desktop dashboard**:
1. **1-Click Background Skills & Hooks**: Automatically install `PreToolUse` Hooks & `SKILL.md` into Claude Code, Antigravity, Cursor, and Codex so noisy build/test/diff commands are compressed automatically in the background.
2. **Transparent MCP Proxy (`tokencut-cli proxy -- <cmd>`)**: Wrap any existing MCP stdio server (GitHub, Postgres, Playwright, etc.) without changing a line of code—auto-supports Windows `npx.cmd` shims.
3. **SQLite FTS5 BM25 Recall**: Full raw outputs are archived locally with WAL concurrency; agents call `tokencut_search` / `tokencut_read_chunk` to inspect folded lines on demand.

---

## Why `tokencut`?

| Feature | `context-mode` | `tokencut` |
| :--- | :--- | :--- |
| **Runtime** | Requires Node.js ≥ 24.15 + Git Bash (Windows) | **Native Rust binaries** (`11MB` Desktop + `2.9MB` CLI), zero runtime deps |
| **Desktop Dashboard** | CLI / MCP only | **Native Tauri v2 GUI** (`EN / 中文`, live bench, MCP auto-wrap, FTS5 search) |
| **Transparent MCP Proxy** | Built-in sandbox only | **Wrap any existing MCP** (`tokencut-cli proxy -- <cmd>`) |
| **Background Hooks** | Claude Code / Gemini CLI | **1-Click Installer** for Claude Code (`PreToolUse`), Antigravity, Cursor & Codex |
| **Windows Encoding** | UTF-8 assumptions | **Auto UTF-8 + Windows GBK/CP936** decoding |
| **License** | ELv2 (source-available) | **MIT** (100% open-source, commercial-friendly) |

---

## Real Benchmark

Measured on Windows x64 (`tokencut` release build):

| Workload | Original | Slimmed | Saved | Time |
| :--- | ---: | ---: | ---: | ---: |
| Cargo Build & Test Log | 8.7 KB | 526 B | **94.1%** | 54 µs |
| GitHub Issues Large JSON (180 items) | 165.3 KB | 720 B | **99.6%** | 458 µs |
| Multi-file Git Diff (18 files) | 36.5 KB | 6.4 KB | **82.5%** | 42 µs |
| Repeated Retry Logs + Traceback | 5.0 KB | 182 B | **96.5%** | 6 µs |
| **Total** | **215.5 KB** | **7.8 KB** | **96.4%** | **< 0.6 ms** |

---

## Quick Start

### Option A: Desktop App (Recommended)
1. Launch `tokencut.exe` (or build from source).
2. Open **Auto-Slim & MCP** (`后台自动接管`):
   - Click **Enable Auto-Slim** on **Claude Code / Antigravity / Cursor / Codex** to install background Hooks & Skills in one click.
   - Click **Enable Slimming** on any discovered MCP server in your existing configs (`.tokencut.bak` backup is created automatically).

### Option B: CLI & MCP Proxy (`tokencut-cli`)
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

## Build from Source

```bash
cd frontend && npm install && npm run build && cd ..
cargo test --workspace
cargo build --release -p tokencut-desktop
# Outputs: target/release/tokencut(.exe) & target/release/tokencut-cli(.exe)
```

## Feedback & Bug Reports

Found a bug or have a feature suggestion?
- **GitHub Issues**: https://github.com/cxMACD/tokencut/issues
- **Email**: [342175320@qq.com](mailto:342175320@qq.com)

## License

MIT © 2026 tokencut contributors
