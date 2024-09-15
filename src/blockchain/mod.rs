//        _            __    ___  __   ____  _______ _________ _____   _____  __
//   ___ (_)_ _  ___  / /__ / _ )/ /  / __ \/ ___/ //_/ ___/ // / _ | /  _/ |/ /
//  (_-</ /  ' \/ _ \/ / -_) _  / /__/ /_/ / /__/ ,< / /__/ _  / __ |_/ //    / 
// /___/_/_/_/_/ .__/_/\__/____/____/\____/\___/_/|_|\___/_//_/_/ |_/___/_/|_/  
//          /_/                                                              

mod sha256;
pub use sha256::*;

use polars::prelude::*;

use serde::{Serialize, Deserialize};
use serde_json;

use std::error::Error;
use std::sync::atomic::{AtomicU64, Ordering};

use std::fs::File;
use std::io::{Read, Write};

#[derive(Debug, Clone, Serialize, Deserialize)]
enum BlockType {
    NormalBlock,
    SmartContract,
    GenesisBlock,
} // Типизация блоков

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    id: u64,
    btype: BlockType,
    sender: String,
    recipient: String,
    amount: u64,
    lbhash: String,
} // Струтура блока

// Создание счётчика id
static PREV_BLOCK_ID: AtomicU64 = AtomicU64::new(0);

impl Block {
    pub fn new(sender: &str, recipient: &str, amount: u64, blockchain: &Vec<Block>) -> Self {
        let new_block_id: u64 = PREV_BLOCK_ID.fetch_add(1, Ordering::SeqCst);
        let last_block_hash = match blockchain.last() {
            Some(block) => &hash_block_sha256(block),
            None => "0xNone",
        };

        Block {
            id: new_block_id,
            btype: BlockType::NormalBlock,
            sender: String::from(sender),
            recipient: String::from(recipient),
            amount: amount,
            lbhash: String::from(last_block_hash),
        }
    } // Создание нового блока по адрессам отправителя, получателя, количеству токенов, и хешу предыдушего блока

    pub fn generate_genesis_block() -> Self {
        let new_block_id: u64 = PREV_BLOCK_ID.fetch_add(1, Ordering::SeqCst);

        Block {
            id: new_block_id,
            btype: BlockType::GenesisBlock,
            sender: String::from("base"),
            recipient: String::from("base"),
            amount: 1000,
            lbhash: String::from("0x0000000000000000000000000000000000000000000000000000000000000000"),
        } // Генерация Генезис блока
    }
}

pub fn validate(blockchain: &Vec<Block>) -> bool {
    // Проходим по всем блокам начиная со второго, т.к. генезис-блок не требует валидации
    for i in 1..blockchain.len() {
        let block = &blockchain[i];
        let prev_block = &blockchain[i - 1];

        // Вычисляем хеш предыдущего блока
        let prev_block_hash = hash_block_sha256(prev_block);

        // Проверяем, совпадает ли хеш с lbhash текущего блока
        if block.lbhash != prev_block_hash {
            return false;  
        }
    }
    true 
} // Валидатор блоков, пинимает вектор с блоками и возварщает true && false

pub fn save_blocks_to_json(blocks: &Vec<Block>, file_name: &str) -> std::io::Result<()> {
    // let json = serde_json::to_string_pretty(&blocks)?;
    let json = serde_json::to_string(&blocks)?;
    let mut file = File::create(file_name)?;
    file.write_all(json.as_bytes())?;
    Ok(())
} // Сохраняет вектор блоков в .json файл 

pub fn read_blocks_from_json(file_path: &str) -> Result<Vec<Block>, Box<dyn Error>> {
    // Открываем файл и обрабатываем возможные ошибки
    let mut file = File::open(file_path)?;
    let mut content = String::new();

    // Считываем содержимое файла и обрабатываем возможные ошибки
    file.read_to_string(&mut content)?;

    // Десериализуем содержимое JSON и обрабатываем возможные ошибки
    let blocks: Vec<Block> = serde_json::from_str(&content)?;
    Ok(blocks)
} // Чтение из json файла в вектор блоков 

pub fn blocks_to_dataframe(blocks: &Vec<Block>) -> Result<DataFrame, PolarsError> {
    let ids: Vec<u64> = blocks.iter().map(|b| b.id).collect();
    let btypes: Vec<String> = blocks.iter().map(|b| format!("{:?}", b.btype)).collect();
    let senders: Vec<String> = blocks.iter().map(|b| b.sender.clone()).collect();
    let recipients: Vec<String> = blocks.iter().map(|b| b.recipient.clone()).collect();
    let amounts: Vec<u64> = blocks.iter().map(|b| b.amount).collect();
    let lbhashes: Vec<String> = blocks.iter().map(|b| b.lbhash.clone()).collect();

    let df = DataFrame::new(vec![
        Series::new(PlSmallStr::from("ID"), ids),
        Series::new(PlSmallStr::from("Type"), btypes),
        Series::new(PlSmallStr::from("Sender"), senders),
        Series::new(PlSmallStr::from("Recipient"), recipients),
        Series::new(PlSmallStr::from_str("Amount"), amounts), 
        Series::new(PlSmallStr::from("Last block hash"), lbhashes),
    ])?;
    
    Ok(df)
} // Без коментариев ...
