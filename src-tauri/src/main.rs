#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use clap::{Parser, Subcommand};
use serde::Serialize;
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State,
};
use tokencut_core::{
    build_cross_platform_tokio_command, compress, decode_command_output, default_db_path,
    discover_mcp_configs, list_agent_integrations, process_claude_pretool_hook, run_mcp_proxy,
    toggle_agent_integration, toggle_mcp_server_wrap, AgentIntegrationStatus, ArchiveEvent,
    ContextStore, DiscoveredMcpFile, SavingsSummary, SearchHit,
};

#[derive(Parser)]
#[command(
    name = "tokencut",
    version,
    about = "Zero-dependency Rust MCP proxy & context-slimming gateway that cuts AI coding agent token waste by 85-98%."
)]
struct Cli {
    #[arg(long, default_value_t = 2400)]
    threshold: usize,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    Proxy {
        #[arg(required = true, trailing_var_arg = true)]
        cmd: Vec<String>,
    },
    Exec {
        #[arg(required = true, trailing_var_arg = true)]
        cmd: Vec<String>,
    },
    Search {
        query: String,
        #[arg(short, long, default_value_t = 5)]
        limit: usize,
    },
    Stats,
    Bench,
    HookClaude,
}

#[derive(Debug, Clone, Serialize)]
struct BenchCaseResult {
    name: String,
    original_bytes: usize,
    compressed_bytes: usize,
    saved_percent: f64,
    elapsed_us: u128,
}

