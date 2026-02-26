use std::collections::HashMap;

use crate::actions::Action;
use crate::config::TokenAllocation;

/// Analyzes portfolio drift and generates rebalance actions.
pub struct PortfolioAnalyzer {
    pub allocations: Vec<TokenAllocation>,
    pub drift_threshold: f64,
}

impl PortfolioAnalyzer {
    pub fn new(allocations: Vec<TokenAllocation>, drift_threshold: f64) -> Self {
        Self { allocations, drift_threshold }
    }

    /// Calculate total drift = sum(abs(current_pct - target_pct)) / 2.
    /// Returns a value in [0.0, 1.0] where 0 = perfectly balanced.
    pub fn total_drift(&self, portfolio: &HashMap<String, u64>) -> f64 {
        let total: u64 = portfolio.values().sum();
        if total == 0 {
            return 0.0;
        }

        let total_f = total as f64;
        let mut drift_sum = 0.0;

        for alloc in &self.allocations {
            let balance = *portfolio.get(&alloc.symbol).unwrap_or(&0) as f64;
            let current_pct = (balance / total_f) * 100.0;
            drift_sum += (current_pct - alloc.target_pct).abs();
        }

        drift_sum / 200.0 // Divide by 2 and convert from pct to fraction
    }

    /// Per-token drift: positive means overweight, negative means underweight.
    pub fn per_token_drift(&self, portfolio: &HashMap<String, u64>) -> HashMap<String, f64> {
        let total: u64 = portfolio.values().sum();
        let mut drifts = HashMap::new();

        if total == 0 {
            return drifts;
        }

        let total_f = total as f64;
        for alloc in &self.allocations {
            let balance = *portfolio.get(&alloc.symbol).unwrap_or(&0) as f64;
            let current_pct = (balance / total_f) * 100.0;
            drifts.insert(alloc.symbol.clone(), current_pct - alloc.target_pct);
        }

        drifts
    }

    /// Generate SWAP actions to move from overweight to underweight tokens.
    /// Returns candidate actions sorted by impact (largest drift first).
    pub fn rebalance_actions(
        &self,
        portfolio: &HashMap<String, u64>,
        secondary_portfolio: &HashMap<String, u64>,
    ) -> Vec<Action> {
        let drifts = self.per_token_drift(portfolio);
        let total: u64 = portfolio.values().sum();
        if total == 0 {
            return vec![];
        }

        let mut overweight: Vec<(&String, f64)> = drifts
            .iter()
            .filter(|(_, d)| **d > 1.0) // More than 1% overweight
            .map(|(s, d)| (s, *d))
            .collect();
        overweight.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut underweight: Vec<(&String, f64)> = drifts
            .iter()
            .filter(|(_, d)| **d < -1.0) // More than 1% underweight
            .map(|(s, d)| (s, d.abs()))
            .collect();
        underweight.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let mut actions = Vec::new();

        for (over_sym, over_drift) in &overweight {
            for (under_sym, _under_drift) in &underweight {
                // Calculate how much to swap: fraction of overweight balance
                let over_balance = *portfolio.get(*over_sym).unwrap_or(&0);
                let swap_amount = ((over_drift / 100.0) * total as f64 * 0.5) as u64;
                let swap_amount = swap_amount.min(over_balance / 2).max(1);

                // Secondary wallet needs enough of the underweight token
                let secondary_has = *secondary_portfolio.get(*under_sym).unwrap_or(&0);
                if secondary_has < swap_amount {
                    continue;
                }

                actions.push(Action::Swap {
                    offer_symbol: (*over_sym).clone(),
                    offer_amount: swap_amount,
                    request_symbol: (*under_sym).clone(),
                    request_amount: swap_amount, // 1:1 ratio for simplicity
                });
            }
        }

        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_allocations() -> Vec<TokenAllocation> {
        vec![
            TokenAllocation { symbol: "GHOST".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "BTC".to_string(), target_pct: 33.3 },
            TokenAllocation { symbol: "ETH".to_string(), target_pct: 33.3 },
        ]
    }

    #[test]
    fn test_balanced_portfolio_has_zero_drift() {
        let analyzer = PortfolioAnalyzer::new(test_allocations(), 0.10);
        let portfolio = HashMap::from([
            ("GHOST".to_string(), 1000),
            ("BTC".to_string(), 1000),
            ("ETH".to_string(), 1000),
        ]);
        let drift = analyzer.total_drift(&portfolio);
        assert!(drift < 0.01, "drift should be near zero, got {drift}");
    }

    #[test]
    fn test_imbalanced_portfolio_has_drift() {
        let analyzer = PortfolioAnalyzer::new(test_allocations(), 0.10);
        let portfolio = HashMap::from([
            ("GHOST".to_string(), 15000),
            ("BTC".to_string(), 5000),
            ("ETH".to_string(), 5000),
        ]);
        let drift = analyzer.total_drift(&portfolio);
        assert!(drift > 0.10, "drift should be significant, got {drift}");
    }

    #[test]
    fn test_rebalance_actions_generated() {
        let analyzer = PortfolioAnalyzer::new(test_allocations(), 0.10);
        let portfolio = HashMap::from([
            ("GHOST".to_string(), 15000),
            ("BTC".to_string(), 5000),
            ("ETH".to_string(), 5000),
        ]);
        let secondary = HashMap::from([
            ("GHOST".to_string(), 5000),
            ("BTC".to_string(), 10000),
            ("ETH".to_string(), 10000),
        ]);
        let actions = analyzer.rebalance_actions(&portfolio, &secondary);
        assert!(!actions.is_empty(), "should generate rebalance actions");
    }

    #[test]
    fn test_empty_portfolio() {
        let analyzer = PortfolioAnalyzer::new(test_allocations(), 0.10);
        let portfolio = HashMap::new();
        let drift = analyzer.total_drift(&portfolio);
        assert_eq!(drift, 0.0);
    }
}
