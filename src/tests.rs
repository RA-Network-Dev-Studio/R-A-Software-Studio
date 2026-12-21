use crate::{
    auth::{Action, Auth},
    storage::*,
};
use anyhow::Result;
use serde_json::json;
use zeroize::Zeroizing;

#[test]
fn round_trip_all_eight_keys_and_schemas() -> Result<()> {
    let root = tempfile::tempdir()?;
    let open = || Store::open(root.path().to_path_buf(), None);
    let mut s = open()?;
    let values = [
        "en",
        "light",
        r#"[{"id":"a","author":"Alice","column":"in_progress","kind":"code","title":"Test","body":"abc","updatedAt":123}]"#,
        r#"[{"id":"b","kind":"command","title":"Test","language":"ts","content":"content","author":"Alice","updatedAt":55}]"#,
        r#"[{"id":"c","fileName":"demo.zip","note":"גרסה","author":"Alice","timestamp":234}]"#,
        "1",
        "0",
        r#"{"accentColor":"amber","position":"top-left","soundPreset":"mute"}"#,
    ];
    for (key, value) in KEYS.iter().zip(values) {
        s.put(key, value)?;
    }
    drop(s);
    let s = open()?;
    for (key, value) in KEYS.iter().zip(values) {
        assert_eq!(s.get(key, ""), value);
    }
    assert_eq!(s.cards[0].title, "Test");
    assert_eq!(s.snippets[0].content, "content");
    assert_eq!(s.snapshots[0].note, "גרסה");
    assert_eq!(s.notice.accent_color, "amber");
    Ok(())
}
#[test]
fn chromium_migration_is_one_time_and_non_destructive() -> Result<()> {
    let old = tempfile::tempdir()?;
    let new = tempfile::tempdir()?;
    let db = old.path().join("Local Storage/leveldb");
    std::fs::create_dir_all(&db)?;
    let mut level = rusty_leveldb::DB::open(&db, Default::default()).unwrap();
    level
        .put(format!("_file://\0\x01{THEME}").as_bytes(), b"\x01light")
        .unwrap();
    level
        .put(
            format!("_file://\0\x01{LANGUAGE}").as_bytes(),
            b"\x00e\x00n\x00",
        )
        .unwrap();
    level.flush().unwrap();
    let mut s = Store::open(new.path().to_path_buf(), Some(old.path()))?;
    assert!(s.warning.is_none());
    assert_eq!(s.get(THEME, ""), "light");
    assert_eq!(s.get(LANGUAGE, ""), "en");
    s.put(THEME, "system")?;
    assert_eq!(
        Store::open(new.path().to_path_buf(), Some(old.path()))?.get(THEME, ""),
        "system"
    );
    assert_eq!(
        level
            .get(format!("_file://\0\x01{THEME}").as_bytes())
            .unwrap()
            .as_ref(),
        b"\x01light"
    );
    Ok(())
}
#[test]
fn auth_restarts_remember_lock_change_delete() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let open = || Auth::open(temp.path());
    let mut a = open()?;
    assert!(
        a.run(Action::Register("a".into()), "notlongenough")
            .is_err()
    );
    assert!(a.run(Action::Register("Alice".into()), "short").is_err());
    a.run(Action::Register(" Alice ".into()), "first-password")?;
    assert_eq!(open()?.session.unwrap().identity.username, "Alice");
    a.edit("שם חדש", None)?;
    assert_eq!(open()?.session.unwrap().identity.username, "שם חדש");
    a.run(
        Action::Change(Zeroizing::new("second-password".into())),
        "first-password",
    )?;
    assert!(open()?.session.is_some());
    a.lock()?;
    let mut a = open()?;
    assert!(a.session.is_none());
    assert!(a.run(Action::Login, "first-password").is_err());
    a.run(Action::Login, "second-password")?;
    assert!(open()?.session.is_none());
    a.remember(true)?;
    assert!(open()?.session.is_some());
    a.run(Action::Delete, "second-password")?;
    assert!(open()?.username.is_none());
    Ok(())
}
#[test]
fn import_tamper_and_cooldown() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut a = Auth::open(temp.path())?;
    a.run(Action::Register("Test".into()), "test-password")?;
    let old = std::fs::read(a.profile())?;
    let mut v: serde_json::Value = serde_json::from_slice(&old)?;
    v["username"] = json!("Tampered");
    let p = temp.path().join("export.rastudio");
    atomic(&p, &serde_json::to_vec(&v)?)?;
    assert!(a.run(Action::Import(p.clone()), "test-password").is_err());
    assert_eq!(std::fs::read(a.profile())?, old);
    atomic(&p, &old)?;
    a.run(Action::Import(p), "test-password")?;
    assert!(a.session.is_none());
    assert!(a.run(Action::Login, "bad").is_err());
    assert!(a.run(Action::Login, "bad").is_err());
    assert!(a.run(Action::Login, "test-password").is_err());
    Ok(())
}
#[test]
fn node_generated_v1_and_v2() -> Result<()> {
    for fixture in FIXTURES {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("security/profile.rastudio");
        atomic(&path, fixture.as_bytes())?;
        let mut auth = Auth::open(temp.path())?;
        auth.run(Action::Login, "fixture-password")?;
        let profile: serde_json::Value = serde_json::from_slice(&std::fs::read(auth.profile())?)?;
        assert_eq!(profile["format"], "RA-STUDIO-VAULT-V3");
        assert_eq!(profile["kdf"]["algorithm"], "Argon2id");
        assert_eq!(auth.session.unwrap().identity.username, "Demo");
    }
    Ok(())
}

