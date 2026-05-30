use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;
use clap::{Parser, Subcommand};
use log::*;
use serde_json::json;
use reqwest::Client;

use crate::blockchain::*;
use crate::blockchain::validator::svalidate;
use crate::network::node::P2PNode;
use crate::http;

const BLOCKCHAIN_PATH: &str = "blockchain.json";
const DEFAULT_NODE_URL: &str = "http://127.0.0.1:8080";

#[derive(Parser)]
#[command(name = "blockchain", about = "SimpleBlockchain CLI (client for P2P node)", version = "0.6.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    /// URL of the blockchain node (e.g., http://127.0.0.1:8080)
    #[arg(short, long)]
    node_url: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize new blockchain (local, requires node not running)
    Init { difficulty: usize },
    /// Send tokens (via HTTP to node)
    Send {
        sender: String,
        recipient: String,
        amount: f64,
        #[arg(short, long)]
        password: String,
        #[arg(long, default_value = "unknown")]
        recipient_addr: String,
    },
    /// Mine a block (via HTTP)
    Mine {
        #[arg(short, long, default_value_t = 10)]
        max_txs: usize,
        #[arg(long)]
        parallel: bool,
    },
    /// Mempool operations
    Mempool {
        #[command(subcommand)]
        cmd: MempoolCmd,
    },
    /// Wallet operations (local only)
    Wallet {
        #[command(subcommand)]
        cmd: WalletCmd,
    },
    /// Check balance
    Balance { name: String },
    /// Show blocks
    Blocks { limit: usize },
    /// Mint tokens (via HTTP)
    Mint { recipient: String, amount: f64 },
    /// Validate blockchain (via HTTP)
    Validate,
    /// Show stats (via HTTP)
    Stats,
    /// Run node (daemon)
    Node {
        #[arg(short, long, default_value_t = 8000)]
        port: u16,
        #[arg(short, long)]
        connect: Vec<String>,
        #[arg(long, default_value_t = 8080)]
        http_port: u16,
    },
    /// Connect to another node (via CLI, sends command to node)
    Connect { addr: String },
    /// Show peers (via HTTP)
    Peers,
}

#[derive(Subcommand)]
enum MempoolCmd {
    List,
    Clear,
}

#[derive(Subcommand)]
enum WalletCmd {
    Create { name: String, password: String },
    Address { name: String, password: String },
}

// ==================== Локальные функции (для Init, Wallet, Node) ====================

fn cmd_init(difficulty: usize) -> Result<(), Box<dyn Error>> {
    let bc = Blockchain::new(difficulty);
    save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
    println!("✓ Новый блокчейн создан: {} блоков", bc.len());
    Ok(())
}

fn cmd_wallet_create(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let w = Wallet::new(name, password);
    println!("✓ Кошелёк создан\n  Имя: {}\n  Адрес: {}", name, w.address);
    Ok(())
}

fn cmd_wallet_address(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let w = Wallet::new(name, password);
    println!("Адрес {}: {}", name, w.address);
    Ok(())
}

