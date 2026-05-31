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
const DEFAULT_NODE_URL: &str = "http://127.0.0.1:8088";

#[derive(Parser)]
#[command(
    name = "blockchain",
    // ФИКС #11: версия совпадает с Cargo.toml
    about = "SimpleBlockchain CLI (P2P + HTTP)",
    version = "0.6.0"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[arg(short, long)]
    node_url: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Инициализировать новый блокчейн
    Init { difficulty: usize },

    /// Отправить токены (через HTTP к ноде)
    Send {
        sender: String,
        recipient: String,
        amount: f64,
        #[arg(short, long)]
        password: String,
        #[arg(long, default_value = "unknown")]
        recipient_addr: String,
    },

    /// Замайнить блок
    // ФИКС #13: --parallel теперь реально передаётся в HTTP body
    Mine {
        #[arg(short, long, default_value_t = 10)]
        max_txs: usize,
        /// Использовать параллельный майнинг (rayon)
        #[arg(long)]
        parallel: bool,
    },

    /// Управление мемпулом
    Mempool {
        #[command(subcommand)]
        cmd: MempoolCmd,
    },

    /// Операции с кошельком (локально)
    Wallet {
        #[command(subcommand)]
        cmd: WalletCmd,
    },

    /// Проверить баланс
    Balance { name: String },

    /// Показать блоки
    Blocks { limit: usize },

    /// Выпустить токены из резерва
    Mint { recipient: String, amount: f64 },

    /// Валидировать блокчейн
    Validate,

    /// Статистика
    Stats,

    /// Запустить ноду (P2P + HTTP)
    Node {
        #[arg(short, long, default_value_t = 8000)]
        port: u16,
        #[arg(short, long)]
        connect: Vec<String>,
        #[arg(long, default_value_t = 8088)]
        http_port: u16,
    },

    /// Подключиться к другой ноде
    Connect { addr: String },

    /// Показать пиров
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

// ─── Локальные команды ───────────────────────────────────────────────────────

fn cmd_init(difficulty: usize) -> Result<(), Box<dyn Error>> {
    let bc = Blockchain::new(difficulty);
    save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
    println!("✓ Блокчейн создан | difficulty={} | genesis hash={}", difficulty, bc.chain[0].hash);
    Ok(())
}

fn cmd_wallet_create(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let w = Wallet::new(name, password);
    println!("✓ Кошелёк создан\n  Имя:    {}\n  Адрес:  {}", name, w.address);
    println!("  ⚠ Сохрани пароль — восстановить нельзя!");
    Ok(())
}

fn cmd_wallet_address(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let w = Wallet::new(name, password);
    println!("Адрес {}: {}", name, w.address);
    Ok(())
}

async fn run_node(port: u16, connect: Vec<String>, http_port: u16) -> Result<(), Box<dyn Error>> {
    let blockchain = Arc::new(tokio::sync::Mutex::new(
        load_or_init_blockchain().expect("Failed to load blockchain"),
    ));
    let node = P2PNode::new(blockchain.clone(), port);

    let node_p2p = node.clone();
    tokio::spawn(async move {
        if let Err(e) = node_p2p.start_server().await {
            eprintln!("Ошибка P2P: {}", e);
        }
    });

    for addr_str in connect {
        match addr_str.parse::<SocketAddr>() {
            Ok(addr) => {
                let node = node.clone();
                tokio::spawn(async move {
                    if let Err(e) = node.connect_to(addr).await {
                        eprintln!("Ошибка подключения к {}: {}", addr, e);
                    }
                });
            }
            Err(_) => eprintln!("Неверный адрес: {}", addr_str),
        }
    }

    let node_http = node.clone();
    tokio::spawn(async move {
        if let Err(e) = http::run_http_server(blockchain, node_http, http_port).await {
            eprintln!("Ошибка HTTP: {}", e);
        }
    });

    info!("Нода запущена | P2P={} | HTTP={}", port, http_port);
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}

// ─── HTTP-клиентские команды ─────────────────────────────────────────────────

