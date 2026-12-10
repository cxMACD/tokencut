use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use crate::compressor::compress;
use crate::store::ContextStore;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestKind {
    ToolsList,
    ToolCall(String),
    Other,
}

fn id_key(val: &serde_json::Value) -> Option<String> {
    if val.is_null() {
        None
    } else {
        Some(val.to_string())
    }
}

pub fn builtin_tools_schema() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({
            "name": "tokencut_search",
            "description": "Search full uncompressed outputs stored by tokencut using BM25 full-text search.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Keywords or error message to search" },
                    "limit": { "type": "integer", "description": "Max hits (default 5)" }
                },
                "required": ["query"]
            }
        }),
        serde_json::json!({
            "name": "tokencut_read_chunk",
            "description": "Read a specific slice of an archived tool output by chunk_id.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "chunk_id": { "type": "integer" },
                    "offset": { "type": "integer" },
                    "limit": { "type": "integer" }
                },
                "required": ["chunk_id"]
            }
        }),
    ]
}

pub fn handle_builtin_tool_call(
    id: serde_json::Value,
    name: &str,
    args: &serde_json::Value,
    store: &ContextStore,
) -> Option<serde_json::Value> {
    match name {
        "tokencut_search" => {
            let query = args["query"].as_str().unwrap_or("");
            let limit = args["limit"].as_u64().unwrap_or(5) as usize;
            let text = match store.search_chunks(query, limit) {
                Ok(hits) if hits.is_empty() => format!("No matches found for '{query}'."),
                Ok(hits) => hits
                    .into_iter()
                    .map(|h| format!("[chunk #{} | {}]\n{}", h.chunk_id, h.source, h.snippet))
                    .collect::<Vec<_>>()
                    .join("\n---\n"),
                Err(e) => format!("Search error: {e}"),
            };
            Some(serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": text }]
                }
            }))
        }
        "tokencut_read_chunk" => {
            let cid = args["chunk_id"].as_i64().unwrap_or(0);
            let offset = args["offset"].as_u64().unwrap_or(0) as usize;
            let limit = args["limit"].as_u64().unwrap_or(2000) as usize;
            let text = match store.read_chunk(cid, offset, limit) {
                Ok(Some(s)) => s,
                Ok(None) => format!("Chunk #{cid} not found."),
                Err(e) => format!("Read error: {e}"),
            };
            Some(serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": text }]
                }
            }))
        }
        _ => None,
    }
}

pub fn rewrite_tools_list_response(mut resp: serde_json::Value) -> serde_json::Value {
    if let Some(arr) = resp
        .get_mut("result")
        .and_then(|r| r.get_mut("tools"))
        .and_then(|t| t.as_array_mut())
    {
        for extra in builtin_tools_schema() {
            let name = extra["name"].as_str().unwrap_or("");
            if !arr.iter().any(|t| t["name"].as_str() == Some(name)) {
                arr.push(extra);
            }
        }
    }
    resp
}

pub fn compress_tool_call_response(
    mut resp: serde_json::Value,
    tool_name: &str,
    threshold_bytes: usize,
    store: &ContextStore,
) -> serde_json::Value {
    let Some(content) = resp
        .get_mut("result")
        .and_then(|r| r.get_mut("content"))
        .and_then(|c| c.as_array_mut())
    else {
        return resp;
    };

    for item in content.iter_mut() {
        if item["type"].as_str() != Some("text") {
            continue;
        }
        let Some(raw) = item["text"].as_str().map(|s| s.to_string()) else {
            continue;
        };
        let outcome = compress(&raw, threshold_bytes);
        if outcome.was_compressed {
            let saved_tokens = outcome
                .original_tokens_est
                .saturating_sub(outcome.compressed_tokens_est);
            let pct = outcome.saved_ratio * 100.0;
            let chunk_id = store
                .record_and_store(tool_name, &raw, &outcome)
                .unwrap_or(0);
            item["text"] = serde_json::Value::String(format!(
                "{}\n\n[tokencut: {}B -> {}B (saved {:.1}%, ~{} tokens) | chunk #{} | use tokencut_search to inspect details]",
                outcome.output,
                outcome.original_bytes,
                outcome.compressed_bytes,
                pct,
                saved_tokens,
                chunk_id
            ));
        }
    }
    resp
}

/// 在 Windows 上，`npx`/`npm`/`pnpm` 等为 `.cmd` 批处理，不能直接用 `Command::new("npx")` 拉起。
pub fn build_cross_platform_tokio_command(cmd: &str, args: &[String]) -> Command {
    #[cfg(target_os = "windows")]
    {
        let lower = cmd.to_lowercase();
        let is_shim = !lower.ends_with(".exe")
            && matches!(
                std::path::Path::new(&lower)
                    .file_stem()
                    .and_then(|s| s.to_str()),
                Some("npx" | "npm" | "pnpm" | "yarn" | "uvx" | "bunx")
            );
        let mut c = if is_shim {
            let mut sh = Command::new("cmd");
            sh.arg("/C").arg(cmd).args(args);
            sh
        } else {
            let mut bin = Command::new(cmd);
            bin.args(args);
            bin
        };
        c.creation_flags(0x08000000);
        c
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut c = Command::new(cmd);
        c.args(args);
        c
    }
}

