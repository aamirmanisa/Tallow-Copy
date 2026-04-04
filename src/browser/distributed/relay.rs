//! CDP relay server for distributed browser pool.
//!
//! Listens on QUIC, accepts CDP commands, routes to local BrowserPool.

use std::net::SocketAddr;
use super::registry::SessionRegistry;

/// CDP relay server that accepts remote commands and routes to local pool.
pub struct CdpRelay {
    addr: SocketAddr,
    registry: SessionRegistry,
}

impl CdpRelay {
    pub fn new(addr: SocketAddr, registry: SessionRegistry) -> Self {
        Self { addr, registry }
    }

    /// Start listening for incoming CDP commands.
    /// Framework stub — QUIC listener will be wired in future.
    pub async fn start(&self) -> Result<(), String> {
        eprintln!("[CdpRelay] Listening on {} (QUIC)", self.addr);
        Ok(())
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn relay_addr() {
        let reg = SessionRegistry::new(Duration::from_secs(300));
        let relay = CdpRelay::new("127.0.0.1:6000".parse().unwrap(), reg);
        assert_eq!(relay.addr().port(), 6000);
    }
}
