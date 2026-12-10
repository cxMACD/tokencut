use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct AgentIntegrationStatus {
    pub id: String,
    pub name: String,
    pub mechanism: String,
    pub target_path: String,
    pub installed: bool,
}

fn user_home() -> PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn tokencut_skill_markdown(exe_path: &str) -> String {
    format!(
        r#"---
name: tokencut
description: Automatically slim noisy build/test/diff command outputs and search archived full logs via tokencut (85-96% context savings).
---

# tokencut Context-Slimming Skill

When running commands likely to emit large logs (`cargo test`, `cargo build`, `pytest`, `npm test`, `npm run build`, `git diff`, `git log`), wrap them with `tokencut`:

```bash
"{exe_path}" exec -- <command>
```

If an error detail or line was folded, search the local SQLite FTS5 archive instead of re-running the full command:

```bash
"{exe_path}" search "<keyword>"
```
"#
    )
}

pub fn tokencut_cursor_mdc(exe_path: &str) -> String {
    format!(
        r#"---
description: Use tokencut to compress noisy CLI/test/diff outputs and recall full details via FTS5.
alwaysApply: true
---

For verbose build, test, or diff commands (`cargo test`, `pytest`, `npm test`, `git diff`), prefer running:
`"{exe_path}" exec -- <command>`
To inspect folded lines or stack traces, run:
`"{exe_path}" search "<keyword>"`
"#
    )
}

fn is_noisy_command(cmd: &str) -> bool {
    let lower = cmd.trim().to_lowercase();
    if lower.is_empty() || lower.contains("tokencut") {
        return false;
    }
    let prefixes = [
        "cargo test",
        "cargo build",
        "cargo check",
        "cargo clippy",
        "pytest",
        "python -m pytest",
        "npm test",
        "npm run build",
        "pnpm test",
        "pnpm build",
        "git diff",
        "git log",
    ];
    prefixes.iter().any(|p| lower.starts_with(p))
}

/// 处理 Claude Code PreToolUse Hook stdin JSON，将易爆日志命令自动改写为 `tokencut exec -- ...`。
pub fn process_claude_pretool_hook(stdin_json: &str, exe_path: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(stdin_json).ok()?;
    if val["tool_name"].as_str() != Some("Bash") {
        return None;
    }
    let cmd = val["tool_input"]["command"].as_str()?.trim();
    if !is_noisy_command(cmd) {
        return None;
    }
    // 含复合管道/重定向/串联时用 sh/cmd 子壳整体包裹，防止 `&&` 只压缩半截
    let has_shell_meta = ["&&", "||", "|", ";", ">", "<"].iter().any(|m| cmd.contains(m));
    let wrapped = if has_shell_meta {
        let escaped = cmd.replace('"', "\\\"");
        if cfg!(target_os = "windows") {
            format!("\"{exe_path}\" exec -- cmd /C \"{escaped}\"")
        } else {
            format!("\"{exe_path}\" exec -- sh -c \"{escaped}\"")
        }
    } else {
        format!("\"{exe_path}\" exec -- {cmd}")
    };
    let out = serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "allow",
            "updatedInput": {
                "command": wrapped
            }
        }
    });
    Some(out.to_string())
}

fn claude_hook_command(exe_path: &str) -> String {
    format!("\"{exe_path}\" hook-claude")
}

fn is_claude_hook_installed(settings_path: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(settings_path) else {
        return false;
    };
    raw.contains("hook-claude")
}

fn toggle_claude_settings_hook(
    settings_path: &Path,
    exe_path: &str,
    enable: bool,
) -> Result<(), String> {
    let mut root = if settings_path.exists() {
        let raw = std::fs::read_to_string(settings_path).map_err(|e| e.to_string())?;
        let bak = settings_path.with_extension("json.tokencut.bak");
        if !bak.exists() {
            let _ = std::fs::write(&bak, &raw);
        }
        serde_json::from_str::<serde_json::Value>(&raw).unwrap_or_else(|_| serde_json::json!({}))
    } else {
        if let Some(p) = settings_path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        serde_json::json!({})
    };

    let hook_cmd = claude_hook_command(exe_path);
    let obj = root
        .as_object_mut()
        .ok_or_else(|| "Claude settings.json 根节点不是对象".to_string())?;
    let hooks = obj
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| "hooks 字段格式异常".to_string())?;
    let pre = hooks
        .entry("PreToolUse")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| "PreToolUse 字段格式异常".to_string())?;

    pre.retain(|entry| !entry.to_string().contains("hook-claude"));
    if enable {
        pre.push(serde_json::json!({
            "matcher": "Bash",
            "hooks": [{
                "type": "command",
                "command": hook_cmd
            }]
        }));
    }

    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    std::fs::write(settings_path, pretty + "\n").map_err(|e| e.to_string())
}