const FIXTURES: [&str; 2] = [
    r#"{"format":"RA-STUDIO-VAULT-V1","username":"Demo","kdf":{"algorithm":"PBKDF2","iterations":100000,"digest":"sha512","saltHex":"0101010101010101010101010101010101010101010101010101010101010101"},"cipher":"AES-256-GCM","ivHex":"010101010101010101010101","authTagHex":"1677a0b55a10256a4663d822dcf056fc","ciphertextHex":"b4f0ef52ea1b004a819c6c8b3818d9f340cda249a7894d97bc158090431ca0ee435c990ac3d0023851569c7abb90146e53e3ca4f0158667d3fc7049d725522f33f7afc24b3319185ef83d83ff5d041f420812bea597d901be1fb0d46e6a0e50828d092b0ed963fb7562792e0f1742a43ff39dec1d58ed2970cd76116af57272a797a46da3a7c95ee0b8e4d5d35d4845bf2734ab525b5bc1e9a31cfed28f96e","updatedAt":1}"#,
    r#"{"format":"RA-STUDIO-VAULT-V2","username":"Demo","kdf":{"algorithm":"scrypt","N":16384,"r":8,"p":1,"saltHex":"0202020202020202020202020202020202020202020202020202020202020202"},"cipher":"AES-256-GCM","ivHex":"020202020202020202020202","authTagHex":"fbc1bc018f9b75bbace4cc4f5bdf9456","ciphertextHex":"1b0c5ee30c9a5c14a4ba732e6a0348eac8109066e7ae09764e3303a6acf3d0888b76e2473bd22022f9423a4a824ff61abe2ea9b11355d09e754e0bb6d0c0a768e6d742444ed2c28bff2007049da13b1ad466a3e39374a1300dec633e07afbb824c095316e84a7113b3d48d7ece4b44c6ecb47e7c77757b35e46b23bd682059eabc31a5e21215ae259c9f79bd1aa5beb50f81f5823856fa1435600115c2efed","updatedAt":1}"#,
];

#[test]
fn settings_restart_and_failed_save() -> Result<()> {
    use std::fs;
    let root = tempfile::tempdir()?;
    let open = || Store::open(root.path().to_path_buf(), None);
    let mut store = open()?;
    store.put("lowResourceMode", "1")?;
    store.put("pollIntervalMs", "5000")?;
    store.put(THEME, "dark")?;
    drop(store);
    let mut store = open()?;
    assert_eq!(store.get("lowResourceMode", ""), "1");
    assert_eq!(store.get("pollIntervalMs", ""), "5000");
    let config = root.path().join("localStorage.json");
    let backup = root.path().join("backup");
    fs::rename(&config, &backup)?;
    fs::create_dir(&config)?;
    assert!(store.put(THEME, "light").is_err());
    assert_eq!(store.get(THEME, ""), "dark");
    fs::remove_dir(&config)?;
    fs::rename(backup, &config)?;
    assert_eq!(open()?.get(THEME, ""), "dark");
    fs::write(&config, b"{")?;
    assert!(open().is_err());
    assert_eq!(fs::read(config)?, b"{");
    Ok(())
}

