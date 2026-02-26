use crate::actions::Action;
use crate::brain::memory::ActionMemory;

/// Manages risk constraints: trade size limits, cooldowns, budget.
pub struct RiskManager {
    /// Maximum fraction of a holding to trade in one action (0.0–1.0).
    pub max_trade_fraction: f64,
    /// Minimum ticks between trades involving the same token pair.
    pub cooldown_ticks: u32,
}

impl RiskManager {
    pub fn new(max_trade_fraction: f64, cooldown_ticks: u32) -> Self {
        Self { max_trade_fraction, cooldown_ticks }
    }

    /// Check if an action is allowed given current risk constraints.
    pub fn is_allowed(&self, action: &Action, current_tick: u32, memory: &ActionMemory) -> bool {
        match action {
            Action::Swap { offer_symbol, request_symbol, .. } => {
                // Check cooldown: has this pair been traded recently?
                let pair_key = format!("{offer_symbol}-{request_symbol}");
                if let Some(last_tick) = memory.last_tick_for_pair(&pair_key) {
                    if current_tick.saturating_sub(last_tick) < self.cooldown_ticks {
                        tracing::debug!(pair = pair_key, last_tick, current_tick, "Cooldown active");
                        return false;
                    }
                }
                true
            }
            Action::Transfer { .. } => true,
            Action::EscrowCreate { .. } | Action::EscrowClaim { .. } => true,
            Action::Mint { .. } => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cooldown_blocks_recent_trade() {
        let risk = RiskManager::new(0.25, 3);
        let mut memory = ActionMemory::new(16);

        let action = Action::Swap {
            offer_symbol: "GHOST".to_string(),
            offer_amount: 100,
            request_symbol: "BTC".to_string(),
            request_amount: 100,
        };

        assert!(risk.is_allowed(&action, 1, &memory));

        memory.record(1, &action, true);

        // Should be blocked for 3 ticks
        assert!(!risk.is_allowed(&action, 2, &memory));
        assert!(!risk.is_allowed(&action, 3, &memory));
        assert!(risk.is_allowed(&action, 4, &memory));
    }
}