pub fn list_agent_integrations() -> Vec<AgentIntegrationStatus> {
    let home = user_home();
    let claude_skill = home.join(".claude").join("skills").join("tokencut").join("SKILL.md");
    let claude_settings = home.join(".claude").join("settings.json");
    let agy_skill = home
        .join(".gemini")
        .join("antigravity")
        .join("skills")
        .join("tokencut")
        .join("SKILL.md");
    let cursor_rule = home.join(".cursor").join("rules").join("tokencut.mdc");
    let codex_skill = home.join(".codex").join("skills").join("tokencut").join("SKILL.md");

    vec![
        AgentIntegrationStatus {
            id: "claude_code".into(),
            name: "Claude Code".into(),
            mechanism: "PreToolUse Hook + SKILL.md".into(),
            target_path: claude_settings.display().to_string(),
            installed: claude_skill.exists() && is_claude_hook_installed(&claude_settings),
        },
        AgentIntegrationStatus {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            mechanism: "SKILL.md".into(),
            target_path: agy_skill.display().to_string(),
            installed: agy_skill.exists(),
        },
        AgentIntegrationStatus {
            id: "cursor".into(),
            name: "Cursor".into(),
            mechanism: "Global Rule (.mdc)".into(),
            target_path: cursor_rule.display().to_string(),
            installed: cursor_rule.exists(),
        },
        AgentIntegrationStatus {
            id: "codex".into(),
            name: "Codex CLI".into(),
            mechanism: "SKILL.md".into(),
            target_path: codex_skill.display().to_string(),
            installed: codex_skill.exists(),
        },
    ]
}

pub fn toggle_agent_integration(
    agent_id: &str,
    exe_path: &str,
    enable: bool,
) -> Result<AgentIntegrationStatus, String> {
    let home = user_home();
    match agent_id {
        "claude_code" => {
            let skill = home.join(".claude").join("skills").join("tokencut").join("SKILL.md");
            let settings = home.join(".claude").join("settings.json");
            if enable {
                if let Some(p) = skill.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&skill, tokencut_skill_markdown(exe_path)).map_err(|e| e.to_string())?;
                toggle_claude_settings_hook(&settings, exe_path, true)?;
            } else {
                let _ = std::fs::remove_file(&skill);
                if settings.exists() {
                    toggle_claude_settings_hook(&settings, exe_path, false)?;
                }
            }
        }
        "antigravity" => {
            let skill = home
                .join(".gemini")
                .join("antigravity")
                .join("skills")
                .join("tokencut")
                .join("SKILL.md");
            if enable {
                if let Some(p) = skill.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&skill, tokencut_skill_markdown(exe_path)).map_err(|e| e.to_string())?;
            } else {
                let _ = std::fs::remove_file(&skill);
            }
        }
        "cursor" => {
            let rule = home.join(".cursor").join("rules").join("tokencut.mdc");
            if enable {
                if let Some(p) = rule.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&rule, tokencut_cursor_mdc(exe_path)).map_err(|e| e.to_string())?;
            } else {
                let _ = std::fs::remove_file(&rule);
            }
        }
        "codex" => {
            let skill = home.join(".codex").join("skills").join("tokencut").join("SKILL.md");
            if enable {
                if let Some(p) = skill.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&skill, tokencut_skill_markdown(exe_path)).map_err(|e| e.to_string())?;
            } else {
                let _ = std::fs::remove_file(&skill);
            }
        }
        other => return Err(format!("未知的 Agent 类型: {other}")),
    }

    list_agent_integrations()
        .into_iter()
        .find(|s| s.id == agent_id)
        .ok_or_else(|| "状态查询失败".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_hook_rewrites_noisy_commands_and_skips_short_ones() {
        let noisy = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": { "command": "cargo test --workspace" }
        })
        .to_string();
        let out = process_claude_pretool_hook(&noisy, "C:\\tokencut.exe").unwrap();
        let val: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            val["hookSpecificOutput"]["updatedInput"]["command"],
            "\"C:\\tokencut.exe\" exec -- cargo test --workspace"
        );

        let clean = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": { "command": "ls -la" }
        })
        .to_string();
        assert!(process_claude_pretool_hook(&clean, "C:\\tokencut.exe").is_none());

        let piped = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": { "command": "cargo test && echo done" }
        })
        .to_string();
        let piped_out = process_claude_pretool_hook(&piped, "C:\\tokencut.exe").unwrap();
        assert!(piped_out.contains("exec -- "));
        assert!(piped_out.contains("cargo test && echo done"));
    }

    #[test]
    fn claude_settings_hook_install_and_uninstall_roundtrip() {
        let tmp = std::env::temp_dir().join("tc_claude_settings_test.json");
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&tmp, r#"{"theme":"light"}"#).unwrap();

        toggle_claude_settings_hook(&tmp, "C:\\tokencut.exe", true).unwrap();
        assert!(is_claude_hook_installed(&tmp));

        toggle_claude_settings_hook(&tmp, "C:\\tokencut.exe", false).unwrap();
        assert!(!is_claude_hook_installed(&tmp));
        let final_raw = std::fs::read_to_string(&tmp).unwrap();
        assert!(final_raw.contains("light"));
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("json.tokencut.bak"));
    }
}
