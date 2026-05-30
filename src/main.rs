use std::error::Error;

use log::info;
use pretty_env_logger;

mod app;
mod blockchain;

fn main() -> Result<(), Box<dyn Error>> {
    pretty_env_logger::init();
    info!("SimpleBlockchain v0.2.0 starting");
    app::run()
}