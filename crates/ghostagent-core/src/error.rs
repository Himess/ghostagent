use thiserror::Error;

#[derive(Debug, Error)]
pub enum GhostError {
    #[error("Miden client error: {0}")]
    MidenClient(String),

    #[error("Wallet error: {0}")]
    Wallet(String),

    #[error("Faucet error: {0}")]
    Faucet(String),

    #[error("Swap error: {0}")]
    Swap(String),

    #[error("Transfer error: {0}")]
    Transfer(String),

    #[error("Escrow error: {0}")]
    Escrow(String),

    #[error("Note import error: {0}")]
    NoteImport(String),

    #[error("Mint error: {0}")]
    Mint(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Brain error: {0}")]
    Brain(String),

    #[error("Agent error: {0}")]
    Agent(String),
}

impl From<miden_client::ClientError> for GhostError {
    fn from(e: miden_client::ClientError) -> Self {
        GhostError::MidenClient(e.to_string())
    }
}
