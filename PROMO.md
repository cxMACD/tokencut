# `tokencut` 开源社区推广文案包

---

## 一、Hacker News (`Show HN`) / Reddit (`r/ClaudeAI`, `r/rust`, `r/LocalLLaMA`) 英文发帖版

**标题（Title）：**
> Show HN: tokencut – Zero-dependency Rust MCP proxy & desktop app that cuts AI coding agent token waste by 96% (MIT)

**正文（Body）：**
Hi HN,

I built **tokencut** (`https://github.com/cxMACD/tokencut`), an MIT-licensed, zero-dependency Rust desktop app & CLI (`2.9 MB`) that sits in front of AI coding agents (Claude Code, Cursor, Antigravity, Codex) and slashes noisy tool outputs before they bloat your context window.

**Why not just `context-mode`?**
1. **No Node.js >= 24.15 or Git Bash needed**: Single native Rust binaries for Windows, macOS, and Linux.
2. **Transparent MCP-to-MCP Proxy**: Wrap *any* existing MCP stdio server (`tokencut-cli proxy -- npx -y @modelcontextprotocol/server-github`) without rewriting workflows. Oversized responses are folded in < 0.5 ms while preserving all error lines, file paths, and JSON schemas.
3. **Full Recall via SQLite FTS5**: Uncompressed outputs are archived locally with WAL concurrency; agents automatically get `tokencut_search` / `tokencut_read_chunk` injected into `tools/list`.
4. **1-Click Background Hook/Skill Installer + Bilingual GUI**: Install `PreToolUse` hooks for Claude Code (auto-rewrites `cargo test` / `pytest` / `git diff`) and track real USD savings in a native Tauri v2 dashboard.

**Measured Benchmarks (`tokencut v0.1.0`):**
- Cargo Build & Test Log: `8.7 KB -> 526 B` (94.1% saved, 54 µs)
- 180 GitHub Issues JSON: `165.3 KB -> 720 B` (99.6% saved, 458 µs)
- 18-file Git Diff: `36.5 KB -> 6.4 KB` (82.5% saved, 42 µs)

Repo: https://github.com/cxMACD/tokencut  
Landing Page: https://cxmacd.github.io/tokencut/

Feedback and PRs welcome!

---

## 二、V2EX / 掘金 / 即刻 / 知乎 中文推广版

**标题：**
> 开源了一个 Rust 桌面端 + 极速 CLI：帮 Claude Code / Cursor 砍掉 96% 的上下文垃圾日志（MIT 开源）

**正文：**
用 Claude Code、Cursor 写代码时，跑一次 `cargo test`、`pytest` 或者调一次 GitHub MCP，经常直接往上下文里塞几万字废话，Token 费用翻倍不说，模型越聊越笨。

之前社区有 `context-mode`，但强制要 Node.js >= 24.15、Windows 还要 Git Bash、而且用的是 ELv2 协议，不能直接套在现有第三方 MCP 外面。

所以我用纯 Rust 写了个 **MIT 开源**替代品：**`tokencut`**（Windows / macOS / Linux 三端）：

- **双模架构**：带图标的桌面端（中英文切换、实时看省了多少钱）+ 仅 **2.9MB** 的极速 CLI (`tokencut-cli`)；
- **一键后台接管**：打开软件点一下开关，直接把 `PreToolUse Hook` / `SKILL.md` 装进 Claude Code、Cursor、Antigravity、Codex，以后跑测试/构建/Diff 后台自动压扁，完全无感；
- **透明 MCP 代理**：一行命令套在任意已有 MCP 外面，把几百 KB 的 JSON/DOM 压到 1KB 以内，报错行和文件路径 100% 保留；
- **SQLite FTS5 全文检索**：原文全部存在本地，AI 需要细节时自己调 `tokencut_search` 秒级查回来。

**实测数据（215.5 KB -> 7.8 KB，整体节省 96.4%）：**
- Cargo 构建测试日志：`8.7 KB -> 526 B`（节省 94.1%，耗时 54 µs）
- 180 条 GitHub Issues JSON：`165.3 KB -> 720 B`（节省 99.6%，耗时 458 µs）

项目地址（求 Star）：https://github.com/cxMACD/tokencut  
官网预览：https://cxmacd.github.io/tokencut/
