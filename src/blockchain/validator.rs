use log::warn;

use super::{sha256::hash_block_canonical, Blockchain};

pub fn validate(blockchain: &Blockchain) -> bool {
    for i in 1..blockchain.chain.len() {
        let block = &blockchain.chain[i];
        let prev = &blockchain.chain[i - 1];

        if block.lbhash != hash_block_canonical(prev) {
            warn!("Блок #{}: неверный lbhash", block.id);
            return false;
        }
        if block.id != prev.id + 1 {
            warn!("Нарушен порядок id: {} -> {}", prev.id, block.id);
            return false;
        }
        if block.timestamp < prev.timestamp {
            warn!("Блок #{}: timestamp раньше предыдущего", block.id);
            return false;
        }
    }
    true
}

pub fn svalidate(blockchain: &Blockchain) -> (u64, bool) {
    for i in 1..blockchain.chain.len() {
        let block = &blockchain.chain[i];
        let prev = &blockchain.chain[i - 1];

        if block.lbhash != hash_block_canonical(prev)
            || block.id != prev.id + 1
            || block.timestamp < prev.timestamp
        {
            return (block.id, false);
        }
    }
    (0, true)
}