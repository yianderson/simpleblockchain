use crate::blockchain::transaction::Transaction;
use std::collections::VecDeque;
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Mempool {
    queue: VecDeque<Transaction>,
}

impl Mempool {
    pub fn new() -> Self {
        Mempool { queue: VecDeque::new() }
    }

    pub fn add_transaction(&mut self, tx: Transaction) {
        self.queue.push_back(tx);
    }

    pub fn take_transactions(&mut self, max: usize) -> Vec<Transaction> {
        let mut taken = Vec::new();
        for _ in 0..max {
            if let Some(tx) = self.queue.pop_front() {
                taken.push(tx);
            } else {
                break;
            }
        }
        taken
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn peek_all(&self) -> Vec<Transaction> {
        self.queue.iter().cloned().collect()
    }

    /// Удалить конкретную транзакцию (по значению, а не по ссылке)
    pub fn remove_transaction(&mut self, tx: &Transaction) {
        self.queue.retain(|t| t != tx);
    }
}
