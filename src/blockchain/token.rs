use crate::blockchain::blockchain::Blockchain;

pub const SBT_UNIT: u64 = 1_000_000;

pub fn units_to_sbt(units: u64) -> f64 {
    units as f64 / SBT_UNIT as f64
}

pub fn sbt_to_units(sbt: f64) -> u64 {
    (sbt * SBT_UNIT as f64).round() as u64
}

/// Баланс в наименьших единицах. Проходим по всем транзакциям всех блоков.
pub fn get_balance(name: &str, blockchain: &Blockchain) -> u64 {
    let mut received = 0u64;
    let mut sent = 0u64;

    for block in &blockchain.chain {
        for tx in &block.transactions {
            if tx.recipient == name {
                received += tx.amount;
            }
            if tx.sender == name {
                sent += tx.amount;
            }
        }
    }
    received.saturating_sub(sent)
}

/// Суммарная эмиссия и курс (только транзакции, где sender == "genesis" или "base"? Но genesis блок пуст. Эмиссия обычно из mint команд. Считаем все исходящие от "base" транзакции как эмиссию)
pub fn get_token_currency(blockchain: &Blockchain) -> (f64, f64) {
    let mut total_units = 0u64;
    for block in &blockchain.chain {
        for tx in &block.transactions {
            if tx.sender == "base" {
                total_units += tx.amount;
            }
        }
    }
    let total_sbt = units_to_sbt(total_units);
    if total_sbt == 0.0 {
        return (0.0, 0.0);
    }
    (1.0 / total_sbt, total_sbt)
}
