use crate::blockchain::blockchain::Blockchain;
use crate::blockchain::block::BlockType;

pub const SBT_UNIT: u64 = 1_000_000;

pub fn units_to_sbt(units: u64) -> f64 {
    units as f64 / SBT_UNIT as f64
}

pub fn sbt_to_units(sbt: f64) -> u64 {
    (sbt * SBT_UNIT as f64).round() as u64
}

pub fn get_balance(name: &str, blockchain: &Blockchain) -> u64 {
    let mut received = 0u64;
    let mut sent = 0u64;

    for block in &blockchain.chain {
        for tx in &block.transactions {
            if tx.recipient == name {
                received = received.saturating_add(tx.amount);
            }
            if tx.sender == name {
                sent = sent.saturating_add(tx.amount);
            }
        }
    }
    received.saturating_sub(sent)
}

// ФИКС #7: считаем эмиссию правильно — и genesis ("genesis" → "base")
// и последующие mint ("base" → кто-то).
// Genesis кладёт токены на "base", mint тратит их с "base".
// Реальная циркулирующая эмиссия = всё что ушло с "base" в чужие руки.
pub fn get_token_currency(blockchain: &Blockchain) -> (f64, f64) {
    // Суммарный резерв who ever received from genesis
    let mut genesis_issued: u64 = 0;
    // Сколько из резерва уже выпущено в оборот (ушло с "base")
    let mut in_circulation: u64 = 0;

    for block in &blockchain.chain {
        for tx in &block.transactions {
            // Транзакция из genesis → base — это первоначальная эмиссия в резерв
            if tx.sender == "genesis" {
                genesis_issued = genesis_issued.saturating_add(tx.amount);
            }
            // Транзакция из base → кто-то — это выпуск в оборот (mint)
            if tx.sender == "base" {
                in_circulation = in_circulation.saturating_add(tx.amount);
            }
        }
    }

    let circulation_sbt = units_to_sbt(in_circulation);
    let reserve_sbt = units_to_sbt(genesis_issued.saturating_sub(in_circulation));

    // Возвращаем: (курс, в обороте)
    // Курс считаем от общей эмиссии чтобы не было деления на 0
    let rate = if in_circulation > 0 { 1.0 / circulation_sbt } else { 0.0 };
    (rate, circulation_sbt)
}

/// Полная статистика токена
pub struct TokenStats {
    pub total_reserve: f64,       // всего в резерве (genesis)
    pub in_circulation: f64,      // выпущено в оборот
    pub remaining_reserve: f64,   // осталось в резерве
}

pub fn get_token_stats(blockchain: &Blockchain) -> TokenStats {
    let mut genesis_issued: u64 = 0;
    let mut in_circulation: u64 = 0;

    for block in &blockchain.chain {
        for tx in &block.transactions {
            if tx.sender == "genesis" {
                genesis_issued = genesis_issued.saturating_add(tx.amount);
            }
            if tx.sender == "base" {
                in_circulation = in_circulation.saturating_add(tx.amount);
            }
        }
    }

    TokenStats {
        total_reserve: units_to_sbt(genesis_issued),
        in_circulation: units_to_sbt(in_circulation),
        remaining_reserve: units_to_sbt(genesis_issued.saturating_sub(in_circulation)),
    }
}
