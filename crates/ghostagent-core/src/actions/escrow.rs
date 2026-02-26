use std::sync::LazyLock;

use miden_client::transaction::TransactionRequestBuilder;
use miden_protocol::{Felt, FieldElement};
use miden_protocol::asset::{Asset, FungibleAsset};
use miden_protocol::note::{
    Note, NoteAssets, NoteInputs, NoteMetadata, NoteRecipient, NoteScript, NoteTag,
    NoteType,
};
use miden_protocol::transaction::OutputNote;
use miden_protocol::utils::serde::Deserializable;
use miden_standards::code_builder::CodeBuilder;
use rand::RngCore;

use crate::error::GhostError;
use crate::wallet::GhostWallet;

const ESCROW_MODULE_MASM: &str = include_str!("../../asm/escrow_payment.masm");

const ESCROW_NOTE_SCRIPT: &str = "\
use escrow::payment

begin
    exec.payment::main
end
";

static ESCROW_SCRIPT: LazyLock<NoteScript> = LazyLock::new(|| {
    CodeBuilder::default()
        .with_linked_module("escrow::payment", ESCROW_MODULE_MASM)
        .expect("escrow module should link")
        .compile_note_script(ESCROW_NOTE_SCRIPT)
        .expect("escrow note script should compile")
});

fn compile_escrow_script() -> &'static NoteScript {
    &ESCROW_SCRIPT
}

/// Create an escrow note from the main wallet to the secondary wallet.
/// The note is Private — passed directly in memory, no chain discovery.
pub async fn execute_escrow_create(
    wallet: &mut GhostWallet,
    symbol: &str,
    amount: u64,
) -> Result<String, GhostError> {
    let faucet_id = *wallet.faucets.get(symbol).ok_or_else(|| {
        GhostError::Escrow(format!("unknown token: {symbol}"))
    })?;

    // Generate random response preimage
    let response_word: [Felt; 4] = [
        Felt::new(rand::random::<u64>() >> 1),
        Felt::new(rand::random::<u64>() >> 1),
        Felt::new(rand::random::<u64>() >> 1),
        Felt::new(rand::random::<u64>() >> 1),
    ];

    // Hash the response to get expected hash
    let response_hash = miden_protocol::crypto::hash::rpo::Rpo256::merge(&[
        [Felt::ZERO; 4].into(),
        response_word.into(),
    ]);

    // Get current block height
    let sync_result = wallet.client.sync_state().await?;
    let current_block = sync_result.block_num.as_u32();
    let reclaim_height = current_block + 100;

    let target = wallet.secondary_id;
    let inputs = NoteInputs::new(vec![
        target.suffix(),
        target.prefix().as_felt(),
        Felt::new(reclaim_height as u64),
        Felt::new(0), // timelock_height
        response_hash[0],
        response_hash[1],
        response_hash[2],
        response_hash[3],
    ])
    .map_err(|e| GhostError::Escrow(format!("failed to create note inputs: {e}")))?;

    let mut serial_bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut serial_bytes);
    let serial_num = [
        Felt::new(u64::from_le_bytes(serial_bytes[0..8].try_into().unwrap()) >> 1),
        Felt::new(u64::from_le_bytes(serial_bytes[8..16].try_into().unwrap()) >> 1),
        Felt::new(u64::from_le_bytes(serial_bytes[16..24].try_into().unwrap()) >> 1),
        Felt::new(u64::from_le_bytes(serial_bytes[24..32].try_into().unwrap()) >> 1),
    ];

    let script = compile_escrow_script().clone();
    let recipient = NoteRecipient::new(serial_num.into(), script, inputs);

    let asset = Asset::Fungible(
        FungibleAsset::new(faucet_id, amount)
            .map_err(|e| GhostError::Escrow(format!("invalid asset: {e}")))?,
    );
    let assets = NoteAssets::new(vec![asset])
        .map_err(|e| GhostError::Escrow(format!("failed to create note assets: {e}")))?;

    let tag = NoteTag::from(0u32);
    let metadata = NoteMetadata::new(wallet.main_id, NoteType::Private, tag);
    let note = Note::new(assets, metadata, recipient);

    let tx_request = TransactionRequestBuilder::new()
        .own_output_notes(vec![OutputNote::Full(note.clone())])
        .build()
        .map_err(|e| GhostError::Escrow(format!("failed to build escrow tx: {e:?}")))?;

    let output_note = tx_request
        .expected_output_own_notes()
        .into_iter()
        .next()
        .ok_or_else(|| GhostError::Escrow("no output note in escrow request".into()))?;
    let note_id = output_note.id();

    let tx_id = wallet
        .client
        .submit_new_transaction(wallet.main_id, tx_request)
        .await
        .map_err(|e| GhostError::Escrow(format!("failed to submit escrow tx: {e}")))?;

    tracing::info!(tx_id = %tx_id, note_id = %note_id, amount, symbol, "Escrow note created (Private)");

    // Claim directly — pass the note in memory as unauthenticated input
    let claim_result = claim_escrow_note_direct(wallet, note.clone(), &response_word).await?;

    Ok(format!(
        "ESCROW cycle: create tx {tx_id}, claim {claim_result}"
    ))
}

