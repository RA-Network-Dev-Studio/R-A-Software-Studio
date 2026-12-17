use crate::storage::{Card, Snippet};
use serde_json::{Value as V, json};
use std::time::{Duration, Instant};
pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
pub fn msg(kind: &str) -> V {
    json!({"type":kind,"timestamp":now()})
}
pub fn text<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn valid_sdp(value: Option<&V>) -> bool {
    let Some(sdp) = value else { return false };
    sdp.is_object()
        && matches!(text(sdp, "type"), "offer" | "answer")
        && sdp["sdp"].as_str().is_some_and(|body| !body.is_empty() && body.len() <= 65536)
        && sdp.to_string().len() <= 100000
}

fn valid_candidate(value: Option<&V>) -> bool {
    let Some(candidate) = value else { return false };
    let optional_text = |key: &str, max: usize| {
        candidate.get(key).is_none_or(|value| {
            value.is_null() || value.as_str().is_some_and(|s| s.len() <= max)
        })
    };
    candidate.is_object()
        && candidate["candidate"].as_str().is_some_and(|s| s.len() <= 8192)
        && optional_text("sdpMid", 256)
        && optional_text("usernameFragment", 256)
        && candidate.get("sdpMLineIndex").is_none_or(|value| {
            value.is_null() || value.as_u64().is_some_and(|n| n <= 65535)
        })
        && candidate.to_string().len() <= 10000
}

pub fn valid(v: &V) -> bool {
    if !v["timestamp"].is_number() {
        return false;
    }
    let s = |k: &str, n: usize| v[k].as_str().is_some_and(|s| s.encode_utf16().count() <= n);
    let opt = |k: &str, n| v.get(k).is_none() || s(k, n);
    let obj = |k: &str, n| v[k].is_object() && v[k].to_string().encode_utf16().count() <= n;
    let host = opt("senderHost", 255);
    match text(v, "type") {
        "PING" | "PONG" | "SYNC_READY" | "PEER_LIST_REQUEST" | "DISCONNECT_PEER"
        | "UNWATCH_FOLDER" | "SNAPSHOT_CREATE" => true,
        "ENGINE_CONFIG" => v
            .get("pollIntervalMs")
            .is_none_or(|x| x.as_f64().is_some_and(|n| (5000.0..=60000.0).contains(&n))),
        "CONNECT_PEER" => {
            s("peerIp", 64) && opt("peerHostName", 255) && opt("localDisplayName", 80)
        }
        "WATCH_FOLDER" => s("folderPath", 4096) && !text(v, "folderPath").is_empty(),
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
                && s("text", 10000)
                && opt("codeSnippet", 20000)
                && opt("language", 64)
        }
        "WEBRTC_SIGNAL" => {
            let signal_shape = match text(v, "signalType") {
                "offer" | "answer" => valid_sdp(v.get("sdp")) && v.get("candidate").is_none(),
                "ice-candidate" => valid_candidate(v.get("candidate")) && v.get("sdp").is_none(),
                "hangup" => v.get("sdp").is_none() && v.get("candidate").is_none(),
                _ => false,
            };
            host && signal_shape
                && matches!(text(v, "mediaKind"), "voice" | "screen")
                && v.get("cameraSupported")
                    .is_none_or(|x| v["mediaKind"] == "voice" && x.is_boolean())
                && v.get("cameraId").is_none_or(|_| {
                    v["mediaKind"] == "voice"
                        && s("cameraId", 36)
                        && text(v, "cameraId").len() == 36
                        && uuid::Uuid::parse_str(text(v, "cameraId")).is_ok()
                })
        }
        "SYNC_ACK" => s("syncId", 128),
        "SYNC_CONFLICT_EVENT" => {
            s("relativePath", 4096)
                && s("originHost", 255)
                && s("localHash", 64)
                && s("remoteHash", 64)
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
                && v.get("hash").is_none_or(|_| {
                    let h = text(v, "hash");
                    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
                })
        }
        _ => false,
    }
}
const MAX_MESSAGES_PER_SECOND: u32 = 120;
const MAX_BYTES_PER_SECOND: u64 = 64 * 1024 * 1024;

pub struct Limit {
    window: Instant,
    messages: u32,
    bytes: u64,
}
impl Default for Limit {
    fn default() -> Self {
        Self {
            window: Instant::now(),
            messages: 0,
            bytes: 0,
        }
    }
}
impl Limit {
    pub fn accept(&mut self, bytes: usize) -> bool {
        if self.window.elapsed() >= Duration::from_secs(1) {
            *self = Self::default();
        }
        self.messages = self.messages.saturating_add(1);
        self.bytes = self.bytes.saturating_add(bytes as u64);
        self.messages <= MAX_MESSAGES_PER_SECOND && self.bytes <= MAX_BYTES_PER_SECOND
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    #[test]
    fn limit_caps_message_rate_and_bytes() {
        let mut limit = Limit::default();
        assert!(limit.accept(16 * 1024 * 1024));
        assert!(limit.accept(16 * 1024 * 1024));
        assert!(limit.accept(16 * 1024 * 1024));
        assert!(!limit.accept(17 * 1024 * 1024));

        let mut count_limit = Limit::default();
        for _ in 0..MAX_MESSAGES_PER_SECOND {
            assert!(count_limit.accept(1));
        }
        assert!(!count_limit.accept(1));
    }
}