#[derive(Debug, Clone, Serialize)]
struct BenchReport {
    cases: Vec<BenchCaseResult>,
    total_original_bytes: usize,
    total_compressed_bytes: usize,
    total_saved_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
struct LabResult {
    kind: String,
    was_compressed: bool,
    original_bytes: usize,
    compressed_bytes: usize,
    saved_ratio: f64,
    output: String,
    chunk_id: i64,
}

struct GuiState {
    store: Mutex<ContextStore>,
}

fn build_bench_report() -> BenchReport {
    let mut build_log = String::new();
    for i in 0..220 {
        build_log.push_str(&format!("   Compiling workspace_crate_{i} v0.4.{}\n", i % 9));
    }
    build_log.push_str("error[E0502]: cannot borrow `state` as mutable because it is also borrowed as immutable\n");
    build_log.push_str("  --> src/engine/scheduler.rs:118:9\n");
    build_log.push_str("test result: FAILED. 48 passed; 1 failed; 0 ignored;\n");

    let json_items: Vec<serde_json::Value> = (0..180)
        .map(|i| {
            serde_json::json!({
                "id": 1000 + i,
                "state": "open",
                "title": format!("Fix memory leak in worker pool #{i}"),
                "body": "Detailed reproduction trace and environment metadata. ".repeat(14),
                "labels": ["bug", "performance", "triage"]
            })
        })
        .collect();
    let json_payload = serde_json::to_string_pretty(&json_items).unwrap();

    let mut diff_text = String::new();
    for f in 0..18 {
        diff_text.push_str(&format!("diff --git a/src/mod_{f}.rs b/src/mod_{f}.rs\n--- a/src/mod_{f}.rs\n+++ b/src/mod_{f}.rs\n@@ -10,12 +10,14 @@\n"));
        for l in 0..24 {
            diff_text.push_str(&format!("+    let metric_{l} = compute_fast_path({l});\n"));
            diff_text.push_str(&format!("-    let old_{l} = legacy_slow_path({l});\n"));
        }
    }

    let mut dup_trace = String::new();
    for _ in 0..85 {
        dup_trace.push_str("WARN retrying connection to 127.0.0.1:6379 (timeout 200ms)\n");
    }
    dup_trace.push_str("Traceback (most recent call last):\n  File \"app/worker.py\", line 92, in run\nConnectionRefusedError: Redis unavailable\n");

    let raw_cases = [
        ("Cargo 构建与测试日志", build_log),
        ("GitHub Issues 大型 JSON (180 条)", json_payload),
        ("多文件 Git Diff (18 个文件)", diff_text),
        ("高频重复告警 + 报错堆栈", dup_trace),
    ];

    let mut cases = Vec::new();
    let mut sum_orig = 0usize;
    let mut sum_comp = 0usize;
    for (name, data) in &raw_cases {
        let t0 = Instant::now();
        let res = compress(data, 400);
        let us = t0.elapsed().as_micros();
        sum_orig += res.original_bytes;
        sum_comp += res.compressed_bytes;
        cases.push(BenchCaseResult {
            name: (*name).to_string(),
            original_bytes: res.original_bytes,
            compressed_bytes: res.compressed_bytes,
            saved_percent: res.saved_ratio * 100.0,
            elapsed_us: us,
        });
    }
    let total_saved_percent = if sum_orig == 0 {
        0.0
    } else {
        ((sum_orig.saturating_sub(sum_comp)) as f64) * 100.0 / (sum_orig as f64)
    };
    BenchReport {
        cases,
        total_original_bytes: sum_orig,
        total_compressed_bytes: sum_comp,
        total_saved_percent,
    }
}

#[tauri::command]
fn gui_get_stats(state: State<'_, GuiState>) -> Result<SavingsSummary, String> {
    state.store.lock().unwrap().get_stats().map_err(|e| e.to_string())
}

#[tauri::command]
fn gui_get_exe_path() -> String {
    if let Ok(cur) = std::env::current_exe() {
        let cli_name = if cfg!(target_os = "windows") {
            "tokencut-cli.exe"
        } else {
            "tokencut-cli"
        };
        let sibling = cur.with_file_name(cli_name);
        if sibling.exists() {
            return sibling.display().to_string();
        }
        return cur.display().to_string();
    }
    "tokencut-cli.exe".into()
}

#[tauri::command]
fn gui_run_bench() -> BenchReport {
    build_bench_report()
}

#[tauri::command]
fn gui_discover_mcp() -> Vec<DiscoveredMcpFile> {
    discover_mcp_configs()
}

#[tauri::command]
fn gui_toggle_mcp_wrap(
    config_path: String,
    server_name: String,
    enable: bool,
) -> Result<bool, String> {
    let exe = gui_get_exe_path();
    toggle_mcp_server_wrap(PathBuf::from(&config_path).as_path(), &server_name, &exe, enable)
}

#[tauri::command]
fn gui_list_agent_integrations() -> Vec<AgentIntegrationStatus> {
    list_agent_integrations()
}

#[tauri::command]
fn gui_toggle_agent_integration(
    agent_id: String,
    enable: bool,
) -> Result<AgentIntegrationStatus, String> {
    let exe = gui_get_exe_path();
    toggle_agent_integration(&agent_id, &exe, enable)
}

#[tauri::command]
fn gui_window_minimize(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        w.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn gui_window_hide(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        w.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(any(target_os = "windows", test))]
fn format_autostart_command(exe_path: &str) -> String {
    format!("\"{exe_path}\" --minimized")
}

fn is_minimized_launch(args: &[String]) -> bool {
    args.len() > 1 && args.iter().skip(1).all(|a| a == "--minimized")
}

#[tauri::command]
fn gui_get_autostart() -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "tokencut",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        Ok(out.status.success())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(false)
    }
}

#[tauri::command]
fn gui_set_autostart(enable: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if enable {
            let exe = gui_get_exe_path();
            let val = format_autostart_command(&exe);
            let out = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "tokencut",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &val,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
            Ok(true)
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "tokencut",
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            Ok(false)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enable;
        Ok(false)
    }
}

