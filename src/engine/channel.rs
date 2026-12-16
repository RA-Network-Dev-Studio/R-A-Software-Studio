//! Noise XX per peer. Trust records are scoped to a tailnet node ID, never a display name.
use super::*;
use sha2::{Digest, Sha256};
use snow::{HandshakeState, TransportState};
use std::sync::Mutex;
use zeroize::Zeroizing;
const DOMAIN: &[u8] = b"RA-Studio/peer-pins/v1";
const MAX: usize = 21 * 1024 * 1024;
const BLOCK: usize = 65535;
pub struct Identity {
    key: Zeroizing<[u8; 32]>,
    path: PathBuf,
    allowed: Mutex<HashMap<String, String>>,
    pins: Mutex<HashMap<String, String>>,
}
impl Identity {
    pub fn new(key: Zeroizing<[u8; 32]>, dir: PathBuf) -> Result<Self> {
        let path = dir.join("security/peer-pins.enc");
        let pins = if path.try_exists()? {
            serde_json::from_slice(&crate::vault::read(&path, DOMAIN, false)?)?
        } else {
            HashMap::new()
        };
        Ok(Self {
            key,
            path,
            allowed: Default::default(),
            pins: Mutex::new(pins),
        })
    }
    pub fn refresh(&self, scan: &V) {
        if let Ok(mut peers) = self.allowed.lock() {
            peers.clear();
            for p in scan["peers"].as_array().into_iter().flatten() {
                if p["online"] == true && !text(p, "id").is_empty() {
                    peers.insert(text(p, "tailscaleIp").into(), text(p, "id").into());
                }
            }
        }
    }
    pub fn node(&self, ip: &str) -> Result<String> {
        self.allowed
            .lock()
            .ok()
            .and_then(|m| m.get(ip).cloned())
            .context("unknown device")
    }
    pub fn fingerprint(&self, node: &str) -> Option<String> {
        self.pins.lock().ok()?.get(node).cloned()
    }
    fn trust(&self, node: &str, key: &[u8]) -> Result<()> {
        let value = hex::encode(Sha256::digest(key));
        let mut pins = self
            .pins
            .lock()
            .map_err(|_| anyhow::anyhow!("pin storage"))?;
        if let Some(pin) = pins.get(node) {
            ensure!(
                crate::vault::equal(pin.as_bytes(), value.as_bytes()),
                "peer key changed"
            );
        } else {
            ensure!(pins.len() < 4096, "pin limit");
            let mut next = pins.clone();
            next.insert(node.into(), value);
            crate::vault::save(&self.path, DOMAIN, serde_json::to_vec(&next)?)?;
            *pins = next;
        }
        Ok(())
    }
    fn start(&self, initiator: bool) -> Result<HandshakeState> {
        let builder = snow::Builder::new("Noise_XX_25519_ChaChaPoly_SHA256".parse()?)
            .local_private_key(self.key.as_ref())?
            .prologue(b"RA-Studio/peer/v1")?;
        Ok(if initiator {
            builder.build_initiator()?
        } else {
            builder.build_responder()?
        })
    }
    pub async fn handshake<S, M>(
        &self,
        sock: &mut S,
        ip: &str,
        initiator: bool,
        display: &str,
    ) -> Result<(TransportState, String)>
    where
        S: futures_util::Stream<Item = std::result::Result<M, M::Err>>
            + futures_util::Sink<M>
            + Unpin,
        M: Packet,
    {
        use futures_util::{SinkExt, StreamExt};
        let node = self.node(ip)?;
        let mut h = self.start(initiator)?;
        let mut buf = [0; 512];
        let mut remote = String::new();
        for turn in 0..3 {
            if initiator && turn == 2 {
                ensure!(self.node(ip)? == node, "node changed");
                self.trust(&node, h.get_remote_static().context("missing public key")?)?;
            }
            if (turn % 2 == 0) == initiator {
                let n =
                    h.write_message(if turn == 2 { display.as_bytes() } else { &[] }, &mut buf)?;
                sock.send(M::packet(buf[..n].to_vec()))
                    .await
                    .map_err(|_| anyhow::anyhow!("handshake write"))?;
            } else {
                let b = sock
                    .next()
                    .await
                    .and_then(|r| r.ok())
                    .and_then(Packet::bytes)
                    .context("handshake")?;
                ensure!(b.len() <= 512, "handshake size");
                let n = h.read_message(&b, &mut buf)?;
                if turn == 2 {
                    remote = std::str::from_utf8(&buf[..n])?
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(80)
                        .collect()
                } else {
                    ensure!(n == 0, "handshake payload")
                }
            }
        }
        ensure!(self.node(ip)? == node, "node changed");
        if !initiator {
            self.trust(&node, h.get_remote_static().context("missing public key")?)?;
        }
        Ok((h.into_transport_mode()?, remote))
    }
}
pub trait Packet: Sized {
    type Err;
    fn packet(v: Vec<u8>) -> Self;
    fn bytes(self) -> Option<bytes::Bytes>;
}
macro_rules! packet {
    ($m:ty,$err:ty) => {
        impl Packet for $m {
            type Err = $err;
            fn packet(v: Vec<u8>) -> Self {
                Self::Binary(v.into())
            }
            fn bytes(self) -> Option<bytes::Bytes> {
                if let Self::Binary(b) = self {
                    Some(b)
                } else {
                    None
                }
            }
        }
    };
}
packet!(axum::extract::ws::Message, axum::Error);
packet!(
    tokio_tungstenite::tungstenite::Message,
    tokio_tungstenite::tungstenite::Error
);

