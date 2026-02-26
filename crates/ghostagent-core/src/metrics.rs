use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;

/// A snapshot of one agent tick.
#[derive(Debug, Clone, Serialize)]
pub struct TickSummary {
    pub tick: u32,
    pub decision: String,
    pub action_desc: Option<String>,
    pub success: bool,
    pub portfolio_pcts: HashMap<String, f64>,
    pub drift: f64,
}

/// Thread-safe metrics shared between the agent loop and the dashboard.
#[derive(Debug, Clone)]
pub struct Metrics {
    inner: Arc<Mutex<MetricsInner>>,
}

#[derive(Debug)]
struct MetricsInner {
    pub current_tick: u32,
    pub total_actions: u32,
    pub total_waits: u32,
    pub total_errors: u32,
    pub history: Vec<TickSummary>,
    pub portfolio_pcts: HashMap<String, f64>,
    pub status: String,
}

/// Serializable status for the dashboard API.
#[derive(Debug, Clone, Serialize)]
pub struct AgentStatus {
    pub current_tick: u32,
    pub total_actions: u32,
    pub total_waits: u32,
    pub total_errors: u32,
    pub portfolio_pcts: HashMap<String, f64>,
    pub status: String,
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(MetricsInner {
                current_tick: 0,
                total_actions: 0,
                total_waits: 0,
                total_errors: 0,
                history: Vec::new(),
                portfolio_pcts: HashMap::new(),
                status: "initializing".to_string(),
            })),
        }
    }

    pub fn set_status(&self, status: &str) {
        if let Ok(mut m) = self.inner.lock() {
            m.status = status.to_string();
        }
    }

    pub fn record_tick(&self, summary: TickSummary) {
        if let Ok(mut m) = self.inner.lock() {
            m.current_tick = summary.tick;
            m.portfolio_pcts = summary.portfolio_pcts.clone();
            if summary.action_desc.is_some() {
                if summary.success {
                    m.total_actions += 1;
                } else {
                    m.total_errors += 1;
                }
            } else {
                m.total_waits += 1;
            }
            m.history.push(summary);
            // Keep last 100 entries
            if m.history.len() > 100 {
                m.history.remove(0);
            }
        }
    }

    pub fn get_status(&self) -> AgentStatus {
        let m = self.inner.lock().expect("metrics lock");
        AgentStatus {
            current_tick: m.current_tick,
            total_actions: m.total_actions,
            total_waits: m.total_waits,
            total_errors: m.total_errors,
            portfolio_pcts: m.portfolio_pcts.clone(),
            status: m.status.clone(),
        }
    }

    pub fn get_history(&self) -> Vec<TickSummary> {
        let m = self.inner.lock().expect("metrics lock");
        m.history.clone()
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}
