use crate::blockchain::block::{Block, BlockType};
use crate::blockchain::mempool::Mempool;
use crate::blockchain::transaction::Transaction;
use crate::blockchain::{get_balance, units_to_sbt, BlockchainError};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blockchain {
    pub chain: Vec<Block>,
    pub difficulty: usize,
    pub mempool: Mempool,
}

impl Blockchain {
    pub fn new(difficulty: usize) -> Self {
        let genesis = Block::generate_genesis_block();
        Blockchain {
            chain: vec![genesis],
            difficulty,
            mempool: Mempool::new(),
        }
    }

    pub fn from_chain(chain: Vec<Block>, difficulty: usize) -> Self {
        Blockchain {
            chain,
            difficulty,
            mempool: Mempool::new(),
        }
    }

    pub fn add_to_mempool(
        &mut self,
        sender: &str,
        sender_addr: &str,
        recipient: &str,
        recipient_addr: &str,
        amount: u64,
    ) -> Result<(), BlockchainError> {
        let balance = get_balance(sender, self);
        let is_system = sender == "genesis" || sender == "base";
        if !is_system && balance < amount {
            return Err(BlockchainError::InsufficientFunds(format!(
                "Need {} SBT, have {} SBT",
                units_to_sbt(amount),
                units_to_sbt(balance)
            )));
        }
        if is_system && balance < amount {
            return Err(BlockchainError::InsufficientReserve(format!(
                "Reserve {} SBT, need {} SBT",
                units_to_sbt(balance),
                units_to_sbt(amount)
            )));
        }

        let tx = Transaction {
            sender: sender.to_string(),
            sender_addr: sender_addr.to_string(),
            recipient: recipient.to_string(),
            recipient_addr: recipient_addr.to_string(),
            amount,
            timestamp: chrono::Utc::now().timestamp(),
        };
        self.mempool.add_transaction(tx);
        Ok(())
    }

    pub fn mine_block(&mut self, max_txs: usize) -> Result<Block, BlockchainError> {
        if self.mempool.is_empty() {
            return Err(BlockchainError::NoTransactions);
        }
        let txs = self.mempool.take_transactions(max_txs);
        if txs.is_empty() {
            return Err(BlockchainError::NoTransactions);
        }

        let last = self.chain.last().unwrap();
        let new_id = last.id + 1;
        let lbhash = last.hash.clone();

        let new_block = Block::mine_new_block(
            new_id,
            BlockType::NormalBlock,
            txs,
            lbhash,
            chrono::Utc::now().timestamp(),
            self.difficulty,
        ).ok_or(BlockchainError::MiningFailed)?;

        self.chain.push(new_block.clone());
        Ok(new_block)
    }

    pub fn mine_block_parallel(&mut self, max_txs: usize) -> Result<Block, BlockchainError> {
        if self.mempool.is_empty() {
            return Err(BlockchainError::NoTransactions);
        }
        let txs = self.mempool.take_transactions(max_txs);
        if txs.is_empty() {
            return Err(BlockchainError::NoTransactions);
        }

        let last = self.chain.last().unwrap();
        let new_id = last.id + 1;
        let lbhash = last.hash.clone();
        let difficulty = self.difficulty;
        let timestamp = chrono::Utc::now().timestamp();

        let num_threads = rayon::current_num_threads();
        let chunk_size = u64::MAX / num_threads as u64;

        let found = (0..num_threads)
            .into_par_iter()
            .find_map_any(|thread_id| {
                let start = thread_id as u64 * chunk_size;
                let end = if thread_id == num_threads - 1 {
                    u64::MAX
                } else {
                    start + chunk_size
                };
                let mut nonce = start;
                while nonce < end {
                    let candidate = Block {
                        id: new_id,
                        btype: BlockType::NormalBlock,
                        transactions: txs.clone(),
                        lbhash: lbhash.clone(),
                        timestamp,
                        nonce,
                        hash: String::new(),
                    };
                    let hash = candidate.compute_hash();
                    if hash.starts_with(&"0".repeat(difficulty)) {
                        let mut block = candidate;
                        block.hash = hash;
                        return Some(block);
                    }
                    nonce += 1;
                }
                None
            });

        match found {
            Some(block) => {
                self.chain.push(block.clone());
                Ok(block)
            }
            None => Err(BlockchainError::MiningFailed),
        }
    }

    pub fn len(&self) -> usize {
        self.chain.len()
    }
}
