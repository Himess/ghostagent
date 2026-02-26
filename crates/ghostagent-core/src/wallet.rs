use std::collections::HashMap;
use std::sync::Arc;

use miden_client::Client;
use miden_client::builder::ClientBuilder;
use miden_client::keystore::FilesystemKeyStore;
use miden_client::rpc::Endpoint;
use miden_client::store::NoteFilter;
use miden_client::transaction::TransactionRequestBuilder;
use miden_client_sqlite_store::SqliteStore;
use miden_protocol::Felt;
use miden_protocol::account::auth::AuthSecretKey;
use miden_protocol::account::{AccountBuilder, AccountId, AccountStorageMode, AccountType};
use miden_protocol::asset::FungibleAsset;
use miden_protocol::note::{Note, NoteType};
use miden_standards::account::auth::AuthFalcon512Rpo;
use miden_standards::account::faucets::BasicFungibleFaucet;
use miden_standards::account::wallets::BasicWallet;
use rand::RngCore;

use crate::config::AgentConfig;
use crate::error::GhostError;

/// Core wallet manager: holds the Miden client, two wallets, and deployed faucets.
pub struct GhostWallet {
    pub client: Client<FilesystemKeyStore>,
    pub main_id: AccountId,
    pub secondary_id: AccountId,
    /// symbol → faucet AccountId
    pub faucets: HashMap<String, AccountId>,
    pub data_dir: String,
}

/// Build a `Client<FilesystemKeyStore>` pointing at the Miden testnet.
pub async fn build_client(data_dir: &str) -> Result<Client<FilesystemKeyStore>, GhostError> {
    std::fs::create_dir_all(data_dir).map_err(|e| {
        GhostError::MidenClient(format!("failed to create data dir {data_dir}: {e}"))
    })?;

    let store_path = format!("{data_dir}/store.sqlite3");
    let keystore_path = format!("{data_dir}/keystore");

    std::fs::create_dir_all(&keystore_path).map_err(|e| {
        GhostError::MidenClient(format!("failed to create keystore dir: {e}"))
    })?;

    let sqlite_store = SqliteStore::new(store_path.as_str().try_into().map_err(|e| {
        GhostError::MidenClient(format!("invalid store path: {e}"))
    })?)
    .await
    .map_err(|e| GhostError::MidenClient(format!("failed to open SQLite store: {e}")))?;

    let endpoint = Endpoint::testnet();

    let client = ClientBuilder::new()
        .grpc_client(&endpoint, Some(10_000))
        .store(Arc::new(sqlite_store))
        .filesystem_keystore(&keystore_path)
        .build()
        .await?;

    Ok(client)
}

/// Create a new BasicWallet account (public, updatable).
pub async fn create_wallet(
    client: &mut Client<FilesystemKeyStore>,
    keystore_path: &str,
) -> Result<AccountId, GhostError> {
    let mut seed = [0u8; 32];
    rand::rng().fill_bytes(&mut seed);

    let auth_secret_key = AuthSecretKey::new_falcon512_rpo();
    let public_key = auth_secret_key.public_key();
    let pub_key_commitment = public_key.to_commitment();

    let auth_component = AuthFalcon512Rpo::new(pub_key_commitment);
    let wallet_component = BasicWallet;

    let account = AccountBuilder::new(seed)
        .account_type(AccountType::RegularAccountUpdatableCode)
        .storage_mode(AccountStorageMode::Public)
        .with_component(wallet_component)
        .with_auth_component(auth_component)
        .build()
        .map_err(|e| GhostError::Wallet(format!("failed to build wallet: {e}")))?;

    let account_id = account.id();

    let keystore = FilesystemKeyStore::new(keystore_path.into())
        .map_err(|e| GhostError::Wallet(format!("failed to open keystore: {e}")))?;
    keystore
        .add_key(&auth_secret_key)
        .map_err(|e| GhostError::Wallet(format!("failed to store key: {e}")))?;

    client
        .add_account(&account, false)
        .await
        .map_err(|e| GhostError::Wallet(format!("failed to add wallet account: {e}")))?;

    tracing::info!(account_id = %account_id.to_hex(), "Wallet created");
    Ok(account_id)
}

