use super::{Category, secret};
use bytes::Bytes;
use reqwest::{Client, StatusCode};
use serde_json::json;
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};
use zeroize::Zeroizing;
const PROXY: &str = env!("RA_COMPILED_FEEDBACK_PROXY");
const CONFIG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/feedback.bin"));
pub const FILE_LIMIT: usize = 10 * 1024 * 1024;
pub const TOTAL: usize = 25 * 1024 * 1024;
pub const COUNT: usize = 10;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Setup,
    Offline,
    Limited,
    Invalid,
    TooLarge,
    TooMany,
    Total,
    Changed,
    Missing,
    Rejected,
    Busy,
    Length,
}
#[derive(Clone, Debug)]
pub struct FileInfo {
    pub path: PathBuf,
    pub size: usize,
    pub mime: &'static str,
}
pub struct Report {
    pub category: Category,
    pub title: Zeroizing<String>,
    pub body: Zeroizing<String>,
    pub files: Vec<FileInfo>,
}
pub fn validate(title: &str, body: &str) -> Result<(), Error> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return Err(Error::Missing);
    }
    if title.encode_utf16().count() > 150 || body.encode_utf16().count() > 4096 {
        return Err(Error::Length);
    }
    Ok(())
}
fn kind(ext: &str, b: &[u8]) -> Result<&'static str, Error> {
    match ext {
        "jpg" | "jpeg" if b.starts_with(&[255, 216, 255]) => Ok("image/jpeg"),
        "png" if b.starts_with(b"\x89PNG\r\n\x1a\n") => Ok("image/png"),
        "gif" if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") => Ok("image/gif"),
        "webp" if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") => Ok("image/webp"),
        "mp4" if b.get(4..8) == Some(b"ftyp") => Ok("video/mp4"),
        "webm" if b.starts_with(&[26, 69, 223, 163]) => Ok("video/webm"),
        _ => Err(Error::Invalid),
    }
}
fn inspect(path: &Path) -> Result<FileInfo, Error> {
    if path.to_string_lossy().starts_with(r"\\") || !path.is_file() {
        return Err(Error::Invalid);
    }
    let mut f = std::fs::File::open(path).map_err(|_| Error::Invalid)?;
    let size = f.metadata().map_err(|_| Error::Invalid)?.len();
    if size > FILE_LIMIT as u64 {
        return Err(Error::TooLarge);
    }
    let mut buf = Zeroizing::new([0; 12]);
    let n = f.read(&mut *buf).map_err(|_| Error::Invalid)?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or(Error::Invalid)?
        .to_ascii_lowercase();
    Ok(FileInfo {
        path: path.to_owned(),
        size: size as usize,
        mime: kind(&ext, &buf[..n])?,
    })
}
pub fn add(mut files: Vec<FileInfo>, paths: Vec<PathBuf>) -> Result<Vec<FileInfo>, Error> {
    for p in paths {
        if files.iter().any(|f| f.path == p) {
            continue;
        }
        if files.len() >= COUNT {
            return Err(Error::TooMany);
        }
        files.push(inspect(&p)?);
        if files.iter().map(|f| f.size).sum::<usize>() > TOTAL {
            return Err(Error::Total);
        }
    }
    Ok(files)
}
fn os() -> String {
    format!(
        "{} · {} · {} logical CPUs",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(1, usize::from)
    )
}
fn embed(r: &Report) -> Zeroizing<String> {
    let mut value = json!({"allowed_mentions":{"parse":[]},"embeds":[{
    "title":r.title.trim(),"description":r.body.trim(),"color":r.category.report_color(),
    "author":{"name":r.category.name(true)},
    "fields":[{"name":"Version","value":env!("CARGO_PKG_VERSION")},{"name":"OS / Arch","value":os()}],
    "footer":{"text":format!("R&A Studio Velocity {} · {}",crate::engine::VERSION,os())}
    }]});
    let result = Zeroizing::new(value.to_string());
    for key in ["title", "description"] {
        if let serde_json::Value::String(s) = &mut value["embeds"][0][key] {
            zeroize::Zeroize::zeroize(s)
        }
    }
    result
}
struct Scrub(Zeroizing<Vec<u8>>);
impl AsRef<[u8]> for Scrub {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}
struct Payload {
    parts: Vec<Bytes>,
    boundary: String,
    len: usize,
}
impl Payload {
    fn push(&mut self, data: Zeroizing<Vec<u8>>) -> Result<(), Error> {
        self.len = self
            .len
            .checked_add(data.len())
            .filter(|n| *n <= TOTAL)
            .ok_or(Error::Total)?;
        self.parts.push(Bytes::from_owner(Scrub(data)));
        Ok(())
    }
    fn build(r: Report) -> Result<Self, Error> {
        validate(&r.title, &r.body)?;
        if r.files.len() > COUNT {
            return Err(Error::TooMany);
        }
        let boundary = uuid::Uuid::new_v4().simple().to_string();
        let mut p = Self {
            boundary: boundary.clone(),
            len: 0,
            parts: Vec::new(),
        };
        let mut head=Zeroizing::new(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n").into_bytes());
        head.extend_from_slice(embed(&r).as_bytes());
        p.push(head)?;
        for (i, f) in r.files.into_iter().enumerate() {
            let current = inspect(&f.path)?;
            if current.size != f.size || current.mime != f.mime {
                return Err(Error::Changed);
            }
            let ext = if f.mime == "image/jpeg" {
                "jpg"
            } else {
                f.mime.split_once('/').ok_or(Error::Invalid)?.1
            };
            let header = format!(
                "\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"files[{i}]\"; filename=\"media-{i}.{ext}\"\r\nContent-Type: {}\r\n\r\n",
                f.mime
            );
            p.push(Zeroizing::new(header.into_bytes()))?;
            if p.len + f.size > TOTAL {
                return Err(Error::Total);
            }
            let mut bytes = Zeroizing::new(vec![0; f.size]);
            let mut file = std::fs::File::open(&f.path).map_err(|_| Error::Changed)?;
            file.read_exact(&mut bytes).map_err(|_| Error::Changed)?;
            if file.metadata().map_err(|_| Error::Changed)?.len() != f.size as u64
                || kind(ext, &bytes)? != f.mime
            {
                return Err(Error::Changed);
            }
            p.push(bytes)?;
        }
        p.push(Zeroizing::new(
            format!("\r\n--{boundary}--\r\n").into_bytes(),
        ))?;
        Ok(p)
    }
}
fn status(code: StatusCode) -> Result<(), Error> {
    match code {
        c if c.is_success() => Ok(()),
        StatusCode::TOO_MANY_REQUESTS => Err(Error::Limited),
        StatusCode::PAYLOAD_TOO_LARGE => Err(Error::Total),
        StatusCode::NOT_FOUND | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            Err(Error::Setup)
        }
        c if c.is_server_error() => Err(Error::Offline),
        _ => Err(Error::Rejected),
    }
}
pub fn client() -> Result<Client, Error> {
    Client::builder()
        .no_proxy()
        .use_rustls_tls()
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .tcp_nodelay(true)
        .pool_max_idle_per_host(1)
        .pool_idle_timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(7))
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|_| Error::Offline)
}
pub fn configured() -> bool {
    !PROXY.is_empty() || !CONFIG.is_empty()
}
fn embedded_destination() -> Option<Zeroizing<String>> {
    let a = include_bytes!(concat!(env!("OUT_DIR"), "/feedback-a.bin"));
    let b = include_bytes!(concat!(env!("OUT_DIR"), "/feedback-b.bin"));
    secret::open(&secret::join(a, b), CONFIG)
}
fn destination() -> Option<Zeroizing<String>> {
    if PROXY.is_empty() {
        embedded_destination()
    } else {
        Some(Zeroizing::new(PROXY.into()))
    }
}
pub(crate) fn protected_config() -> Option<bool> {
    configured().then(|| {
        if PROXY.is_empty() {
            embedded_destination().is_some()
        } else {
            url::Url::parse(PROXY).is_ok_and(|url| {
                url.scheme() == "https"
                    && url.host().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
            })
        }
    })
}
// Stream the executable, including matches across read boundaries. No process dump.
fn has_plain_webhook(bytes: &[u8]) -> bool {
    memchr::memmem::find_iter(bytes, b"/webhooks/").any(|offset| {
        let suffix = &bytes[offset + 10..];
        let Some(split) = suffix.iter().take(21).position(|byte| *byte == b'/') else {
            return false;
        };
        let (id, token) = (&suffix[..split], &suffix[split + 1..]);
        (15..=20).contains(&id.len())
            && id.iter().all(u8::is_ascii_digit)
            && token
                .iter()
                .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
                .take(32)
                .count()
                == 32
    })
}
pub fn binary_check() -> Option<bool> {
    let secret = embedded_destination();
    let wide = Zeroizing::new(secret.as_deref().map_or_else(Vec::new, |url| {
        url.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }));
    let mut f = std::fs::File::open(std::env::current_exe().ok()?).ok()?;
    let mut buf = Zeroizing::new(vec![0u8; 65536]);
    let mut carry = 0;
    loop {
        let n = f.read(&mut buf[carry..]).ok()?;
        if n == 0 {
            return Some(true);
        }
        let end = carry + n;
        let bytes = &buf[..end];
        if has_plain_webhook(bytes)
            || (0..2).any(|offset| {
                let ascii: Vec<_> = bytes
                    .get(offset..)
                    .unwrap_or_default()
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| if pair[1] == 0 { pair[0] } else { 0 })
                    .collect();
                has_plain_webhook(&ascii)
            })
            || secret
                .as_deref()
                .is_some_and(|url| memchr::memmem::find(bytes, url.as_bytes()).is_some())
            || (!wide.is_empty() && memchr::memmem::find(bytes, &wide).is_some())
        {
            return Some(false);
        }
        carry = end.min(512.max(wide.len()));
        buf.copy_within(end - carry..end, 0);
    }
}
pub async fn warm(c: Client) {
    let endpoint = if PROXY.is_empty() {
        if CONFIG.is_empty() {
            return;
        }
        "https://discord.com/"
    } else {
        PROXY
    };
    let _ = c
        .head(endpoint)
        .timeout(Duration::from_secs(5))
        .send()
        .await;
}
pub async fn deliver(c: Client, r: Report) -> Result<(), Error> {
    let p = tokio::task::spawn_blocking(move || Payload::build(r))
        .await
        .map_err(|_| Error::Busy)??;
    let stream = futures_util::stream::iter(p.parts.into_iter().map(Ok::<_, std::io::Error>));
    let url = destination().ok_or(Error::Setup)?;
    let mut request = c.post(url.as_str());
    if PROXY.is_empty() {
        request = request.query(&[("wait", true)]);
    }
    let request = request
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={}", p.boundary),
        )
        .header("Content-Length", p.len)
        .body(reqwest::Body::wrap_stream(stream))
        .build()
        .map_err(|_| Error::Setup)?;
    drop(url);
    let response = c.execute(request).await.map_err(|_| Error::Offline)?;
    status(response.status())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(files: Vec<FileInfo>) -> Report {
        Report {
            category: Category::Bug,
            title: Zeroizing::new("בדיקה".into()),
            body: Zeroizing::new("**בדיקה**".into()),
            files,
        }
    }
    #[test]
    fn embedded_build_record() {
        if !CONFIG.is_empty() {
            let value = embedded_destination().expect("authenticated build data");
            assert!(secret::valid_url(&value));
            assert_eq!(binary_check(), Some(true));
            assert!(!CONFIG.windows(value.len()).any(|b| b == value.as_bytes()));
        }
    }
    #[test]
    fn limits() {
        assert_eq!(validate(" ", "a"), Err(Error::Missing));
        assert!(validate(&"א".repeat(150), &"x".repeat(4096)).is_ok());
        assert_eq!(validate(&"x".repeat(151), "ok"), Err(Error::Length));
        assert_eq!(validate("hi", &"x".repeat(4097)), Err(Error::Length));
        assert_eq!(status(StatusCode::TOO_MANY_REQUESTS), Err(Error::Limited));
        assert_eq!(status(StatusCode::NOT_FOUND), Err(Error::Setup));
        assert!(status(StatusCode::OK).is_ok());
    }
    #[test]
    fn attachment_limits_and_framing() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let make = |i: usize, len: usize| -> std::io::Result<PathBuf> {
            let path = dir.path().join(format!("private-{i}.gif"));
            std::fs::write(&path, b"GIF89a")?;
            std::fs::OpenOptions::new()
                .write(true)
                .open(&path)?
                .set_len(len as u64)?;
            Ok(path)
        };
        let paths = (0..10)
            .map(|i| make(i, 6))
            .collect::<std::io::Result<Vec<_>>>()?;
        let files = add(vec![], paths).expect("ten media");
        assert!(matches!(
            add(files.clone(), vec![make(12, 6)?]),
            Err(Error::TooMany)
        ));
        let payload = Payload::build(report(files)).expect("multipart");
        let flat = payload.parts.concat();
        assert_eq!(flat.len(), payload.len);
        let text = String::from_utf8_lossy(&flat);
        assert!(
            text.contains("files[9]")
                && text.contains("payload_json")
                && !text.contains("private-")
        );
        assert!(matches!(
            inspect(&make(14, FILE_LIMIT + 1)?),
            Err(Error::TooLarge)
        ));
        let files = add(
            vec![],
            vec![
                make(15, FILE_LIMIT)?,
                make(16, FILE_LIMIT)?,
                make(17, TOTAL - 2 * FILE_LIMIT)?,
            ],
        )
        .expect("file sizes");
        assert!(matches!(Payload::build(report(files)), Err(Error::Total)));
        assert!(kind("jpg", b"GIF89a").is_err());
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn plaintext_webhook_scan_does_not_treat_relay_paths_as_credentials() {
    assert!(!has_plain_webhook(b"https://example.invalid/feedback"));
    let fixture = [b"/webhooks/".as_slice(), &[b'1'; 18], b"/", &[b'x'; 40]].concat();
    assert!(has_plain_webhook(&fixture));
}
