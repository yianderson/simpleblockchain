use crate::blockchain::transaction::Transaction;
use std::collections::{VecDeque, HashSet};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Mempool {
    queue: VecDeque<Transaction>,
    #[serde(skip)]
    seen: HashSet<Transaction>,
}

impl Mempool {
    pub fn new() -> Self {
        Mempool {
            queue: VecDeque::new(),
            seen: HashSet::new(),
        }
    }

    pub fn add_transaction(&mut self, tx: Transaction) {
        if !self.seen.contains(&tx) {
            self.seen.insert(tx.clone());
            self.queue.push_back(tx);
        }
    }

    pub fn take_transactions(&mut self, max: usize) -> Vec<Transaction> {
        let mut taken = Vec::new();
        for _ in 0..max {
            if let Some(tx) = self.queue.pop_front() {
                self.seen.remove(&tx);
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
        self.seen.clear();
    }

    pub fn peek_all(&self) -> Vec<Transaction> {
        self.queue.iter().cloned().collect()
    }

    pub fn remove_transaction(&mut self, tx: &Transaction) {
        if let Some(pos) = self.queue.iter().position(|t| t == tx) {
            self.queue.remove(pos);
            self.seen.remove(tx);
        }
    }
}