#[tauri::command]
fn gui_list_events(state: State<'_, GuiState>, limit: Option<usize>) -> Result<Vec<ArchiveEvent>, String> {
    state
        .store
        .lock()
        .unwrap()
        .list_recent_events(limit.unwrap_or(40))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn gui_search_chunks(
    state: State<'_, GuiState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    state
        .store
        .lock()
        .unwrap()
        .search_chunks(&query, limit.unwrap_or(10))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn gui_read_chunk(state: State<'_, GuiState>, chunk_id: i64) -> Result<String, String> {
    state
        .store
        .lock()
        .unwrap()
        .read_chunk(chunk_id, 0, 8000)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("未找到 chunk #{chunk_id}"))
}

#[tauri::command]
fn gui_compress_text(
    state: State<'_, GuiState>,
    text: String,
    source: String,
) -> Result<LabResult, String> {
    let res = compress(&text, 400);
    let chunk_id = state
        .store
        .lock()
        .unwrap()
        .record_and_store(&source, &text, &res)
        .map_err(|e| e.to_string())?;
    let kind = serde_json::to_string(&res.kind)
        .unwrap_or_else(|_| "plain_text".into())
        .trim_matches('"')
        .to_string();
    Ok(LabResult {
        kind,
        was_compressed: res.was_compressed,
        original_bytes: res.original_bytes,
        compressed_bytes: res.compressed_bytes,
        saved_ratio: res.saved_ratio,
        output: res.output,
        chunk_id,
    })
}

#[tauri::command]
fn gui_clear_archive(state: State<'_, GuiState>) -> Result<(), String> {
    state.store.lock().unwrap().clear_all().map_err(|e| e.to_string())
}

async fn run_command_with_timeout(cmd: &str, args: &[String]) -> Result<(i32, String), String> {
    let mut c = build_cross_platform_tokio_command(cmd, args);
    let fut = c.output();
    let output = tokio::time::timeout(std::time::Duration::from_secs(45), fut)
        .await
        .map_err(|_| "命令执行超时（45秒）".to_string())?
        .map_err(|e| format!("执行命令 '{cmd}' 失败: {e}"))?;

    let mut combined = decode_command_output(&output.stdout);
    let err_str = decode_command_output(&output.stderr);
    if !err_str.trim().is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(&err_str);
    }
    Ok((output.status.code().unwrap_or(0), combined))
}

#[tauri::command]
async fn gui_exec_command(state: State<'_, GuiState>, cmd_line: String) -> Result<LabResult, String> {
    let clean = cmd_line.trim().to_string();
    if clean.is_empty() {
        return Err("请输入要执行的命令".into());
    }
    #[cfg(target_os = "windows")]
    let (exe, args) = ("cmd", vec!["/C".to_string(), clean.clone()]);
    #[cfg(not(target_os = "windows"))]
    let (exe, args) = ("sh", vec!["-c".to_string(), clean.clone()]);

    let (_code, combined) = run_command_with_timeout(exe, &args).await?;
    let res = compress(&combined, 400);
    let chunk_id = state
        .store
        .lock()
        .unwrap()
        .record_and_store(&clean, &combined, &res)
        .map_err(|e| e.to_string())?;
    let kind = serde_json::to_string(&res.kind)
        .unwrap_or_else(|_| "plain_text".into())
        .trim_matches('"')
        .to_string();
    Ok(LabResult {
        kind,
        was_compressed: res.was_compressed,
        original_bytes: res.original_bytes,
        compressed_bytes: res.compressed_bytes,
        saved_ratio: res.saved_ratio,
        output: res.output,
        chunk_id,
    })
}

fn format_bytes(b: usize) -> String {
    if b >= 1024 * 1024 {
        format!("{:.2} MB", (b as f64) / (1024.0 * 1024.0))
    } else if b >= 1024 {
        format!("{:.1} KB", (b as f64) / 1024.0)
    } else {
        format!("{b} B")
    }
}

