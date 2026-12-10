pub mod agent_install;
pub mod compressor;
pub mod mcp_discover;
pub mod proxy;
pub mod store;

pub use agent_install::{
    list_agent_integrations, process_claude_pretool_hook, toggle_agent_integration,
    AgentIntegrationStatus,
};

pub use compressor::{
    compress, decode_command_output, estimate_tokens, CompressionOutcome, ContentKind,
};
pub use mcp_discover::{
    discover_mcp_configs, toggle_mcp_server_wrap, DiscoveredMcpFile, DiscoveredMcpServer,
};
pub use proxy::{build_cross_platform_tokio_command, run_mcp_proxy};
pub use store::{default_db_path, ArchiveEvent, ContextStore, SavingsSummary, SearchHit};
