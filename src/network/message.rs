use serde::{Serialize, Deserialize};
use crate::blockchain::{Block, Transaction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum P2PMessage {
    /// Версия и приветствие
    Handshake { version: u32 },
    /// Запросить всю цепочку блоков
    GetChain,
    /// Ответ с цепочкой (все блоки)
    Chain(Vec<Block>),
    /// Уведомление о новой транзакции
    NewTransaction(Transaction),
    /// Уведомление о новом блоке
    NewBlock(Block),
    /// Запросить недостающие блоки начиная с id
    GetBlocksFrom(u64),
    /// Ответ с блоками (максимум до 100)
    Blocks(Vec<Block>),
}