fn run_cli_mode(cli: Cli, store: ContextStore, db_path: PathBuf) {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async move {
        match cli.command.unwrap() {
            Commands::Proxy { cmd } => {
                let shared = Arc::new(Mutex::new(store));
                match run_mcp_proxy(&cmd[0], &cmd[1..], cli.threshold, shared).await {
                    Ok(code) => std::process::exit(code),
                    Err(e) => {
                        eprintln!("tokencut proxy error: {e}");
                        std::process::exit(1);
                    }
                }
            }
            Commands::Exec { cmd } => {
                match run_command_with_timeout(&cmd[0], &cmd[1..]).await {
                    Ok((code, combined)) => {
                        let res = compress(&combined, cli.threshold);
                        let _ = store.record_and_store(&cmd.join(" "), &combined, &res);
                        println!("{}", res.output);
                        std::process::exit(code);
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                }
            }
            Commands::Search { query, limit } => {
                if let Ok(hits) = store.search_chunks(&query, limit) {
                    for h in hits {
                        println!("=== chunk #{} ({}) ===\n{}\n", h.chunk_id, h.source, h.snippet);
                    }
                }
            }
            Commands::Stats => {
                if let Ok(s) = store.get_stats() {
                    println!("tokencut Savings Ledger ({})", db_path.display());
                    println!("  Intercepted payloads : {}", s.total_events);
                    println!("  Context saved        : {:.1}% (~{} tokens)", s.saved_ratio * 100.0, s.saved_tokens);
                    println!("  Estimated USD saved  : ${:.4}", s.estimated_usd_saved);
                }
            }
            Commands::Bench => {
                let r = build_bench_report();
                for c in r.cases {
                    println!(
                        "{} | {} -> {} ({:.1}%, {} us)",
                        c.name,
                        format_bytes(c.original_bytes),
                        format_bytes(c.compressed_bytes),
                        c.saved_percent,
                        c.elapsed_us
                    );
                }
                println!("Total saved: {:.1}%", r.total_saved_percent);
            }
            Commands::HookClaude => {
                use std::io::Read;
                let mut input = String::new();
                let _ = std::io::stdin().read_to_string(&mut input);
                let exe = gui_get_exe_path();
                if let Some(out) = process_claude_pretool_hook(&input, &exe) {
                    println!("{out}");
                }
            }
        }
    });
}

fn main() {
    let db_path = default_db_path();
    let store = ContextStore::open(&db_path).expect("failed to open tokencut sqlite store");
    let raw_args: Vec<String> = std::env::args().collect();
    let start_minimized = is_minimized_launch(&raw_args);

    // 若携带 CLI 子命令参数（如 `tokencut proxy -- ...`），走纯 stdio/CLI 模式，不弹桌面窗口
    if raw_args.len() > 1 && !start_minimized {
        #[cfg(target_os = "windows")]
        unsafe {
            extern "system" {
                fn AttachConsole(dwProcessId: u32) -> i32;
            }
            const ATTACH_PARENT_PROCESS: u32 = 0xFFFFFFFF;
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
        let cli = Cli::parse();
        if cli.command.is_some() {
            run_cli_mode(cli, store, db_path);
            return;
        }
    }

    // 无参数启动（或 --minimized 开机静默启动）：打开带专属图标与系统托盘的 Windows 桌面应用
    tauri::Builder::default()
        .manage(GuiState {
            store: Mutex::new(store),
        })
        .setup(move |app| {
            if start_minimized {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }

            let show_item = MenuItemBuilder::with_id("show", "显示 tokencut 主窗口").build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "退出").build(app)?;
            let menu = MenuBuilder::new(app).items(&[&show_item, &quit_item]).build()?;

            let mut tray = TrayIconBuilder::new().menu(&menu);
            if let Some(icon) = app.default_window_icon().cloned() {
                tray = tray.icon(icon);
            }
            let _ = tray
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .build(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            gui_get_stats,
            gui_get_exe_path,
            gui_window_minimize,
            gui_window_hide,
            gui_get_autostart,
            gui_set_autostart,
            gui_run_bench,
            gui_discover_mcp,
            gui_toggle_mcp_wrap,
            gui_list_agent_integrations,
            gui_toggle_agent_integration,
            gui_list_events,
            gui_search_chunks,
            gui_read_chunk,
            gui_compress_text,
            gui_exec_command,
            gui_clear_archive,
        ])
        .run(tauri::generate_context!())
        .expect("error running tokencut desktop application");
}

#[cfg(test)]
mod tests {
    use super::{format_autostart_command, is_minimized_launch};

    #[test]
    fn autostart_command_quotes_exe_and_passes_minimized_flag() {
        let cmd = format_autostart_command(r"C:\Program Files\tokencut\tokencut.exe");
        assert_eq!(cmd, r#""C:\Program Files\tokencut\tokencut.exe" --minimized"#);
    }

    #[test]
    fn minimized_launch_only_triggers_when_only_minimized_flag_passed() {
        assert!(!is_minimized_launch(&["tokencut.exe".into()]));
        assert!(is_minimized_launch(&["tokencut.exe".into(), "--minimized".into()]));
        assert!(!is_minimized_launch(&["tokencut.exe".into(), "proxy".into()]));
    }
}
