#[path = "src/feedback/secret.rs"]
mod secret;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use zeroize::{Zeroize, Zeroizing};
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
    let var = "RA_FEEDBACK_WEBHOOK_URL";
    let value = Zeroizing::new(std::env::var(var).unwrap_or_default());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo output"));
    let mut a = Zeroizing::new([0u8; 32]);
    let mut b = Zeroizing::new([0u8; 32]);
    getrandom::fill(a.as_mut()).expect("key entropy");
    getrandom::fill(b.as_mut()).expect("key entropy");
    let key = secret::join(&a, &b);
    std::fs::write(out.join("feedback-a.bin"), a.as_slice()).expect("key share");
    std::fs::write(out.join("feedback-b.bin"), b.as_slice()).expect("key share");
    let data = if value.is_empty() {
        Vec::new()
    } else {
        let plain = if value.starts_with("dpapi:") {
            user_secret(&value)
        } else {
            Some(value)
        }
        .expect("Invalid protected feedback configuration. Run scripts/set-webhook.ps1");
        let record = secret::seal(&key, &plain).expect("Invalid feedback URL");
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
    println!("cargo:rerun-if-env-changed={var}");
    std::fs::write(out.join("feedback.bin"), data).expect("feedback build data");
}
fn main() {
    feedback();
    println!("cargo:rerun-if-changed=assets/velocity-dark.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        println!("cargo:rerun-if-changed=assets/velocity-light.ico");
        res.append_rc_content("STRINGTABLE\nBEGIN\n  101 \"R&A Studio Velocity\"\nEND\n")
            .set_icon("assets/velocity-dark.ico")
            .set_icon_with_id("assets/velocity-light.ico", "2")
            .set_version_info(winresource::VersionInfo::FILEVERSION, 0x000100000000000a)
            .set_version_info(winresource::VersionInfo::PRODUCTVERSION, 0x000100000000000a)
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
