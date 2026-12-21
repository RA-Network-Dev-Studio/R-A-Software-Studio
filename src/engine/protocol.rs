use crate::storage::{Card, Snippet};
use serde_json::{Value as V, json};
use std::time::Instant;
pub const FILE_CHUNK_BYTES: usize = 256 * 1024;
const MAX_FILE_BYTES: u64 = 15 * 1024 * 1024;
pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn msg(kind: &str) -> V {
    json!({"type":kind,"timestamp":now()})
}
pub fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn valid_transfer_id(v: &V) -> bool {
    uuid::Uuid::parse_str(text(v, "transferId")).is_ok()
}
fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
pub fn valid(v: &V) -> bool {
    if !v["timestamp"].is_number() {
        return false;
    }
    let exact_command = v.as_object().is_some_and(|object| object.len() == 3);
    let s = |k: &str, n: usize| v[k].as_str().is_some_and(|s| s.encode_utf16().count() <= n);
    let opt = |k: &str, n| v.get(k).is_none() || s(k, n);
    let obj = |k: &str, n| v[k].is_object() && v[k].to_string().encode_utf16().count() <= n;
    let host = opt("senderHost", 255);
    match text(v, "type") {
        "PING" | "PONG" | "SYNC_READY" | "PEER_LIST_REQUEST" | "DISCONNECT_PEER"
        | "UNWATCH_FOLDER" | "SNAPSHOT_CREATE" => true,
        "SET_RECEIVE_ONLY" => exact_command && v["enabled"].is_boolean(),
        "APPROVE_PENDING_FILE" | "REJECT_PENDING_FILE" => {
            exact_command
                && text(v, "id").len() == 36
                && uuid::Uuid::parse_str(text(v, "id")).is_ok()
        }
        "FORGET_DEVICE" => s("node", 255) && !text(v, "node").is_empty(),
        "ENGINE_CONFIG" => v
            .get("pollIntervalMs")
            .is_none_or(|x| x.as_f64().is_some_and(|n| (5000.0..=60000.0).contains(&n))),
        "CONNECT_PEER" => {
            s("peerIp", 64) && opt("peerHostName", 255) && opt("localDisplayName", 80)
        }
        "WATCH_FOLDER" => s("folderPath", 4096) && !text(v, "folderPath").is_empty(),
        "RESOLVE_CONFLICT" => {
            s("relativePath", 4096)
                && s("conflictPath", 4096)
                && s("syncId", 128)
                && s("localHash", 64)
                && s("remoteHash", 64)
                && matches!(text(v, "resolution"), "keep-local" | "accept-remote")
        }
        "BOARD_SYNC" => {
            host && opt("cardId", 128)
                && match text(v, "action") {
                    "upsert" => {
                        obj("card", 50000)
                            && serde_json::from_value::<Card>(v["card"].clone()).is_ok()
                    }
                    "delete" => s("cardId", 128),
                    "full-sync" => {
                        v["cards"].as_array().is_some_and(|a| a.len() <= 200)
                            && v["cards"].to_string().encode_utf16().count() <= 2000000
                            && serde_json::from_value::<Vec<Card>>(v["cards"].clone()).is_ok()
                    }
                    _ => false,
                }
        }
        "VAULT_SYNC" => {
            host && opt("snippetId", 128)
                && match text(v, "action") {
                    "upsert" => {
                        obj("snippet", 100000)
                            && text(&v["snippet"], "id").encode_utf16().count() <= 128
                            && serde_json::from_value::<Snippet>(v["snippet"].clone()).is_ok()
                    }
                    "delete" => s("snippetId", 128),
                    _ => false,
                }
        }
        "CHAT_MESSAGE" => {
            s("id", 128)
                && s("sender", 80)
                && match v.get("action") {
                    None => s("text", 10000),
                    Some(action) if action == "edit" => s("text", 10000),
                    Some(action) => action == "delete",
                }
                && opt("codeSnippet", 20000)
                && opt("language", 64)
        }
        "VOICE_PRESENCE" => v["joined"].is_boolean(),
        "WEBRTC_SIGNAL" => {
            host && matches!(
                text(v, "signalType"),
                "offer" | "answer" | "ice-candidate" | "hangup"
            ) && matches!(text(v, "mediaKind"), "voice" | "screen")
                && (v.get("sdp").is_none() || obj("sdp", 100000))
                && (v.get("candidate").is_none() || obj("candidate", 10000))
                && v.get("cameraSupported")
                    .is_none_or(|x| v["mediaKind"] == "voice" && x.is_boolean())
                && v.get("cameraId").is_none_or(|_| {
                    v["mediaKind"] == "voice"
                        && s("cameraId", 36)
                        && text(v, "cameraId").len() == 36
                        && uuid::Uuid::parse_str(text(v, "cameraId")).is_ok()
                })
        }
        "SYNC_ACK" => {
            s("syncId", 128) && v.get("hash").is_none_or(|_| valid_sha256(text(v, "hash")))
        }
        "FILE_CHUNK" => {
            let transfer = valid_transfer_id(v);
            match text(v, "phase") {
                "begin" => {
                    let total_bytes = v["totalBytes"].as_u64().unwrap_or(0);
                    let total_chunks = v["totalChunks"].as_u64().unwrap_or(0);
                    transfer
                        && matches!(text(v, "action"), "add" | "change")
                        && s("relativePath", 4096)
                        && s("originHost", 255)
                        && s("syncId", 128)
                        && total_bytes <= MAX_FILE_BYTES
                        && total_chunks == total_bytes.div_ceil(FILE_CHUNK_BYTES as u64)
                        && valid_sha256(text(v, "sha256"))
                }
                "data" => {
                    transfer
                        && v["chunkIndex"].as_u64().is_some()
                        && v["totalChunks"].as_u64().is_some_and(|count| count > 0)
                        && v["offset"]
                            .as_u64()
                            .is_some_and(|offset| offset < MAX_FILE_BYTES)
                        && s("contentBase64", 350000)
                        && !text(v, "contentBase64").is_empty()
                }
                "end" => transfer && valid_sha256(text(v, "sha256")),
                "abort" => transfer && v.as_object().is_some_and(|object| object.len() == 4),
                _ => false,
            }
        }
        "FILE_CHUNK_ACK" => {
            valid_transfer_id(v)
                && v["nextOffset"]
                    .as_u64()
                    .is_some_and(|offset| offset <= MAX_FILE_BYTES)
                && opt("error", 64)
                && v.get("complete").is_none_or(|value| value.is_boolean())
        }
        "FILE_TRANSFER_PROGRESS" => {
            valid_transfer_id(v)
                && s("relativePath", 4096)
                && matches!(text(v, "direction"), "inbound" | "outbound")
                && v["bytesTransferred"].as_u64().is_some()
                && v["totalBytes"].as_u64().is_some()
                && v["progressPercent"]
                    .as_f64()
                    .is_some_and(|value| (0.0..=100.0).contains(&value))
        }
        "SYNC_CONFLICT_EVENT" => {
            s("relativePath", 4096)
                && s("originHost", 255)
                && s("localHash", 64)
                && s("remoteHash", 64)
                && opt("syncId", 128)
                && opt("conflictPath", 4096)
                && v.get("resolutionAvailable")
                    .is_none_or(|value| value.is_boolean())
                && v["detectedAt"].is_number()
        }
        "FILE_SYNC_EVENT" => {
            matches!(
                text(v, "action"),
                "add" | "change" | "unlink" | "addDir" | "unlinkDir"
            ) && s("relativePath", 4096)
                && s("originHost", 255)
                && opt("syncId", 128)
                && opt("contentBase64", 20971520)
                && v.get("hash").is_none_or(|_| valid_sha256(text(v, "hash")))
        }
        _ => false,
    }
}
pub struct Limit(Instant, u32);
impl Default for Limit {
    fn default() -> Self {
        Self(Instant::now(), 0)
    }
}
impl Limit {
    pub fn accept(&mut self) -> bool {
        if self.0.elapsed().as_secs() > 0 {
            *self = Self::default()
        }
        self.1 += 1;
        self.1 <= 120
    }
}
