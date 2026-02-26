pub mod portfolio;
pub mod opportunity;
pub mod risk;
pub mod memory;

use crate::actions::Action;

/// The result of a brain decision.
#[derive(Debug, Clone)]
pub enum Decision {
    /// Execute this action.
    Act(Action, String),
    /// Do nothing this tick, with a reason.
    Wait(String),
}

/// Trait for pluggable decision engines.
pub trait Brain {
    fn decide(
        &mut self,
        portfolio: &std::collections::HashMap<String, u64>,
        secondary_portfolio: &std::collections::HashMap<String, u64>,
        tick: u32,
    ) -> Decision;
}

/// Rule-based rebalancing brain.
pub struct RebalanceBrain {
    pub analyzer: portfolio::PortfolioAnalyzer,
    pub scanner: opportunity::OpportunityScanner,
    pub risk: risk::RiskManager,
    pub memory: memory::ActionMemory,
}

impl RebalanceBrain {
    pub fn new(
        allocations: Vec<crate::config::TokenAllocation>,
        drift_threshold: f64,
        max_trade_fraction: f64,
        cooldown_ticks: u32,
    ) -> Self {
        Self {
            analyzer: portfolio::PortfolioAnalyzer::new(allocations, drift_threshold),
            scanner: opportunity::OpportunityScanner,
            risk: risk::RiskManager::new(max_trade_fraction, cooldown_ticks),
            memory: memory::ActionMemory::new(64),
        }
    }
}

impl Brain for RebalanceBrain {
    fn decide(
        &mut self,
        portfolio: &std::collections::HashMap<String, u64>,
        secondary_portfolio: &std::collections::HashMap<String, u64>,
        tick: u32,
    ) -> Decision {
        // 1. Analyze drift
        let drift = self.analyzer.total_drift(portfolio);
        tracing::info!(drift = format!("{drift:.4}"), threshold = format!("{:.4}", self.analyzer.drift_threshold), "Portfolio drift");

        if drift < self.analyzer.drift_threshold {
            return Decision::Wait(format!("drift {drift:.4} below threshold {:.4}", self.analyzer.drift_threshold));
        }

        // 2. Find rebalance actions
        let candidates = self.analyzer.rebalance_actions(portfolio, secondary_portfolio);
        if candidates.is_empty() {
            return Decision::Wait("no rebalance actions needed".to_string());
        }

        // 3. Scan for best opportunity after risk filtering
        let opportunities = self.scanner.scan(&candidates);
        for action in &opportunities {
            if self.risk.is_allowed(action, tick, &self.memory) {
                let reason = format!("drift {drift:.4} — executing rebalance");
                return Decision::Act(action.clone(), reason);
            }
        }

        Decision::Wait("all candidates blocked by risk manager".to_string())
    }
}
