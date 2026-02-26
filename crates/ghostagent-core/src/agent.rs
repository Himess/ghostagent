use std::collections::HashMap;

use crate::actions;
use crate::brain::{Brain, Decision, RebalanceBrain};
use crate::config::AgentConfig;
use crate::error::GhostError;
use crate::metrics::{Metrics, TickSummary};
use crate::wallet::GhostWallet;

/// Main agent loop: observe → think → act → learn.
pub async fn run_agent(config: AgentConfig, metrics: Metrics) -> Result<(), GhostError> {
    metrics.set_status("initializing wallet");
    tracing::info!("=== GhostAgent Starting ===");

    let mut wallet = GhostWallet::initialize(&config).await?;

    let mut brain = RebalanceBrain::new(
        config.allocations.clone(),
        config.drift_threshold,
        config.max_trade_fraction,
        config.cooldown_ticks,
    );

    metrics.set_status("running");
    tracing::info!("=== Agent Loop Starting ===");

    let max_ticks = if config.max_ticks == 0 { u32::MAX } else { config.max_ticks };

    for tick in 1..=max_ticks {
        tracing::info!(tick, "--- Tick Start ---");

        // OBSERVE: sync state and get portfolios
        if let Err(e) = wallet.client.sync_state().await {
            tracing::warn!(tick, %e, "Failed to sync state, continuing");
        }

        let portfolio = wallet.get_portfolio().await;
        let secondary_portfolio = wallet.get_secondary_portfolio().await;

        // Calculate portfolio percentages for display
        let portfolio_pcts = to_percentages(&portfolio);

        tracing::info!(tick, ?portfolio_pcts, "Portfolio state");

        // THINK: let the brain decide
        let decision = brain.decide(&portfolio, &secondary_portfolio, tick);

        match &decision {
            Decision::Act(action, reason) => {
                tracing::info!(tick, reason, action = action.describe(), "Brain decided to ACT");

                // ACT: execute the action
                let result = actions::execute_action(&mut wallet, action).await;

                match result {
                    Ok(desc) => {
                        tracing::info!(tick, desc, "Action succeeded");
                        brain.memory.record(tick, action, true);
                        metrics.record_tick(TickSummary {
                            tick,
                            decision: reason.clone(),
                            action_desc: Some(desc),
                            success: true,
                            portfolio_pcts: portfolio_pcts.clone(),
                            drift: brain.analyzer.total_drift(&portfolio),
                        });
                    }
                    Err(e) => {
                        tracing::error!(tick, %e, "Action failed");
                        brain.memory.record(tick, action, false);
                        metrics.record_tick(TickSummary {
                            tick,
                            decision: reason.clone(),
                            action_desc: Some(format!("FAILED: {e}")),
                            success: false,
                            portfolio_pcts: portfolio_pcts.clone(),
                            drift: brain.analyzer.total_drift(&portfolio),
                        });
                    }
                }
            }
            Decision::Wait(reason) => {
                tracing::info!(tick, reason, "Brain decided to WAIT");
                metrics.record_tick(TickSummary {
                    tick,
                    decision: reason.clone(),
                    action_desc: None,
                    success: true,
                    portfolio_pcts: portfolio_pcts.clone(),
                    drift: brain.analyzer.total_drift(&portfolio),
                });
            }
        }

        tracing::info!(tick, "--- Tick End ---");

        if tick < max_ticks {
            tokio::time::sleep(std::time::Duration::from_secs(config.interval_secs)).await;
        }
    }

    metrics.set_status("completed");
    tracing::info!("=== GhostAgent Completed ===");
    Ok(())
}

/// Convert balances to percentages.
fn to_percentages(portfolio: &HashMap<String, u64>) -> HashMap<String, f64> {
    let total: u64 = portfolio.values().sum();
    if total == 0 {
        return portfolio.keys().map(|k| (k.clone(), 0.0)).collect();
    }
    let total_f = total as f64;
    portfolio
        .iter()
        .map(|(k, v)| (k.clone(), (*v as f64 / total_f) * 100.0))
        .collect()
}
