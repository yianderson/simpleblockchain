pub mod handlers;

use std::sync::Arc;
use axum::{
    routing::{get, post},
    Router,
};
use tokio::sync::Mutex;
use tower_http::cors::{CorsLayer, Any};

use crate::blockchain::Blockchain;
use crate::network::node::P2PNode;

pub async fn run_http_server(
    blockchain: Arc<Mutex<Blockchain>>,
    p2p_node: P2PNode,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let app = Router::new()
        .route("/transaction", post(handlers::send_transaction))
        .route("/mint", post(handlers::mint_tokens))
        .route("/mine", post(handlers::mine_block))
        .route("/balance/:name", get(handlers::handle_get_balance))
        .route("/blocks", get(handlers::get_blocks))
        .route("/mempool", get(handlers::get_mempool))
        .route("/mempool/clear", post(handlers::clear_mempool))
        .route("/stats", get(handlers::get_stats))
        .route("/peers", get(handlers::get_peers))
        .route("/validate", get(handlers::validate_chain))
        .layer(CorsLayer::new().allow_origin(Any))
        .with_state((blockchain, p2p_node));

    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    log::info!("HTTP сервер запущен на http://{}", addr);
    axum::serve(listener, app).await?;
    Ok(())
}
