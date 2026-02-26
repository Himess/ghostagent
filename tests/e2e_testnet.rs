use ghostagent_core::agent;
use ghostagent_core::config::{AgentConfig, TokenAllocation};
use ghostagent_core::metrics::Metrics;

#[tokio::test]
#[ignore] // Requires testnet access + takes several minutes
async fn e2e_agent_5_ticks() {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .try_init()
        .ok();

    let config = AgentConfig {
        data_dir: format!("./test-data-{}", rand::random::<u32>()),
        max_ticks: 5,
        interval_secs: 10,
        allocations: vec![
            TokenAllocation { symbol: "GHOST".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "BTC".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "ETH".to_string(), target_pct: 33.3 },
        ],
        drift_threshold: 0.10,
        max_trade_fraction: 0.25,
        cooldown_ticks: 2,
        dashboard_port: 3001,
        initial_mints: vec![
            ("GHOST".to_string(), 15000, 5000),
            ("BTC".to_string(), 5000, 10000),
            ("ETH".to_string(), 5000, 10000),
        ],
    };

    let metrics = Metrics::new();

    agent::run_agent(config, metrics.clone()).await.expect("agent should complete 5 ticks");

    let status = metrics.get_status();
    assert_eq!(status.current_tick, 5);
    assert!(status.total_actions + status.total_waits > 0);
}
