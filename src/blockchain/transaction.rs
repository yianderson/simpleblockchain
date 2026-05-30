use std::hash::{Hash, Hasher};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Transaction {
    pub sender: String,
    pub sender_addr: String,
    pub recipient: String,
    pub recipient_addr: String,
    pub amount: u64,
    pub timestamp: i64,
}