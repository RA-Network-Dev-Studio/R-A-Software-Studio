//! Stream ZIP bytes through bounded GCM records. A final authenticated empty record
//! commits the archive length. An archive gets a new random key, never reused.
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::AeadInPlace};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
use zeroize::{Zeroize, Zeroizing};
const PURPOSE: &[u8] = b"RA-Studio/snapshot/v1";
const WRAPPER_MAGIC: &[u8] = b"RA-SNAPSHOT-WRAPPERS-V1\n";
const CHUNK: usize = 256 * 1024;
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct WrapperBundle {
    primary: Vec<u8>,
    recovery: Option<crate::recovery::Wrapped>,
}
pub struct Writer {
    file: File,
    cipher: Aes256Gcm,
    index: u64,
    block: Zeroizing<Vec<u8>>,
}
fn nonce(i: u64) -> [u8; 12] {
    let mut n = [0; 12];
    n[4..].copy_from_slice(&i.to_be_bytes());
    n
}
impl Writer {
    pub fn new_with_recovery(
        mut file: File,
        dek: Option<&crate::sealed::DataKey>,
        recovery_key: Option<&crate::recovery::RecoveryKey>,
    ) -> Result<Self> {
        let mut k = Zeroizing::new([0u8; 32]);
        getrandom::fill(k.as_mut()).map_err(|_| anyhow::anyhow!("entropy"))?;
        let primary = match dek {
            Some(dek) => crate::sealed::seal_keyed(dek, PURPOSE, k.as_ref()),
            None => crate::sealed::seal(PURPOSE, k.as_ref()),
        }
        .context("archive key protection")?;
        let record = if let Some(recovery_key) = recovery_key {
            let recovery =
                crate::recovery::seal(recovery_key, crate::recovery::ARCHIVE_PURPOSE, k.as_ref())?;
            let bundle = serde_json::to_vec(&WrapperBundle {
                primary,
                recovery: Some(recovery),
            })?;
            let mut record = WRAPPER_MAGIC.to_vec();
            record.extend_from_slice(&bundle);
            record
        } else {
            primary
        };
        ensure!(record.len() <= 65536, "archive key wrapper is too large");
        file.write_all(&(record.len() as u32).to_le_bytes())?;
        file.write_all(&record)?;
        Ok(Self {
            file,
            cipher: Aes256Gcm::new((&*k).into()),
            index: 0,
            block: Zeroizing::new(Vec::with_capacity(CHUNK + 16)),
        })
    }
    fn commit(&mut self) -> std::io::Result<()> {
        let n = nonce(self.index);
        self.index = self
            .index
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("archive limit"))?;
        self.cipher
            .encrypt_in_place(Nonce::from_slice(&n), PURPOSE, &mut *self.block)
            .map_err(|_| std::io::Error::other("archive encryption"))?;
        self.file
            .write_all(&(self.block.len() as u32).to_le_bytes())?;
        self.file.write_all(&self.block)?;
        self.block.zeroize();
        Ok(())
    }
    pub fn finish(mut self) -> Result<File> {
        self.flush()?;
        self.commit()?;
        Ok(self.file)
    }
}
impl Write for Writer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = b.len().min(CHUNK - self.block.len());
        self.block.extend_from_slice(&b[..n]);
        if self.block.len() == CHUNK {
            self.commit()?
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if !self.block.is_empty() {
            self.commit()?
        }
        Ok(())
    }
}
fn record(f: &mut File, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
    let mut len = [0; 4];
    f.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    ensure!((16..=limit).contains(&n), "archive length");
    let mut b = Zeroizing::new(vec![0; n]);
    f.read_exact(&mut b)?;
    Ok(b)
}
pub fn export(src: &Path, dst: &Path) -> Result<()> {
    export_with(src, dst, None)
}
pub fn export_with(src: &Path, dst: &Path, dek: Option<&crate::sealed::DataKey>) -> Result<()> {
    export_with_recovery(src, dst, dek, None)
}
pub fn export_with_recovery(
    src: &Path,
    dst: &Path,
    dek: Option<&crate::sealed::DataKey>,
    recovery_key: Option<&crate::recovery::RecoveryKey>,
) -> Result<()> {
    let mut f = File::open(src)?;
    let wrapped = record(&mut f, 65536)?;
    let (primary, recovery) = if wrapped.starts_with(WRAPPER_MAGIC) {
        let bundle: WrapperBundle =
            serde_json::from_slice(&wrapped[WRAPPER_MAGIC.len()..]).context("archive wrappers")?;
        (bundle.primary, bundle.recovery)
    } else {
        (wrapped.to_vec(), None)
    };
    let k = if let Some(recovery_key) = recovery_key {
        let wrapper = recovery
            .as_ref()
            .context("archive has no recovery wrapper")?;
        Some(crate::recovery::open(
            recovery_key,
            crate::recovery::ARCHIVE_PURPOSE,
            wrapper,
        )?)
    } else if primary.starts_with(crate::sealed::KEYED) {
        crate::sealed::open_keyed(dek.context("password unlock required")?, PURPOSE, &primary)
    } else {
        crate::sealed::open(PURPOSE, &primary)
    }
    .context("archive key")?;
    let cipher = Aes256Gcm::new_from_slice(&k).map_err(|_| anyhow::anyhow!("key"))?;
    let mut t = tempfile::NamedTempFile::new_in(dst.parent().context("folder")?)?;
    crate::vault::private(t.path())?;
    for i in 0..u64::MAX {
        let mut b = record(&mut f, CHUNK + 16)?;
        cipher
            .decrypt_in_place(Nonce::from_slice(&nonce(i)), PURPOSE, &mut *b)
            .map_err(|_| anyhow::anyhow!("invalid archive"))?;
        if b.is_empty() {
            ensure!(f.read(&mut [0])? == 0, "trailing bytes");
            t.as_file().sync_all()?;
            t.persist_noclobber(dst)?;
            return Ok(());
        }
        t.write_all(&b)?;
    }
    anyhow::bail!("archive limit")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authenticated_end() -> Result<()> {
        let d = tempfile::tempdir()?;
        let f = d.path().join("a");
        let dest = d.path().join("out");
        let mut w = Writer::new_with_recovery(File::create(&f)?, None, None)?;
        w.write_all(&vec![45; CHUNK + 5])?;
        let file = w.finish()?;
        file.set_len(file.metadata()?.len() - 20)?;
        drop(file);
        assert!(export(&f, &dest).is_err());
        assert!(!dest.exists());
        Ok(())
    }

    #[test]
    fn archive_can_be_opened_with_only_the_recovery_key() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let archive = directory.path().join("snapshot.enc");
        let restored = directory.path().join("restored.zip");
        let key = crate::recovery::RecoveryKey::new([0x45; 32]);
        let mut writer = Writer::new_with_recovery(File::create(&archive)?, None, Some(&key))?;
        writer.write_all(b"portable archive fixture")?;
        writer.finish()?;
        export_with_recovery(&archive, &restored, None, Some(&key))?;
        assert_eq!(std::fs::read(restored)?, b"portable archive fixture");
        Ok(())
    }
}