/// Deploy a new fungible faucet account.
pub async fn deploy_faucet(
    client: &mut Client<FilesystemKeyStore>,
    symbol: &str,
    decimals: u8,
    max_supply: u64,
    keystore_path: &str,
) -> Result<AccountId, GhostError> {
    let mut seed = [0u8; 32];
    rand::rng().fill_bytes(&mut seed);

    let auth_secret_key = AuthSecretKey::new_falcon512_rpo();
    let public_key = auth_secret_key.public_key();
    let pub_key_commitment = public_key.to_commitment();

    let token_symbol = miden_protocol::asset::TokenSymbol::new(symbol).map_err(|e| {
        GhostError::Faucet(format!("invalid token symbol '{symbol}': {e}"))
    })?;

    let faucet_component =
        BasicFungibleFaucet::new(token_symbol, decimals, Felt::new(max_supply)).map_err(|e| {
            GhostError::Faucet(format!("failed to create BasicFungibleFaucet: {e}"))
        })?;

    let auth_component = AuthFalcon512Rpo::new(pub_key_commitment);

    let account = AccountBuilder::new(seed)
        .account_type(AccountType::FungibleFaucet)
        .storage_mode(AccountStorageMode::Public)
        .with_component(faucet_component)
        .with_auth_component(auth_component)
        .build()
        .map_err(|e| GhostError::Faucet(format!("failed to build faucet account: {e}")))?;

    let faucet_id = account.id();

    let keystore = FilesystemKeyStore::new(keystore_path.into())
        .map_err(|e| GhostError::Faucet(format!("failed to open keystore: {e}")))?;
    keystore
        .add_key(&auth_secret_key)
        .map_err(|e| GhostError::Faucet(format!("failed to store key: {e}")))?;

    client
        .add_account(&account, false)
        .await
        .map_err(|e| GhostError::Faucet(format!("failed to add faucet account: {e}")))?;

    tracing::info!(faucet_id = %faucet_id.to_hex(), symbol, "Faucet deployed");
    Ok(faucet_id)
}

/// Mint fungible tokens from a deployed faucet to a target account.
pub async fn mint_tokens(
    client: &mut Client<FilesystemKeyStore>,
    faucet_id: AccountId,
    target_id: AccountId,
    amount: u64,
) -> Result<String, GhostError> {
    let asset = FungibleAsset::new(faucet_id, amount)
        .map_err(|e| GhostError::Mint(format!("invalid asset: {e}")))?;

    let tx_request = TransactionRequestBuilder::new()
        .build_mint_fungible_asset(asset, target_id, NoteType::Public, client.rng())
        .map_err(|e| GhostError::Mint(format!("failed to build mint request: {e}")))?;

    let tx_id = client
        .submit_new_transaction(faucet_id, tx_request)
        .await
        .map_err(|e| GhostError::Mint(format!("failed to submit mint tx: {e}")))?;

    tracing::info!(
        tx_id = %tx_id,
        faucet = %faucet_id.to_hex(),
        target = %target_id.to_hex(),
        amount,
        "Tokens minted"
    );

    Ok(tx_id.to_hex())
}

/// Consume all committed input notes for a given account.
/// Notes are consumed one-by-one: if a note is not consumable by this account, it is skipped.
pub async fn consume_pending_notes(
    client: &mut Client<FilesystemKeyStore>,
    account_id: AccountId,
) -> Result<u32, GhostError> {
    client.sync_state().await?;

    let input_notes = client
        .get_input_notes(NoteFilter::Committed)
        .await
        .map_err(|e| GhostError::Wallet(format!("failed to query input notes: {e}")))?;

    if input_notes.is_empty() {
        return Ok(0);
    }

    let notes: Vec<Note> = input_notes
        .into_iter()
        .filter_map(|record| {
            let note: Result<Note, _> = record.try_into();
            note.ok()
        })
        .collect();

    if notes.is_empty() {
        return Ok(0);
    }

    // Try consuming each note individually — skip notes not meant for this account
    let mut consumed = 0u32;
    for note in notes {
        let note_id = note.id();
        let tx_request = match TransactionRequestBuilder::new()
            .input_notes(vec![(note, None)])
            .build()
        {
            Ok(req) => req,
            Err(e) => {
                tracing::debug!(note_id = %note_id, %e, "Skipping note (build failed)");
                continue;
            }
        };

        match client.submit_new_transaction(account_id, tx_request).await {
            Ok(_) => {
                consumed += 1;
                tracing::debug!(note_id = %note_id, account = %account_id.to_hex(), "Note consumed");
            }
            Err(e) => {
                tracing::debug!(note_id = %note_id, %e, "Skipping note (not for this account)");
            }
        }
    }

    if consumed > 0 {
        tracing::info!(account = %account_id.to_hex(), consumed, "Consumed pending notes");
    }
    Ok(consumed)
}

