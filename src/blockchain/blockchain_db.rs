// use std::error::Error;

// use log::info;
// use rusqlite::{params, Connection, Result};

// use super::{Block, BlockType, Blockchain};

// pub fn save_blockchain_to_db(
//     blockchain: &Blockchain,
//     conn: &Connection,
// ) -> Result<(), Box<dyn Error>> {
//     // Создание таблицы, если она не существует
//     conn.execute(
//         "CREATE TABLE IF NOT EXISTS blocks (
//             id INTEGER PRIMARY KEY,
//             btype TEXT,
//             sender TEXT,
//             recipient TEXT,
//             amount REAL,
//             lbhash TEXT,
//             total_amount REAL
//         )",
//         [],
//     )?;

//     // Очистка таблицы перед сохранением нового блокчейна
//     conn.execute("DELETE FROM blocks", [])?;

//     // Сохранение блоков в базу данных
//     for block in &blockchain.chain {
//         conn.execute(
//             "INSERT INTO blocks (id, btype, sender, recipient, amount, lbhash, total_amount)
//              VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
//             params![
//                 block.id,
//                 match block.btype {
//                     BlockType::GenesisBlock => "GenesisBlock",
//                     BlockType::NormalBlock => "NormalBlock",
//                     BlockType::SmartContract => "SmartContract",
//                 },
//                 block.sender,
//                 block.recipient,
//                 block.amount,
//                 block.lbhash,
//                 block.total_amount
//             ],
//         )?;
//     }

//     info!("Blockchain saved to database");
//     Ok(())
// }

// pub fn load_blockchain_from_db(conn: &Connection) -> Result<Blockchain, Box<dyn Error>> {
//     let mut stmt = conn
//         .prepare("SELECT id, btype, sender, recipient, amount, lbhash, total_amount FROM blocks")?;
//     let block_iter = stmt.query_map([], |row| {
//         Ok(Block {
//             id: row.get(0)?,
//             btype: match row.get::<_, String>(1)?.as_str() {
//                 "GenesisBlock" => BlockType::GenesisBlock,
//                 "NormalBlock" => BlockType::NormalBlock,
//                 _ => panic!("Unknown block type"),
//             },
//             sender: row.get(2)?,
//             recipient: row.get(3)?,
//             amount: row.get(4)?,
//             lbhash: row.get(5)?,
//             total_amount: row.get(6)?,
//         })
//     })?;

//     let mut chain = Vec::new();
//     for block in block_iter {
//         chain.push(block?);
//     }

//     let size = chain.len() as i64;
//     let blockchain = Blockchain { chain, size };

//     info!("Blockchain loaded from database");
//     Ok(blockchain)
// }