/// Claim an escrow note directly as unauthenticated input — no chain discovery.
async fn claim_escrow_note_direct(
    wallet: &mut GhostWallet,
    escrow_note: Note,
    response_word: &[Felt; 4],
) -> Result<String, GhostError> {
    let note_id = escrow_note.id();

    // Wait for the creating transaction to be committed on-chain
    let mut synced = false;
    for attempt in 0..12 {
        wallet.client.sync_state().await?;

        let input_notes = wallet
            .client
            .get_input_notes(miden_client::store::NoteFilter::All)
            .await
            .map_err(|e| GhostError::Escrow(format!("failed to query input notes: {e}")))?;

        if input_notes.iter().any(|n| n.id() == note_id) {
            synced = true;
            break;
        }

        tracing::debug!(attempt, %note_id, "Waiting for escrow note to be committed");
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    }

    if !synced {
        return Err(GhostError::Escrow("escrow note not committed after 60s".into()));
    }

    let response: miden_protocol::Word = (*response_word).into();

    // Consume directly as unauthenticated input
    let tx_request = TransactionRequestBuilder::new()
        .input_notes(vec![(escrow_note, Some(response))])
        .build()
        .map_err(|e| GhostError::Escrow(format!("failed to build claim request: {e:?}")))?;

    let tx_id = wallet
        .client
        .submit_new_transaction(wallet.secondary_id, tx_request)
        .await
        .map_err(|e| GhostError::Escrow(format!("failed to submit claim tx: {e:?}")))?;

    tracing::info!(tx_id = %tx_id, note_id = %note_id, "Escrow claimed (Private, unauthenticated input)");
    Ok(tx_id.to_hex())
}

/// Execute an external escrow claim (for the Action::EscrowClaim variant).
pub async fn execute_escrow_claim(
    wallet: &mut GhostWallet,
    note_data_hex: &str,
    response: &[String; 4],
) -> Result<String, GhostError> {
    let note_bytes = hex::decode(note_data_hex)
        .map_err(|e| GhostError::Escrow(format!("invalid hex: {e}")))?;
    let note = Note::read_from_bytes(&note_bytes)
        .map_err(|e| GhostError::Escrow(format!("failed to deserialize note: {e}")))?;

    let response_felts: [Felt; 4] = response
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let v = u64::from_str_radix(h.strip_prefix("0x").unwrap_or(h), 16).map_err(|e| {
                GhostError::InvalidInput(format!("invalid response felt[{i}] '{h}': {e}"))
            })?;
            Ok(Felt::new(v))
        })
        .collect::<Result<Vec<_>, GhostError>>()?
        .try_into()
        .map_err(|_| GhostError::Escrow("response must be exactly 4 felts".into()))?;

    let claim_tx = claim_escrow_note_direct(wallet, note, &response_felts).await?;
    Ok(format!("ESCROW_CLAIM tx: {claim_tx}"))
}
