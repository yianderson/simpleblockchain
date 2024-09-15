use log::*;
use pretty_env_logger;

mod blockchain;
mod app;

fn main() {
    pretty_env_logger::init();
    info!("Starting blockchain");

    app::start();
}