async fn run_node(port: u16, connect: Vec<String>, http_port: u16) -> Result<(), Box<dyn Error>> {
    let blockchain = Arc::new(tokio::sync::Mutex::new(
        load_or_init_blockchain().expect("Failed to load blockchain")
    ));
    let node = P2PNode::new(blockchain.clone(), port);

    // Запуск P2P сервера
    let node_clone = node.clone();
    tokio::spawn(async move {
        if let Err(e) = node_clone.start_server().await {
            eprintln!("Ошибка запуска P2P сервера: {}", e);
        }
    });

    // Подключение к другим узлам
    for addr_str in connect {
        if let Ok(addr) = addr_str.parse::<SocketAddr>() {
            let node = node.clone();
            tokio::spawn(async move {
                if let Err(e) = node.connect_to(addr).await {
                    eprintln!("Ошибка подключения к {}: {}", addr, e);
                }
            });
        } else {
            eprintln!("Неверный адрес: {}", addr_str);
        }
    }

    // Запуск HTTP сервера
    let node_for_http = node.clone();
    tokio::spawn(async move {
        if let Err(e) = http::run_http_server(blockchain, node_for_http, http_port).await {
            eprintln!("Ошибка HTTP сервера: {}", e);
        }
    });

    // Бесконечное ожидание
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

// ==================== Клиентские функции (через HTTP) ====================

async fn run_command(node_url: &str, cmd: Commands) -> Result<(), Box<dyn Error>> {
    let client = Client::new();
    match cmd {
        Commands::Init { .. } => unreachable!(),
        Commands::Send { sender, recipient, amount, password, recipient_addr } => {
            let body = json!({
                "sender": sender,
                "recipient": recipient,
                "amount": amount,
                "password": password,
                "recipient_addr": recipient_addr
            });
            let response = client.post(&format!("{}/transaction", node_url))
                .json(&body)
                .send()
                .await?;
            let status = response.status();
            let text = response.text().await?;
            if status.is_success() {
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                    Err(e) => println!("Ответ не JSON: {}\nТекст: {}", e, text),
                }
            } else {
                println!("Ошибка HTTP {}: {}", status, text);
            }
        }
        Commands::Mine { max_txs, parallel } => {
            let body = json!({ "max_txs": max_txs, "parallel": parallel });
            let response = client.post(&format!("{}/mine", node_url))
                .json(&body)
                .send()
                .await?;
            let status = response.status();
            let text = response.text().await?;
            if status.is_success() {
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                    Err(e) => println!("Ответ не JSON: {}\nТекст: {}", e, text),
                }
            } else {
                println!("Ошибка HTTP {}: {}", status, text);
            }
        }
        Commands::Mempool { cmd } => match cmd {
            MempoolCmd::List => {
                let response = client.get(&format!("{}/mempool", node_url)).send().await?;
                let text = response.text().await?;
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                    Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
                }
            }
            MempoolCmd::Clear => {
                let response = client.post(&format!("{}/mempool/clear", node_url)).send().await?;
                let text = response.text().await?;
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                    Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
                }
            }
        },
        Commands::Wallet { .. } => unreachable!(),
        Commands::Balance { name } => {
            let response = client.get(&format!("{}/balance/{}", node_url, name)).send().await?;
            let text = response.text().await?;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
            }
        }
        Commands::Blocks { limit } => {
            let response = client.get(&format!("{}/blocks", node_url)).send().await?;
            let text = response.text().await?;
            let blocks: serde_json::Value = serde_json::from_str(&text)?;
            let blocks = if limit > 0 {
                if let Some(arr) = blocks.as_array() {
                    let len = arr.len();
                    let start = if len > limit { len - limit } else { 0 };
                    serde_json::Value::Array(arr[start..].to_vec())
                } else {
                    blocks
                }
            } else {
                blocks
            };
            println!("{}", serde_json::to_string_pretty(&blocks)?);
        }
        Commands::Mint { recipient, amount } => {
            let body = json!({ "recipient": recipient, "amount": amount });
            let response = client.post(&format!("{}/mint", node_url))
                .json(&body)
                .send()
                .await?;
            let status = response.status();
            let text = response.text().await?;
            if status.is_success() {
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                    Err(e) => println!("Ответ не JSON: {}\nТекст: {}", e, text),
                }
            } else {
                println!("Ошибка HTTP {}: {}", status, text);
            }
        }
        Commands::Validate => {
            let response = client.get(&format!("{}/validate", node_url)).send().await?;
            let text = response.text().await?;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
            }
        }
        Commands::Stats => {
            let response = client.get(&format!("{}/stats", node_url)).send().await?;
            let text = response.text().await?;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
            }
        }
        Commands::Node { .. } => unreachable!(),
        Commands::Connect { addr } => {
            let body = json!({ "addr": addr });
            let response = client.post(&format!("{}/connect", node_url))
                .json(&body)
                .send()
                .await?;
            let text = response.text().await?;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
            }
        }
        Commands::Peers => {
            let response = client.get(&format!("{}/peers", node_url)).send().await?;
            let text = response.text().await?;
            match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
                Err(e) => println!("Ошибка парсинга: {}\nТекст: {}", e, text),
            }
        }
    }
    Ok(())
}

// ==================== Точка входа ====================

fn load_or_init_blockchain() -> Result<Blockchain, BlockchainError> {
    match load_blockchain_from_json(BLOCKCHAIN_PATH) {
        Ok(bc) => Ok(bc),
        Err(_) => {
            warn!("Файл блокчейна не найден, создаю genesis со сложностью 4...");
            let bc = Blockchain::new(4);
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
            Ok(bc)
        }
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let node_url = cli.node_url.unwrap_or_else(|| DEFAULT_NODE_URL.to_string());

    // Init и Wallet команды выполняются локально
    match &cli.command {
        Commands::Init { difficulty } => {
            return cmd_init(*difficulty);
        }
        Commands::Wallet { cmd } => {
            return match cmd {
                WalletCmd::Create { name, password } => cmd_wallet_create(name, password),
                WalletCmd:: Address { name, password } => cmd_wallet_address(name, password),
            };
        }
        Commands::Node { port, connect, http_port } => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(run_node(*port, connect.clone(), *http_port))?;
            return Ok(());
        }
        _ => {}
    }

    // Все остальные команды – HTTP-запросы к ноде
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(run_command(&node_url, cli.command))
}