#[test]
fn invalid_remember_token_locks_without_losing_profile() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut auth = Auth::open(root.path())?;
    auth.run(Action::Register("Alice".into()), "first-password")?;
    let before = std::fs::read(auth.profile())?;
    std::fs::write(root.path().join("security/session.dpapi"), b"invalid")?;
    let reopened = Auth::open(root.path())?;
    assert!(reopened.session.is_none());
    assert_eq!(std::fs::read(reopened.profile())?, before);
    Ok(())
}

#[test]
fn background_store_flushes_latest_snapshot_on_close() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(dir.path().into(), None)?;
    let errors = store.background()?;
    store.put(LANGUAGE, "en")?;
    for i in 0..100 {
        store.put("revision", &i.to_string())?
    }
    drop(store);
    assert!(errors.is_empty());
    let saved = Store::open(dir.path().into(), None)?;
    assert_eq!(saved.get(LANGUAGE, ""), "en");
    assert_eq!(saved.get("revision", ""), "99");
    Ok(())
}

#[test]
fn initialize_isolated_measurement_profile() -> Result<()> {
    let Some(path) = std::env::var_os("RA_NEW_QA_PROFILE") else {
        return Ok(());
    };
    let dir = std::path::PathBuf::from(path);
    std::fs::create_dir(&dir)?;
    let mut s = Store::open(dir.clone(), None)?;
    s.put(TOUR, "1")?;
    s.put(NOTIFY, r#"{"soundPreset":"mute"}"#)?;
    let mut auth = Auth::open(&dir)?;
    auth.run(
        Action::Register("Studio QA".into()),
        &uuid::Uuid::new_v4().to_string(),
    )?;
    Ok(())
}

#[test]
fn notification_volume_preserves_legacy_preferences() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let open = || Store::open(dir.path().to_owned(), None);
    let mut s = open()?;
    s.put(NOTIFY, r#"{"soundPreset":"mute","custom":true}"#)?;
    assert_eq!(s.notice.volume, 80);
    for v in [0, 37, 100] {
        let mut n = s.notice.clone();
        n.volume = v;
        s.put(NOTIFY, &serde_json::to_string(&n)?)?;
        let saved = open()?.notice;
        assert_eq!(saved.volume, v);
        assert_eq!(saved.sound_preset, "mute");
        assert_eq!(saved.extra["custom"], true);
    }
    Ok(())
}
#[test]
fn scan_authenticates_without_modifying_corrupt_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut auth = Auth::open(dir.path())?;
    auth.run(Action::Register("Test Studio".into()), "test-passphrase")?;
    auth.integrity_check().expect("session")()?;
    auth.remember(false)?;
    auth.integrity_check().expect("no saved login")()?;
    auth.remember(true)?;
    let path = dir.path().join("security/session.dpapi");
    let token = std::fs::read(&path)?;
    std::fs::write(&path, b"broken")?;
    assert!(auth.integrity_check().expect("stored login")().is_err());
    assert_eq!(std::fs::read(&path)?, b"broken");
    std::fs::write(&path, token)?;
    std::fs::write(auth.profile(), b"bad envelope")?;
    assert!(auth.integrity_check().expect("invalid profile")().is_err());
    Ok(())
}

#[test]
fn reject_unbounded_v3_before_allocating() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut auth = Auth::open(d.path())?;
    auth.run(Action::Register("Alice".into()), "long-secret-pass")?;
    auth.lock()?;
    let mut profile: serde_json::Value = serde_json::from_slice(&std::fs::read(auth.profile())?)?;
    profile["kdf"]["memoryKiB"] = json!(4294967295u64);
    atomic(&auth.profile(), &serde_json::to_vec(&profile)?)?;
    assert!(auth.run(Action::Login, "long-secret-pass").is_err());
    Ok(())
}

