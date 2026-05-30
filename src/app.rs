use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;
use chrono::DateTime;
use clap::{Parser, Subcommand};
use log::*;

use crate::blockchain::*;
use crate::blockchain::validator::svalidate;
use crate::network::node::P2PNode;

const BLOCKCHAIN_PATH: &str = "blockchain.json";

#[derive(Parser)]
#[command(name = "blockchain", about = "SimpleBlockchain CLI с P2P", version = "0.4.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init { difficulty: usize },
    Send {
        sender: String,
        recipient: String,
        amount: f64,
        #[arg(short, long)]
        password: String,
        #[arg(long, default_value = "unknown")]
        recipient_addr: String,
    },
    Mine {
        #[arg(short, long, default_value_t = 10)]
        max_txs: usize,
        #[arg(long)]
        parallel: bool,
    },
    Mempool {
        #[command(subcommand)]
        cmd: MempoolCmd,
    },
    Wallet {
        #[command(subcommand)]
        cmd: WalletCmd,
    },
    Balance { name: String },
    Blocks { limit: usize },
    Mint { recipient: String, amount: f64 },
    Validate,
    Stats,
    Node {
        #[arg(short, long, default_value_t = 8000)]
        port: u16,
        #[arg(short, long)]
        connect: Vec<String>,
    },
    Connect { addr: String },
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
    match cli.command {
        Commands::Init { difficulty } => cmd_init(difficulty),
        Commands::Send { sender, recipient, amount, password, recipient_addr } => {
            cmd_send(&sender, &recipient, amount, &password, &recipient_addr)
        }
        Commands::Mine { max_txs, parallel } => cmd_mine(max_txs, parallel),
        Commands::Mempool { cmd } => match cmd {
            MempoolCmd::List => cmd_mempool_list(),
            MempoolCmd::Clear => cmd_mempool_clear(),
        },
        Commands::Wallet { cmd } => match cmd {
            WalletCmd::Create { name, password } => cmd_wallet_create(&name, &password),
            WalletCmd::Address { name, password } => cmd_wallet_address(&name, &password),
        },
        Commands::Balance { name } => cmd_balance(&name),
        Commands::Blocks { limit } => cmd_blocks(limit),
        Commands::Mint { recipient, amount } => cmd_mint(&recipient, amount),
        Commands::Validate => cmd_validate(),
        Commands::Stats => cmd_stats(),
        Commands::Node { port, connect } => {
            let blockchain = Arc::new(tokio::sync::Mutex::new(
                load_or_init_blockchain().expect("Failed to load blockchain")
            ));
            let node = P2PNode::new(blockchain, port);
            // Создаём tokio runtime и запускаем в нём ноду
            let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");
            rt.block_on(async {
                let node_clone = node.clone();
                tokio::spawn(async move {
                    if let Err(e) = node_clone.start_server().await {
                        eprintln!("Ошибка запуска сервера: {}", e);
                    }
                });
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
                // Бесконечное ожидание, чтобы сервер работал
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            });
            unreachable!()
        }
        Commands::Connect { addr } => {
            let addr = addr.parse::<SocketAddr>()?;
            let blockchain = Arc::new(tokio::sync::Mutex::new(
                load_or_init_blockchain().expect("Failed to load blockchain")
            ));
            let node = P2PNode::new(blockchain, 0);
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                if let Err(e) = node.connect_to(addr).await {
                    eprintln!("Ошибка подключения: {}", e);
                }
            });
            Ok(())
        }
        Commands::Peers => {
            println!("Список пиров доступен только при запущенном узле (команда node).");
            Ok(())
        }
    }
}

// --- Все остальные команды (они остаются без изменений) ---

fn cmd_init(difficulty: usize) -> Result<(), Box<dyn Error>> {
    let bc = Blockchain::new(difficulty);
    save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
    println!("✓ Новый блокчейн создан: {} блоков", bc.len());
    Ok(())
}

