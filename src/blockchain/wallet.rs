use crate::blockchain::{Blockchain, get_balance, units_to_sbt};
use crate::blockchain::sha256::hash_string_sha256;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wallet {
    pub name: String,
    pub address: String, // SHA-256 от (name + password)
    balance_cache: u64,  // кешированный баланс (не сохраняем в JSON)
}

impl Wallet {
    /// Создаёт кошелёк. address = sha256(name + ":" + password)
    pub fn new(name: &str, password: &str) -> Self {
        let address = hash_string_sha256(&format!("{}:{}", name, password));
        Wallet {
            name: name.to_string(),
            address,
            balance_cache: 0,
        }
    }

    /// Загружает актуальный баланс из блокчейна
    pub fn refresh_balance(&mut self, blockchain: &Blockchain) {
        self.balance_cache = get_balance(&self.name, blockchain);
    }

    pub fn balance_sbt(&self) -> f64 {
        units_to_sbt(self.balance_cache)
    }

    pub fn balance_units(&self) -> u64 {
        self.balance_cache
    }

    pub fn check_password(&self, name: &str, password: &str) -> bool {
        let expected = hash_string_sha256(&format!("{}:{}", name, password));
        self.address == expected
    }
}