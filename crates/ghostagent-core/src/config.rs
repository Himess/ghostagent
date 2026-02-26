use serde::{Deserialize, Serialize};

/// Target portfolio allocation for a single token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenAllocation {
    pub symbol: String,
    pub target_pct: f64,
}

/// Agent configuration — can be loaded from CLI args or a config file.
#[derive(Debug, Clone)]
pub struct AgentConfig {
    /// Directory for wallet data (sqlite, keystore).
    pub data_dir: String,
    /// Maximum number of ticks before the agent stops (0 = unlimited).
    pub max_ticks: u32,
    /// Seconds between each agent tick.
    pub interval_secs: u64,
    /// Target portfolio allocations.
    pub allocations: Vec<TokenAllocation>,
    /// Drift threshold (0.0–1.0) before rebalancing triggers.
    pub drift_threshold: f64,
    /// Maximum fraction of a holding to trade in one action (0.0–1.0).
    pub max_trade_fraction: f64,
    /// Minimum ticks between actions on the same token pair.
    pub cooldown_ticks: u32,
    /// Dashboard HTTP port.
    pub dashboard_port: u16,
    /// Initial mint amounts per token: (symbol, main_wallet_amount, secondary_wallet_amount).
    pub initial_mints: Vec<(String, u64, u64)>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            data_dir: "./ghostagent-data".to_string(),
            max_ticks: 0,
            interval_secs: 30,
            allocations: vec![
                TokenAllocation { symbol: "GHOST".to_string(), target_pct: 33.3 },
                TokenAllocation { symbol: "BTC".to_string(), target_pct: 33.3 },
                TokenAllocation { symbol: "ETH".to_string(), target_pct: 33.3 },
            ],
            drift_threshold: 0.10,
            max_trade_fraction: 0.25,
            cooldown_ticks: 3,
            dashboard_port: 3000,
            initial_mints: vec![
                ("GHOST".to_string(), 15000, 5000),
                ("BTC".to_string(), 5000, 10000),
                ("ETH".to_string(), 5000, 10000),
            ],
        }
    }
}
