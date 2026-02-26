use miden_client::transaction::{SwapTransactionData, TransactionRequestBuilder};
use miden_protocol::asset::{Asset, FungibleAsset};
use miden_protocol::note::NoteType;
use crate::error::GhostError;
use crate::wallet::GhostWallet;

/// Execute a SWAP: main wallet offers tokens, secondary wallet consumes the SWAP note.
/// Both SWAP and payback notes are Private — no chain discovery needed since the agent
/// controls both wallets and passes the note directly in memory.
pub async fn execute_swap(
    wallet: &mut GhostWallet,
    offer_symbol: &str,
    offer_amount: u64,
    request_symbol: &str,
    request_amount: u64,
) -> Result<String, GhostError> {
    let offered_faucet = *wallet.faucets.get(offer_symbol).ok_or_else(|| {
        GhostError::Swap(format!("unknown token: {offer_symbol}"))
    })?;
    let requested_faucet = *wallet.faucets.get(request_symbol).ok_or_else(|| {
        GhostError::Swap(format!("unknown token: {request_symbol}"))
    })?;

    let offered_asset = Asset::Fungible(
        FungibleAsset::new(offered_faucet, offer_amount)
            .map_err(|e| GhostError::Swap(format!("invalid offered asset: {e}")))?,
    );
    let requested_asset = Asset::Fungible(
        FungibleAsset::new(requested_faucet, request_amount)
            .map_err(|e| GhostError::Swap(format!("invalid requested asset: {e}")))?,
    );

    let swap_data = SwapTransactionData::new(wallet.main_id, offered_asset, requested_asset);

    let tx_request = TransactionRequestBuilder::new()
        .build_swap(
            &swap_data,
            NoteType::Private, // SWAP note: Private — passed in memory
            NoteType::Private, // Payback note: Private
            wallet.client.rng(),
        )
        .map_err(|e| GhostError::Swap(format!("failed to build swap request: {e}")))?;

    // Extract the full SWAP Note object before submission
    let swap_note = tx_request
        .expected_output_own_notes()
        .into_iter()
        .next()
        .ok_or_else(|| GhostError::Swap("no output note in SWAP request".into()))?;
    let swap_note_clone = swap_note.clone();

    let tx_id = wallet
        .client
        .submit_new_transaction(wallet.main_id, tx_request)
        .await
        .map_err(|e| GhostError::Swap(format!("failed to submit swap tx: {e}")))?;

    tracing::info!(
        tx_id = %tx_id,
        offer = format!("{offer_amount} {offer_symbol}"),
        request = format!("{request_amount} {request_symbol}"),
        "SWAP offer created (Private)"
    );

    // Consume directly — pass the note as unauthenticated input (no chain import)
    let consume_tx = consume_swap_note_direct(wallet, swap_note_clone).await?;

    Ok(format!(
        "SWAP complete: {offer_amount} {offer_symbol} → {request_amount} {request_symbol} (create: {tx_id}, consume: {consume_tx})"
    ))
}

/// Consume a SWAP note directly as unauthenticated input — no chain discovery needed.
/// The note object is passed in memory from the creation step.
async fn consume_swap_note_direct(
    wallet: &mut GhostWallet,
    swap_note: miden_protocol::note::Note,
) -> Result<String, GhostError> {
    let note_id = swap_note.id();

    // Wait for the creating transaction to be committed on-chain
    let mut synced = false;
    for attempt in 0..12 {
        wallet.client.sync_state().await?;

        // Check if the note is now in the store (committed)
        let input_notes = wallet
            .client
            .get_input_notes(miden_client::store::NoteFilter::All)
            .await
            .map_err(|e| GhostError::Swap(format!("failed to query input notes: {e}")))?;

        if input_notes.iter().any(|n| n.id() == note_id) {
            synced = true;
            break;
        }

        tracing::debug!(attempt, %note_id, "Waiting for SWAP note to be committed");
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }

    if !synced {
        return Err(GhostError::Swap("SWAP note not committed after 60s".into()));
    }

    // Consume the note as unauthenticated input
    let tx_request = TransactionRequestBuilder::new()
        .input_notes(vec![(swap_note, None)])
        .build()
        .map_err(|e| GhostError::Swap(format!("failed to build consume request: {e:?}")))?;

    let tx_id = wallet
        .client
        .submit_new_transaction(wallet.secondary_id, tx_request)
        .await
        .map_err(|e| GhostError::Swap(format!("failed to submit consume tx: {e:?}")))?;

    tracing::info!(tx_id = %tx_id, note_id = %note_id, "SWAP note consumed (Private, unauthenticated input)");
    Ok(tx_id.to_hex())
}
