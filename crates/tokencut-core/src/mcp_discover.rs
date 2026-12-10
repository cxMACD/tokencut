use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredMcpServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub wrapped_by_tokencut: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveredMcpFile {
    pub client_name: String,
    pub config_path: String,
    pub servers: Vec<DiscoveredMcpServer>,
}

fn candidate_config_paths() -> Vec<(&'static str, PathBuf)> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let appdata = std::env::var("APPDATA").map(PathBuf::from).ok();

    let mut list = vec![
        ("Cursor", home.join(".cursor").join("mcp.json")),
        ("Claude Code", home.join(".claude.json")),
        ("Antigravity", home.join(".gemini").join("antigravity").join("mcp_config.json")),
    ];
    if let Some(ad) = appdata {
        list.push(("Claude Desktop", ad.join("Claude").join("claude_desktop_config.json")));
    }
    list
}

fn is_wrapped(command: &str, args: &[String]) -> bool {
    let cmd_lower = command.to_lowercase();
    (cmd_lower.ends_with("tokencut") || cmd_lower.ends_with("tokencut.exe"))
        && args.first().map(|s| s == "proxy").unwrap_or(false)
}

pub fn parse_mcp_servers_from_json(val: &serde_json::Value) -> Vec<DiscoveredMcpServer> {
    let Some(map) = val.get("mcpServers").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, cfg) in map {
        let Some(cmd) = cfg.get("command").and_then(|v| v.as_str()) else {
            continue;
        };
        let args: Vec<String> = cfg
            .get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let wrapped = is_wrapped(cmd, &args);
        out.push(DiscoveredMcpServer {
            name: name.clone(),
            command: cmd.to_string(),
            args,
            wrapped_by_tokencut: wrapped,
        });
    }
    out
}

pub fn discover_mcp_configs() -> Vec<DiscoveredMcpFile> {
    let mut out = Vec::new();
    for (client_name, path) in candidate_config_paths() {
        if !path.exists() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let servers = parse_mcp_servers_from_json(&val);
        if !servers.is_empty() {
            out.push(DiscoveredMcpFile {
                client_name: client_name.to_string(),
                config_path: path.display().to_string(),
                servers,
            });
        }
    }
    out
}

pub fn toggle_mcp_server_wrap_in_value(
    val: &mut serde_json::Value,
    server_name: &str,
    tokencut_exe: &str,
    enable: bool,
) -> Result<bool, String> {
    let server = val
        .get_mut("mcpServers")
        .and_then(|v| v.as_object_mut())
        .and_then(|m| m.get_mut(server_name))
        .and_then(|s| s.as_object_mut())
        .ok_or_else(|| format!("未找到 MCP 服务 '{server_name}'"))?;

    let cmd = server
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let args: Vec<String> = server
        .get("args")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    if enable {
        if is_wrapped(&cmd, &args) {
            return Ok(true);
        }
        let mut new_args = vec!["proxy".to_string(), "--".to_string(), cmd];
        new_args.extend(args);
        server.insert("command".into(), serde_json::Value::String(tokencut_exe.to_string()));
        server.insert(
            "args".into(),
            serde_json::Value::Array(new_args.into_iter().map(serde_json::Value::String).collect()),
        );
        Ok(true)
    } else {
        if !is_wrapped(&cmd, &args) {
            return Ok(false);
        }
        // args 形如 ["proxy", "--", original_cmd, ...original_args]
        let rest_start = if args.get(1).map(|s| s == "--").unwrap_or(false) {
            2
        } else {
            1
        };
        if let Some(orig_cmd) = args.get(rest_start) {
            let orig_args: Vec<serde_json::Value> = args
                .iter()
                .skip(rest_start + 1)
                .map(|s| serde_json::Value::String(s.clone()))
                .collect();
            server.insert("command".into(), serde_json::Value::String(orig_cmd.clone()));
            server.insert("args".into(), serde_json::Value::Array(orig_args));
        }
        Ok(false)
    }
}

pub fn toggle_mcp_server_wrap(
    config_path: &Path,
    server_name: &str,
    tokencut_exe: &str,
    enable: bool,
) -> Result<bool, String> {
    let raw = std::fs::read_to_string(config_path).map_err(|e| format!("读取配置失败: {e}"))?;
    let mut val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析 JSON 失败: {e}"))?;

    // 首次修改自动创建 .tokencut.bak 备份
    let bak = config_path.with_extension("json.tokencut.bak");
    if !bak.exists() {
        let _ = std::fs::write(&bak, &raw);
    }

    let now_wrapped = toggle_mcp_server_wrap_in_value(&mut val, server_name, tokencut_exe, enable)?;
    let pretty = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
    std::fs::write(config_path, pretty + "\n").map_err(|e| format!("写入配置失败: {e}"))?;
    Ok(now_wrapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_unwrap_mcp_server_roundtrips_cleanly() {
        let mut cfg = serde_json::json!({
            "mcpServers": {
                "github": {
                    "command": "npx",
                    "args": ["-y", "@modelcontextprotocol/server-github"]
                }
            }
        });
        assert!(toggle_mcp_server_wrap_in_value(&mut cfg, "github", "C:\\tokencut.exe", true).unwrap());
        let servers = parse_mcp_servers_from_json(&cfg);
        assert!(servers[0].wrapped_by_tokencut);
        assert_eq!(servers[0].command, "C:\\tokencut.exe");

        assert!(!toggle_mcp_server_wrap_in_value(&mut cfg, "github", "C:\\tokencut.exe", false).unwrap());
        let restored = parse_mcp_servers_from_json(&cfg);
        assert!(!restored[0].wrapped_by_tokencut);
        assert_eq!(restored[0].command, "npx");
        assert_eq!(restored[0].args, vec!["-y", "@modelcontextprotocol/server-github"]);
    }
}
