use std::fmt;

#[derive(Debug)]
pub enum BlockchainError {
    InsufficientFunds(String),
    InsufficientReserve(String),
    NoTransactions,
    MiningFailed,
    IoError(std::io::Error),
    SerdeError(serde_json::Error),
}

impl fmt::Display for BlockchainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlockchainError::InsufficientFunds(msg) => write!(f, "Insufficient funds: {}", msg),
            BlockchainError::InsufficientReserve(msg) => write!(f, "Insufficient reserve: {}", msg),
            BlockchainError::NoTransactions => write!(f, "No transactions in mempool"),
            BlockchainError::MiningFailed => write!(f, "Mining failed (no valid nonce found)"),
            BlockchainError::IoError(e) => write!(f, "IO error: {}", e),
            BlockchainError::SerdeError(e) => write!(f, "Serialization error: {}", e),
        }
    }
}

impl std::error::Error for BlockchainError {}

impl From<std::io::Error> for BlockchainError {
    fn from(e: std::io::Error) -> Self {
        BlockchainError::IoError(e)
    }
}

impl From<serde_json::Error> for BlockchainError {
    fn from(e: serde_json::Error) -> Self {
        BlockchainError::SerdeError(e)
    }
}