// Each record authenticates its continuation flag as well as the payload.
pub fn encode(t: &mut TransportState, v: &V) -> Result<bytes::Bytes> {
    let data = Zeroizing::new(serde_json::to_vec(v)?);
    ensure!(data.len() <= MAX, "frame too large");
    let count = data.len().div_ceil(BLOCK - 17);
    let mut out = vec![0; data.len() + count * 17];
    let mut block = Zeroizing::new(Vec::with_capacity(BLOCK));
    for (i, b) in data.chunks(BLOCK - 17).enumerate() {
        block.clear();
        block.push((i + 1 == count) as u8);
        block.extend_from_slice(b);
        t.write_message(&block, &mut out[i * BLOCK..])?;
    }
    Ok(out.into())
}
pub fn decode(t: &mut TransportState, data: &[u8]) -> Result<V> {
    ensure!(!data.is_empty() && data.len() <= MAX + 8192, "wire size");
    let mut block = Zeroizing::new(vec![0; BLOCK]);
    let mut plain = Zeroizing::new(Vec::with_capacity(data.len()));
    let count = data.len().div_ceil(BLOCK);
    for (i, b) in data.chunks(BLOCK).enumerate() {
        let n = t.read_message(b, &mut block)?;
        ensure!(
            n > 1 && block[0] == (i + 1 == count) as u8,
            "record boundary"
        );
        plain.extend_from_slice(&block[1..n]);
    }
    ensure!(plain.len() <= MAX, "frame size");
    Ok(serde_json::from_slice(&plain)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_and_records() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path().to_owned();
        let a = Identity::new(Zeroizing::new([1; 32]), dir.clone())?;
        let b = Identity::new(Zeroizing::new([2; 32]), dir.clone())?;
        let (mut x, mut y) = (a.start(true)?, b.start(false)?);
        let mut wire = [0; 256];
        let mut buf = [0; 256];
        for from in [true, false, true] {
            let (src, dst) = if from {
                (&mut x, &mut y)
            } else {
                (&mut y, &mut x)
            };
            let n = src.write_message(&[], &mut wire)?;
            dst.read_message(&wire[..n], &mut buf)?;
        }
        a.trust("device", x.get_remote_static().context("key")?)?;
        assert!(
            Identity::new(Zeroizing::new([1; 32]), dir)?
                .trust("device", &[3; 32])
                .is_err()
        );
        let (mut x, mut y) = (x.into_transport_mode()?, y.into_transport_mode()?);
        let value = json!({"test":"x".repeat(150000)});
        let encoded = encode(&mut x, &value)?;
        assert_eq!(decode(&mut y, &encoded)?, value);
        assert!(decode(&mut y, &encoded).is_err());
        let mut bad = encode(&mut x, &value)?.to_vec();
        bad[17] ^= 1;
        assert!(decode(&mut y, &bad).is_err());
        Ok(())
    }
}
