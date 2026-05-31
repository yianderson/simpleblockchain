use std::sync::Arc;
use axum::{
    extract::{Path, State},
    Json,
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::blockchain::*;
use crate::blockchain::token::{get_token_currency, get_token_stats};
use crate::blockchain::validator::svalidate;
use crate::network::node::P2PNode;
use crate::network::message::P2PMessage;

// ─── Request/Response типы ───────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct SendTxRequest {
    pub sender: String,
    pub recipient: String,
    pub amount: f64,
    pub password: String,
    pub recipient_addr: Option<String>,
}

#[derive(Deserialize)]
pub struct MintRequest {
    pub recipient: String,
    pub amount: f64,
}

// ФИКС #14: теперь handler принимает тело с max_txs и parallel
#[derive(Deserialize)]
pub struct MineRequest {
    #[serde(default = "default_max_txs")]
    pub max_txs: usize,
    #[serde(default)]
    pub parallel: bool,
}

fn default_max_txs() -> usize { 100 }

#[derive(Serialize)]
pub struct TxResponse {
    pub status: String,
    pub message: String,
}

#[derive(Serialize)]
pub struct BalanceResponse {
    pub name: String,
    pub balance_sbt: f64,
    pub balance_units: u64,
}

#[derive(Serialize)]
pub struct BlockInfo {
    pub id: u64,
    pub timestamp: i64,
    pub transactions: Vec<TransactionSimple>,
    pub nonce: u64,
    pub hash: String,
    pub prev_hash: String,
}

#[derive(Serialize)]
pub struct TransactionSimple {
    pub from: String,
    pub to: String,
    pub amount_sbt: f64,
    pub timestamp: i64,
}

// ─── Handlers ────────────────────────────────────────────────────────────────

