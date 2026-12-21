use crate::{locale::message, screens::group, shell::Studio, ui::*};
use anyhow::{Context as _, Result, ensure};
use gpui::{prelude::*, *};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const REPO: &str = "RA-Network-Dev-Studio/R-A-Software-Studio";
const MAX_INSTALLER: u64 = 128 * 1024 * 1024;
const EARLY_ACCESS: &str = "early-access-updates";

pub(crate) fn early_access(dir: &std::path::Path) -> bool {
    crate::vault::bounded(&dir.join("security").join(EARLY_ACCESS), 1)
        .is_ok_and(|value| value.as_slice() == b"1")
}

pub(crate) fn set_early_access(dir: &std::path::Path, enabled: bool) -> Result<()> {
    crate::storage::atomic(
        &dir.join("security").join(EARLY_ACCESS),
        if enabled { b"1" } else { b"0" },
    )
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
}

#[derive(Clone)]
pub(crate) struct Update {
    version: Version,
    prerelease: bool,
    size: u64,
    highlights: Vec<String>,
    nsis_destination: Option<PathBuf>,
}

impl Update {
    fn file_name(&self) -> String {
        format!(
            "RA-Studio-Velocity-{}-{}.exe",
            self.version,
            if self.nsis_destination.is_some() {
                "Setup"
            } else {
                "Installer"
            }
        )
    }
    fn url(&self, asset: &str) -> String {
        format!(
            "https://github.com/{REPO}/releases/download/v{}/{asset}",
            self.version
        )
    }
}

#[derive(Default)]
pub(crate) struct UpdateChecks {
    epoch: u64,
    scheduled: bool,
}

impl UpdateChecks {
    fn schedule(&mut self) -> Option<u64> {
        (!std::mem::replace(&mut self.scheduled, true)).then_some(self.epoch)
    }

    fn reset(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.scheduled = false;
    }
}

pub(crate) enum UpdateState {
    Idle,
    Checking,
    Current,
    Error,
    Available(Update),
    Downloading(Update, u64),
    Ready(Update, Installer),
    Launching,
}

fn select_release(
    releases: Vec<Release>,
    running: &Version,
    early: bool,
    nsis_destination: Option<&Path>,
) -> Option<Update> {
    releases
        .into_iter()
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            let prerelease = release.prerelease || !version.pre.is_empty();
            if release.draft
                || (!early && prerelease)
                || !version.cmp_precedence(running).is_gt()
                || release.tag_name != format!("v{version}")
            {
                return None;
            }
            let matches = |name: &str, limit: u64| {
                release.assets.iter().find(|asset| {
                    asset.name == name
                        && asset.state == "uploaded"
                        && (1..=limit).contains(&asset.size)
                })
            };
            let mut update = Update {
                version,
                prerelease,
                size: 0,
                highlights: vec![],
                nsis_destination: nsis_destination.map(PathBuf::from),
            };
            update.size = matches(&update.file_name(), MAX_INSTALLER)?.size;
            matches("SHA256SUMS.txt", 16 * 1024)?;
            matches("manifest.sig", 256)?;
            update.highlights = release
                .body
                .unwrap_or_default()
                .lines()
                .map(|line| {
                    line.trim()
                        .trim_start_matches('#')
                        .trim()
                        .trim_start_matches(['-', '*'])
                        .trim()
                })
                .filter(|line| !line.is_empty())
                .take(6)
                .map(|line| {
                    line.chars()
                        .filter(|ch| !ch.is_control())
                        .take(220)
                        .collect()
                })
                .collect();
            Some(update)
        })
        .max_by(|a, b| a.version.cmp_precedence(&b.version))
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("RA-Studio-Velocity/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(90))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() <= 4
                && attempt.url().scheme() == "https"
                && attempt.url().username().is_empty()
                && attempt.url().password().is_none()
                && matches!(
                    attempt.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("Untrusted update redirect")
            }
        }))
        .build()?)
}

