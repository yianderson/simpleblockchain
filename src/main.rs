mod app;
mod blockchain;
mod network;

use pretty_env_logger;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();
    println!("SimpleBlockchain v0.4.0 (P2P)");
    app::run()
}