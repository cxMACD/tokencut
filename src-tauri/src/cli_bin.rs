use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use clap::{Parser, Subcommand};
use tokencut_core::{
    build_cross_platform_tokio_command, compress, decode_command_output, default_db_path,
    process_claude_pretool_hook, run_mcp_proxy, ContextStore,
};

#[derive(Parser)]
#[command(
    name = "tokencut-cli",
    version,
    about = "Ultra-fast zero-dependency CLI & MCP Proxy for tokencut."
)]
struct Cli {
    #[arg(long, default_value_t = 2400)]
    threshold: usize,

    #[command(subcommand)]
    command: Commands,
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
    HookClaude,
}

fn self_exe() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "tokencut-cli".into())
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let db_path: PathBuf = default_db_path();
    let store = ContextStore::open(&db_path).expect("failed to open tokencut sqlite store");

    match cli.command {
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
            let mut c = build_cross_platform_tokio_command(&cmd[0], &cmd[1..]);
            let output = match tokio::time::timeout(std::time::Duration::from_secs(45), c.output()).await {
                Ok(Ok(o)) => o,
                Ok(Err(e)) => {
                    eprintln!("Failed to execute '{}': {e}", cmd[0]);
                    std::process::exit(1);
                }
                Err(_) => {
                    eprintln!("Command timed out after 45s");
                    std::process::exit(124);
                }
            };
            let mut combined = decode_command_output(&output.stdout);
            let err_str = decode_command_output(&output.stderr);
            if !err_str.trim().is_empty() {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(&err_str);
            }
            let res = compress(&combined, cli.threshold);
            let _ = store.record_and_store(&cmd.join(" "), &combined, &res);
            println!("{}", res.output);
            std::process::exit(output.status.code().unwrap_or(0));
        }
        Commands::Search { query, limit } => match store.search_chunks(&query, limit) {
            Ok(hits) if hits.is_empty() => println!("No matches found for '{query}'."),
            Ok(hits) => {
                for h in hits {
                    println!("=== chunk #{} ({}) ===\n{}\n", h.chunk_id, h.source, h.snippet);
                }
            }
            Err(e) => {
                eprintln!("Search failed: {e}");
                std::process::exit(1);
            }
        },
        Commands::Stats => match store.get_stats() {
            Ok(s) => {
                println!("tokencut Savings Ledger ({})", db_path.display());
                println!("  Intercepted payloads : {}", s.total_events);
                println!("  Context saved        : {:.1}% (~{} tokens)", s.saved_ratio * 100.0, s.saved_tokens);
                println!("  Estimated USD saved  : ${:.4}", s.estimated_usd_saved);
            }
            Err(e) => {
                eprintln!("Stats failed: {e}");
                std::process::exit(1);
            }
        },
        Commands::HookClaude => {
            use std::io::Read;
            let mut input = String::new();
            let _ = std::io::stdin().read_to_string(&mut input);
            let exe = self_exe();
            if let Some(out) = process_claude_pretool_hook(&input, &exe) {
                println!("{out}");
            }
        }
    }
}
