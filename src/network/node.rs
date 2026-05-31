use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;
use log::{info, warn, error, debug};
use serde_json;
use crate::blockchain::*;
use crate::network::message::P2PMessage;
use crate::network::peer::{PeerManager, handle_connection};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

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

    pub async fn start_server(self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let addr = format!("0.0.0.0:{}", self.listen_port);
        let listener = TcpListener::bind(&addr).await?;
        info!("P2P сервер запущен на {}", addr);
        loop {
            let (stream, addr) = listener.accept().await?;
            let node = self.clone();
            let peer_manager = self.peer_manager.clone();

            // Явно указываем тип BoxFuture, чтобы разорвать цикл вывода типов компилятора
            let fut: std::pin::Pin<Box<dyn std::future::Future<Output=()> + Send>> = Box::pin(async move {
                handle_connection(stream, addr, node, peer_manager).await;
            });
            tokio::spawn(fut);
        }
    }

    pub async fn connect_to(&self, target: SocketAddr) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut stream = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(target))
            .await
            .map_err(|_| {
                Box::<dyn std::error::Error + Send + Sync>::from(
                    format!("Таймаут подключения к {}", target)
                )
            })??;

        info!("Подключились к {}", target);

        // Handshake
        let handshake = P2PMessage::Handshake {
            version: 1,
            p2p_port: self.listen_port,
        };
        let data = serde_json::to_string(&handshake)? + "\n";
        stream.write_all(data.as_bytes()).await?;

        // Запрашиваем цепочку
        let get_chain = P2PMessage::GetChain;
        let data = serde_json::to_string(&get_chain)? + "\n";
        stream.write_all(data.as_bytes()).await?;

        // Запрашиваем список пиров сразу при подключении
        let get_peers = P2PMessage::GetPeers;
        let data = serde_json::to_string(&get_peers)? + "\n";
        stream.write_all(data.as_bytes()).await?;

        let node = self.clone();
        let peer_manager = self.peer_manager.clone();

        let fut: std::pin::Pin<Box<dyn std::future::Future<Output=()> + Send>> = Box::pin(async move {
            handle_connection(stream, target, node, peer_manager).await;
        });
        tokio::spawn(fut);
        Ok(())
    }

    pub async fn broadcast(&self, msg: P2PMessage, exclude: Option<SocketAddr>) {
        let peers = self.peer_manager.get_peers();
        if peers.is_empty() {
            warn!("Broadcast: нет подключенных пиров");
            return;
        }
        let msg_type = match &msg {
            P2PMessage::NewTransaction(_) => "NewTransaction",
            P2PMessage::NewBlock(_) => "NewBlock",
            _ => "Other",
        };
        info!("Broadcast {} → {} пиров", msg_type, peers.len());

        let mut handles = Vec::new();
        for peer in peers {
            if Some(peer) == exclude {
                continue;
            }
            let msg_clone = msg.clone();
            let node = self.clone();
            handles.push(tokio::spawn(async move {
                if let Err(e) = node.send_message(peer, msg_clone).await {
                    error!("Не удалось отправить {} {}: {}", msg_type, peer, e);
                } else {
                    debug!("Отправлено пиру {}", peer);
                }
            }));
        }
        for h in handles {
            let _ = h.await;
        }
    }

    async fn send_message(
        &self,
        target: SocketAddr,
        msg: P2PMessage,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        tokio::time::timeout(SEND_TIMEOUT, async {
            let mut stream = TcpStream::connect(target).await?;
            let data = serde_json::to_string(&msg)? + "\n";
            stream.write_all(data.as_bytes()).await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
        })
            .await
            .map_err(|_| {
                Box::<dyn std::error::Error + Send + Sync>::from(
                    format!("Таймаут отправки пиру {}", target)
                )
            })?
    }

    pub async fn get_peers(&self) -> Vec<SocketAddr> {
        self.peer_manager.get_peers()
    }

    pub fn handle_incoming_message(
        &self,
        from: SocketAddr,
        msg: P2PMessage,
    ) -> Pin<Box<dyn Future<Output=Option<P2PMessage>> + Send + '_>> {

        // 2. Обернули всё тело функции в Box::pin(async move { ... })
        Box::pin(async move {
            match msg {
                P2PMessage::Handshake { version, p2p_port } => {
                    info!("Handshake от {} v{}, P2P порт: {}", from, version, p2p_port);
                    let real_addr = SocketAddr::new(from.ip(), p2p_port);
                    self.peer_manager.add_peer(real_addr);
                    Some(P2PMessage::Handshake { version: 1, p2p_port: self.listen_port })
                }

                P2PMessage::GetPeers => {
                    let peers = self.peer_manager.get_peers();
                    let addrs: Vec<String> = peers.into_iter().map(|a| a.to_string()).collect();
                    Some(P2PMessage::Peers(addrs))
                }

                // ИМЕННО ЗДЕСЬ БЫЛА ПРОБЛЕМА. Теперь мы можем использовать обычный tokio::spawn
                P2PMessage::Peers(addrs) => {
                    let node = self.clone();
                    let my_port = self.listen_port;

                    tokio::spawn(async move {
                        for addr_str in addrs {
                            if let Ok(addr) = addr_str.parse::<SocketAddr>() {
                                if addr.port() != my_port && !node.peer_manager.get_peers().contains(&addr) {
                                    let _ = node.connect_to(addr).await;
                                }
                            }
                        }
                    });
                    None
                }

                P2PMessage::GetChain => {
                    let blockchain = self.blockchain.lock().await;
                    Some(P2PMessage::Chain(blockchain.chain.clone()))
                }

                P2PMessage::Chain(chain) => {
                    let mut blockchain = self.blockchain.lock().await;
                    if chain.len() > blockchain.chain.len() && chain[0].hash == blockchain.chain[0].hash {
                        let temp_bc = Blockchain::from_chain(chain.clone(), blockchain.difficulty);
                        if crate::blockchain::validator::svalidate(&temp_bc).1 {
                            *blockchain = temp_bc;
                            let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
                        }
                    }
                    None
                }

                P2PMessage::NewTransaction(tx) => {
                    let mut blockchain = self.blockchain.lock().await;
                    blockchain.mempool.add_transaction(tx);
                    None
                }

                P2PMessage::NewBlock(block) => {
                    let mut blockchain = self.blockchain.lock().await;
                    let last = blockchain.chain.last().unwrap();
                    if block.lbhash == last.hash && block.id == last.id + 1 && block.verify_pow(blockchain.difficulty) {
                        for tx in &block.transactions { blockchain.mempool.remove_transaction(tx); }
                        blockchain.chain.push(block.clone());
                        let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
                    }
                    None
                }

                P2PMessage::GetBlocksFrom(start_id) => {
                    let blockchain = self.blockchain.lock().await;
                    let blocks: Vec<_> = blockchain.chain.iter().filter(|b| b.id >= start_id).take(100).cloned().collect();
                    Some(P2PMessage::Blocks(blocks))
                }

                P2PMessage::Blocks(blocks) => {
                    let mut blockchain = self.blockchain.lock().await;
                    let mut new_chain = blockchain.chain.clone();
                    for block in blocks {
                        let last = new_chain.last().unwrap();
                        if block.id == last.id + 1 && block.lbhash == last.hash { new_chain.push(block); } else { break; }
                    }
                    if new_chain.len() > blockchain.chain.len() {
                        let temp_bc = Blockchain::from_chain(new_chain.clone(), blockchain.difficulty);
                        if crate::blockchain::validator::svalidate(&temp_bc).1 {
                            *blockchain = temp_bc;
                            let _ = save_blockchain_to_json(&blockchain, "blockchain.json");
                        }
                    }
                    None
                }
            }
        })
    }
}