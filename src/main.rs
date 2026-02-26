use clap::Parser;
use ghostagent_core::agent;
use ghostagent_core::config::{AgentConfig, TokenAllocation};
use ghostagent_core::metrics::Metrics;

#[derive(Parser, Debug)]
#[command(name = "ghostagent", about = "Autonomous private AI agent on Miden")]
struct Cli {
    /// Data directory for wallet state.
    #[arg(long, default_value = "./ghostagent-data")]
    data_dir: String,

    /// Maximum number of ticks (0 = unlimited).
    #[arg(long, default_value_t = 0)]
    max_ticks: u32,

    /// Seconds between ticks.
    #[arg(long, default_value_t = 30)]
    interval: u64,

    /// Drift threshold to trigger rebalancing (0.0–1.0).
    #[arg(long, default_value_t = 0.10)]
    drift_threshold: f64,

    /// Max fraction of a holding to trade per action.
    #[arg(long, default_value_t = 0.25)]
    max_trade_fraction: f64,

    /// Cooldown ticks between same-pair trades.
    #[arg(long, default_value_t = 3)]
    cooldown: u32,

    /// Dashboard HTTP port.
    #[arg(long, default_value_t = 3000)]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    let config = AgentConfig {
        data_dir: cli.data_dir,
        max_ticks: cli.max_ticks,
        interval_secs: cli.interval,
        allocations: vec![
            TokenAllocation { symbol: "GHOST".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "BTC".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "ETH".to_string(), target_pct: 33.3 },
        ],
        drift_threshold: cli.drift_threshold,
        max_trade_fraction: cli.max_trade_fraction,
        cooldown_ticks: cli.cooldown,
        dashboard_port: cli.port,
        initial_mints: vec![
            ("GHOST".to_string(), 15000, 5000),
            ("BTC".to_string(), 5000, 10000),
            ("ETH".to_string(), 5000, 10000),
        ],
    };

    let metrics = Metrics::new();

    // Start the dashboard server
    let dashboard_metrics = metrics.clone();
    let dashboard_port = config.dashboard_port;
    tokio::spawn(async move {
        let router = ghostagent_dashboard::api::build_router(dashboard_metrics);
        let bind_addr = format!("0.0.0.0:{dashboard_port}");
        tracing::info!("Dashboard listening on {bind_addr}");
        let listener = tokio::net::TcpListener::bind(&bind_addr)
            .await
            .expect("failed to bind dashboard");
        axum::serve(listener, router).await.expect("dashboard crashed");
    });

    // Run the agent
    agent::run_agent(config, metrics).await?;

    Ok(())
}
