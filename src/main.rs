#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod account;
mod archive;
mod audit;
mod auth;
mod desktop;
mod diagnostics;
mod editor;
mod engine;
mod feedback;
mod installer;
mod live;
mod locale;
mod measure;
mod media;
mod repair;
mod screens;
mod sealed;
mod security;
mod shell;
mod storage;
mod ui;
mod vault;
mod workspace;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use shell::Studio;

#[cfg(windows)]
fn initialize_windows_dll_policy() -> Result<(), u32> {
    use windows_sys::Win32::{
        Foundation::GetLastError,
        System::{
            LibraryLoader::{
                LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
                SetDefaultDllDirectories, SetDllDirectoryW,
            },
            Threading::{ProcessImageLoadPolicy, SetProcessMitigationPolicy},
        },
    };

    unsafe {
        if SetDefaultDllDirectories(
            LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_APPLICATION_DIR,
        ) == 0
        {
            return Err(GetLastError());
        }
        if SetDllDirectoryW([0].as_ptr()) == 0 {
            return Err(GetLastError());
        }
        let flags = 0b11_u32;
        if SetProcessMitigationPolicy(
            ProcessImageLoadPolicy,
            (&flags as *const u32).cast(),
            std::mem::size_of_val(&flags),
        ) == 0
        {
            return Err(GetLastError());
        }
    }
    Ok(())
}

#[cfg(windows)]
fn notify_startup_hardening_failure(error: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let message: Vec<u16> = format!("Windows startup hardening failed (error {error}).")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = "R&A Studio Velocity"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn main() {
    #[cfg(windows)]
    if let Err(error) = initialize_windows_dll_policy() {
        notify_startup_hardening_failure(error);
        std::process::exit(1);
    }

    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match command.as_ref().and_then(|s| s.to_str()) {
        Some("--installer") => {
            installer::run();
            return;
        }
        Some("--pack-installer") => {
            let result = args
                .next()
                .zip(args.next())
                .is_some_and(|(a, b)| installer::payload::pack(a.as_ref(), b.as_ref()).is_ok());
            std::process::exit(i32::from(!result));
        }
        Some("--verify-install") => {
            if let Err(error) = installer::payload::verify() {
                eprintln!("{error:#}");
                std::process::exit(1);
            }
            return;
        }

        Some("--start-tailscale-service") => {
            std::process::exit(i32::from(!security::repair_tailnet(true)))
        }
        Some("--connect-tailscale") => {
            std::process::exit(i32::from(!security::repair_tailnet(false)))
        }
        _ => {}
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--stamp-velocity-link")) {
        std::process::exit(
            if args
                .next()
                .is_some_and(|path| desktop::stamp_link(path.as_ref()).is_ok())
            {
                0
            } else {
                1
            },
        );
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--export-snapshot")) {
        let (Some(src), Some(dst)) = (args.next(), args.next()) else {
            std::process::exit(2)
        };
        let result = if let Some(profile) = args.next() {
            use std::io::Read;
            let mut password = zeroize::Zeroizing::new(String::new());
            std::io::stdin()
                .take(4097)
                .read_to_string(&mut password)
                .map_err(anyhow::Error::from)
                .and_then(|n| {
                    anyhow::ensure!(n <= 4096, "password length");
                    auth::Auth::archive_key(
                        profile.as_ref(),
                        password.trim_end_matches(char::is_control),
                    )
                })
                .and_then(|key| archive::export_with(src.as_ref(), dst.as_ref(), Some(&key)))
        } else {
            archive::export(src.as_ref(), dst.as_ref())
        };
        if result.is_err() {
            std::process::exit(1)
        }
        return;
    }
    desktop::init();
    application().run(|cx: &mut App| {
        let _ = cx
            .text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!(
                "../assets/Heebo.ttf"
            ))]);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1380.), px(860.)), cx);
        let restarting = std::env::args_os().any(|a| a == "--restarted");
        let main = cx.open_window(
            WindowOptions {
                show: !restarting,
                inactive_frame_interval: if std::env::args_os().any(|a| a == "--measure") {
                    None
                } else {
                    WindowOptions::default().inactive_frame_interval
                },
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1040.), px(660.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("R&A Studio Velocity".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Studio::new(window, cx)),
        );
        cx.spawn(async move |cx| {
            let handle = main.await?;
            if restarting {
                handle.update(cx, |s, _, _| s.desktop.reveal())?;
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    desktop::restart_if_requested();
}

#[cfg(test)]
mod tests;
