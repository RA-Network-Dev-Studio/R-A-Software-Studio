#[path = "src/feedback/secret.rs"]
mod secret;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use zeroize::{Zeroize, Zeroizing};
fn manifest_public_key() {
    const PATH: &str = "src/integrity-public-key.hex";
    let public = include_str!("src/integrity-public-key.hex").trim();
    assert!(
        public.len() == 64
            && public
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
        "Invalid pinned Ed25519 public key"
    );
    println!("cargo:rerun-if-changed={PATH}");
    println!("cargo:rustc-env=RA_MANIFEST_PUBLIC_KEY_HEX={public}");
    println!("cargo:rerun-if-env-changed=RA_REQUIRE_MANIFEST_SIGNATURE");
    if std::env::var("PROFILE").as_deref() == Ok("release")
        && std::env::var("RA_REQUIRE_MANIFEST_SIGNATURE").as_deref() == Ok("1")
    {
        println!("cargo:rustc-env=RA_MANIFEST_SIGNATURE_REQUIRED=1");
    }
}
fn user_secret(value: &str) -> Option<Zeroizing<String>> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let mut bytes = STANDARD.decode(value.strip_prefix("dpapi:")?).ok()?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().ok()?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: Windows owns the output allocation until LocalFree. No UI or logs.
    unsafe {
        if CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        ) == 0
            || out.pbData.is_null()
        {
            return None;
        }
        let raw = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = std::str::from_utf8(raw)
            .ok()
            .map(|v| Zeroizing::new(v.to_owned()));
        raw.zeroize();
        LocalFree(out.pbData.cast());
        result
    }
}
fn feedback() {
    println!("cargo:rerun-if-changed=src/sealed.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/feedback/secret.rs");
    const WEBHOOK: &str = "RA_FEEDBACK_WEBHOOK_URL";
    const PROXY: &str = "RA_FEEDBACK_PROXY_URL";
    const PRIVATE: &str = "RA_ALLOW_PRIVATE_EMBEDDED_WEBHOOK";
    for var in [WEBHOOK, PROXY, PRIVATE, "CI"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    if std::env::var("CI").as_deref() == Ok("true") {
        println!("cargo:rustc-env=RA_FEEDBACK_CI_BUILD=1");
    }
    let value = Zeroizing::new(std::env::var(WEBHOOK).unwrap_or_default());
    let proxy = std::env::var(PROXY).unwrap_or_default();
    let proxy = if proxy.is_empty()
        && std::env::var("PROFILE").as_deref() == Ok("release")
        && std::env::var("CI").as_deref() != Ok("true")
    {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey("Environment")
            .and_then(|key| key.get_value::<String, _>(PROXY))
            .unwrap_or_default()
    } else {
        proxy
    };
    if !proxy.is_empty() {
        assert!(
            !proxy.bytes().any(|b| b.is_ascii_control()),
            "Invalid feedback relay URL"
        );
        let endpoint = url::Url::parse(&proxy).expect("Invalid feedback relay URL");
        assert!(
            endpoint.scheme() == "https"
                && endpoint.host_str().is_some_and(|h| {
                    let h = h.trim_end_matches('.');
                    !["discord.com", "discordapp.com"]
                        .iter()
                        .any(|domain| h == *domain || h.ends_with(&format!(".{domain}")))
                })
                && endpoint.username().is_empty()
                && endpoint.password().is_none()
                && endpoint.query().is_none()
                && endpoint.fragment().is_none(),
            "A public HTTPS relay without credentials is required"
        );
        println!("cargo:rustc-env=RA_COMPILED_FEEDBACK_PROXY={endpoint}");
    } else {
        println!("cargo:rustc-env=RA_COMPILED_FEEDBACK_PROXY=");
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo output"));
    let mut a = Zeroizing::new([0u8; 32]);
    let mut b = Zeroizing::new([0u8; 32]);
    let data = if value.is_empty() {
        Vec::new()
    } else {
        assert!(
            proxy.is_empty()
                && std::env::var(PRIVATE).as_deref() == Ok("1")
                && std::env::var("CI").as_deref() != Ok("true"),
            "Direct webhook embedding is forbidden. Use RA_FEEDBACK_PROXY_URL. The private opt-in is for local builds only."
        );
        let plain = if value.starts_with("dpapi:") {
            user_secret(&value)
        } else {
            Some(value)
        }
        .expect("Invalid private feedback configuration");
        getrandom::fill(a.as_mut()).expect("key entropy");
        getrandom::fill(b.as_mut()).expect("key entropy");
        let key = secret::join(&a, &b);
        let record = secret::seal(&key, &plain).expect("Invalid private webhook URL");
        assert!(
            secret::open(&key, &record).is_some_and(|p| subtle::ConstantTimeEq::ct_eq(
                p.as_bytes(),
                plain.as_bytes()
            )
            .into()),
            "Feedback encryption failed"
        );
        record
    };
    std::fs::write(out.join("feedback-a.bin"), a.as_slice()).expect("key share");
    std::fs::write(out.join("feedback-b.bin"), b.as_slice()).expect("key share");
    std::fs::write(out.join("feedback.bin"), data).expect("feedback build data");
}
fn main() {
    manifest_public_key();
    feedback();
    println!("cargo:rerun-if-changed=assets/velocity-dark.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        println!("cargo:rerun-if-changed=assets/velocity-light.ico");
        res.append_rc_content("STRINGTABLE\nBEGIN\n  101 \"R&A Studio Velocity\"\nEND\n")
            .set_icon("assets/velocity-dark.ico")
            .set_icon_with_id("assets/velocity-light.ico", "2")
            .set_version_info(winresource::VersionInfo::FILEVERSION, 0x0001000000010000)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, 0x0001000000010000)
            .set("FileVersion", concat!("v", env!("CARGO_PKG_VERSION")))
            .set("ProductVersion", concat!("v", env!("CARGO_PKG_VERSION")))
            .set("ProductName", "R&A Studio Velocity")
            .set("FileDescription", "R&A Studio Velocity")
            .set("OriginalFilename", "RA-Studio.exe")
            .set("CompanyName", "R&A Network Dev Studio");
        if let Err(e) = res.compile() {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
