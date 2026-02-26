pub mod swap;
pub mod transfer;
pub mod escrow;
pub mod mint;

use serde::{Deserialize, Serialize};

use crate::error::GhostError;
use crate::wallet::GhostWallet;

/// All possible actions the agent can take.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Action {
    Swap {
        offer_symbol: String,
        offer_amount: u64,
        request_symbol: String,
        request_amount: u64,
    },
    Transfer {
        symbol: String,
        amount: u64,
        from_main: bool, // true = main→secondary, false = secondary→main
    },
    EscrowCreate {
        symbol: String,
        amount: u64,
    },
    EscrowClaim {
        note_data_hex: String,
        response: [String; 4],
    },
    Mint {
        symbol: String,
        amount: u64,
        to_main: bool,
    },
}

impl Action {
    /// Return a pair key for cooldown tracking (if applicable).
    pub fn pair_key(&self) -> Option<String> {
        match self {
            Action::Swap { offer_symbol, request_symbol, .. } => {
                Some(format!("{offer_symbol}-{request_symbol}"))
            }
            _ => None,
        }
    }

    /// Human-readable description of this action.
    pub fn describe(&self) -> String {
        match self {
            Action::Swap { offer_symbol, offer_amount, request_symbol, request_amount } => {
                format!("SWAP {offer_amount} {offer_symbol} → {request_amount} {request_symbol}")
            }
            Action::Transfer { symbol, amount, from_main } => {
                let dir = if *from_main { "main→secondary" } else { "secondary→main" };
                format!("TRANSFER {amount} {symbol} ({dir})")
            }
            Action::EscrowCreate { symbol, amount } => {
                format!("ESCROW_CREATE {amount} {symbol}")
            }
            Action::EscrowClaim { .. } => "ESCROW_CLAIM".to_string(),
            Action::Mint { symbol, amount, to_main } => {
                let target = if *to_main { "main" } else { "secondary" };
                format!("MINT {amount} {symbol} → {target}")
            }
        }
    }
}

/// Execute an action against the wallet. Returns Ok(description) on success.
pub async fn execute_action(
    wallet: &mut GhostWallet,
    action: &Action,
) -> Result<String, GhostError> {
    match action {
        Action::Swap { offer_symbol, offer_amount, request_symbol, request_amount } => {
            swap::execute_swap(
                wallet,
                offer_symbol,
                *offer_amount,
                request_symbol,
                *request_amount,
            )
            .await
        }
        Action::Transfer { symbol, amount, from_main } => {
            transfer::execute_transfer(wallet, symbol, *amount, *from_main).await
        }
        Action::EscrowCreate { symbol, amount } => {
            escrow::execute_escrow_create(wallet, symbol, *amount).await
        }
        Action::EscrowClaim { note_data_hex, response } => {
            escrow::execute_escrow_claim(wallet, note_data_hex, response).await
        }
        Action::Mint { symbol, amount, to_main } => {
            mint::execute_mint(wallet, symbol, *amount, *to_main).await
        }
    }
}
