use crate::error::GhostError;
use crate::wallet::{self, GhostWallet};

/// Mint tokens from a deployed faucet to one of the agent's wallets.
pub async fn execute_mint(
    ghost: &mut GhostWallet,
    symbol: &str,
    amount: u64,
    to_main: bool,
) -> Result<String, GhostError> {
    let faucet_id = *ghost.faucets.get(symbol).ok_or_else(|| {
        GhostError::Mint(format!("unknown token: {symbol}"))
    })?;

    let target_id = if to_main { ghost.main_id } else { ghost.secondary_id };

    let tx_id = wallet::mint_tokens(&mut ghost.client, faucet_id, target_id, amount).await?;

    // Wait and consume
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    wallet::consume_pending_notes(&mut ghost.client, target_id).await?;

    let target_label = if to_main { "main" } else { "secondary" };
    Ok(format!("MINT {amount} {symbol} → {target_label} tx: {tx_id}"))
}
