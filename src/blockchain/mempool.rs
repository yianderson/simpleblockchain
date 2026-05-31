use crate::blockchain::transaction::Transaction;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Mempool {
    queue: VecDeque<Transaction>,
    // ФИКС #5: seen больше не пропускается при сериализации.
    // Используем BTreeSet-совместимый подход: восстанавливаем seen из queue
    // после десериализации через кастомный Deserialize (ниже).
    // Но проще всего — просто убрать seen совсем и делать O(n) проверку.
    // При типичных размерах мемпула (< 10_000 tx) это незначительно.
}

impl Mempool {
    pub fn new() -> Self {
        Mempool {
            queue: VecDeque::new(),
        }
    }

    pub fn add_transaction(&mut self, tx: Transaction) {
        // ФИКС #5: дедупликация через поиск по queue — работает и после
        // десериализации, в отличие от #[serde(skip)] HashSet
        if !self.queue.contains(&tx) {
            self.queue.push_back(tx);
        }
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

    pub fn remove_transaction(&mut self, tx: &Transaction) {
        if let Some(pos) = self.queue.iter().position(|t| t == tx) {
            self.queue.remove(pos);
        }
    }
}