async fn run_command(node_url: &str, cmd: Commands) -> Result<(), Box<dyn Error>> {
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(300)) // майнинг может занять время
        .build()?;

    match cmd {
        Commands::Init { .. } | Commands::Wallet { .. } | Commands::Node { .. } => unreachable!(),

        Commands::Send { sender, recipient, amount, password, recipient_addr } => {
            let body = json!({
                "sender": sender, "recipient": recipient,
                "amount": amount, "password": password,
                "recipient_addr": recipient_addr
            });
            print_response(client.post(&format!("{}/transaction", node_url)).json(&body).send().await?).await?;
        }

        // ФИКС #13: parallel реально передаётся в тело запроса
        Commands::Mine { max_txs, parallel } => {
            println!("⛏ Майним блок... (parallel={}, это может занять время)", parallel);
            let body = json!({ "max_txs": max_txs, "parallel": parallel });
            print_response(client.post(&format!("{}/mine", node_url)).json(&body).send().await?).await?;
        }

        Commands::Mempool { cmd } => match cmd {
            MempoolCmd::List => print_response(client.get(&format!("{}/mempool", node_url)).send().await?).await?,
            MempoolCmd::Clear => print_response(client.post(&format!("{}/mempool/clear", node_url)).send().await?).await?,
        },

        Commands::Balance { name } => {
            print_response(client.get(&format!("{}/balance/{}", node_url, name)).send().await?).await?;
        }

        Commands::Blocks { limit } => {
            let resp = client.get(&format!("{}/blocks", node_url)).send().await?;
            let text = resp.text().await?;
            let blocks: serde_json::Value = serde_json::from_str(&text)?;
            let output = if limit > 0 {
                if let Some(arr) = blocks.as_array() {
                    serde_json::Value::Array(arr.iter().take(limit).cloned().collect())
                } else { blocks }
            } else { blocks };
            println!("{}", serde_json::to_string_pretty(&output)?);
        }

        Commands::Mint { recipient, amount } => {
            println!("⛏ Mint — майним блок эмиссии...");
            let body = json!({ "recipient": recipient, "amount": amount });
            print_response(client.post(&format!("{}/mint", node_url)).json(&body).send().await?).await?;
        }

        Commands::Validate => {
            print_response(client.get(&format!("{}/validate", node_url)).send().await?).await?;
        }

        Commands::Stats => {
            print_response(client.get(&format!("{}/stats", node_url)).send().await?).await?;
        }

        Commands::Connect { addr } => {
            let body = json!({ "addr": addr });
            print_response(client.post(&format!("{}/connect", node_url)).json(&body).send().await?).await?;
        }

        Commands::Peers => {
            print_response(client.get(&format!("{}/peers", node_url)).send().await?).await?;
        }
    }
    Ok(())
}

async fn print_response(resp: reqwest::Response) -> Result<(), Box<dyn Error>> {
    let status = resp.status();
    let text = resp.text().await?;
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(json) => println!("{}", serde_json::to_string_pretty(&json)?),
        Err(_) => println!("{}", text),
    }
    if !status.is_success() {
        eprintln!("HTTP {}", status);
    }
    Ok(())
}

// ─── Точка входа ────────────────────────────────────────────────────────────

fn load_or_init_blockchain() -> Result<Blockchain, BlockchainError> {
    match load_blockchain_from_json(BLOCKCHAIN_PATH) {
        Ok(bc) => Ok(bc),
        Err(_) => {
            warn!("Создаю новый блокчейн (difficulty=4)...");
            let bc = Blockchain::new(4);
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
            Ok(bc)
        }
    }
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let node_url = cli.node_url.unwrap_or_else(|| DEFAULT_NODE_URL.to_string());

    match &cli.command {
        Commands::Init { difficulty } => return cmd_init(*difficulty),
        Commands::Wallet { cmd } => {
            return match cmd {
                WalletCmd::Create { name, password } => cmd_wallet_create(name, password),
                WalletCmd::Address { name, password } => cmd_wallet_address(name, password),
            };
        }
        Commands::Node { port, connect, http_port } => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(run_node(*port, connect.clone(), *http_port))?;
            return Ok(());
        }
        _ => {}
    }

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(run_command(&node_url, cli.command))
}
