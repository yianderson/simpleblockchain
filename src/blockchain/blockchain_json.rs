use std::fs;
use std::io::{Read, Write};

use log::info;
use serde_json;

use std::error::Error;

use super::Blockchain;

pub fn save_blockchain_to_json(blockchain: &Blockchain, path: &str) -> Result<(), Box<dyn Error>> {
    let serialized = serde_json::to_string(blockchain)?;
    fs::write(path, serialized)?;
    info!("Blockchain saved to {}", path);
    Ok(())
}

pub fn load_blockchain_from_json(path: &str) -> Result<Blockchain, Box<dyn Error>> {
    let data = fs::read_to_string(path)?;
    let blockchain: Blockchain = serde_json::from_str(&data)?;
    info!("Blockchain loaded from {}", path);
    Ok(blockchain)
}