pub async fn send_transaction(
    State((blockchain, p2p_node)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
    Json(req): Json<SendTxRequest>,
) -> Result<Json<TxResponse>, (StatusCode, String)> {
    let wallet = Wallet::new(&req.sender, &req.password);
    let amount_units = sbt_to_units(req.amount);
    if amount_units == 0 {
        return Err((StatusCode::BAD_REQUEST, "Amount too small".to_string()));
    }
    let recipient_addr = req.recipient_addr.unwrap_or_else(|| "unknown".to_string());

    let mut bc = blockchain.lock().await;
    match bc.add_to_mempool(
        &req.sender,
        &wallet.address,
        &req.recipient,
        &recipient_addr,
        amount_units,
    ) {
        Ok(()) => {
            let tx = bc.mempool.peek_all().last().unwrap().clone();
            let _ = save_blockchain_to_json(&bc, "blockchain.json");
            drop(bc);
            p2p_node.broadcast(P2PMessage::NewTransaction(tx), None).await;
            Ok(Json(TxResponse {
                status: "ok".to_string(),
                message: "Transaction added to mempool".to_string(),
            }))
        }
        Err(e) => Err((StatusCode::BAD_REQUEST, e.to_string())),
    }
}

pub async fn mint_tokens(
    State((blockchain, p2p_node)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
    Json(req): Json<MintRequest>,
) -> Result<Json<TxResponse>, (StatusCode, String)> {
    let amount_units = sbt_to_units(req.amount);
    if amount_units == 0 {
        return Err((StatusCode::BAD_REQUEST, "Amount too small".to_string()));
    }
    let mut bc = blockchain.lock().await;
    let reserve = get_balance("base", &bc);
    if reserve < amount_units {
        return Err((
            StatusCode::BAD_REQUEST,
            format!(
                "Insufficient reserve: have {} SBT, need {} SBT",
                units_to_sbt(reserve),
                req.amount
            ),
        ));
    }
    let genesis_addr =
        "0000000000000000000000000000000000000000000000000000000000000000".to_string();
    match bc.add_to_mempool("base", &genesis_addr, &req.recipient, "unknown", amount_units) {
        Ok(()) => {
            let tx = bc.mempool.peek_all().last().unwrap().clone();
            let _ = save_blockchain_to_json(&bc, "blockchain.json");
            drop(bc);
            p2p_node.broadcast(P2PMessage::NewTransaction(tx), None).await;
            Ok(Json(TxResponse {
                status: "ok".to_string(),
                message: format!("Mint of {} SBT queued for {}", req.amount, req.recipient),
            }))
        }
        Err(e) => Err((StatusCode::BAD_REQUEST, e.to_string())),
    }
}

// ФИКС #3 + #14: принимает MineRequest, выбирает parallel или sequential
pub async fn mine_block(
    State((blockchain, p2p_node)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
    // axum позволяет опциональное тело — если тело пустое, используем defaults
    body: Option<Json<MineRequest>>,
) -> Result<Json<TxResponse>, (StatusCode, String)> {
    let req = body.map(|b| b.0).unwrap_or_default();

    let mut bc = blockchain.lock().await;
    if bc.mempool.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "No transactions in mempool".to_string()));
    }

    log::info!(
        "Mining block: max_txs={}, parallel={}",
        req.max_txs,
        req.parallel
    );

    // ФИКС #3: выбираем режим майнинга на основе флага
    let result = if req.parallel {
        bc.mine_block_parallel(req.max_txs)
    } else {
        bc.mine_block(req.max_txs)
    };

    match result {
        Ok(block) => {
            let _ = save_blockchain_to_json(&bc, "blockchain.json");
            let block_clone = block.clone();
            drop(bc);
            p2p_node.broadcast(P2PMessage::NewBlock(block_clone), None).await;
            Ok(Json(TxResponse {
                status: "ok".to_string(),
                message: format!(
                    "Block #{} mined (nonce={}, parallel={})",
                    block.id, block.nonce, req.parallel
                ),
            }))
        }
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

// ФИКС #14: MineRequest нужен Default для Option<Json<MineRequest>>
impl Default for MineRequest {
    fn default() -> Self {
        MineRequest {
            max_txs: default_max_txs(),
            parallel: false,
        }
    }
}

pub async fn handle_get_balance(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
    Path(name): Path<String>,
) -> Json<BalanceResponse> {
    let bc = blockchain.lock().await;
    let bal = get_balance(&name, &bc);
    Json(BalanceResponse {
        name,
        balance_sbt: units_to_sbt(bal),
        balance_units: bal,
    })
}

pub async fn get_blocks(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<Vec<BlockInfo>> {
    let bc = blockchain.lock().await;
    let blocks: Vec<BlockInfo> = bc
        .chain
        .iter()
        .rev()
        .map(|b| BlockInfo {
            id: b.id,
            timestamp: b.timestamp,
            transactions: b
                .transactions
                .iter()
                .map(|tx| TransactionSimple {
                    from: tx.sender.clone(),
                    to: tx.recipient.clone(),
                    amount_sbt: units_to_sbt(tx.amount),
                    timestamp: tx.timestamp,
                })
                .collect(),
            nonce: b.nonce,
            hash: b.hash.clone(),
            prev_hash: b.lbhash.clone(),
        })
        .collect();
    Json(blocks)
}

pub async fn get_mempool(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<Vec<TransactionSimple>> {
    let bc = blockchain.lock().await;
    let txs: Vec<TransactionSimple> = bc
        .mempool
        .peek_all()
        .iter()
        .map(|tx| TransactionSimple {
            from: tx.sender.clone(),
            to: tx.recipient.clone(),
            amount_sbt: units_to_sbt(tx.amount),
            timestamp: tx.timestamp,
        })
        .collect();
    Json(txs)
}

pub async fn clear_mempool(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<serde_json::Value> {
    let mut bc = blockchain.lock().await;
    let count = bc.mempool.len();
    bc.mempool.clear();
    let _ = save_blockchain_to_json(&bc, "blockchain.json");
    Json(serde_json::json!({ "status": "ok", "cleared": count }))
}

pub async fn get_stats(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<serde_json::Value> {
    let bc = blockchain.lock().await;
    // ФИКС #7 + #11: используем get_token_stats для полной картины эмиссии
    let stats = get_token_stats(&bc);
    let tx_count: usize = bc.chain.iter().map(|b| b.transactions.len()).sum();

    Json(serde_json::json!({
        "blocks": bc.chain.len(),
        "transactions": tx_count,
        "total_reserve_sbt": stats.total_reserve,
        "in_circulation_sbt": stats.in_circulation,
        "remaining_reserve_sbt": stats.remaining_reserve,
        "exchange_rate": if stats.in_circulation > 0.0 { 1.0 / stats.in_circulation } else { 0.0 },
        "difficulty": bc.difficulty,
        "mempool_size": bc.mempool.len(),
    }))
}

pub async fn get_peers(
    State((_, p2p_node)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<Vec<String>> {
    let peers = p2p_node.get_peers().await;
    Json(peers.into_iter().map(|a| a.to_string()).collect())
}

pub async fn validate_chain(
    State((blockchain, _)): State<(Arc<Mutex<Blockchain>>, P2PNode)>,
) -> Json<serde_json::Value> {
    let bc = blockchain.lock().await;
    let (bad_block, valid) = svalidate(&bc);
    Json(serde_json::json!({
        "valid": valid,
        "first_bad_block": if valid { None } else { Some(bad_block) },
        "blocks": bc.chain.len()
    }))
}