async fn read_bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            body.len() + chunk.len() <= limit,
            "Release response exceeds size limit"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn check(early: bool) -> Result<Option<Update>> {
    let client = client()?;
    let nsis_destination = crate::installer::payload::nsis_update_destination();
    let version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let mut selected: Option<Update> = None;
    for page in 1..=5 {
        let response = client
            .get(format!(
                "https://api.github.com/repos/{REPO}/releases?per_page=30&page={page}"
            ))
            .header("Accept", "application/vnd.github+json")
            .send()
            .await?
            .error_for_status()?;
        let releases: Vec<Release> =
            serde_json::from_slice(&read_bounded(response, 2 << 20).await?)?;
        let last = releases.len() < 30;
        if let Some(candidate) =
            select_release(releases, &version, early, nsis_destination.as_deref())
            && selected
                .as_ref()
                .is_none_or(|best| candidate.version.cmp_precedence(&best.version).is_gt())
        {
            selected = Some(candidate);
        }
        if last {
            break;
        }
    }
    Ok(selected)
}

fn expected_checksum(checksums: &[u8], file: &str) -> Result<[u8; 32]> {
    let mut matches = std::str::from_utf8(checksums)?.lines().filter_map(|line| {
        let (hash, name) = line.split_once("  ")?;
        (name == file).then_some(hash)
    });
    let mut digest = [0; 32];
    hex::decode_to_slice(
        matches.next().context("Installer missing from checksums")?,
        &mut digest,
    )?;
    ensure!(matches.next().is_none(), "Duplicate installer checksum");
    Ok(digest)
}

pub(crate) struct Installer {
    path: tempfile::TempPath,
    digest: [u8; 32],
    nsis_destination: Option<PathBuf>,
}
impl Installer {
    fn launch(self) -> Result<()> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&self.path)?;
        let mut digest = Sha256::new();
        std::io::copy(&mut file, &mut digest)?;
        ensure!(
            crate::vault::equal(&digest.finalize(), &self.digest),
            "Staged installer changed"
        );
        let mut command = std::process::Command::new(&self.path);
        if let Some(destination) = self.nsis_destination.as_deref() {
            command.raw_arg(nsis_destination_arg(destination));
        }
        command.spawn()?;
        drop(file);
        let _ = self.path.keep();
        Ok(())
    }
}
// NSIS consumes the remainder of the command line after /D=, including spaces.
fn nsis_destination_arg(destination: &Path) -> std::ffi::OsString {
    let mut arg = std::ffi::OsString::from("/D=");
    arg.push(destination);
    arg
}

async fn download(update: &Update, progress: async_channel::Sender<u64>) -> Result<Installer> {
    let client = client()?;
    let small = |asset| client.get(update.url(asset)).send();
    let checksums = read_bounded(
        small("SHA256SUMS.txt").await?.error_for_status()?,
        16 * 1024,
    )
    .await?;
    let signature = read_bounded(small("manifest.sig").await?.error_for_status()?, 256).await?;
    crate::integrity::verify_release_checksums(&checksums, &signature)?;
    let name = update.file_name();
    let expected = expected_checksum(&checksums, &name)?;
    let mut response = client
        .get(update.url(&name))
        .send()
        .await?
        .error_for_status()?;
    ensure!(
        response
            .content_length()
            .is_none_or(|size| size == update.size),
        "Installer length mismatch"
    );
    let mut file = tempfile::Builder::new()
        .prefix("ra-verified-update-")
        .suffix(&format!("-{name}"))
        .tempfile()?;
    let mut digest = Sha256::new();
    let mut downloaded = 0;
    let mut refreshed = Instant::now();
    while let Some(chunk) = response.chunk().await? {
        ensure!(!progress.is_closed(), "Download cancelled");
        downloaded += chunk.len() as u64;
        ensure!(
            downloaded <= update.size,
            "Installer exceeded expected size"
        );
        file.write_all(&chunk)?;
        digest.update(&chunk);
        if refreshed.elapsed() >= Duration::from_millis(100) {
            let _ = progress.try_send(downloaded);
            refreshed = Instant::now();
        }
    }
    ensure!(
        downloaded == update.size && crate::vault::equal(&digest.finalize(), &expected),
        "Installer checksum mismatch"
    );
    file.as_file().sync_all()?;
    Ok(Installer {
        path: file.into_temp_path(),
        digest: expected,
        nsis_destination: update.nsis_destination.clone(),
    })
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?)
}

