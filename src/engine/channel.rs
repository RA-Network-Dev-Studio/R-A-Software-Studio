//! Noise XX per peer. Trust records are scoped to a tailnet node ID, never a display name.
use super::*;
use sha2::{Digest, Sha256};
use snow::{HandshakeState, TransportState};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};
use zeroize::Zeroizing;
const DOMAIN: &[u8] = b"RA-Studio/peer-pins/v1";
const MAX: usize = 21 * 1024 * 1024;
const BLOCK: usize = 65535;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PinRecord {
    fingerprint: String,
    pinned_at: i64,
}
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum StoredPin {
    Legacy(String),
    Current(PinRecord),
}
fn valid_fingerprint(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn short_authentication_string(handshake_hash: &[u8]) -> Result<String> {
    let prefix: [u8; 8] = handshake_hash
        .get(..8)
        .context("invalid Noise handshake hash")?
        .try_into()?;
    Ok(format!("{:06}", u64::from_be_bytes(prefix) % 1_000_000))
}
pub struct Identity {
    key: Zeroizing<[u8; 32]>,
    pub(super) data_key: Option<crate::sealed::DataKey>,
    recovery_key: std::sync::Mutex<Option<crate::recovery::RecoveryKey>>,
    pub(super) dir: PathBuf,
    allowed: Mutex<HashMap<String, String>>,
    pins: Mutex<HashMap<String, PinRecord>>,
    pin_revision: AtomicU64,
    pub(super) handshakes: tokio::sync::Semaphore,
    pub(super) listeners: tokio::sync::Semaphore,
    pub(super) voice: tokio::sync::watch::Sender<bool>,
}
impl Identity {
    pub fn new(
        key: Zeroizing<[u8; 32]>,
        dir: PathBuf,
        data_key: Option<crate::sealed::DataKey>,
    ) -> Result<Self> {
        let path = dir.join("security/peer-pins.enc");
        let pins = if path.try_exists()? {
            let plain = crate::vault::read_with(&path, DOMAIN, false, data_key.as_ref())?;
            let stored: HashMap<String, StoredPin> = serde_json::from_slice(&plain)?;
            let mut migrated = false;
            let mut pins = HashMap::with_capacity(stored.len());
            for (node, pin) in stored {
                let record = match pin {
                    StoredPin::Legacy(fingerprint) => {
                        migrated = true;
                        PinRecord {
                            fingerprint,
                            pinned_at: 0,
                        }
                    }
                    StoredPin::Current(record) => record,
                };
                ensure!(
                    !node.is_empty()
                        && node.encode_utf16().count() <= 255
                        && valid_fingerprint(&record.fingerprint)
                        && record.pinned_at >= 0,
                    "invalid peer pin"
                );
                pins.insert(node, record);
            }
            if migrated {
                crate::vault::save_with(
                    &path,
                    DOMAIN,
                    serde_json::to_vec(&pins)?,
                    data_key.as_ref(),
                )?;
            }
            pins
        } else {
            HashMap::new()
        };
        Ok(Self {
            key,
            data_key,
            recovery_key: std::sync::Mutex::new(None),
            dir,
            allowed: Default::default(),
            pins: Mutex::new(pins),
            pin_revision: AtomicU64::new(0),
            handshakes: tokio::sync::Semaphore::new(4),
            listeners: tokio::sync::Semaphore::new(12),
            voice: tokio::sync::watch::channel(false).0,
        })
    }
    pub fn set_recovery_key(&self, key: Option<crate::recovery::RecoveryKey>) {
        *self
            .recovery_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = key;
    }
    pub(super) fn recovery_key(&self) -> Option<crate::recovery::RecoveryKey> {
        self.recovery_key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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
        self.pins
            .lock()
            .ok()?
            .get(node)
            .map(|pin| pin.fingerprint.clone())
    }
    pub fn pin_info(&self, node: &str) -> Option<(String, i64)> {
        self.pins
            .lock()
            .ok()?
            .get(node)
            .map(|pin| (pin.fingerprint.clone(), pin.pinned_at))
    }
    pub fn forget(&self, node: &str) -> Result<bool> {
        let mut pins = self
            .pins
            .lock()
            .map_err(|_| anyhow::anyhow!("pin storage"))?;
        if !pins.contains_key(node) {
            return Ok(false);
        }
        let mut next = pins.clone();
        next.remove(node);
        crate::vault::save_with(
            &self.dir.join("security/peer-pins.enc"),
            DOMAIN,
            serde_json::to_vec(&next)?,
            self.data_key.as_ref(),
        )?;
        *pins = next;
        self.pin_revision.fetch_add(1, Ordering::AcqRel);
        Ok(true)
    }
    #[cfg(test)]
    pub(super) fn trust(&self, node: &str, key: &[u8]) -> Result<()> {
        self.trust_at(node, key, self.pin_revision.load(Ordering::Acquire))
    }
    fn trust_at(&self, node: &str, key: &[u8], revision: u64) -> Result<()> {
        ensure!(
            !node.is_empty() && node.encode_utf16().count() <= 255,
            "invalid peer node"
        );
        ensure!(
            self.pin_revision.load(Ordering::Acquire) == revision,
            "peer trust changed during pairing"
        );
        let fingerprint = hex::encode(Sha256::digest(key));
        let mut pins = self
            .pins
            .lock()
            .map_err(|_| anyhow::anyhow!("pin storage"))?;
        if let Some(pin) = pins.get(node) {
            ensure!(
                crate::vault::equal(pin.fingerprint.as_bytes(), fingerprint.as_bytes()),
                "peer key changed"
            );
        } else {
            ensure!(pins.len() < 4096, "pin limit");
            let mut next = pins.clone();
            next.insert(
                node.into(),
                PinRecord {
                    fingerprint,
                    pinned_at: now(),
                },
            );
            crate::vault::save_with(
                &self.dir.join("security/peer-pins.enc"),
                DOMAIN,
                serde_json::to_vec(&next)?,
                self.data_key.as_ref(),
            )?;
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
    pub(super) async fn handshake<S, M>(
        &self,
        sock: &mut S,
        ip: &str,
        initiator: bool,
        display: &str,
        tx: &Tx,
        allow_pairing: bool,
    ) -> Result<(TransportState, String)>
    where
        S: futures_util::Stream<Item = std::result::Result<M, M::Err>>
            + futures_util::Sink<M>
            + Unpin,
        M: Packet,
    {
        use futures_util::{SinkExt, StreamExt};
        let node = self.node(ip)?;
        let pin_revision = self.pin_revision.load(Ordering::Acquire);
        let mut h = if allow_pairing {
            self.start(initiator)?
        } else {
            let builder = snow::Builder::new("Noise_XX_25519_ChaChaPoly_SHA256".parse()?)
                .local_private_key(self.key.as_ref())?
                .prologue(b"RA-Studio/voice-presence/v1")?;
            if initiator {
                builder.build_initiator()?
            } else {
                builder.build_responder()?
            }
        };
        let mut buf = [0; 512];
        let mut remote = String::new();
        tokio::time::timeout(ms(8000), async {
            for turn in 0..3 {
                if initiator
                    && turn == 2
                    && let Some(pin) = self.fingerprint(&node)
                {
                    let fingerprint = hex::encode(Sha256::digest(
                        h.get_remote_static().context("missing public key")?,
                    ));
                    ensure!(
                        crate::vault::equal(pin.as_bytes(), fingerprint.as_bytes()),
                        "peer key changed"
                    );
                }
                if (turn % 2 == 0) == initiator {
                    let n = h.write_message(
                        if turn == 2 { display.as_bytes() } else { &[] },
                        &mut buf,
                    )?;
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
            Ok::<_, anyhow::Error>(())
        })
        .await
        .context("network handshake timed out")??;
        ensure!(self.node(ip)? == node, "node changed");
        let key = h.get_remote_static().context("missing public key")?;
        let fingerprint = hex::encode(Sha256::digest(key));
        if let Some(stored) = self.fingerprint(&node) {
            ensure!(
                crate::vault::equal(stored.as_bytes(), fingerprint.as_bytes()),
                "peer key changed"
            );
        } else {
            ensure!(allow_pairing, "unpaired presence connection");
            let (decision, response) = tokio::sync::oneshot::channel();
            let sas = short_authentication_string(h.get_handshake_hash())?;
            tx.send(Event::Pair(
                json!({
                    "type":"LOCAL_PAIR_REQUEST", "ip":ip, "fingerprint":fingerprint, "sas":sas,
                    "name":remote, "node":node,
                }),
                decision,
            ))
            .await?;
            ensure!(
                matches!(
                    tokio::time::timeout(ms(60000), response).await,
                    Ok(Ok(true))
                ),
                "peer approval declined or expired"
            );
            ensure!(self.node(ip)? == node, "node changed");
            self.trust_at(&node, key, pin_revision)?;
        }
        ensure!(
            self.pin_revision.load(Ordering::Acquire) == pin_revision,
            "peer trust changed during handshake"
        );
        let mut transport = h.into_transport_mode()?;
        let expected = b"RA-Studio/pair-approved/v1";
        let n = transport.write_message(expected, &mut buf)?;
        sock.send(M::packet(buf[..n].to_vec()))
            .await
            .map_err(|_| anyhow::anyhow!("approval write"))?;
        let proof = sock
            .next()
            .await
            .and_then(|r| r.ok())
            .and_then(Packet::bytes)
            .context("peer approval")?;
        ensure!(proof.len() == expected.len() + 16, "peer approval payload");
        let n = transport.read_message(&proof, &mut buf)?;
        ensure!(&buf[..n] == expected, "peer approval payload");
        Ok((transport, remote))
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
    #[tokio::test]
    async fn network_handshake_times_out_without_peer_response() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let identity = Identity::new(Zeroizing::new([1; 32]), directory.path().to_owned(), None)?;
        identity.refresh(&json!({
            "peers":[{"id":"device","tailscaleIp":"127.0.0.1","online":true}]
        }));
        let (stream, _peer) = tokio::io::duplex(1024);
        let mut socket = tokio_tungstenite::WebSocketStream::from_raw_socket(
            stream,
            tokio_tungstenite::tungstenite::protocol::Role::Client,
            None,
        )
        .await;
        let (tx, _) = tokio::sync::mpsc::channel(1);
        let started = tokio::time::Instant::now();
        let failure = identity
            .handshake(&mut socket, "127.0.0.1", true, "local", &tx, true)
            .await
            .expect_err("silent peer must time out");
        assert_eq!(failure.to_string(), "network handshake timed out");
        assert!(started.elapsed() < ms(10000));
        Ok(())
    }

    #[test]
    fn legacy_pin_records_migrate_with_unknown_pin_date() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("security/peer-pins.enc");
        let fingerprint = hex::encode(Sha256::digest([7; 32]));
        crate::vault::save_with(
            &path,
            DOMAIN,
            serde_json::to_vec(&json!({"device":fingerprint}))?,
            None,
        )?;
        let identity = Identity::new(Zeroizing::new([1; 32]), directory.path().to_owned(), None)?;
        assert_eq!(identity.pin_info("device"), Some((fingerprint.clone(), 0)));
        let migrated = crate::vault::read_with(&path, DOMAIN, false, None)?;
        let migrated: V = serde_json::from_slice(&migrated)?;
        assert_eq!(migrated["device"]["fingerprint"], fingerprint);
        assert_eq!(migrated["device"]["pinned_at"], 0);
        Ok(())
    }

    #[test]
    fn pins_and_records() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path().to_owned();
        let a = Identity::new(Zeroizing::new([1; 32]), dir.clone(), None)?;
        let b = Identity::new(Zeroizing::new([2; 32]), dir.clone(), None)?;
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
        assert_eq!(
            short_authentication_string(x.get_handshake_hash())?,
            short_authentication_string(y.get_handshake_hash())?
        );
        a.trust("device", x.get_remote_static().context("key")?)?;
        assert!(
            a.pin_info("device")
                .is_some_and(|(_, pinned_at)| pinned_at > 0)
        );
        assert!(
            Identity::new(Zeroizing::new([1; 32]), dir, None)?
                .trust("device", &[3; 32])
                .is_err()
        );
        assert!(a.forget("device")?);
        assert!(a.fingerprint("device").is_none());
        a.trust("device", &[3; 32])?;
        assert_eq!(
            a.fingerprint("device"),
            Some(hex::encode(Sha256::digest([3; 32])))
        );
        assert!(!a.forget("missing-device")?);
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
