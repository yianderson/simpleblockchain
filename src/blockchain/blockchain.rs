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
    // ФИКС #9: #[serde(default)] — старые JSON без поля mempool десериализуются без паники
    #[serde(default)]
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

    // Последовательный майнинг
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

    // ФИКС #3: параллельный майнинг теперь реально вызывается через флаг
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
        // ФИКС #4: небольшие чанки вместо одного огромного диапазона на поток —
        // при малой сложности thread 0 найдёт nonce почти сразу и rayon
        // остановит всех через find_map_any, а не будет ждать конца чанка
        let chunk_size: u64 = 100_000;

        let prefix = "0".repeat(difficulty);

        let found = (0u64..)
            .step_by(chunk_size as usize * num_threads)
            .find_map(|base| {
                (0..num_threads as u64).into_par_iter().find_map_any(|t| {
                    let start = base + t * chunk_size;
                    let end = start.saturating_add(chunk_size);
                    for nonce in start..end {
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
                        if hash.starts_with(&prefix) {
                            let mut block = candidate;
                            block.hash = hash;
                            return Some(block);
                        }
                    }
                    None
                })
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
