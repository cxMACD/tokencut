# tokencut

[English](README.md) | [简体中文](README.zh-CN.md) | [日本語](README.ja.md)

**依存関係ゼロの Rust 製デスクトップアプリ & MCP コンテキスト軽量化ゲートウェイ — AI コーディングエージェントの無駄なトークン消費を 82%–99.6% 削減。**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Desktop%20%2B%202.9MB%20CLI-emerald.svg)](#)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#)

**Claude Code**、**Cursor**、**Antigravity**、**Codex** などの AI コーディングエージェントは、`cargo test` や `pytest` の出力、GitHub/Playwright MCP の巨大な JSON、繰り返されるリトライログなどで大量のトークンを消費します。

**`tokencut`** は **バックグラウンド自動軽量化** と **ネイティブデスクトップ管理画面** を同時に提供します：
1. **ワンクリックでバックグラウンド Skill & Hook を導入**：Claude Code（`PreToolUse` フック + `SKILL.md`）、Antigravity、Cursor、Codex へワンクリック導入し、テスト・ビルド・Diff の冗長出力を自動圧縮。
2. **透過型 MCP プロキシ（`tokencut-cli proxy -- <cmd>`）**：既存のあらゆる MCP stdio サーバー（GitHub、Postgres、Playwright など）をコード変更なしでラップ可能（Windows の `npx.cmd` にも対応）。
3. **SQLite FTS5 BM25 によるオンデマンド検索**：圧縮前の全原文を WAL モードのローカル SQLite に保存。必要に応じて `tokencut_search` / `tokencut_read_chunk` で詳細を瞬時に復元できます。

---

## `tokencut` が選ばれる理由

| 比較項目 | `context-mode` | `tokencut` |
| :--- | :--- | :--- |
| **動作要件** | Node.js ≥ 24.15 + Git Bash (Windows) 必須 | **依存ゼロのネイティブ Rust バイナリ**（`11MB` GUI + `2.9MB` CLI） |
| **デスクトップ UI** | なし（CLI/MCP のみ） | **Tauri v2 デスクトップアプリ**（ライブベンチマーク、MCP 自動設定、FTS5 検索） |
| **透過型 MCP プロキシ** | 内蔵サンドボックスのみ | **既存の任意の MCP をワンクリックでラップ**（`tokencut-cli proxy -- <cmd>`） |
| **バックグラウンド連携** | Claude / Gemini CLI | **ワンクリック導入**（Claude Code `PreToolUse`、Antigravity、Cursor、Codex） |
| **Windows 文字コード** | UTF-8 前提 | **UTF-8 + Windows GBK/CP936** 自動デコード対応 |
| **ライセンス** | ELv2（制限付き） | **MIT**（完全オープンソース・商用利用可） |

---

## 実測ベンチマーク

Windows x64（`tokencut` リリースビルド）にて実測：

| ワークロード | 圧縮前 | 圧縮後 | 削減率 | 処理時間 |
| :--- | ---: | ---: | ---: | ---: |
| Cargo ビルド & テストログ | 8.7 KB | 526 B | **94.1%** | 54 µs |
| GitHub Issues 大容量 JSON (180 件) | 165.3 KB | 720 B | **99.6%** | 458 µs |
| 複数ファイル Git Diff (18 ファイル) | 36.5 KB | 6.4 KB | **82.5%** | 42 µs |
| 重複警告ログ + スタックトレース | 5.0 KB | 182 B | **96.5%** | 6 µs |
| **合計** | **215.5 KB** | **7.8 KB** | **96.4%** | **< 0.6 ms** |

---

## クイックスタート

### 方法 A：デスクトップアプリ（推奨）
1. [Releases](https://github.com/cxMACD/tokencut/releases) から OS 別のアーカイブをダウンロードして解凍し、`tokencut` を起動します。
2. **Auto-Slim & MCP** タブを開きます：
   - **Claude Code / Antigravity / Cursor / Codex** の **Enable Auto-Slim** をクリックするとバックグラウンド Hook / Skill が自動導入されます。
   - 検出された MCP サーバーの **Enable Slimming** をクリックすると安全にラップされます（変更前に `.tokencut.bak` を自動バックアップ）。

### 方法 B：CLI & MCP プロキシ（`tokencut-cli`）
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

## ソースからビルド

```bash
cd frontend && npm install && npm run build && cd ..
cargo test --workspace
cargo build --release -p tokencut-desktop
# 出力: target/release/tokencut(.exe) & target/release/tokencut-cli(.exe)
```

## バグ報告・お問い合わせ

バグの発見や機能のご要望は以下までお気軽にご連絡ください：
- **GitHub Issues**: https://github.com/cxMACD/tokencut/issues
- **メール**: [342175320@qq.com](mailto:342175320@qq.com)

## ライセンス

MIT © 2026 tokencut contributors
