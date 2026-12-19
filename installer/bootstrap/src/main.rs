#![windows_subsystem = "windows"]
#[path = "../../../src/installer/uninstall.rs"]
mod uninstall;

use std::{
    env,
    fs::{self, File},
    io::{self, Cursor, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

const MAGIC: &[u8; 8] = b"RAVZIP1!";
const LIMIT: u64 = 100 * 1024 * 1024;

fn archive(exe: &Path) -> io::Result<(Vec<u8>, u64)> {
    let mut file = File::open(exe)?;
    let size = file.metadata()?.len();
    let check = |file: &mut File, offset: u64| -> io::Result<Option<[u8; 16]>> {
        let mut footer = [0; 16];
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(&mut footer)?;
        Ok((&footer[8..] == MAGIC).then_some(footer))
    };
    let mut end = size
        .checked_sub(16)
        .ok_or_else(|| io::Error::other("Installer size"))?;
    let mut footer = check(&mut file, end)?;
    if footer.is_none() {
        let mut word = [0; 4];
        file.seek(SeekFrom::Start(0x3c))?;
        file.read_exact(&mut word)?;
        file.seek(SeekFrom::Start(
            u64::from(u32::from_le_bytes(word)) + 24 + 112 + 4 * 8,
        ))?;
        file.read_exact(&mut word)?;
        let certificate = u64::from(u32::from_le_bytes(word));
        if !(23..size).contains(&certificate) {
            return Err(io::Error::other("Certificate offset"));
        }
        for padding in 0..=7 {
            end = certificate - 16 - padding;
            footer = check(&mut file, end)?;
            if footer.is_some() {
                break;
            }
        }
    }
    let len = u64::from_le_bytes(
        footer.ok_or_else(|| io::Error::other("Installer footer"))?[..8]
            .try_into()
            .unwrap(),
    );
    if len == 0 || len > LIMIT || len >= end {
        return Err(io::Error::other("Payload size"));
    }
    file.seek(SeekFrom::Start(end - len))?;
    let mut payload = vec![0; len as usize];
    file.read_exact(&mut payload)?;
    Ok((payload, end - len))
}

fn launch(exe: &Path, verify: bool) -> io::Result<i32> {
    let stage = tempfile::Builder::new()
        .prefix("Velocity-Setup-")
        .tempdir()?;
    let (payload, stub) = archive(exe)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(payload)).map_err(io::Error::other)?;
    let names: Vec<String> = zip
        .file_names()
        .map(|entry| entry.map(|name| name.into_owned()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(io::Error::other)?;
    let has_manifest = names
        .iter()
        .any(|name| name == uninstall::OPTIONAL_FILES[0]);
    let has_signature = names
        .iter()
        .any(|name| name == uninstall::OPTIONAL_FILES[1]);
    if has_manifest != has_signature
        || zip.len()
            != uninstall::FILES.len()
                + if has_manifest {
                    uninstall::OPTIONAL_FILES.len()
                } else {
                    0
                }
        || !zip.decompressed_size().is_some_and(|n| n <= LIMIT.into())
    {
        return Err(io::Error::other("Unexpected installer payload"));
    }
    let names = uninstall::FILES.iter().chain(if has_manifest {
        uninstall::OPTIONAL_FILES
    } else {
        &[]
    });
    for name in names {
        let mut data = zip.by_name(name).map_err(io::Error::other)?;
        if !data.is_file() || data.is_symlink() || data.size() > LIMIT {
            return Err(io::Error::other("Invalid installer file"));
        }
        let mut f = File::create_new(stage.path().join(name))?;
        if io::copy(&mut (&mut data).take(LIMIT + 1), &mut f)? != data.size() {
            return Err(io::Error::other("Incomplete payload"));
        }
    }
    let mut maintenance = File::create_new(stage.path().join("Uninstall.exe"))?;
    io::copy(&mut File::open(exe)?.take(stub), &mut maintenance)?;
    drop(maintenance);
    let app = stage.path().join("RA-Studio.exe");
    if !uninstall::digest_file(&app)?
        .eq_ignore_ascii_case(fs::read_to_string(stage.path().join("RA-Studio.exe.sha256"))?.trim())
    {
        return Err(io::Error::other("Application checksum mismatch"));
    }
    let status = Command::new(app)
        .arg(if verify {
            "--verify-install"
        } else {
            "--installer"
        })
        .status()?;
    Ok(status.code().unwrap_or(1))
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
    fn CloseHandle(handle: isize) -> i32;
}
#[link(name = "rstrtmgr")]
unsafe extern "system" {
    fn RmStartSession(session: *mut u32, flags: u32, key: *mut u16) -> u32;
    fn RmRegisterResources(
        session: u32,
        count: u32,
        files: *const *const u16,
        apps_count: u32,
        apps: *const std::ffi::c_void,
        services_count: u32,
        services: *const *const u16,
    ) -> u32;
    fn RmGetList(
        session: u32,
        needed: *mut u32,
        count: *mut u32,
        apps: *mut std::ffi::c_void,
        reboot: *mut u32,
    ) -> u32;
    fn RmEndSession(session: u32) -> u32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(window: isize, text: *const u16, title: *const u16, flags: u32) -> i32;
}

fn dialog(message: &str, error: bool) {
    let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = "R&A Studio Velocity".encode_utf16().chain([0]).collect();
    // SAFETY: Both buffers are NUL-terminated and live until MessageBoxW returns.
    unsafe {
        MessageBoxW(
            0,
            text.as_ptr(),
            title.as_ptr(),
            if error { 0x30 } else { 0x40 },
        );
    }
}

fn check_not_running(app: &Path) -> io::Result<()> {
    use std::{
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    if !app.try_exists()? {
        return Ok(());
    }
    let file: Vec<u16> = app.as_os_str().encode_wide().chain([0]).collect();
    let mut session = 0;
    let mut key = [0; 33];
    let check = |code: u32| {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    };
    // SAFETY: The session key and filename meet the Restart Manager API's size,
    // termination and lifetime requirements. The zero-capacity query uses NULL.
    unsafe {
        check(RmStartSession(&mut session, 0, key.as_mut_ptr()))?;
        let result = (|| {
            check(RmRegisterResources(
                session,
                1,
                &file.as_ptr(),
                0,
                null(),
                0,
                null(),
            ))?;
            let (mut needed, mut count, mut reboot) = (0, 0, 0);
            let code = RmGetList(session, &mut needed, &mut count, null_mut(), &mut reboot);
            if code == 234 || (code == 0 && needed != 0) {
                return Err(io::Error::other(
                    "Close R&A Studio Velocity from the system tray and try uninstalling again.",
                ));
            }
            check(code)
        })();
        RmEndSession(session);
        result
    }
}

fn installed() -> io::Result<()> {
    let exe = env::current_exe()?;
    let folder = exe
        .parent()
        .ok_or_else(|| io::Error::other("Uninstall folder"))?;
    check_not_running(&folder.join("RA-Studio.exe"))?;
    let tmp = tempfile::Builder::new()
        .prefix("Velocity-Remove-")
        .tempdir()?;
    let copy = tmp.path().join("velocity-removal.exe");
    fs::copy(&exe, &copy)?;
    Command::new(copy)
        .arg("--cleanup")
        .arg(folder)
        .arg(std::process::id().to_string())
        .spawn()?;
    let _ = tmp.keep();
    Ok(())
}
fn cleanup(folder: PathBuf, parent: u32) -> io::Result<()> {
    let handle = unsafe { OpenProcess(0x00100000, 0, parent) };
    if handle != 0 {
        let result = unsafe { WaitForSingleObject(handle, 5000) };
        unsafe { CloseHandle(handle) };
        if result != 0 {
            return Err(io::Error::other("Uninstaller is still running"));
        }
    }
    check_not_running(&folder.join("RA-Studio.exe"))?;
    uninstall::remove(uninstall::REGISTRY, &folder)
}
fn main() {
    let mut args = env::args_os().skip(1);
    let action = args.next();
    let action = action.as_deref().and_then(|arg| arg.to_str());
    let result = match action {
        Some("--uninstall") => installed().map(|_| 0),
        Some("--cleanup") => {
            let folder = args.next().map(PathBuf::from);
            let pid = args.next().and_then(|v| v.to_str()?.parse().ok());
            folder
                .zip(pid)
                .ok_or_else(|| io::Error::other("Cleanup arguments"))
                .and_then(|(folder, pid)| cleanup(folder, pid))
                .map(|_| 0)
        }
        Some("--verify-payload") => env::current_exe().and_then(|exe| launch(&exe, true)),
        None => env::current_exe().and_then(|exe| launch(&exe, false)),
        _ => Err(io::Error::other("Unknown installer option")),
    };
    match (&result, action) {
        (Err(error), Some("--uninstall" | "--cleanup")) => {
            dialog(
                &format!("Uninstall could not be completed.\n\n{error}"),
                true,
            );
        }
        (Ok(0), Some("--cleanup")) => dialog("R&A Studio Velocity was uninstalled.", false),
        _ => {}
    }
    std::process::exit(result.unwrap_or(1));
}

#[cfg(test)]
#[test]
fn restart_manager_detects_the_running_executable() -> io::Result<()> {
    let missing = tempfile::tempdir()?;
    check_not_running(&missing.path().join("RA-Studio.exe"))?;
    let running = check_not_running(&env::current_exe()?).unwrap_err();
    assert!(running.to_string().contains("Close R&A Studio Velocity"));
    Ok(())
}
