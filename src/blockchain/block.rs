use crate::blockchain::sha256::hash_string_sha256;
use crate::blockchain::transaction::Transaction;
use serde::{Deserialize, Serialize};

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
    pub transactions: Vec<Transaction>,
    pub lbhash: String,
    pub timestamp: i64,
    pub nonce: u64,
    pub hash: String,
}

impl Block {
    pub fn compute_hash(&self) -> String {
        let txs_str = self.transactions
            .iter()
            .map(|tx| format!("{}:{}:{}:{}:{}:{}",
                              tx.sender, tx.sender_addr, tx.recipient, tx.recipient_addr, tx.amount, tx.timestamp))
            .collect::<Vec<_>>()
            .join("|");
        let data = format!(
            "{}:{:?}:{}:{}:{}:{}",
            self.id,
            self.btype,
            txs_str,
            self.lbhash,
            self.timestamp,
            self.nonce
        );
        hash_string_sha256(&data)
    }

    pub fn verify_pow(&self, difficulty: usize) -> bool {
        if self.hash != self.compute_hash() {
            return false;
        }
        let prefix = "0".repeat(difficulty);
        self.hash.starts_with(&prefix)
    }

    /// Генезис-блок с одной транзакцией: genesis → base (1 триллион SBT)
    pub fn generate_genesis_block() -> Self {
        let genesis_tx = Transaction {
            sender: "genesis".to_string(),
            sender_addr: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            recipient: "base".to_string(),
            recipient_addr: "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
            amount: 1_000_000_000_000,  // 1 000 000 SBT (если SBT_UNIT=1_000_000)
            timestamp: 0,
        };
        let mut block = Block {
            id: 0,
            btype: BlockType::GenesisBlock,
            transactions: vec![genesis_tx],
            lbhash: "Hava Nagila!".to_string(),
            timestamp: 0,
            nonce: 0,
            hash: String::new(),
        };
        block.hash = block.compute_hash();
        block
    }

    pub fn mine_new_block(
        id: u64,
        btype: BlockType,
        transactions: Vec<Transaction>,
        lbhash: String,
        timestamp: i64,
        difficulty: usize,
    ) -> Option<Self> {
        let mut block = Block {
            id,
            btype,
            transactions,
            lbhash,
            timestamp,
            nonce: 0,
            hash: String::new(),
        };
        while block.nonce < u64::MAX {
            let hash = block.compute_hash();
            if hash.starts_with(&"0".repeat(difficulty)) {
                block.hash = hash;
                return Some(block);
            }
            block.nonce += 1;
        }
        None
    }
}
