use crate::blockchain::Blockchain;
use log::warn;

pub fn svalidate(blockchain: &Blockchain) -> (u64, bool) {
    for i in 1..blockchain.chain.len() {
        let block = &blockchain.chain[i];
        let prev = &blockchain.chain[i - 1];
        if block.lbhash != prev.hash
            || !block.verify_pow(blockchain.difficulty)
            || block.id != prev.id + 1
            || block.timestamp < prev.timestamp
        {
            return (block.id, false);
        }
        // Дополнительно можно проверить, что timestamp транзакций внутри блока не позже timestamp блока
        for tx in &block.transactions {
            if tx.timestamp > block.timestamp {
                warn!("Транзакция {} в блоке #{} имеет timestamp позже блока", tx.sender, block.id);
                return (block.id, false);
            }
        }
    }
    (0, true)
}