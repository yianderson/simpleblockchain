use super::Blockchain;

pub const SBT_UNIT: u64 = 1_000_000;

pub fn units_to_sbt(units: u64) -> f64 {
    units as f64 / SBT_UNIT as f64
}

pub fn sbt_to_units(sbt: f64) -> u64 {
    (sbt * SBT_UNIT as f64).round() as u64
}

/// Баланс в наименьших единицах. Никогда не отрицательный.
pub fn get_balance(name: &str, blockchain: &Blockchain) -> u64 {
    let received: u64 = blockchain
        .chain
        .iter()
        .filter(|b| b.recipient == name)
        .map(|b| b.amount)
        .sum();

    let sent: u64 = blockchain
        .chain
        .iter()
        .filter(|b| b.sender == name)
        .map(|b| b.amount)
        .sum();

    received.saturating_sub(sent)
}

/// Суммарная эмиссия (только из genesis-блоков) и курс
pub fn get_token_currency(blockchain: &Blockchain) -> (f64, f64) {
    use super::BlockType;
    let total_units: u64 = blockchain
        .chain
        .iter()
        .filter(|b| matches!(b.btype, BlockType::GenesisBlock))
        .map(|b| b.amount)
        .sum();

    let total_sbt = units_to_sbt(total_units);
    if total_sbt == 0.0 {
        return (0.0, 0.0);
    }
    (1.0 / total_sbt, total_sbt)
}