use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use log::{info, warn, error};
use serde_json;
use crate::network::node::P2PNode;

#[derive(Clone)]
pub struct PeerManager {
    peers: Arc<Mutex<HashSet<SocketAddr>>>,
}

impl PeerManager {
    pub fn new() -> Self {
        PeerManager {
            peers: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub fn add_peer(&self, addr: SocketAddr) {
        let mut peers = self.peers.lock().unwrap();
        peers.insert(addr);
    }

    pub fn remove_peer(&self, addr: SocketAddr) {
        let mut peers = self.peers.lock().unwrap();
        peers.remove(&addr);
    }

    pub fn get_peers(&self) -> Vec<SocketAddr> {
        let peers = self.peers.lock().unwrap();
        peers.iter().cloned().collect()
    }
}

pub async fn handle_connection(
    mut stream: TcpStream,
    addr: SocketAddr,
    node: P2PNode,
    peer_manager: PeerManager,
) {
    info!("Новое подключение от {}", addr);
    peer_manager.add_peer(addr);
    let (reader, mut writer) = stream.split();
    let mut reader = BufReader::new(reader);
    let mut lines = reader.lines();

    loop {
        match lines.next_line().await {
            Ok(Some(line)) => {
                match serde_json::from_str(&line) {
                    Ok(msg) => {
                        if let Some(response) = node.handle_incoming_message(addr, msg).await {
                            let data = serde_json::to_string(&response).unwrap() + "\n";
                            if let Err(e) = writer.write_all(data.as_bytes()).await {
                                error!("Ошибка отправки ответа {}: {}", addr, e);
                                break;
                            }
                        }
                    }
                    Err(e) => warn!("Ошибка парсинга JSON от {}: {}", addr, e),
                }
            }
            Ok(None) => {
                info!("{} отключился", addr);
                break;
            }
            Err(e) => {
                error!("Ошибка чтения от {}: {}", addr, e);
                break;
            }
        }
    }
    peer_manager.remove_peer(addr);
}
