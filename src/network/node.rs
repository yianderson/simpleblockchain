use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;
use log::{info, warn, error};
use serde_json;
use crate::blockchain::*;
use crate::network::message::P2PMessage;
use crate::network::peer::{PeerManager, handle_connection};

#[derive(Clone)]
pub struct P2PNode {
    pub blockchain: Arc<Mutex<Blockchain>>,
    peer_manager: PeerManager,
    listen_port: u16,
}

impl P2PNode {
    pub fn new(blockchain: Arc<Mutex<Blockchain>>, listen_port: u16) -> Self {
        P2PNode {
            blockchain,
            peer_manager: PeerManager::new(),
            listen_port,
        }
    }

    pub async fn start_server(self) -> Result<(), Box<dyn std::error::Error>> {
        let addr = format!("0.0.0.0:{}", self.listen_port);
        let listener = TcpListener::bind(&addr).await?;
        info!("P2P сервер запущен на {}", addr);
        loop {
            let (stream, addr) = listener.accept().await?;
            let node = self.clone();
            let peer_manager = self.peer_manager.clone();
            tokio::spawn(async move {
                handle_connection(stream, addr, node, peer_manager).await;
            });
        }
    }

    pub async fn connect_to(&self, target: SocketAddr) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(target).await?;
        info!("Подключились к {}", target);
        let handshake = P2PMessage::Handshake { version: 1 };
        let data = serde_json::to_string(&handshake).unwrap() + "\n";
        stream.write_all(data.as_bytes()).await?;
        let get_chain = P2PMessage::GetChain;
        let data = serde_json::to_string(&get_chain).unwrap() + "\n";
        stream.write_all(data.as_bytes()).await?;
        let node = self.clone();
        let peer_manager = self.peer_manager.clone();
        tokio::spawn(async move {
            handle_connection(stream, target, node, peer_manager).await;
        });
        Ok(())
    }

    pub async fn handle_incoming_message(&self, from: SocketAddr, msg: P2PMessage) -> Option<P2PMessage> {
        match msg {
            P2PMessage::Handshake { version } => {
                info!("Handshake от {} версия {}", from, version);
                None
            }
            P2PMessage::GetChain => {
                let blockchain = self.blockchain.lock().await;
                let chain = blockchain.chain.clone();
                drop(blockchain);
                Some(P2PMessage::Chain(chain))
            }
            P2PMessage::Chain(chain) => {
                info!("Получена цепочка из {} блоков от {}", chain.len(), from);
                let mut blockchain = self.blockchain.lock().await;
                info!("Текущая длина цепочки: {}", blockchain.chain.len());
                if chain.len() > blockchain.chain.len() {
                    info!("Новая цепочка длиннее, проверяем генезис...");
                    if chain[0].hash == blockchain.chain[0].hash {
                        info!("Генезис совпадает, заменяем цепочку");
                        *blockchain = Blockchain::from_chain(chain, blockchain.difficulty);
                        // Сохраняем в файл
                        match save_blockchain_to_json(&blockchain, "blockchain.json") {
                            Ok(_) => info!("Цепочка успешно сохранена в blockchain.json ({} блоков)", blockchain.chain.len()),
                            Err(e) => error!("Ошибка сохранения цепочки: {}", e),
                        }
                    } else {
                        warn!("Генезис не совпадает: наш {} vs полученный {}",
                              &blockchain.chain[0].hash[..16], &chain[0].hash[..16]);
                    }
                } else {
                    warn!("Полученная цепочка не длиннее текущей");
                }
                None
            }
            P2PMessage::NewTransaction(tx) => {
                info!("Новая транзакция от {}: {} → {}", from, tx.sender, tx.recipient);
                let mut blockchain = self.blockchain.lock().await;
                blockchain.mempool.add_transaction(tx.clone());
                None
            }
            P2PMessage::NewBlock(block) => {
                info!("Новый блок #{} от {}", block.id, from);
                let mut blockchain = self.blockchain.lock().await;
                let last = blockchain.chain.last().unwrap();
                if block.lbhash == last.hash && block.id == last.id + 1 && block.verify_pow(blockchain.difficulty) {
                    blockchain.chain.push(block.clone());
                    for tx in &block.transactions {
                        blockchain.mempool.remove_transaction(tx);
                    }
                    if let Err(e) = save_blockchain_to_json(&blockchain, "blockchain.json") {
                        error!("Не удалось сохранить блокчейн после добавления блока: {}", e);
                    }
                    info!("Блок #{} принят и добавлен", block.id);
                } else {
                    warn!("Блок #{} отклонён: невалидный", block.id);
                }
                None
            }
            P2PMessage::GetBlocksFrom(start_id) => {
                let blockchain = self.blockchain.lock().await;
                let mut blocks = Vec::new();
                for b in &blockchain.chain {
                    if b.id >= start_id {
                        blocks.push(b.clone());
                        if blocks.len() >= 100 { break; }
                    }
                }
                drop(blockchain);
                Some(P2PMessage::Blocks(blocks))
            }
            P2PMessage::Blocks(blocks) => {
                info!("Получено {} блоков от {}", blocks.len(), from);
                let mut blockchain = self.blockchain.lock().await;
                let mut changed = false;
                for block in blocks {
                    if block.id > blockchain.chain.len() as u64 {
                        blockchain.chain.push(block);
                        changed = true;
                    }
                }
                if changed {
                    if let Err(e) = save_blockchain_to_json(&blockchain, "blockchain.json") {
                        error!("Не удалось сохранить блокчейн после получения блоков: {}", e);
                    } else {
                        info!("Добавленные блоки сохранены в файл");
                    }
                }
                None
            }
        }
    }
}
