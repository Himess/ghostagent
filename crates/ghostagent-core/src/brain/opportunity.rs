use crate::actions::Action;

/// Scans candidate actions and ranks them by opportunity value.
pub struct OpportunityScanner;

impl OpportunityScanner {
    /// Filter and rank actions. Currently passes through sorted by swap amount (largest first).
    pub fn scan(&self, candidates: &[Action]) -> Vec<Action> {
        let mut ranked = candidates.to_vec();
        ranked.sort_by(|a, b| {
            let a_amount = match a {
                Action::Swap { offer_amount, .. } => *offer_amount,
                Action::Transfer { amount, .. } => *amount,
                Action::Mint { amount, .. } => *amount,
                _ => 0,
            };
            let b_amount = match b {
                Action::Swap { offer_amount, .. } => *offer_amount,
                Action::Transfer { amount, .. } => *amount,
                Action::Mint { amount, .. } => *amount,
                _ => 0,
            };
            b_amount.cmp(&a_amount)
        });
        ranked
    }
}
