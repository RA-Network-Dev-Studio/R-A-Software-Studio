use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

const SELECTED: &str = "selected-profile";
const DISPLAY: &str = "display-name";

pub(crate) struct Choice {
    pub id: Option<Uuid>,
    pub label: Option<String>,
}

pub(crate) fn home() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("RA_STUDIO_DATA_DIR") {
        return Ok(path.into());
    }
    Ok(PathBuf::from(std::env::var_os("APPDATA").context("APPDATA")?).join("RA-Studio-Rust"))
}

pub(crate) fn resolved(home: &Path, id: Option<Uuid>) -> Result<PathBuf> {
    let Some(id) = id else {
        return Ok(home.to_path_buf());
    };
    let profiles = home.join("profiles");
    let dir = profiles.join(id.to_string());
    for path in [&profiles, &dir] {
        use std::os::windows::fs::MetadataExt;
        let metadata = fs::symlink_metadata(path)?;
        ensure!(
            metadata.is_dir() && metadata.file_attributes() & 0x400 == 0,
            "Invalid profile directory"
        );
    }
    Ok(dir)
}

pub(crate) fn active(home: &Path) -> Result<PathBuf> {
    let path = home.join(SELECTED);
    if let Ok(value) = crate::vault::bounded(&path, 64)
        && let Ok(text) = std::str::from_utf8(&value)
        && let Ok(id) = Uuid::parse_str(text.trim())
        && let Ok(dir) = resolved(home, Some(id))
    {
        return Ok(dir);
    }
    resolved(home, None)
}

pub(crate) fn select(home: &Path, id: Option<Uuid>) -> Result<()> {
    resolved(home, id)?;
    let value = id.map_or_else(|| "default".into(), |id| id.to_string());
    crate::storage::atomic(&home.join(SELECTED), value.as_bytes())
}

pub(crate) fn create(home: &Path) -> Result<Uuid> {
    let profiles = home.join("profiles");
    crate::vault::secure_dir(&profiles)?;
    let id = Uuid::new_v4();
    fs::create_dir(profiles.join(id.to_string()))?;
    Ok(id)
}

fn label(dir: &Path) -> Option<String> {
    let bytes = crate::vault::bounded(&dir.join("security").join(DISPLAY), 128).ok()?;
    let value = std::str::from_utf8(&bytes).ok()?;
    (!value.is_empty() && !value.chars().any(char::is_control)).then(|| value.to_owned())
}

pub(crate) fn remember_name(dir: &Path, name: &str) -> Result<()> {
    crate::storage::atomic(&dir.join("security").join(DISPLAY), name.as_bytes())
}

pub(crate) fn choices(home: &Path) -> Result<Vec<Choice>> {
    let mut defaults = vec![Choice {
        id: None,
        label: label(home),
    }];
    let profiles = home.join("profiles");
    if !profiles.try_exists()? {
        return Ok(defaults);
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(profiles)?.take(256) {
        let entry = entry?;
        let Some(id) = entry
            .file_name()
            .to_str()
            .and_then(|name| Uuid::parse_str(name).ok())
        else {
            continue;
        };
        let Ok(dir) = resolved(home, Some(id)) else {
            continue;
        };
        if dir.join("security/profile.rastudio").is_file() {
            entries.push(Choice {
                id: Some(id),
                label: label(&dir),
            });
        }
    }
    entries.sort_by(|a, b| a.label.cmp(&b.label).then(a.id.cmp(&b.id)));
    defaults.extend(entries);
    Ok(defaults)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::{Action, Auth},
        storage::Store,
    };

    #[test]
    fn switching_local_profiles_isolates_keys_preferences_and_remembered_sign_in() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        let mut root_store = Store::open(home.into(), None)?;
        let mut root = Auth::open(home)?;
        let first_password = "fixture-main-password";
        root.run(Action::Register("Original".into()), first_password)?;
        root.protect_workspace(first_password)?;
        root_store.enable_password(
            root.session
                .as_ref()
                .and_then(|s| s.data_key())
                .context("original key")?,
        )?;
        crate::updater::set_early_access(home, true)?;
        root.remember_device(true)?;
        root_store.park();

        let id = create(home)?;
        let path = resolved(home, Some(id))?;
        let mut second_store = Store::open(path.clone(), None)?;
        let mut second = Auth::open_locked(&path)?;
        let other_password = "fixture-other-password";
        second.run(Action::Register("Additional".into()), other_password)?;
        second.protect_workspace(other_password)?;
        second_store.enable_password(
            second
                .session
                .as_ref()
                .and_then(|s| s.data_key())
                .context("second key")?,
        )?;
        assert!(!crate::updater::early_access(&path));
        assert!(crate::updater::early_access(home));
        assert!(!second.has_remembered());

        select(home, Some(id))?;
        assert_eq!(active(home)?, path);
        assert_eq!(choices(home)?.len(), 2);
        select(home, None)?;
        assert_eq!(active(home)?, home);
        assert!(Auth::open_locked(home)?.session.is_none());
        assert!(Auth::open(home)?.session.is_some());
        assert_eq!(Auth::open(home)?.username.as_deref(), Some("Original"));
        assert_eq!(
            Auth::open_locked(&path)?.username.as_deref(),
            Some("Additional")
        );
        Ok(())
    }
}
