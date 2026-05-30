use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;
use log::{info, warn, error, debug};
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
        let handshake = P2PMessage::Handshake {
            version: 1,
            p2p_port: self.listen_port,
        };
        let data = serde_json::to_string(&handshake)? + "\n";
        stream.write_all(data.as_bytes()).await?;
        let get_chain = P2PMessage::GetChain;
        let data = serde_json::to_string(&get_chain)? + "\n";
        stream.write_all(data.as_bytes()).await?;
        let node = self.clone();
        let peer_manager = self.peer_manager.clone();
        tokio::spawn(async move {
            handle_connection(stream, target, node, peer_manager).await;
        });
        Ok(())
    }

    /// Рассылка всем пирам (кроме exclude)
    pub async fn broadcast(&self, msg: P2PMessage, exclude: Option<SocketAddr>) {
        let peers = self.peer_manager.get_peers();
        if peers.is_empty() {
            warn!("Broadcast: нет подключенных пиров");
            return;
        }
        let msg_type = match msg {
            P2PMessage::NewTransaction(_) => "NewTransaction",
            P2PMessage::NewBlock(_) => "NewBlock",
            _ => "unknown",
        };
        info!("Broadcast {} сообщения {} пирам", msg_type, peers.len());
        for peer in peers {
            if Some(peer) == exclude { continue; }
            if let Err(e) = self.send_message(peer, msg.clone()).await {
                error!("Не удалось отправить сообщение {}: {}", peer, e);
            } else {
                debug!("Сообщение отправлено пиру {}", peer);
            }
        }
    }

    async fn send_message(&self, target: SocketAddr, msg: P2PMessage) -> Result<(), Box<dyn std::error::Error>> {
        let mut stream = TcpStream::connect(target).await?;
        let data = serde_json::to_string(&msg)? + "\n";
        stream.write_all(data.as_bytes()).await?;
        Ok(())
    }

    pub async fn get_peers(&self) -> Vec<SocketAddr> {
        self.peer_manager.get_peers()
    }

    pub async fn handle_incoming_message(&self, from: SocketAddr, msg: P2PMessage) -> Option<P2PMessage> {
        match msg {
            P2PMessage::Handshake { version, p2p_port } => {
                info!("Handshake от {} версия {}, его P2P порт: {}", from, version, p2p_port);
                let real_addr = SocketAddr::new(from.ip(), p2p_port);
                self.peer_manager.add_peer(real_addr);
                info!("Пир {} добавлен в список", real_addr);
                Some(P2PMessage::Handshake {
                    version: 1,
                    p2p_port: self.listen_port,
                })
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
                if chain.len() > blockchain.chain.len() {
                    if chain[0].hash == blockchain.chain[0].hash {
                        let temp_bc = Blockchain::from_chain(chain.clone(), blockchain.difficulty);
                        if crate::blockchain::validator::svalidate(&temp_bc).1 {
                            *blockchain = temp_bc;
                            let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
                            info!("Цепочка заменена на более длинную ({} блоков)", blockchain.chain.len());
                        } else {
                            warn!("Получена невалидная цепочка");
                        }
                    } else {
                        warn!("Генезис не совпадает");
                    }
                }
                None
            }
            P2PMessage::NewTransaction(tx) => {
                info!("Новая транзакция от {}: {} -> {}", from, tx.sender, tx.recipient);
                let mut blockchain = self.blockchain.lock().await;
                blockchain.mempool.add_transaction(tx);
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
                    let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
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
                let mut new_chain = blockchain.chain.clone();
                let mut added = false;
                for block in blocks {
                    if block.id == new_chain.len() as u64 && block.lbhash == new_chain.last().unwrap().hash {
                        new_chain.push(block);
                        added = true;
                    } else {
                        break;
                    }
                }
                if added && new_chain.len() > blockchain.chain.len() {
                    let temp_bc = Blockchain::from_chain(new_chain.clone(), blockchain.difficulty);
                    if crate::blockchain::validator::svalidate(&temp_bc).1 {
                        *blockchain = temp_bc;
                        let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
                        info!("Цепочка обновлена после получения блоков, теперь {} блоков", blockchain.chain.len());
                    }
                }
                None
            }
        }
    }
}