fn cmd_send(sender: &str, recipient: &str, amount_sbt: f64, password: &str, recipient_addr: &str) -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init_blockchain()?;
    let wallet = Wallet::new(sender, password);
    let amount_units = sbt_to_units(amount_sbt);
    if amount_units == 0 {
        println!("✗ Сумма слишком мала");
        return Ok(());
    }
    match bc.add_to_mempool(sender, &wallet.address, recipient, recipient_addr, amount_units) {
        Ok(()) => {
            println!("✓ Транзакция добавлена в mempool");
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
        }
        Err(e) => println!("✗ {}", e),
    }
    Ok(())
}

fn cmd_mine(max_txs: usize, parallel: bool) -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init_blockchain()?;
    if bc.mempool.is_empty() {
        println!("✗ Нет транзакций в mempool");
        return Ok(());
    }
    println!("⛏️  Майнинг блока...");
    let start = std::time::Instant::now();
    let result = if parallel { bc.mine_block_parallel(max_txs) } else { bc.mine_block(max_txs) };
    match result {
        Ok(block) => {
            println!("✓ Блок #{} найден за {:?}", block.id, start.elapsed());
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
        }
        Err(e) => println!("✗ {}", e),
    }
    Ok(())
}

fn cmd_mempool_list() -> Result<(), Box<dyn Error>> {
    let bc = load_or_init_blockchain()?;
    let pending = bc.mempool.peek_all();
    if pending.is_empty() {
        println!("📭 Mempool пуст");
    } else {
        for (i, tx) in pending.iter().enumerate() {
            println!("  {}. {} → {}  {} SBT", i+1, tx.sender, tx.recipient, units_to_sbt(tx.amount));
        }
    }
    Ok(())
}

fn cmd_mempool_clear() -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init_blockchain()?;
    bc.mempool.clear();
    save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
    println!("✓ Mempool очищен");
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

fn cmd_balance(name: &str) -> Result<(), Box<dyn Error>> {
    let bc = load_or_init_blockchain()?;
    let bal = get_balance(name, &bc);
    println!("Баланс {}: {} SBT", name, units_to_sbt(bal));
    Ok(())
}

fn cmd_blocks(limit: usize) -> Result<(), Box<dyn Error>> {
    let bc = load_or_init_blockchain()?;
    let iter: Vec<_> = if limit == 0 {
        bc.chain.iter().rev().collect()
    } else {
        bc.chain.iter().rev().take(limit).collect()
    };
    for block in iter {
        let dt = DateTime::from_timestamp(block.timestamp, 0).unwrap_or_default();
        println!("#{}  {} транзакций  {}", block.id, block.transactions.len(), dt.format("%H:%M:%S"));
    }
    Ok(())
}

fn cmd_mint(recipient: &str, amount_sbt: f64) -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init_blockchain()?;
    let amount_units = sbt_to_units(amount_sbt);
    let reserve = get_balance("base", &bc);
    if reserve < amount_units {
        println!("✗ Недостаточно резерва");
        return Ok(());
    }
    let genesis_addr = "0000000000000000000000000000000000000000000000000000000000000000";
    match bc.add_to_mempool("base", genesis_addr, recipient, "unknown", amount_units) {
        Ok(()) => {
            println!("✓ Выпущено {} SBT → {}", amount_sbt, recipient);
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
        }
        Err(e) => println!("✗ {}", e),
    }
    Ok(())
}

fn cmd_validate() -> Result<(), Box<dyn Error>> {
    let bc = load_or_init_blockchain()?;
    let (bad, ok) = svalidate(&bc);
    if ok {
        println!("✓ Блокчейн валиден");
    } else {
        println!("✗ Невалиден, блок #{}", bad);
    }
    Ok(())
}

fn cmd_stats() -> Result<(), Box<dyn Error>> {
    let bc = load_or_init_blockchain()?;
    println!("Блоков: {}", bc.len());
    println!("Сложность: {}", bc.difficulty);
    Ok(())
}