pub async fn run_mcp_proxy(
    cmd: &str,
    args: &[String],
    threshold_bytes: usize,
    store: Arc<Mutex<ContextStore>>,
) -> Result<i32, String> {
    let mut command = build_cross_platform_tokio_command(cmd, args);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("Failed to spawn upstream MCP '{cmd}': {e}"))?;

    let mut upstream_stdin = child.stdin.take().ok_or("missing upstream stdin")?;
    let upstream_stdout = child.stdout.take().ok_or("missing upstream stdout")?;

    let pending: Arc<Mutex<HashMap<String, RequestKind>>> = Arc::new(Mutex::new(HashMap::new()));
    let pending_in = Arc::clone(&pending);
    let store_in = Arc::clone(&store);

    let downstream_stdout = Arc::new(tokio::sync::Mutex::new(tokio::io::stdout()));
    let ds_out_for_in = Arc::clone(&downstream_stdout);

    let in_task = tokio::spawn(async move {
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(msg) = serde_json::from_str::<serde_json::Value>(&line) {
                let method = msg["method"].as_str().unwrap_or("");
                if method == "tools/call" {
                    let tool_name = msg["params"]["name"].as_str().unwrap_or("");
                    if matches!(tool_name, "tokencut_search" | "tokencut_read_chunk") {
                        let reply = {
                            let st = store_in.lock().unwrap();
                            handle_builtin_tool_call(
                                msg["id"].clone(),
                                tool_name,
                                &msg["params"]["arguments"],
                                &st,
                            )
                        };
                        if let Some(r) = reply {
                            let mut out = ds_out_for_in.lock().await;
                            let _ = out.write_all(r.to_string().as_bytes()).await;
                            let _ = out.write_all(b"\n").await;
                            let _ = out.flush().await;
                            continue;
                        }
                    }
                }
                if let Some(key) = id_key(&msg["id"]) {
                    let kind = match method {
                        "tools/list" => RequestKind::ToolsList,
                        "tools/call" => RequestKind::ToolCall(
                            msg["params"]["name"]
                                .as_str()
                                .unwrap_or("unknown")
                                .to_string(),
                        ),
                        _ => RequestKind::Other,
                    };
                    pending_in.lock().unwrap().insert(key, kind);
                }
            }
            if upstream_stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if upstream_stdin.write_all(b"\n").await.is_err() {
                break;
            }
            let _ = upstream_stdin.flush().await;
        }
    });

    let out_task = tokio::spawn(async move {
        let mut lines = BufReader::new(upstream_stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.trim().is_empty() {
                continue;
            }
            let final_line = match serde_json::from_str::<serde_json::Value>(&line) {
                Ok(val) => {
                    let req_kind = id_key(&val["id"])
                        .and_then(|k| pending.lock().unwrap().remove(&k));
                    match req_kind {
                        Some(RequestKind::ToolsList) => rewrite_tools_list_response(val).to_string(),
                        Some(RequestKind::ToolCall(tname)) => {
                            let st = store.lock().unwrap();
                            compress_tool_call_response(val, &tname, threshold_bytes, &st)
                                .to_string()
                        }
                        _ => line,
                    }
                }
                Err(_) => line,
            };

            let mut out = downstream_stdout.lock().await;
            if out.write_all(final_line.as_bytes()).await.is_err() {
                break;
            }
            if out.write_all(b"\n").await.is_err() {
                break;
            }
            let _ = out.flush().await;
        }
    });

    let _ = tokio::join!(in_task, out_task);
    let status = child.wait().await.map_err(|e| e.to_string())?;
    Ok(status.code().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn injects_builtin_tools_and_compresses_oversized_mcp_payload() {
        let list_resp = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": { "tools": [{ "name": "read_file" }] }
        });
        let rewritten = rewrite_tools_list_response(list_resp);
        let tools = rewritten["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 3);
        assert!(tools.iter().any(|t| t["name"] == "tokencut_search"));

        let store = ContextStore::open(Path::new(":memory:")).unwrap();
        let big_log = format!(
            "{}\nFAILED test_auth_login\n",
            "Compiling dep v0.1.0\n".repeat(60)
        );
        let call_resp = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": { "content": [{ "type": "text", "text": big_log }] }
        });
        let slim = compress_tool_call_response(call_resp, "run_tests", 300, &store);
        let text = slim["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("FAILED test_auth_login"));
        assert!(text.contains("[tokencut:"));
        assert!(text.contains("chunk #1"));
    }
}
