use chrono::Utc;
use serde::{Deserialize, Serialize};

use super::sha256::hash_block_canonical;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BlockType {
    NormalBlock,
    SmartContract,
    GenesisBlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    pub btype: BlockType,
    pub sender: String,
    pub sender_addr: String,
    pub recipient: String,
    pub recipient_addr: String,
    pub amount: u64,
    pub lbhash: String,
    pub timestamp: i64,
}

impl Block {
    pub fn new(
        sender: &str,
        sender_addr: &str,
        recipient: &str,
        recipient_addr: &str,
        amount: u64,
        blockchain: &super::Blockchain,
    ) -> Self {
        let last = blockchain.chain.last().expect("Chain cannot be empty");
        Block {
            id: last.id + 1,
            btype: BlockType::NormalBlock,
            sender: sender.to_string(),
            sender_addr: sender_addr.to_string(),
            recipient: recipient.to_string(),
            recipient_addr: recipient_addr.to_string(),
            amount,
            lbhash: hash_block_canonical(last),
            timestamp: Utc::now().timestamp(),
        }
    }

    pub fn generate_genesis_block() -> Self {
        Block {
            id: 0,
            btype: BlockType::GenesisBlock,
            sender: "genesis".to_string(),
            sender_addr: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            recipient: "base".to_string(),
            recipient_addr: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            amount: 1_000_000_000_000,
            lbhash: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            timestamp: Utc::now().timestamp(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blockchain {
    pub chain: Vec<Block>,
}

impl Blockchain {
    pub fn new() -> Self {
        Blockchain {
            chain: vec![Block::generate_genesis_block()],
        }
    }

    pub fn new_block(
        &mut self,
        sender: &str,
        sender_addr: &str,
        recipient: &str,
        recipient_addr: &str,
        amount: u64,
    ) -> Result<(), String> {
        let balance = super::get_balance(sender, self);
        // "genesis" и "base" — системные адреса, balance у них особый
        let is_system = sender == "genesis" || sender == "base";
        if !is_system && balance < amount {
            return Err(format!(
                "Недостаточно средств: есть {} SBT, нужно {} SBT",
                super::units_to_sbt(balance),
                super::units_to_sbt(amount)
            ));
        }
        if is_system && balance < amount {
            return Err(format!(
                "Недостаточно резерва: доступно {} SBT, нужно {} SBT",
                super::units_to_sbt(balance),
                super::units_to_sbt(amount)
            ));
        }
        let block = Block::new(sender, sender_addr, recipient, recipient_addr, amount, self);
        self.chain.push(block);
        Ok(())
    }

    pub fn add_block(&mut self, block: Block) {
        self.chain.push(block);
    }

    pub fn len(&self) -> usize {
        self.chain.len()
    }
}