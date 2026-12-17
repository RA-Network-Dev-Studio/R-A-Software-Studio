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
    if zip.len() != uninstall::FILES.len()
        || !zip.decompressed_size().is_some_and(|n| n <= LIMIT.into())
    {
        return Err(io::Error::other("Unexpected installer payload"));
    }
    for name in uninstall::FILES {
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
fn installed() -> io::Result<()> {
    let exe = env::current_exe()?;
    let folder = exe
        .parent()
        .ok_or_else(|| io::Error::other("Uninstall folder"))?;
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
    uninstall::remove(uninstall::REGISTRY, &folder)
}
fn main() {
    let mut args = env::args_os().skip(1);
    let result = match args.next().as_deref().and_then(|arg| arg.to_str()) {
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
    std::process::exit(result.unwrap_or(1));
}
