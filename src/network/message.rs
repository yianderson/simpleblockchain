use serde::{Serialize, Deserialize};
use crate::blockchain::{Block, Transaction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum P2PMessage {
    Handshake { version: u32, p2p_port: u16 },   // ← добавлен p2p_port
    GetChain,
    Chain(Vec<Block>),
    NewTransaction(Transaction),
    NewBlock(Block),
    GetBlocksFrom(u64),
    Blocks(Vec<Block>),
}
