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
mod integrity;
mod live;
mod locale;
mod measure;
mod media;
mod profiles;
mod recovery;
mod repair;
mod screens;
mod sealed;
mod security;
mod session_guard;
mod shell;
mod sound;
mod storage;
mod ui;
mod updater;
mod vault;
mod workspace;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use shell::Studio;

#[cfg(windows)]
const INSTANCE_MUTEX: &str = "Local\\RAStudioVelocity-v1";

#[cfg(windows)]
struct InstanceMutexGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for InstanceMutexGuard {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Threading::ReleaseMutex(self.0);
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn acquire_instance_mutex(name: &str) -> Result<Option<InstanceMutexGuard>, u32> {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, SetLastError},
        System::Threading::CreateMutexW,
    };

    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SetLastError(0);
        let mutex = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if mutex.is_null() {
            return Err(GetLastError());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            windows_sys::Win32::Foundation::CloseHandle(mutex);
            Ok(None)
        } else {
            Ok(Some(InstanceMutexGuard(mutex)))
        }
    }
}

#[cfg(windows)]
fn focus_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };

    let title: Vec<u16> = "R&A Studio Velocity"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if !window.is_null() {
            ShowWindow(
                window,
                if IsIconic(window) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(window);
        }
    }
}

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
fn notify_startup_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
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

#[cfg(windows)]
fn sanitized_crash_report() -> String {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!(
        "R&A Studio Velocity crash report\nVersion: {}\nTimestamp (Unix ms): {timestamp}\nPanic payload and stack trace omitted to protect sensitive data.\n",
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(windows)]
fn write_sanitized_crash_report_at(
    app_data: &std::path::Path,
) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;

    let directory = app_data.join("R&A Studio Velocity").join("crashes");
    std::fs::create_dir_all(&directory)?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = directory.join(format!("crash-{timestamp}-{}.log", std::process::id()));
    let mut report = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    report.write_all(sanitized_crash_report().as_bytes())?;
    report.sync_all()?;
    Ok(path)
}

#[cfg(windows)]
fn write_sanitized_crash_report() -> std::io::Result<std::path::PathBuf> {
    let app_data = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| std::io::Error::other("APPDATA is unavailable"))?;
    write_sanitized_crash_report_at(&app_data)
}

#[cfg(windows)]
fn install_sanitized_panic_hook() {
    std::panic::set_hook(Box::new(|_| {
        let message = if write_sanitized_crash_report().is_ok() {
            "The application encountered an unexpected error. A sanitized crash report was saved under your AppData folder."
        } else {
            "The application encountered an unexpected error. A sanitized crash report could not be saved."
        };
        notify_startup_error(message);
    }));
}

fn main() {
    #[cfg(windows)]
    if let Err(error) = initialize_windows_dll_policy() {
        notify_startup_error(&format!(
            "Windows startup hardening failed (error {error})."
        ));
        std::process::exit(1);
    }
    #[cfg(windows)]
    install_sanitized_panic_hook();

    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match command.as_ref().and_then(|s| s.to_str()) {
        Some("--sign-release-checksums") => {
            let Some((source, output)) = args.next().zip(args.next()) else {
                std::process::exit(2);
            };
            if let Err(error) = integrity::sign_release_checksums(source.as_ref(), output.as_ref())
            {
                eprintln!("{error:#}");
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        Some("--sign-manifest") => {
            let Some(path) = args.next() else {
                std::process::exit(2)
            };
            if let Err(error) = integrity::sign_from_environment(std::path::Path::new(&path)) {
                eprintln!("{error:#}");
                std::process::exit(1);
            }
            std::process::exit(0);
        }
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
    if command.as_deref() == Some(std::ffi::OsStr::new("--export-snapshot-recovery")) {
        let (Some(src), Some(dst)) = (args.next(), args.next()) else {
            std::process::exit(2)
        };
        use std::io::Read;
        let mut code = zeroize::Zeroizing::new(String::new());
        let result = std::io::stdin()
            .take(4097)
            .read_to_string(&mut code)
            .map_err(anyhow::Error::from)
            .and_then(|length| {
                anyhow::ensure!(length <= 4096, "recovery key length");
                recovery::decode(code.trim())
            })
            .and_then(|key| {
                archive::export_with_recovery(src.as_ref(), dst.as_ref(), None, Some(&key))
            });
        if result.is_err() {
            std::process::exit(1)
        }
        return;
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

    #[cfg(windows)]
    let instance_mutex = match acquire_instance_mutex(INSTANCE_MUTEX) {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            focus_existing_window();
            return;
        }
        Err(error) => {
            notify_startup_error(&format!(
                "Could not acquire the single-instance lock (Windows error {error})."
            ));
            std::process::exit(1);
        }
    };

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
    #[cfg(windows)]
    drop(instance_mutex);
    desktop::restart_if_requested();
}

#[cfg(test)]
mod tests;
