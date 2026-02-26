use miden_client::transaction::{PaymentNoteDescription, TransactionRequestBuilder};
use miden_protocol::asset::{Asset, FungibleAsset};
use miden_protocol::note::NoteType;

use crate::error::GhostError;
use crate::wallet::{self, GhostWallet};

/// Execute a P2ID private transfer between the agent's two wallets.
pub async fn execute_transfer(
    wallet: &mut GhostWallet,
    symbol: &str,
    amount: u64,
    from_main: bool,
) -> Result<String, GhostError> {
    let faucet_id = *wallet.faucets.get(symbol).ok_or_else(|| {
        GhostError::Transfer(format!("unknown token: {symbol}"))
    })?;

    let (sender_id, receiver_id) = if from_main {
        (wallet.main_id, wallet.secondary_id)
    } else {
        (wallet.secondary_id, wallet.main_id)
    };

    let asset = FungibleAsset::new(faucet_id, amount)
        .map_err(|e| GhostError::Transfer(format!("invalid asset: {e}")))?;

    let payment = PaymentNoteDescription::new(
        vec![Asset::Fungible(asset)],
        sender_id,
        receiver_id,
    );

    let tx_request = TransactionRequestBuilder::new()
        .build_pay_to_id(payment, NoteType::Private, wallet.client.rng())
        .map_err(|e| GhostError::Transfer(format!("failed to build P2ID request: {e}")))?;

    let tx_id = wallet
        .client
        .submit_new_transaction(sender_id, tx_request)
        .await
        .map_err(|e| GhostError::Transfer(format!("failed to submit P2ID tx: {e}")))?;

    let direction = if from_main { "main→secondary" } else { "secondary→main" };
    tracing::info!(tx_id = %tx_id, amount, symbol, direction, "P2ID transfer submitted");

    // Wait for note to settle, then consume at receiver
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    wallet::consume_pending_notes(&mut wallet.client, receiver_id).await?;

    Ok(format!(
        "TRANSFER {amount} {symbol} ({direction}) tx: {tx_id}"
    ))
}
