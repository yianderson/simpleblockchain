mod app;
mod blockchain;
mod network;
mod http;

use pretty_env_logger;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    pretty_env_logger::init();
    println!("SimpleBlockchain v0.5.0 (P2P + HTTP API)");
    app::run()
}