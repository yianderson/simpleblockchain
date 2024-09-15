use log::*;

// use std::thread;
// use std::time::Duration;

use crate::blockchain::*;

pub fn start() {
    
    let blockchain_path = "blockchain.json";


    match read_blocks_from_json(blockchain_path) {
        Ok(blockchain) => {
            info!("Found blockchain file!");

            let valid = validate(&blockchain);
            if valid {
                info!("Blockchain is valid!");
            } else {
                warn!("Blockchain is not valid!");
            }

            let df = blocks_to_dataframe(&blockchain).unwrap();
            println!("{:?}", df);
        },
        Err(_) => {
            warn!("There is no any blockchain file");
            let genesis_block = Block::generate_genesis_block();
            info!("Genesis block is generated!");
        
            let mut blockchain: Vec<Block> = vec![genesis_block];
        
            for _ in 0..10000 {
                let block = Block::new("John", "Margo", 1000, &blockchain);
                info!("Generated block with a hash: {}", hash_block_sha256(&block));
        
                info!("{:#?}", block);
        
                blockchain.push(block);
            }
        
            let valid = validate(&blockchain);
            if valid {
                info!("Blockchain is valid!");
        
                // Сохранение блоков в JSON файл
                if let Err(e) = save_blocks_to_json(&blockchain, blockchain_path) {
                    warn!("Error saving blockchain: {}", e);
                } else {
                    info!("Blockchain saved to blockchain.json");
                }
            } else {
                warn!("Blockchain is not valid!");
            }
        },
        
    };
}
