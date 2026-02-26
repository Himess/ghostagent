use std::collections::HashMap;
use crate::actions::Action;

/// A record of an action taken by the agent.
#[derive(Debug, Clone)]
pub struct ActionRecord {
    pub tick: u32,
    pub action: Action,
    pub success: bool,
}

/// Ring buffer of recent action outcomes for the brain to learn from.
pub struct ActionMemory {
    records: Vec<ActionRecord>,
    capacity: usize,
    /// pair_key → last tick it was traded
    pair_ticks: HashMap<String, u32>,
}

impl ActionMemory {
    pub fn new(capacity: usize) -> Self {
        Self {
            records: Vec::with_capacity(capacity),
            capacity,
            pair_ticks: HashMap::new(),
        }
    }

    /// Record an action outcome.
    pub fn record(&mut self, tick: u32, action: &Action, success: bool) {
        if self.records.len() >= self.capacity {
            self.records.remove(0);
        }
        self.records.push(ActionRecord {
            tick,
            action: action.clone(),
            success,
        });

        // Track pair cooldowns
        if let Some(pair_key) = action.pair_key() {
            self.pair_ticks.insert(pair_key, tick);
        }
    }

    /// Get the last tick a pair was traded.
    pub fn last_tick_for_pair(&self, pair_key: &str) -> Option<u32> {
        self.pair_ticks.get(pair_key).copied()
    }

    /// Success rate over the last N actions.
    pub fn success_rate(&self, last_n: usize) -> f64 {
        let recent: Vec<&ActionRecord> = self.records.iter().rev().take(last_n).collect();
        if recent.is_empty() {
            return 1.0;
        }
        let successes = recent.iter().filter(|r| r.success).count();
        successes as f64 / recent.len() as f64
    }

    /// Total number of recorded actions.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether memory is empty.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Get all records (for dashboard).
    pub fn records(&self) -> &[ActionRecord] {
        &self.records
    }
}