#[test]
fn park_and_resume_preserve_vault() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut s = Store::open(d.path().into(), None)?;
    s.put(VAULT, "protected example")?;
    s.park();
    assert!(s.get(VAULT, "").is_empty());
    s.put(LANGUAGE, "he")?;
    s.resume()?;
    assert_eq!(s.get(VAULT, ""), "protected example");
    Ok(())
}

#[test]
fn workspace_refuses_plaintext_downgrade() -> Result<()> {
    let d = tempfile::tempdir()?;
    drop(Store::open(d.path().into(), None)?);
    let p = d.path().join("localStorage.json");
    std::fs::write(&p, b"{}")?;
    assert!(Store::open(d.path().into(), None).is_err());
    assert_eq!(std::fs::read(p)?, b"{}");
    Ok(())
}

#[test]
fn workspace_immediate_park_and_resume_drains_latest_snapshot() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut store = Store::open(temp.path().to_path_buf(), None)?;
    let key = Zeroizing::new([42; 32]);
    store.enable_password(key.clone())?;
    let _errors = store.background()?;
    for value in ["light", "system", "dark", "light"] {
        store.put(THEME, value)?;
    }
    store.park();
    store.enable_password(key)?;
    assert_eq!(store.get(THEME, ""), "light");
    Ok(())
}

#[cfg(windows)]
#[test]
fn dll_search_policy_excludes_rogue_current_directory() -> Result<()> {
    use std::{os::windows::ffi::OsStrExt, process::Command};
    use windows_sys::Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{LoadLibraryW, SetDllDirectoryW},
    };

    if std::env::var_os("RA_DLL_POLICY_TEST_CHILD").is_some() {
        let current_dir: Vec<u16> = std::env::current_dir()?
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let name: Vec<u16> = "rogue_fixture.dll"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            assert_ne!(SetDllDirectoryW(current_dir.as_ptr()), 0);
            let module = LoadLibraryW(name.as_ptr());
            assert!(
                !module.is_null(),
                "fixture did not load from working directory"
            );
            FreeLibrary(module);
            crate::initialize_windows_dll_policy().map_err(|error| {
                anyhow::anyhow!("process DLL policy failed with Windows error {error}")
            })?;
            assert!(
                LoadLibraryW(name.as_ptr()).is_null(),
                "rogue DLL resolved from working directory after hardening"
            );
        }
        return Ok(());
    }

    let working_dir = tempfile::tempdir()?;
    let system_dll = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("WINDIR is unavailable"))?
        .join("System32")
        .join("winmm.dll");
    std::fs::copy(system_dll, working_dir.path().join("rogue_fixture.dll"))?;
    let output = Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "tests::dll_search_policy_excludes_rogue_current_directory",
        ])
        .env("RA_DLL_POLICY_TEST_CHILD", "1")
        .current_dir(working_dir.path())
        .output()?;
    assert!(
        output.status.success(),
        "child test failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn single_instance_mutex_rejects_duplicate_and_releases_cleanly() -> Result<()> {
    let name = format!("Local\\RAStudioVelocity-test-{}", uuid::Uuid::new_v4());
    let first = crate::acquire_instance_mutex(&name)
        .map_err(|error| anyhow::anyhow!("CreateMutexW failed with Windows error {error}"))?;
    assert!(first.is_some());
    let second = crate::acquire_instance_mutex(&name)
        .map_err(|error| anyhow::anyhow!("CreateMutexW failed with Windows error {error}"))?;
    assert!(second.is_none());
    drop(first);
    assert!(
        crate::acquire_instance_mutex(&name)
            .map_err(|error| anyhow::anyhow!("CreateMutexW failed with Windows error {error}"))?
            .is_some()
    );
    Ok(())
}

#[cfg(windows)]
#[test]
fn panic_crash_report_contains_no_panic_payload() -> Result<()> {
    let app_data = tempfile::tempdir()?;
    let path = crate::write_sanitized_crash_report_at(app_data.path())?;
    let report = std::fs::read_to_string(path)?;
    assert!(report.contains("Panic payload and stack trace omitted"));
    assert!(!report.contains("fixture-password"));
    assert!(!report.contains("fixture-secret-token"));
    Ok(())
}
