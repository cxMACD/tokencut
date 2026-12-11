# Contributing to `tokencut`

Thank you for helping improve `tokencut`!

## Local Development

### Prerequisites
- Rust stable (`rustc` / `cargo`)
- Node.js 20+ (for building the Tauri v2 frontend in `frontend/`)
- On Linux: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

### Run Tests & Build
```bash
cd frontend && npm install && npm run build && cd ..
cargo test --workspace
cargo build --release -p tokencut-desktop
```

## Guidelines
- Keep `crates/tokencut-core` zero-dependency on GUI crates so `tokencut-cli` remains fast and tiny (~2.9 MB).
- Any new compression rule must include unit tests verifying:
  1. `compressed_bytes <= original_bytes`
  2. Critical errors, file paths, and line numbers are never stripped.
- Bug reports or questions: open an [Issue](https://github.com/cxMACD/tokencut/issues) or email `342175320@qq.com`.