impl Studio {
    fn early_access(&self) -> bool {
        self.state.early_access
    }
    pub(crate) fn reset_update_check(&mut self) {
        self.update_checks.reset();
        self.update_state = UpdateState::Idle;
    }
    pub(crate) fn schedule_update_check(&mut self, cx: &mut Context<Self>) {
        let Some(epoch) = self.update_checks.schedule() else {
            return;
        };
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            let _ = view.update(cx, |studio, cx| {
                if studio.update_checks.epoch == epoch
                    && matches!(studio.update_state, UpdateState::Idle)
                {
                    studio.check_updates(cx);
                }
            });
        })
        .detach();
    }
    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.update_state,
            UpdateState::Checking | UpdateState::Downloading(..) | UpdateState::Launching
        ) {
            return;
        }
        let early = self.early_access();
        let epoch = self.update_checks.epoch;
        let profile = self.state.store.dir.clone();
        self.update_state = UpdateState::Checking;
        let job = cx.background_spawn(async move { runtime()?.block_on(check(early)) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |studio, cx| {
                if studio.update_checks.epoch == epoch
                    && studio.state.store.dir == profile
                    && studio.early_access() == early
                    && matches!(studio.update_state, UpdateState::Checking)
                {
                    studio.update_state = match result {
                        Ok(Some(update)) => UpdateState::Available(update),
                        Ok(None) => UpdateState::Current,
                        Err(_) => UpdateState::Error,
                    };
                    if !studio.state.locked()
                        && matches!(studio.update_state, UpdateState::Available(_))
                    {
                        studio.alert(message("updates.available").into(), cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn download_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Available(update) = &self.update_state else {
            return;
        };
        let update = update.clone();
        let generation = self.engine.generation;
        self.update_state = UpdateState::Downloading(update.clone(), 0);
        let (progress, received) = async_channel::bounded(1);
        let copy = update.clone();
        let job =
            cx.background_spawn(async move { runtime()?.block_on(download(&copy, progress)) });
        cx.spawn(async move |view, cx| {
            while let Ok(value) = received.recv().await {
                if !view
                    .update(cx, |studio, cx| {
                        if studio.engine.generation != generation || studio.state.locked() {
                            return false;
                        }
                        if let UpdateState::Downloading(_, downloaded) = &mut studio.update_state {
                            *downloaded = value;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    return;
                }
            }
            let result = job.await;
            let _ = view.update(cx, |studio, cx| {
                if studio.engine.generation == generation && !studio.state.locked() {
                    studio.update_state = match result {
                        Ok(installer) => UpdateState::Ready(update, installer),
                        Err(_) => UpdateState::Error,
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn launch_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Ready(_, installer) =
            std::mem::replace(&mut self.update_state, UpdateState::Launching)
        else {
            return;
        };
        let job = cx.background_spawn(async move { installer.launch() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |studio, cx| {
                if result.is_ok() {
                    studio.stop_session();
                    cx.quit();
                } else {
                    studio.update_state = UpdateState::Error;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Studio {
    pub(crate) fn update_banner(&self, cx: &Context<Self>) -> Stateful<Div> {
        self.button(
            "update-banner",
            row()
                .w_full()
                .gap(px(10.))
                .px(px(18.))
                .py(px(6.))
                .gap(px(8.))
                .when(!crate::locale::english(), |row| row.flex_row_reverse())
                .bg(glass(PANEL, 0.9))
                .border_b_1()
                .border_color(paint(LINE))
                .child(icon(glyph!("refresh-cw"), 14., BLUE))
                .child(label(message("updates.open"), 12., BLUE)),
            cx,
            |studio, _| {
                studio.navigate(crate::shell::Page::Settings);
                studio.tab = 5;
                Ok(())
            },
        )
    }
    pub(crate) fn updates_card(&self, cx: &Context<Self>) -> Div {
        let en = crate::locale::english();
        let early = self.early_access();
        let mut card = group()
            .p(px(18.))
            .gap(px(12.))
            .child(bold(message("updates.title"), 15., TEXT))
            .child(
                self.button(
                    "update-channel",
                    row()
                        .gap(px(8.))
                        .when(!en, |d| d.flex_row_reverse())
                        .child(icon(
                            if early {
                                glyph!("check")
                            } else {
                                glyph!("square")
                            },
                            16.,
                            if early { BLUE } else { MUTED },
                        ))
                        .child(label(message("updates.early"), 13., TEXT)),
                    cx,
                    move |studio, cx| {
                        if matches!(
                            studio.update_state,
                            UpdateState::Checking
                                | UpdateState::Downloading(..)
                                | UpdateState::Launching
                        ) {
                            return Ok(());
                        }
                        set_early_access(&studio.state.store.dir, !early)?;
                        studio.state.early_access = !early;
                        studio.reset_update_check();
                        studio.check_updates(cx);
                        Ok(())
                    },
                ),
            );
        let current = match &self.update_state {
            UpdateState::Available(update)
            | UpdateState::Ready(update, _)
            | UpdateState::Downloading(update, _) => Some(update),
            _ => None,
        };
        if let Some(update) = current {
            card = card.child(
                row()
                    .gap(px(10.))
                    .when(!en, |d| d.flex_row_reverse())
                    .child(mono(format!("v{}", update.version), 12., BLUE))
                    .child(label(
                        message(if update.prerelease {
                            "updates.beta"
                        } else {
                            "updates.stable"
                        }),
                        12.,
                        BLUE,
                    ))
                    .child(mono(
                        format!("{:.1} MiB", update.size as f64 / 1048576.),
                        12.,
                        MUTED,
                    )),
            );
            for line in &update.highlights {
                card = card.child(
                    label(format!("• {line}"), 12., MUTED)
                        .whitespace_normal()
                        .when(!en, |d| d.text_right()),
                );
            }
        }
        match &self.update_state {
            UpdateState::Checking => card.child(label(message("updates.checking"), 12., MUTED)),
            UpdateState::Downloading(update, downloaded) => {
                let progress = (*downloaded as f32 / update.size as f32).clamp(0., 1.);
                card.child(label(message("updates.downloading"), 12., MUTED))
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .overflow_hidden()
                            .bg(paint(FIELD))
                            .child(div().h_full().w(relative(progress)).bg(paint(BLUE))),
                    )
            }
            UpdateState::Launching => card.child(label(message("updates.launching"), 12., MUTED)),
            _ => {
                let (title, primary) = match self.update_state {
                    UpdateState::Available(_) => ("updates.download", true),
                    UpdateState::Ready(..) => ("updates.install", true),
                    _ => ("updates.check", false),
                };
                let status = match self.update_state {
                    UpdateState::Current => Some("updates.current"),
                    UpdateState::Error => Some("updates.error"),
                    _ => None,
                };
                card.when_some(status, |d, status| {
                    d.child(label(message(status), 12., MUTED))
                })
                .child(self.button(
                    "update-action",
                    chip(glyph!("refresh-cw"), message(title), primary),
                    cx,
                    |s, cx| {
                        match s.update_state {
                            UpdateState::Available(_) => s.download_update(cx),
                            UpdateState::Ready(..) => s.launch_update(cx),
                            _ => s.check_updates(cx),
                        }
                        Ok(())
                    },
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asset, Release, expected_checksum, select_release};
    use anyhow::{Context as _, Result};
    use semver::Version;

    fn release(tag: &str, pre: bool, draft: bool) -> Release {
        let asset = |name: String| Asset {
            name,
            size: 40,
            state: "uploaded".into(),
        };
        Release {
            tag_name: tag.into(),
            draft,
            prerelease: pre,
            body: Some("# Highlights\n- Fixes".into()),
            assets: vec![
                asset(format!("RA-Studio-Velocity-{}-Installer.exe", &tag[1..])),
                asset(format!("RA-Studio-Velocity-{}-Setup.exe", &tag[1..])),
                asset("SHA256SUMS.txt".into()),
                asset("manifest.sig".into()),
            ],
        }
    }
    #[test]
    fn release_channels_and_assets_use_semver_precedence() -> Result<()> {
        let candidates = || {
            vec![
                release("v1.0.2", false, false),
                release("v1.0.3-beta.9", true, false),
                release("v1.0.3-beta.10", true, false),
                release("v9.0.0", false, true),
            ]
        };
        let running = Version::parse("1.0.1-beta")?;
        assert_eq!(
            select_release(candidates(), &running, false, None)
                .context("stable")?
                .version,
            Version::parse("1.0.2")?
        );
        assert_eq!(
            select_release(candidates(), &running, true, None)
                .context("early")?
                .version,
            Version::parse("1.0.3-beta.10")?
        );
        let mut unsigned = release("v1.0.9", false, false);
        unsigned.assets.pop();
        assert!(
            select_release(
                vec![unsigned, release("v1.0.8-beta", false, false)],
                &running,
                false,
                None,
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn update_checks_reschedule_after_session_change_with_the_new_channel() -> Result<()> {
        let mut checks = super::UpdateChecks::default();
        let locked_epoch = checks.schedule().context("initial check")?;
        assert!(checks.schedule().is_none());
        checks.reset();
        let next_epoch = checks.schedule().context("next profile check")?;
        assert_ne!(locked_epoch, next_epoch);
        let running = Version::parse("1.0.2-beta")?;
        let profiles = tempfile::tempdir()?;
        let early_profile = profiles.path().join("early");
        std::fs::create_dir_all(early_profile.join("security"))?;
        super::set_early_access(&early_profile, true)?;
        assert!(
            select_release(
                vec![release("v1.0.3-beta", true, false)],
                &running,
                super::early_access(profiles.path()),
                None
            )
            .is_none()
        );
        assert!(
            select_release(
                vec![release("v1.0.3-beta", true, false)],
                &running,
                super::early_access(&early_profile),
                None
            )
            .is_some()
        );
        Ok(())
    }

    #[test]
    fn installer_asset_and_nsis_arguments_preserve_the_installation_format() -> Result<()> {
        use std::path::Path;
        let running = Version::parse("1.0.2-beta")?;
        let folder = Path::new(r"C:\Apps\Studio Velocity");
        let candidate = || vec![release("v1.0.3", false, false)];
        let native = select_release(candidate(), &running, false, None).context("native")?;
        assert!(native.file_name().ends_with("-Installer.exe"));
        assert!(native.nsis_destination.is_none());
        let nsis = select_release(candidate(), &running, false, Some(folder)).context("NSIS")?;
        assert!(nsis.file_name().ends_with("-Setup.exe"));
        assert_eq!(nsis.nsis_destination.as_deref(), Some(folder));
        assert_eq!(
            super::nsis_destination_arg(folder),
            r"/D=C:\Apps\Studio Velocity"
        );
        Ok(())
    }

    #[test]
    fn installer_checksum_requires_unique_exact_name() {
        let line = format!("{}  installer.exe\r\n", "22".repeat(32));
        assert_eq!(
            expected_checksum(line.as_bytes(), "installer.exe").ok(),
            Some([0x22; 32])
        );
        assert!(expected_checksum(line.as_bytes(), "other.exe").is_err());
        assert!(expected_checksum(line.repeat(2).as_bytes(), "installer.exe").is_err());
    }
}
