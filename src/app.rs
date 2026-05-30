use std::error::Error;

use chrono::{DateTime, Utc};
use clap::{Parser, Subcommand};
use log::*;

use super::blockchain::*;

const BLOCKCHAIN_PATH: &str = "blockchain.json";

// ─── CLI-структура (clap derive) ────────────────────────────────────────────

#[derive(Parser)]
#[command(
    name = "blockchain",
    about = "SimpleBlockchain CLI — учебный блокчейн на Rust",
    version = "0.2.0"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Инициализировать новый блокчейн (удаляет старый файл)
    Init,

    /// Отправить токены
    ///
    /// Пример: blockchain send John Margo 0.15 --password secret
    Send {
        sender: String,
        recipient: String,
        /// Сумма в SBT (например 0.15)
        amount: f64,
        /// Пароль отправителя (для верификации кошелька)
        #[arg(short, long)]
        password: String,
        /// Адрес кошелька получателя (опционально)
        #[arg(long, default_value = "unknown")]
        recipient_addr: String,
    },

    /// Создать кошелёк
    ///
    /// Пример: blockchain wallet create John --password secret
    #[command(subcommand)]
    Wallet(WalletCommands),

    /// Проверить баланс
    ///
    /// Пример: blockchain balance John
    Balance {
        name: String,
    },

    /// Показать все блоки
    ///
    /// Пример: blockchain blocks
    ///         blockchain blocks --limit 5
    Blocks {
        #[arg(short, long, default_value_t = 0)]
        limit: usize,
    },

    /// Выпустить токены из резерва genesis на кошелёк пользователя
    ///
    /// Пример: blockchain mint John 500
    Mint {
        recipient: String,
        /// Сумма в SBT
        amount: f64,
    },

    /// Валидировать цепочку
    Validate,

    /// Статистика блокчейна
    Stats,
}

#[derive(Subcommand)]
enum WalletCommands {
    /// Создать новый кошелёк
    Create {
        name: String,
        #[arg(short, long)]
        password: String,
    },
    /// Показать адрес кошелька
    Address {
        name: String,
        #[arg(short, long)]
        password: String,
    },
}

// ─── Точка входа ────────────────────────────────────────────────────────────

pub fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init => cmd_init(),
        Commands::Send { sender, recipient, amount, password, recipient_addr } => {
            cmd_send(&sender, &recipient, amount, &password, &recipient_addr)
        }
        Commands::Wallet(w) => match w {
            WalletCommands::Create { name, password } => cmd_wallet_create(&name, &password),
            WalletCommands::Address { name, password } => cmd_wallet_address(&name, &password),
        },
        Commands::Balance { name } => cmd_balance(&name),
        Commands::Blocks { limit } => cmd_blocks(limit),
        Commands::Mint { recipient, amount } => cmd_mint(&recipient, amount),
        Commands::Validate => cmd_validate(),
        Commands::Stats => cmd_stats(),
    }
}

// ─── Команды ────────────────────────────────────────────────────────────────

fn cmd_init() -> Result<(), Box<dyn Error>> {
    let bc = Blockchain::new();
    save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
    println!("✓ Новый блокчейн создан: {} блоков", bc.len());
    println!("  Genesis хеш: {}", hash_block_canonical(&bc.chain[0]));
    Ok(())
}

fn cmd_send(
    sender: &str,
    recipient: &str,
    amount_sbt: f64,
    password: &str,
    recipient_addr: &str,
) -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init()?;

    // Верифицируем кошелёк отправителя
    let wallet = Wallet::new(sender, password);
    info!("Адрес отправителя: {}", wallet.address);

    let amount_units = sbt_to_units(amount_sbt);
    if amount_units == 0 {
        println!("✗ Сумма слишком мала (минимум 0.000001 SBT)");
        return Ok(());
    }

    match bc.new_block(sender, &wallet.address, recipient, recipient_addr, amount_units) {
        Ok(()) => {
            let block = bc.chain.last().unwrap();
            println!("✓ Транзакция выполнена!");
            println!("  Блок #{}  |  {} → {}  |  {} SBT", block.id, sender, recipient, amount_sbt);
            println!("  Хеш: {}", hash_block_canonical(block));
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
        }
        Err(e) => println!("✗ Ошибка: {}", e),
    }
    Ok(())
}

fn cmd_wallet_create(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let wallet = Wallet::new(name, password);
    println!("✓ Кошелёк создан");
    println!("  Имя:    {}", name);
    println!("  Адрес:  {}", wallet.address);
    println!("\n  ⚠ Сохрани пароль — восстановить нельзя!");
    Ok(())
}

fn cmd_wallet_address(name: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let wallet = Wallet::new(name, password);
    println!("Адрес {}: {}", name, wallet.address);
    Ok(())
}