/// Query the balance of a specific faucet token for an account.
pub async fn get_balance(
    client: &Client<FilesystemKeyStore>,
    account_id: AccountId,
    faucet_id: AccountId,
) -> Result<u64, GhostError> {
    let record = client
        .get_account(account_id)
        .await
        .map_err(|e| GhostError::Wallet(format!("failed to get account: {e}")))?;

    let balance = match record {
        Some(rec) => {
            match rec.account_data() {
                miden_client::store::AccountRecordData::Full(account) => {
                    account.vault().get_balance(faucet_id).unwrap_or(0)
                }
                miden_client::store::AccountRecordData::Partial(_) => 0,
            }
        }
        None => 0,
    };

    Ok(balance)
}

impl GhostWallet {
    /// Initialize the full wallet setup: 2 wallets, 3 faucets, initial token mints.
    pub async fn initialize(config: &AgentConfig) -> Result<Self, GhostError> {
        let data_dir = &config.data_dir;
        let keystore_path = format!("{data_dir}/keystore");

        tracing::info!("Building Miden client...");
        let mut client = build_client(data_dir).await?;

        tracing::info!("Creating main wallet...");
        let main_id = create_wallet(&mut client, &keystore_path).await?;

        tracing::info!("Creating secondary wallet...");
        let secondary_id = create_wallet(&mut client, &keystore_path).await?;

        let mut faucets = HashMap::new();

        // Deploy faucets for each token in the allocations
        let symbols: Vec<String> = config.allocations.iter().map(|a| a.symbol.clone()).collect();
        for symbol in &symbols {
            tracing::info!(symbol, "Deploying faucet...");
            let faucet_id = deploy_faucet(
                &mut client,
                symbol,
                8, // decimals
                1_000_000_000,
                &keystore_path,
            )
            .await?;
            faucets.insert(symbol.clone(), faucet_id);
        }

        // Sync before minting
        client.sync_state().await?;

        // Mint initial tokens with asymmetric distribution
        for (symbol, main_amount, secondary_amount) in &config.initial_mints {
            if let Some(&faucet_id) = faucets.get(symbol) {
                tracing::info!(symbol, main_amount, secondary_amount, "Minting initial tokens...");

                if *main_amount > 0 {
                    mint_tokens(&mut client, faucet_id, main_id, *main_amount).await?;
                }
                if *secondary_amount > 0 {
                    mint_tokens(&mut client, faucet_id, secondary_id, *secondary_amount).await?;
                }
            }
        }

        // Wait for notes to land, then consume
        tracing::info!("Waiting for minted notes to settle...");
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;

        consume_pending_notes(&mut client, main_id).await?;
        consume_pending_notes(&mut client, secondary_id).await?;

        // Final sync
        client.sync_state().await?;

        tracing::info!(
            main = %main_id.to_hex(),
            secondary = %secondary_id.to_hex(),
            faucets = ?faucets.keys().collect::<Vec<_>>(),
            "GhostWallet initialized"
        );

        Ok(Self {
            client,
            main_id,
            secondary_id,
            faucets,
            data_dir: data_dir.clone(),
        })
    }

    /// Get the current portfolio as symbol → balance for the main wallet.
    pub async fn get_portfolio(&self) -> HashMap<String, u64> {
        let mut portfolio = HashMap::new();
        for (symbol, &faucet_id) in &self.faucets {
            let balance = get_balance(&self.client, self.main_id, faucet_id).await.unwrap_or(0);
            portfolio.insert(symbol.clone(), balance);
        }
        portfolio
    }

    /// Get the current portfolio for the secondary wallet.
    pub async fn get_secondary_portfolio(&self) -> HashMap<String, u64> {
        let mut portfolio = HashMap::new();
        for (symbol, &faucet_id) in &self.faucets {
            let balance = get_balance(&self.client, self.secondary_id, faucet_id).await.unwrap_or(0);
            portfolio.insert(symbol.clone(), balance);
        }
        portfolio
    }

    /// Keystore path helper.
    pub fn keystore_path(&self) -> String {
        format!("{}/keystore", self.data_dir)
    }
}
