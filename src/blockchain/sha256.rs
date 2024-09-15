use sha2::{Sha256, Digest};
use serde_json;

use super::Block;

pub fn _hash_string_sha256(input: &str) -> String {
    // Создаем новый экземпляр SHA-256
    let mut hasher = Sha256::new();

    // Обновляем хэшер данными из строки
    hasher.update(input);

    // Получаем результат хэширования
    let result = hasher.finalize();

    // Преобразуем результат в строку в формате hex
    format!("0x{:x}", result)
}

pub fn hash_block_sha256(block: &Block) -> String {
    // Создаем новый экземпляр SHA-256
    let mut hasher = Sha256::new();

    let serialized = serde_json::to_string(&block).unwrap();

    // Обновляем хэшер данными из строки
    hasher.update(serialized);

    // Получаем результат хэширования
    let result = hasher.finalize();

    // Преобразуем результат в строку в формате hex
    format!("0x{:x}", result)
}