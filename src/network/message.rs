use serde::{Serialize, Deserialize};
use std::net::SocketAddr;
use crate::blockchain::{Block, Transaction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum P2PMessage {
    Handshake { version: u32, p2p_port: u16 },
    GetChain,
    Chain(Vec<Block>),
    NewTransaction(Transaction),
    NewBlock(Block),
    GetBlocksFrom(u64),
    Blocks(Vec<Block>),
    // НОВОЕ: запрос списка пиров и ответ
    GetPeers,
    Peers(Vec<String>), // Vec<String> а не SocketAddr — проще сериализовать
}