fn cmd_mint(recipient: &str, amount_sbt: f64) -> Result<(), Box<dyn Error>> {
    let mut bc = load_or_init()?;

    let amount_units = sbt_to_units(amount_sbt);
    if amount_units == 0 {
        println!("✗ Сумма слишком мала (минимум 0.000001 SBT)");
        return Ok(());
    }

    // Сколько ещё можно выпустить из резерва genesis
    let reserve = get_balance("base", &bc);
    if reserve < amount_units {
        println!(
            "✗ Недостаточно резерва: доступно {} SBT, запрошено {} SBT",
            units_to_sbt(reserve),
            amount_sbt
        );
        println!("  Подсказка: сделай `blockchain init` чтобы создать новый блокчейн с полным резервом.");
        return Ok(());
    }

    // Транзакция от "base" (резерв genesis) к получателю
    let genesis_addr = "0000000000000000000000000000000000000000000000000000000000000000";
    match bc.new_block("base", genesis_addr, recipient, "unknown", amount_units) {
        Ok(()) => {
            let block = bc.chain.last().unwrap();
            println!("✓ Выпущено {} SBT → {}", amount_sbt, recipient);
            println!("  Блок #{} | Резерв остаток: {} SBT", block.id, units_to_sbt(get_balance("base", &bc)));
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
        }
        Err(e) => println!("✗ Ошибка: {}", e),
    }
    Ok(())
}

fn cmd_balance(name: &str) -> Result<(), Box<dyn Error>> {
    let bc = load_or_init()?;
    let mut wallet_view = Wallet::new(name, "");  // пароль не нужен для баланса
    wallet_view.refresh_balance(&bc);

    println!("Баланс {}: {} SBT  ({} единиц)", name, wallet_view.balance_sbt(), wallet_view.balance_units());

    println!("\nИстория транзакций:");
    let mut found = false;
    for block in &bc.chain {
        if block.sender == name || block.recipient == name {
            found = true;
            let dir = if block.recipient == name { "↓ получил " } else { "↑ отправил" };
            let dt: DateTime<Utc> = DateTime::from_timestamp(block.timestamp, 0).unwrap_or_default();
            println!(
                "  #{:<4}  {}  {:>12} SBT  {}  → {}",
                block.id,
                dir,
                units_to_sbt(block.amount),
                dt.format("%Y-%m-%d %H:%M:%S"),
                if block.recipient == name { &block.sender } else { &block.recipient }
            );
        }
    }
    if !found {
        println!("  Транзакций нет.");
    }
    Ok(())
}

fn cmd_blocks(limit: usize) -> Result<(), Box<dyn Error>> {
    let bc = load_or_init()?;
    let blocks: Vec<_> = if limit > 0 {
        bc.chain.iter().rev().take(limit).collect()
    } else {
        bc.chain.iter().rev().collect()
    };

    println!("Блоков в цепочке: {}", bc.chain.len());
    println!("{:-<72}", "");

    for block in blocks {
        let dt: DateTime<Utc> = DateTime::from_timestamp(block.timestamp, 0).unwrap_or_default();
        let btype = format!("{:?}", block.btype);
        println!(
            "#{:<4}  {:<14}  {} → {}  |  {} SBT",
            block.id,
            btype,
            block.sender,
            block.recipient,
            units_to_sbt(block.amount)
        );
        println!("       {}", dt.format("%Y-%m-%d %H:%M:%S UTC"));
        println!("       lbhash: {}...", &block.lbhash[..24]);
        println!("       hash:   {}...", &hash_block_canonical(block)[..24]);
        println!();
    }
    Ok(())
}

fn cmd_validate() -> Result<(), Box<dyn Error>> {
    let bc = load_or_init()?;
    let (bad_id, valid) = svalidate(&bc);
    if valid {
        println!("✓ Блокчейн валиден ({} блоков)", bc.len());
    } else {
        println!("✗ Невалиден! Первый сломанный блок: #{}", bad_id);
    }
    Ok(())
}

fn cmd_stats() -> Result<(), Box<dyn Error>> {
    let bc = load_or_init()?;

    let (rate, total_sbt) = get_token_currency(&bc);
    let tx_count = bc.chain.iter().filter(|b| !matches!(b.btype, BlockType::GenesisBlock)).count();

    let first_dt: DateTime<Utc> = DateTime::from_timestamp(bc.chain[0].timestamp, 0).unwrap_or_default();
    let last_dt: DateTime<Utc> = DateTime::from_timestamp(bc.chain.last().unwrap().timestamp, 0).unwrap_or_default();

    println!("╔═══════════════════════════════╗");
    println!("║   SimpleBlockchain  Stats     ║");
    println!("╠═══════════════════════════════╣");
    println!("  Блоков:       {}", bc.len());
    println!("  Транзакций:   {}", tx_count);
    println!("  Эмиссия:      {} SBT", total_sbt);
    println!("  Курс:         1 SBT = {:.8}", rate);
    println!("  Genesis:      {}", first_dt.format("%Y-%m-%d %H:%M:%S UTC"));
    println!("  Последний:    {}", last_dt.format("%Y-%m-%d %H:%M:%S UTC"));

    // Топ-5 активных участников
    let mut activity: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    for b in &bc.chain {
        if b.sender != "genesis" {
            *activity.entry(b.sender.as_str()).or_insert(0) += b.amount;
        }
    }
    if !activity.is_empty() {
        println!("\n  Топ отправителей:");
        let mut sorted: Vec<_> = activity.iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (name, amount) in sorted.iter().take(5) {
            println!("    {}: {} SBT", name, units_to_sbt(**amount));
        }
    }
    Ok(())
}

// ─── Хелпер ─────────────────────────────────────────────────────────────────

fn load_or_init() -> Result<Blockchain, Box<dyn Error>> {
    match load_blockchain_from_json(BLOCKCHAIN_PATH) {
        Ok(bc) => Ok(bc),
        Err(_) => {
            warn!("Файл не найден, создаю genesis...");
            let bc = Blockchain::new();
            save_blockchain_to_json(&bc, BLOCKCHAIN_PATH)?;
            Ok(bc)
        }
    }
}