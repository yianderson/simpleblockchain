use sha2::{Digest, Sha256};

use super::Block;

pub fn hash_string_sha256(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Канонический хеш блока — только стабильные поля тела блока.
/// НЕ включаем lbhash (это ссылка, не тело) и не используем serde_json
/// (порядок полей может меняться между версиями).
pub fn hash_block_canonical(block: &Block) -> String {
    let mut hasher = Sha256::new();
    let data = format!(
        "{}:{}:{}:{}:{}:{}",
        block.id,
        block.sender,
        block.sender_addr,
        block.recipient,
        block.amount,
        block.timestamp
    );
    hasher.update(data.as_bytes());
    format!("{:x}", hasher.finalize())
}