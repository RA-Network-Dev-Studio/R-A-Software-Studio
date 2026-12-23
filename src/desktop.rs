use crate::{shell::Studio, ui::*};
use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    Media::Audio::*,
    System::{
        LibraryLoader::GetModuleHandleW,
        RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
    },
    UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*},
};
const ICON_SIZES: [i32; 12] = [16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80, 96];
const TRAY_W: f32 = 282.;
const TRAY_H: f32 = 410.;
const REVEAL: u32 = WM_APP + 369;
// The shell and both window slots share resource handles owned by Windows.
fn load_mark(light: bool, size: i32) -> HICON {
    unsafe {
        LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            std::ptr::without_provenance::<u16>(if light { 2 } else { 1 }),
            IMAGE_ICON,
            size,
            size,
            LR_SHARED,
        )
    }
}
const EVENT: u32 = WM_APP + 367;
const ID: usize = 726;
static RESTART: AtomicBool = AtomicBool::new(false);
const APP_ID: &str = "RA.NetworkDevStudio.Velocity";
fn shell_key(pid: u32) -> windows::Win32::Foundation::PROPERTYKEY {
    windows::Win32::Foundation::PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid,
    }
}
pub fn stamp_link(path: &std::path::Path) -> anyhow::Result<()> {
    use windows::{
        Win32::{
            System::{Com::StructuredStorage::PROPVARIANT, Com::*},
            UI::Shell::PropertiesSystem::*,
        },
        core::HSTRING,
    };
    anyhow::ensure!(
        path.file_name() == Some(std::ffi::OsStr::new("R&A Studio Velocity.lnk"))
            && path.is_file()
            && !path.is_symlink(),
        "Unexpected shortcut"
    );
    // This mode runs only for the installer-created Velocity shortcut, before any GPUI window.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = (|| -> windows::core::Result<()> {
            let store: IPropertyStore = SHGetPropertyStoreFromParsingName(
                &HSTRING::from(path.as_os_str()),
                None,
                GPS_READWRITE,
            )?;
            store.SetValue(&shell_key(5), &PROPVARIANT::from(APP_ID))?;
            store.Commit()
        })();
        CoUninitialize();
        result?;
    }
    Ok(())
}
fn relaunch(hwnd: HWND, light: Option<bool>, initial: bool) -> anyhow::Result<()> {
    use windows::Win32::{
        System::Com::StructuredStorage::PROPVARIANT, UI::Shell::PropertiesSystem::*,
    };
    // The window owns this property store. Set the identity last and clear it before destruction.
    unsafe {
        let store: IPropertyStore =
            SHGetPropertyStoreForWindow(windows::Win32::Foundation::HWND(hwnd))?;
        if let Some(light) = light {
            let exe = std::env::current_exe()?;
            let exe = exe.display();
            if initial {
                store.SetValue(
                    &shell_key(2),
                    &PROPVARIANT::from(format!(r#""{exe}""#).as_str()),
                )?;
                store.SetValue(
                    &shell_key(4),
                    &PROPVARIANT::from(format!("@{exe},-101").as_str()),
                )?;
            }
            store.SetValue(
                &shell_key(3),
                &PROPVARIANT::from(format!("{exe},-{}", if light { 2 } else { 1 }).as_str()),
            )?;
            if initial {
                store.SetValue(&shell_key(5), &PROPVARIANT::from(APP_ID))?;
            }
        } else {
            for pid in [5, 3, 4, 2] {
                store.SetValue(&shell_key(pid), &PROPVARIANT::default())?;
            }
        }
    }
    Ok(())
}
pub fn init() {
    let app: Vec<_> = APP_ID.encode_utf16().chain([0]).collect();
    // SAFETY: the string is terminated and borrowed only during this call.
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(app.as_ptr());
    }
}
impl Studio {
    pub(crate) fn exit_studio(&mut self, restart: bool, cx: &mut Context<Self>) {
        RESTART.store(restart, Ordering::Release);
        self.feedback = None;
        self.media.reset();
        cx.quit()
    }
}
pub fn restart_if_requested() {
    if RESTART.load(Ordering::Acquire)
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = std::process::Command::new(exe).arg("--restarted").spawn();
    }
}
fn put<const N: usize>(buf: &mut [u16; N], text: &str) {
    for (dst, c) in buf.iter_mut().take(N - 1).zip(text.encode_utf16()) {
        *dst = c
    }
}
fn tray_icon(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    // SAFETY: resource 1 belongs to this executable, LR_SHARED leaves ownership with Windows.
    let mut n = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: EVENT,
        hIcon: icon,
        ..Default::default()
    };
    put(&mut n.szTip, "R&A Studio Velocity");
    n
}
enum DesktopEvent {
    Lock,
    Tray,
    WindowSize,
}

struct Hook {
    icons: [[HICON; ICON_SIZES.len()]; 2],
    dpi: std::cell::Cell<u32>,
    light: std::cell::Cell<Option<bool>>,
    events: async_channel::Sender<DesktopEvent>,
    taskbar: u32,
    installed: bool,
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: SetWindowSubclass stores a stable Box pointer, removed on the same UI thread before drop.
    unsafe {
        let h = &*(data as *const Hook);
        if msg == WM_SIZE && matches!(w as u32, SIZE_MINIMIZED | SIZE_RESTORED | SIZE_MAXIMIZED) {
            let _ = h.events.try_send(DesktopEvent::WindowSize);
        }
        if msg == WM_DPICHANGED {
            h.dpi.set(0);
        }
        if msg == WM_WTSSESSION_CHANGE && w as u32 == WTS_SESSION_LOCK {
            let _ = h.events.force_send(DesktopEvent::Lock);
        }
        if msg == EVENT {
            match l as u32 {
                WM_RBUTTONUP | WM_LBUTTONUP => {
                    let _ = h.events.try_send(DesktopEvent::Tray);
                }
                NIN_BALLOONUSERCLICK | WM_LBUTTONDBLCLK => show(hwnd),
                _ => {}
            }
            return 0;
        }
        if msg == h.taskbar && msg != 0 {
            let _ = Shell_NotifyIconW(
                NIM_ADD,
                &tray_icon(hwnd, h.icons[h.light.get().unwrap_or(false) as usize][0]),
            );
        }
        if h.installed && msg == WM_CLOSE {
            ShowWindow(hwnd, SW_HIDE);
            return 0;
        }
        if msg == WM_DESTROY {
            let _ = relaunch(hwnd, None, false);
        }
        if msg == WM_NCDESTROY {
            WTSUnRegisterSessionNotification(hwnd);
            Shell_NotifyIconW(
                NIM_DELETE,
                &tray_icon(hwnd, h.icons[h.light.get().unwrap_or(false) as usize][0]),
            );
            RemoveWindowSubclass(hwnd, Some(callback), ID);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}
fn show(hwnd: HWND) {
    // SAFETY: this handle belongs to the main GPUI window.
    unsafe {
        ShowWindow(
            hwnd,
            if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        SetForegroundWindow(hwnd);
    }
}
pub struct Desktop {
    hwnd: HWND,
    hook: Box<Hook>,
    popup: Option<WindowHandle<Tray>>,
    overlay: Option<WindowHandle<Overlay>>,
    call_popup: Option<WindowHandle<CallPopup>>,
    call_opening: bool,
    opening: bool,
    sensitive_clipboard: std::cell::Cell<u32>,
}
impl Desktop {
    pub fn new(window: &Window, cx: &mut Context<Studio>) -> Self {
        let (events, rx) = async_channel::bounded(4);
        let hwnd = match HasWindowHandle::window_handle(window).map(|w| w.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
            _ => null_mut(),
        };
        let name: Vec<_> = "TaskbarCreated\0".encode_utf16().collect();
        // SAFETY: subclass installation and destruction both occur on GPUI's owning thread.
        let hook = unsafe {
            let mut h = Box::new(Hook {
                icons: [false, true].map(|light| ICON_SIZES.map(|size| load_mark(light, size))),
                dpi: std::cell::Cell::new(0),
                light: std::cell::Cell::new(None),
                events,
                taskbar: RegisterWindowMessageW(name.as_ptr()),
                installed: false,
            });
            if !hwnd.is_null()
                && SetWindowSubclass(hwnd, Some(callback), ID, (&*h as *const Hook) as usize) != 0
            {
                h.installed = Shell_NotifyIconW(
                    NIM_ADD,
                    &tray_icon(hwnd, h.icons[h.light.get().unwrap_or(false) as usize][0]),
                ) != 0;
            }
            if !hwnd.is_null() {
                WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            }
            h
        };
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |s, cx| match event {
                        DesktopEvent::Lock => s.request_session_lock(cx),
                        DesktopEvent::Tray => s.desktop.toggle(cx),
                        DesktopEvent::WindowSize => s
                            .desktop
                            .call_popup(s.media.room() && !s.state.locked(), cx),
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            hwnd,
            hook,
            popup: None,
            overlay: None,
            call_popup: None,
            call_opening: false,
            opening: false,
            sensitive_clipboard: std::cell::Cell::new(0),
        }
    }
    pub(crate) fn copy_sensitive(
        &self,
        value: &str,
        cx: &mut Context<Studio>,
    ) -> std::io::Result<()> {
        use crate::session_guard::{self, CLIPBOARD_LIFETIME};
        let sequence = session_guard::write(self.hwnd, value)?;
        self.sensitive_clipboard.set(sequence);
        let executor = cx.background_executor().clone();
        cx.spawn(async move |_, _| {
            executor.timer(CLIPBOARD_LIFETIME).await;
            for _ in 0..4 {
                if session_guard::clear(sequence, CLIPBOARD_LIFETIME).is_ok() {
                    break;
                }
                executor.timer(std::time::Duration::from_millis(250)).await;
            }
        })
        .detach();
        Ok(())
    }
    pub fn sync_icons(&self, light: bool) {
        if self.hwnd.is_null() {
            return;
        }
        if self.hook.light.get() == Some(light) && self.hook.dpi.get() != 0 {
            return;
        }
        // SAFETY: the subclass and this method run on the window owner thread.
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        let icons = self.hook.icons[light as usize];
        let choose = |base: u32| {
            icons[ICON_SIZES
                .iter()
                .position(|n| *n as u32 * 96 >= base * dpi)
                .unwrap_or(ICON_SIZES.len() - 1)]
        };
        let (small, big) = (choose(24), choose(48));
        self.hook.dpi.set(dpi);
        if small.is_null() || big.is_null() {
            return;
        }
        let audit = std::env::args_os().any(|a| a == "--visual-audit");
        let started = Instant::now();
        let initial = self.hook.light.replace(Some(light)).is_none();
        let identity = relaunch(self.hwnd, Some(light), initial).is_ok();
        // SAFETY: these shared resources outlive the window and the taskbar.
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
            SendMessageW(self.hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
            if self.installed() {
                let mut n = tray_icon(self.hwnd, choose(16));
                n.uFlags = NIF_ICON;
                let updated = Shell_NotifyIconW(NIM_MODIFY, &n) != 0;
                if audit {
                    let micros = started.elapsed().as_micros();
                    let slots = SendMessageW(self.hwnd, WM_GETICON, ICON_SMALL as usize, 0)
                        == small as isize
                        && SendMessageW(self.hwnd, WM_GETICON, ICON_BIG as usize, 0)
                            == big as isize;
                    eprintln!(
                        "brand light={light} us={micros} tray={updated} slots={slots} identity={identity}"
                    );
                }
            }
        }
    }
    pub fn reveal(&self) {
        show(self.hwnd)
    }
    pub fn installed(&self) -> bool {
        self.hook.installed
    }
    pub fn popup_id(&self, cx: &mut App) -> Option<isize> {
        self.popup
            .as_ref()?
            .update(cx, |_, w, _| crate::audit::handle(w))
            .ok()
            .flatten()
    }
    pub fn popup_visible(&self, cx: &App) -> bool {
        self.popup.as_ref().is_some_and(|p| p.read(cx).is_ok())
    }
    pub fn toggle(&mut self, cx: &mut Context<Studio>) {
        if let Some(p) = self.popup.take()
            && p.update(cx, |_, w, _| w.remove_window()).is_ok()
        {
            return;
        }
        let parent = cx.entity();
        let (x, y, scale) = position(self.hwnd);
        let bounds = Bounds::new(
            point(px(x as f32 / scale), px(y as f32 / scale)),
            size(px(TRAY_W), px(TRAY_H)),
        );
        let opts = WindowOptions {
            kind: WindowKind::PopUp,
            show: false,
            focus: false,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        };
        let opened = cx.open_window(opts, move |w, cx| {
            if let Ok(RawWindowHandle::Win32(raw)) =
                HasWindowHandle::window_handle(w).map(|h| h.as_raw())
            {
                // SAFETY: the popup has just been created. Its position is specified in physical pixels.
                unsafe {
                    let h = raw.hwnd.get() as HWND;
                    popup_frame(h);
                    SetWindowPos(
                        h,
                        HWND_TOPMOST,
                        x,
                        y,
                        (TRAY_W * scale) as i32,
                        (TRAY_H * scale) as i32,
                        SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                    // SetWindowRgn takes ownership only on success.
                    use windows_sys::Win32::Graphics::Gdi::{
                        CreateRoundRectRgn, DeleteObject, SetWindowRgn,
                    };
                    let radius = (24. * scale).round() as i32;
                    let mask = CreateRoundRectRgn(
                        0,
                        0,
                        (TRAY_W * scale) as i32 + 1,
                        (TRAY_H * scale) as i32 + 1,
                        radius,
                        radius,
                    );
                    if !mask.is_null() && SetWindowRgn(h, mask, 1) == 0 {
                        DeleteObject(mask);
                    }
                    prepare_popup(h, true);
                }
            }
            cx.new(|cx| {
                cx.observe_window_activation(w, |_: &mut Tray, w, _| {
                    if !w.is_window_active() {
                        w.remove_window()
                    }
                })
                .detach();
                cx.observe(&parent, |_, _, cx| cx.notify()).detach();
                Tray {
                    exit_hover: None,
                    shown: std::time::Instant::now(),
                    parent: parent.downgrade(),
                }
            })
        });
        cx.spawn(async move |this, cx| {
            let result = opened.await;
            let _ = this.update(cx, |v, _| match result {
                Ok(p) => v.desktop.popup = Some(p),
                Err(_) => show(v.desktop.hwnd),
            });
        })
        .detach()
    }
    fn balloon(&self, title: &str) {
        // SAFETY: NIF_INFO copies both arrays before returning. The sound buffer lives through synchronous playback.
        unsafe {
            if self.hook.installed && GetForegroundWindow() != self.hwnd {
                let mut n = tray_icon(self.hwnd, null_mut());
                n.uFlags = NIF_INFO;
                n.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
                put(&mut n.szInfoTitle, "R&A Studio Velocity");
                put(&mut n.szInfo, title);
                Shell_NotifyIconW(NIM_MODIFY, &n);
            }
        }
    }
    pub fn overlay_id(&self, cx: &mut App) -> Option<isize> {
        self.overlay
            .as_ref()?
            .update(cx, |_, w, _| crate::audit::handle(w))
            .ok()
            .flatten()
    }
    fn call_popup(&mut self, live: bool, cx: &mut Context<Studio>) {
        // SAFETY: the handle belongs to the main window on this UI thread.
        if !live || unsafe { IsIconic(self.hwnd) } == 0 {
            if let Some(handle) = self.call_popup.take() {
                let _ = handle.update(cx, |_, w, _| dismiss_overlay(w));
            }
            return;
        }
        if self
            .call_popup
            .is_some_and(|h| h.update(cx, |_, _, _| {}).is_ok())
        {
            return;
        }
        if self.call_opening {
            return;
        }
        self.call_opening = true;
        let owner = cx.entity();
        let opened = cx.open_window(
            WindowOptions {
                kind: WindowKind::PopUp,
                window_background: WindowBackgroundAppearance::Transparent,
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(330.), px(58.)),
                ))),
                titlebar: None,
                focus: false,
                show: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |w, cx| {
                position_popup(w, "bottom-right", 330., 58.);
                if let Some(h) = crate::audit::handle(w) {
                    // SAFETY: GPUI owns this popup handle and its compositor surfaces.
                    unsafe {
                        let hwnd = h as HWND;
                        SetWindowSubclass(hwnd, Some(popup_proc), ID, 0);
                        gpui_renderer_d3d11::reveal_after_present(h);
                        PostMessageW(hwnd, WM_PAINT, 0, 0);
                    }
                }
                cx.new(|cx| {
                    cx.observe(&owner, |_: &mut CallPopup, _, cx| cx.notify())
                        .detach();
                    CallPopup {
                        owner: owner.downgrade(),
                    }
                })
            },
        );
        cx.spawn(async move |owner, cx| {
            let opened = opened.await;
            let _ = owner.update(cx, |s, cx| {
                s.desktop.call_opening = false;
                if let Ok(handle) = opened {
                    s.desktop.call_popup = Some(handle);
                    s.desktop
                        .call_popup(s.media.room() && !s.state.locked(), cx);
                }
            });
        })
        .detach();
    }
    pub fn notify(
        &mut self,
        title: &str,
        settings: &crate::storage::Notifications,
        cx: &mut Context<Studio>,
    ) {
        let corner = &settings.position;
        if !self.opening {
            let pos = corner.to_owned();
            if self.overlay.is_none_or(|p| {
                p.update(cx, |o, w, cx| {
                    o.corner = pos.clone();
                    position_alert(w, &pos);
                    cx.notify()
                })
                .is_err()
            }) {
                self.opening = true;
                let owner = cx.entity();
                let title = title.to_owned();
                let opts = WindowOptions {
                    kind: WindowKind::PopUp,
                    window_background: WindowBackgroundAppearance::Transparent,
                    focus: false,
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                        point(px(0.), px(0.)),
                        size(px(412.), px(280.)),
                    ))),
                    titlebar: None,
                    is_resizable: false,
                    is_minimizable: false,
                    ..Default::default()
                };
                let opened = cx.open_window(opts, move |w, cx| {
                    position_alert(w, &pos);
                    if let Some(h) = crate::audit::handle(w) {
                        // The compositor receives the transparent card before this HWND can become visible.
                        unsafe {
                            let hwnd = h as HWND;
                            SetWindowSubclass(hwnd, Some(popup_proc), ID, 0);
                            gpui_renderer_d3d11::reveal_after_present(h);
                            PostMessageW(hwnd, WM_PAINT, 0, 0);
                        }
                    }
                    cx.new(|cx| {
                        cx.observe(&owner, |_: &mut Overlay, _, cx| cx.notify())
                            .detach();
                        Overlay {
                            owner: owner.downgrade(),
                            corner: pos,
                            shape: None,
                            slots: Default::default(),
                        }
                    })
                });
                cx.spawn(async move |this, cx| {
                    let result = opened.await;
                    let _ = this.update(cx, |s, _| {
                        s.desktop.opening = false;
                        match result {
                            Ok(p) => s.desktop.overlay = Some(p),
                            Err(_) => {
                                if !s.state.locked() {
                                    s.desktop.balloon(&title)
                                }
                            }
                        }
                    });
                })
                .detach();
            }
        }
        if settings.sound_preset != "mute" && !std::env::args_os().any(|a| a == "--visual-audit") {
            Self::play(settings.volume)
        }
    }
    pub fn play(volume: u8) {
        Self::play_cue(crate::sound::Cue::Notice, volume);
    }
    pub(crate) fn play_cue(cue: crate::sound::Cue, volume: u8) {
        static PLAYING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        use std::sync::atomic::Ordering::Relaxed;
        if volume == 0 || PLAYING.swap(true, Relaxed) {
            return;
        }
        if std::thread::Builder::new()
            .name("studio-chime".into())
            .spawn(move || {
                let bytes = crate::sound::wave(cue, volume);
                // SAFETY: synchronous memory playback on a short-lived worker keeps the RIFF buffer alive.
                unsafe {
                    PlaySoundW(
                        bytes.as_ptr().cast(),
                        null_mut(),
                        SND_MEMORY | SND_NODEFAULT | SND_SYNC,
                    );
                }
                PLAYING.store(false, Relaxed);
            })
            .is_err()
        {
            PLAYING.store(false, Relaxed);
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        let sequence = self.sensitive_clipboard.get();
        if sequence != 0 {
            let _ = crate::session_guard::clear(sequence, crate::session_guard::CLIPBOARD_LIFETIME);
        }
        // SAFETY: both Win32 functions also accept a destroyed HWND and will simply return false.
        unsafe {
            if !self.hwnd.is_null() {
                WTSUnRegisterSessionNotification(self.hwnd);
                RemoveWindowSubclass(self.hwnd, Some(callback), ID);
                Shell_NotifyIconW(NIM_DELETE, &tray_icon(self.hwnd, null_mut()));
            }
        }
    }
}
fn position(hwnd: HWND) -> (i32, i32, f32) {
    // SAFETY: valid local output buffers and a monitored window handle.
    unsafe {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        let known = Shell_NotifyIconGetRect(&id, &mut rect) == 0
            && rect.right > rect.left
            && rect.bottom > rect.top;
        let p = POINT {
            x: rect.left + (rect.right - rect.left) / 2,
            y: rect.top + (rect.bottom - rect.top) / 2,
        };
        let mut m = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut m);
        let mut dpi = 0;
        let mut dy = 0;
        use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy) != 0 {
            dpi = GetDpiForWindow(hwnd);
        }
        let s = dpi.max(96) as f32 / 96.;
        let r = m.rcWork;
        let rtl = matches!(
            windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff,
            1 | 13 | 32 | 41
        );
        let (x, y) = anchor(r, known.then_some(rect), rtl, s);
        (x, y, s)
    }
}
fn anchor(
    work: windows_sys::Win32::Foundation::RECT,
    icon: Option<windows_sys::Win32::Foundation::RECT>,
    rtl: bool,
    s: f32,
) -> (i32, i32) {
    let width = (TRAY_W * s).round() as i32;
    let height = (TRAY_H * s).round() as i32;
    let gap = (10. * s).round() as i32;
    let min = work.left + gap;
    let max = (work.right - width - gap).max(min);
    let x = icon.map_or(if rtl { min } else { max }, |i| {
        i.left + (i.right - i.left - width) / 2
    });
    let top = work.top + gap;
    let y = icon.map_or(work.bottom, |i| i.top.min(work.bottom)) - height - gap;
    (x.clamp(min, max), y.max(top))
}
struct Tray {
    exit_hover: Option<(std::time::Instant, bool, f32)>,
    shown: std::time::Instant,
    parent: WeakEntity<Studio>,
}
impl Tray {
    fn exit_progress(&self) -> f32 {
        self.exit_hover.map_or(0., |(at, on, start)| {
            start
                + ((if on { 1. } else { 0. }) - start) * ease_out(at.elapsed().as_secs_f32() / 0.14)
        })
    }
}
fn blend(from: u32, to: u32, t: f32) -> Rgba {
    let a = paint(from);
    let b = paint(to);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.,
    }
}
impl Render for Tray {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(parent) = self.parent.upgrade() else {
            return col();
        };
        let studio = parent.read(cx);
        let locked = studio.state.locked();

        let online = studio.live.own["online"] == true && studio.live.issue.is_empty();
        let username = studio.state.name();
        let peer = studio.live.connected() && !locked;
        let exit = self.exit_progress();
        if self
            .exit_hover
            .is_some_and(|(at, _, _)| at.elapsed().as_millis() < 140)
        {
            w.request_animation_frame()
        }
        let action = |i: usize, enabled: bool, base: Div| {
            let owner = self.parent.clone();
            base.id(("tray-item", i))
                .when(!enabled, |v| v.opacity(0.6))
                .when(enabled, |s| {
                    s.cursor_pointer()
                        .when(i == 0, |d| {
                            d.hover(|s| s.bg(rgba(0x23588de8)).border_color(rgb(0x72bcff)))
                        })
                        .when(i != 4 && i != 0, |d| d.hover(|s| s.bg(paint(BORDER))))
                        .when(i == 4, |d| {
                            d.bg(blend(0x15181c, 0x431f26, exit))
                                .border_color(blend(BORDER, 0xb44650, exit))
                                .on_hover(cx.listener(|s, over: &bool, _, cx| {
                                    s.exit_hover =
                                        Some((std::time::Instant::now(), *over, s.exit_progress()));
                                    cx.notify()
                                }))
                        })
                        .on_click(cx.listener(move |_, _, w, cx| {
                            if i != 1 && i != 2 {
                                w.remove_window()
                            }
                            let _ = owner.update(cx, |v, cx| {
                                match i {
                                    0 => show(v.desktop.hwnd),
                                    1 if !v.state.locked() && v.media.voice => {
                                        v.media.command("mute")
                                    }
                                    2 if !v.state.locked() && !v.live.folder.is_empty() => {
                                        v.snapshot()
                                    }
                                    3 | 4 => v.exit_studio(i == 3, cx),
                                    _ => {}
                                }
                                cx.notify()
                            });
                        }))
                })
        };
        let tile = |ic, title, color, bg| {
            col()
                .items_center()
                .justify_center()
                .flex_1()
                .gap(px(4.))
                .h(px(59.))
                .rounded(px(8.))
                .border_1()
                .border_color(paint(if color == BLUE { ACTIVE } else { BORDER }))
                .bg(paint(bg))
                .child(icon(ic, 16., color))
                .child(bold(title, 11., color))
        };
        let footer = |ic, title| {
            let color = blend(MUTED, 0xf87171, if title == "יציאה" { exit } else { 0. });
            center()
                .flex_1()
                .h(px(32.))
                .rounded(px(8.))
                .gap(px(6.))
                .border_1()
                .border_color(paint(BORDER))
                .bg(paint(0x15181c))
                .child(bold(title, 12., MUTED).text_color(color))
                .child(icon(ic, 13., MUTED).text_color(color))
        };
        let status = if online { GREEN } else { RED };
        let a = ease_out(self.shown.elapsed().as_secs_f32() / 0.16);
        if a < 1. {
            w.request_animation_frame()
        }
        col()
            .relative()
            .size_full()
            .font_family("Heebo")
            .bg(paint(CANVAS))
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(paint(LINE))
            .child(
                row()
                    .h(px(40.))
                    .px(px(12.))
                    .bg(paint(PANEL))
                    .border_b_1()
                    .border_color(paint(LINE))
                    .child(brand_version())
                    .child(div().flex_1())
                    .gap(px(8.))
                    .child(bold("R&A Studio Velocity", 12., TEXT))
                    .child(studio.logo(25.)),
            )
            .child(
                col()
                    .flex_1()
                    .p(px(12.))
                    .opacity(0.8 + 0.2 * a)
                    .relative()
                    .top(px(5. * (1. - a)))
                    .gap(px(10.))
                    .child(
                        row()
                            .h(px(55.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(paint(BORDER))
                            .bg(paint(FIELD))
                            .px(px(12.))
                            .gap(px(10.))
                            .child(dot(status, 8.))
                            .child(div().flex_1())
                            .child(stack(
                                if locked { "נעול" } else { &username },
                                if online {
                                    "Tailscale מחובר"
                                } else {
                                    "Tailscale מנותק"
                                },
                            ))
                            .child(icon(glyph!("radio"), 18., status)),
                    )
                    .child(
                        col()
                            .justify_center()
                            .items_end()
                            .h(px(50.))
                            .gap(px(4.))
                            .px(px(12.))
                            .bg(paint(0x15181c))
                            .border_1()
                            .border_color(paint(BORDER))
                            .rounded(px(8.))
                            .child(label("חיבור פעיל", 10., MUTED))
                            .child(
                                bold(
                                    if peer {
                                        studio.live.display()
                                    } else {
                                        "אין חיבור פעיל".into()
                                    },
                                    13.,
                                    TEXT,
                                )
                                .truncate()
                                .max_w_full(),
                            ),
                    )
                    .child(
                        row()
                            .gap(px(8.))
                            .child(action(
                                2,
                                !locked
                                    && !studio.live.folder.is_empty()
                                    && studio.live.pending.is_none(),
                                tile(
                                    glyph!("archive"),
                                    if studio.live.pulse.is_some() {
                                        "גרסה נשמרה"
                                    } else if studio.live.pending.is_some() {
                                        "יוצר גרסה…"
                                    } else {
                                        "Snapshot"
                                    },
                                    if studio.live.pulse.is_some() {
                                        GREEN
                                    } else {
                                        BLUE
                                    },
                                    0x182733,
                                ),
                            ))
                            .child(action(
                                1,
                                !locked && studio.media.voice,
                                tile(
                                    glyph!("mic"),
                                    if studio.media.muted {
                                        "הפעל מיקרופון"
                                    } else {
                                        "השתק מיקרופון"
                                    },
                                    TEXT,
                                    FIELD,
                                ),
                            )),
                    )
                    .when(!locked && !studio.live.folder.is_empty(), |s| {
                        s.child(mono(studio.live.folder.clone(), 11., MUTED).truncate())
                    }),
            )
            .child(
                col()
                    .border_t_1()
                    .border_color(paint(LINE))
                    .p(px(10.))
                    .gap(px(6.))
                    .bg(paint(PANEL))
                    .child(action(
                        0,
                        true,
                        center()
                            .w_full()
                            .h(px(32.))
                            .gap(px(7.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(rgb(0x438ed2))
                            .bg(rgb(0x21659f))
                            .child(bold("פתח סטודיו", 12., 0xffffff))
                            .child(icon(glyph!("external-link"), 14., 0xffffff)),
                    ))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(action(4, true, footer(glyph!("power"), "יציאה")))
                            .child(action(3, true, footer(glyph!("rotate-ccw"), "הפעל מחדש"))),
                    ),
            )
    }
}

use std::time::{Duration, Instant};
pub struct Notice {
    pub id: i64,
    title: String,
    born: Instant,
    paused: Option<Instant>,
    held: Duration,
    leaving: Option<Instant>,
}
impl Notice {
    pub fn new(id: i64, title: String) -> Self {
        Self {
            id,
            title,
            born: Instant::now(),
            paused: None,
            held: Duration::ZERO,
            leaving: None,
        }
    }
    fn hover(&mut self, on: bool, now: Instant) {
        if on && self.leaving.is_none() {
            self.paused.get_or_insert(now);
        } else if let Some(start) = self.paused.take() {
            self.held += now.saturating_duration_since(start)
        }
    }
    fn age(&self, now: Instant) -> f32 {
        self.paused
            .unwrap_or(now)
            .saturating_duration_since(self.born)
            .saturating_sub(self.held)
            .as_secs_f32()
            * 1000.
    }
    fn leave(&self, now: Instant) -> f32 {
        self.leaving
            .map_or((self.age(now) - 4800.) / 250., |t| {
                now.saturating_duration_since(t).as_secs_f32() / 0.25
            })
            .clamp(0., 1.)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct NoticeBounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

struct Overlay {
    owner: WeakEntity<Studio>,
    corner: String,
    shape: Option<(Vec<NoticeBounds>, u32)>,
    slots: std::collections::HashMap<i64, (f32, f32, Instant)>,
}
// Post after creation so the first WM_PAINT runs outside GPUI's open_window callback.
// The renderer can submit its dark scene before the compositor sees this HWND.
unsafe fn prepare_popup(hwnd: HWND, focus: bool) {
    unsafe {
        if SetWindowSubclass(hwnd, Some(popup_proc), ID, focus as usize) == 0
            || PostMessageW(hwnd, REVEAL, 0, 0) == 0
        {
            ShowWindow(hwnd, if focus { SW_SHOW } else { SW_SHOWNOACTIVATE });
        }
    }
}
unsafe extern "system" fn popup_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    focus: usize,
) -> LRESULT {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        match msg {
            WM_ERASEBKGND => {
                let mut r = Default::default();
                GetClientRect(h, &mut r);
                let brush = CreateSolidBrush(0x00120f0d);
                if !brush.is_null() {
                    FillRect(w as HDC, &r, brush);
                    DeleteObject(brush);
                }
                1
            }
            gpui_renderer_d3d11::PRESENTED if focus == 0 => {
                // A completed Present, not a WM_PAINT request, gates first visibility.
                windows_sys::Win32::Graphics::Dwm::DwmFlush();
                ShowWindow(h, SW_SHOWNOACTIVATE);
                0
            }
            WM_CLOSE | WM_DESTROY | WM_NCDESTROY if focus == 0 => {
                gpui_renderer_d3d11::cancel_reveal(h as isize);
                if msg != WM_NCDESTROY {
                    ShowWindow(h, SW_HIDE);
                }
                DefSubclassProc(h, msg, w, l)
            }
            REVEAL => {
                SendMessageW(h, WM_PAINT, 0, 0);
                if IsWindow(h) != 0 {
                    ShowWindow(
                        h,
                        if focus == 1 {
                            SW_SHOW
                        } else {
                            SW_SHOWNOACTIVATE
                        },
                    );
                    if focus == 1 {
                        SetForegroundWindow(h);
                    }
                }
                0
            }
            _ => DefSubclassProc(h, msg, w, l),
        }
    }
}
unsafe fn popup_frame(hwnd: HWND) {
    // SAFETY: caller passes a live GPUI popup on the UI thread. Remove the implicit overlapped frame.
    unsafe {
        let flags = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            (flags & !((WS_CAPTION | WS_THICKFRAME) as isize)) | WS_POPUP as isize,
        );
    }
}
fn position_alert(w: &Window, corner: &str) {
    position_popup(w, corner, 412., 280.);
}

fn position_popup(w: &Window, corner: &str, width: f32, height: f32) {
    let Ok(RawWindowHandle::Win32(raw)) = HasWindowHandle::window_handle(w).map(|h| h.as_raw())
    else {
        return;
    };
    // SAFETY: the handle comes from the live GPUI popup on its owning thread.
    unsafe {
        let hwnd = raw.hwnd.get() as HWND;
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTONEAREST),
            &mut info,
        ) == 0
        {
            return;
        }
        let r = info.rcWork;
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
        let (width, height, margin) = (
            (width * scale) as i32,
            (height * scale) as i32,
            (16. * scale) as i32,
        );
        let x = if corner.ends_with("left") {
            r.left + margin
        } else {
            r.right - width - margin
        };
        let y = if corner.starts_with("top") {
            r.top + margin
        } else {
            r.bottom - height - margin
        };
        popup_frame(hwnd);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
        );
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}
fn dismiss_overlay(w: &mut Window) {
    if let Some(h) = crate::audit::handle(w) {
        gpui_renderer_d3d11::cancel_reveal(h);
        // Stop queued reveal messages before the swapchain or its last texture is released.
        unsafe {
            let hwnd = h as HWND;
            RemoveWindowSubclass(hwnd, Some(popup_proc), ID);
            ShowWindow(hwnd, SW_HIDE);
        }
    }
    w.remove_window();
}
struct CallPopup {
    owner: WeakEntity<Studio>,
}

impl Render for CallPopup {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            dismiss_overlay(w);
            return col();
        };
        let studio = owner.read(cx);
        if !studio.media.room()
            || studio.state.locked()
            || unsafe { IsIconic(studio.desktop.hwnd) } == 0
        {
            dismiss_overlay(w);
            return col();
        }
        let restore = self.owner.clone();
        let mute = self.owner.clone();
        let deaf = self.owner.clone();
        let end = self.owner.clone();
        let action = |id: &'static str,
                      glyph,
                      tint: u32,
                      enabled: bool,
                      f: fn(&mut Studio, &mut Context<Studio>),
                      owner: WeakEntity<Studio>| {
            center()
                .id(id)
                .h(px(34.))
                .px(px(7.))
                .gap(px(4.))
                .rounded_full()
                .bg(glass(tint, 0.10))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(move |d| d.bg(glass(tint, 0.22)))
                })
                .when(!enabled, |d| d.opacity(0.42))
                .child(icon(glyph, 15., tint))
                .child(label(crate::locale::message(id), 10., TEXT))
                .on_click(move |_, w, cx| {
                    if enabled {
                        let _ = owner.update(cx, |s, cx| {
                            f(s, cx);
                            s.media_frame(w, cx);
                            cx.notify();
                        });
                    }
                })
        };
        let monitoring = studio.media.monitoring();
        col().size_full().justify_center().child(
            row()
                .size_full()
                .justify_between()
                .px(px(8.))
                .rounded(px(15.))
                .border_1()
                .border_color(glass(BLUE, 0.48))
                .bg(rgba(0x0d1117f3))
                .child(
                    center()
                        .cursor_move()
                        .size(px(34.))
                        .rounded_full()
                        .border_1()
                        .border_color(glass(BLUE, if studio.media.speaking() { 1. } else { 0.3 }))
                        .child(studio.logo(21.))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move()),
                )
                .child(action(
                    "voice.return",
                    glyph!("headphones"),
                    BLUE,
                    true,
                    |s, _| {
                        show(s.desktop.hwnd);
                        s.navigate(crate::shell::Page::Voice);
                    },
                    restore,
                ))
                .child(action(
                    if studio.media.muted {
                        "voice.unmute"
                    } else {
                        "voice.mute"
                    },
                    glyph!("mic"),
                    if studio.media.muted { RED } else { BLUE },
                    !monitoring,
                    |s, _| s.media.command("mute"),
                    mute,
                ))
                .child(action(
                    if studio.media.deafened() {
                        "voice.undeafen"
                    } else {
                        "voice.deafen"
                    },
                    glyph!("headphones"),
                    if studio.media.deafened() { RED } else { BLUE },
                    !monitoring,
                    |s, _| s.media.command("deaf"),
                    deaf,
                ))
                .child(action(
                    "voice.end",
                    glyph!("phone"),
                    RED,
                    true,
                    |s, _| s.media.command("end"),
                    end,
                )),
        )
    }
}
impl Render for Overlay {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            dismiss_overlay(w);
            return col();
        };
        let s = owner.read(cx);
        if s.state.locked() || s.live.alerts.is_empty() {
            dismiss_overlay(w);
            return col();
        }
        let now = Instant::now();
        let compact = s.live.alerts.len() == 3;
        let height = if compact { 84 } else { 102 };
        let bottom = self.corner.starts_with("bottom");
        let left = self.corner.ends_with("left");
        self.slots
            .retain(|id, _| s.live.alerts.iter().any(|a| a.id == *id));
        let rects = s
            .live
            .alerts
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let target = if bottom {
                    280 - height - i as i32 * (height + 8)
                } else {
                    i as i32 * (height + 8)
                } as f32;
                let slot = self.slots.entry(n.id).or_insert((target, target, now));
                let t = ease_out(now.duration_since(slot.2).as_secs_f32() / 0.20);
                let y = slot.0 + (slot.1 - slot.0) * t;
                if slot.1 != target {
                    *slot = (y, target, now);
                }
                if (target - y).abs() > 0.1 {
                    w.request_animation_frame()
                }
                let expand = ease_out((n.born.elapsed().as_secs_f32() - 0.18) / 0.16)
                    * (1. - ease_out(n.leave(now)));
                let width = (56. + 356. * expand).round() as i32;
                let animated_height = (56. + (height as f32 - 56.) * expand).round() as i32;
                NoticeBounds {
                    x: if left { 0 } else { 412 - width },
                    y: y.round() as i32 + if bottom { height - animated_height } else { 0 },
                    width,
                    height: animated_height,
                }
            })
            .collect::<Vec<_>>();
        if s.live.alerts.iter().any(|a| a.leave(now) >= 1.) {
            let owner = self.owner.clone();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |s, cx| {
                    s.live.alerts.retain(|a| a.leave(now) < 1.);
                    cx.notify()
                });
            });
        }
        let s = owner.read(cx);
        // Give Windows the union of the visible cards. The gaps remain click-through,
        // including on systems where the fallback swap chain is opaque.
        if let Ok(RawWindowHandle::Win32(raw)) =
            HasWindowHandle::window_handle(w).map(|h| h.as_raw())
        {
            use windows_sys::Win32::Graphics::Gdi::{
                CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
            };
            // SAFETY: temporary regions are released locally. Windows owns the final region on success.
            unsafe {
                let hwnd = raw.hwnd.get() as HWND;
                let dpi = GetDpiForWindow(hwnd).max(96);
                if self
                    .shape
                    .as_ref()
                    .is_none_or(|(old, d)| old != &rects || *d != dpi)
                {
                    let scaled = |v: i32| (v * dpi as i32 + 48) / 96;
                    let area = CreateRectRgn(0, 0, 0, 0);
                    if !area.is_null() {
                        for bounds in &rects {
                            let card = CreateRoundRectRgn(
                                scaled(bounds.x),
                                scaled(bounds.y),
                                scaled(bounds.x + bounds.width) + 1,
                                scaled(bounds.y + bounds.height) + 1,
                                scaled(28),
                                scaled(28),
                            );
                            if !card.is_null() {
                                CombineRgn(area, area, card, RGN_OR);
                                DeleteObject(card);
                            }
                        }
                        if SetWindowRgn(hwnd, area, 1) == 0 {
                            DeleteObject(area);
                        } else {
                            self.shape = Some((rects.clone(), dpi));
                        }
                    }
                }
            }
        }
        let accent = notice_color(&s.state.store.notice.accent_color);
        col()
            .size_full()
            .relative()
            .children(s.live.alerts.iter().enumerate().rev().map(|(i, n)| {
                let parent = self.owner.clone();
                let hover = parent.clone();
                let id = n.id;
                let title = &n.title;
                let age = n.age(now);
                let enter = ease_out(n.born.elapsed().as_secs_f32() / 0.18);
                let leave = n.leave(now).powi(2);
                if n.born.elapsed().as_millis() < 340 || n.paused.is_none() || n.leaving.is_some() {
                    w.request_animation_frame()
                }
                let detail = title == "התראת שולחן עבודה חיה" && !compact;
                let bounds = rects[i];
                let expanded = bounds.width > 225;
                let en = crate::locale::english();
                col()
                    .absolute()
                    .top(px(bounds.y as f32))
                    .left(px(bounds.x as f32))
                    .w(px(bounds.width as f32))
                    .opacity((0.22 + 0.78 * enter) * (1. - leave))
                    .id(("desktop-alert", id as usize))
                    .on_hover(move |over, _, cx| {
                        let _ = hover.update(cx, |s, cx| {
                            if let Some(n) = s.live.alerts.iter_mut().find(|a| a.id == id) {
                                n.hover(*over, Instant::now());
                                cx.notify()
                            }
                        });
                    })
                    .h(px(bounds.height as f32))
                    .justify_between()
                    .bg(rgba(0x0c131dfb))
                    .border_1()
                    .border_color(glass(accent, 0.56))
                    .rounded(px(14.))
                    .overflow_hidden()
                    .when(!expanded, |d| d.child(center().flex_1().child(s.logo(36.))))
                    .when(expanded, |d| {
                        d.child(
                            row()
                                .items_center()
                                .gap(px(11.))
                                .px(px(15.))
                                .flex_1()
                                .child(
                                    center()
                                        .id(("close-notice", id as usize))
                                        .size(px(18.))
                                        .cursor_pointer()
                                        .rounded(px(5.))
                                        .hover(|d| d.bg(paint(BORDER)))
                                        .child(icon(glyph!("x"), 14., MUTED))
                                        .on_click(move |_, _, cx| {
                                            let _ = parent.update(cx, |s, cx| {
                                                if let Some(n) =
                                                    s.live.alerts.iter_mut().find(|a| a.id == id)
                                                {
                                                    n.leaving.get_or_insert(Instant::now());
                                                }
                                                cx.notify()
                                            });
                                        }),
                                )
                                .child(
                                    col()
                                        .items_end()
                                        .when(en, |r| r.items_start())
                                        .min_w_0()
                                        .flex_1()
                                        .gap(px(3.))
                                        .child(
                                            label("R&A Studio Velocity", 11.5, accent)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .child(
                                            bold(title.clone(), 14., 0xffffff)
                                                .truncate()
                                                .max_w_full(),
                                        )
                                        .when(detail, |r| {
                                            r.child(label(
                                                if en {
                                                    "Updates will appear here in real time."
                                                } else {
                                                    "עדכונים יופיעו כאן בזמן אמת."
                                                },
                                                12.5,
                                                0xcbd5e1,
                                            ))
                                        }),
                                )
                                .child(
                                    center()
                                        .size(px(44.))
                                        .rounded(px(12.))
                                        .border_1()
                                        .border_color(paint(accent))
                                        .bg(rgba(0x5b9bd524))
                                        .child(s.logo(36.)),
                                ),
                        )
                    })
                    .when(expanded, |d| {
                        d.child(
                            div()
                                .w_full()
                                .h(px(3.))
                                .flex()
                                .bg(glass(accent, 0.12))
                                .when(!en, |r| r.justify_end())
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(paint(accent))
                                        .w(relative((1. - age / 4800.).clamp(0., 1.))),
                                ),
                        )
                    })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[core::prelude::v1::test]
    fn tray_centers_on_icon_and_clamps_at_edges() {
        use windows_sys::Win32::Foundation::RECT;
        let work = RECT {
            left: 0,
            right: 1884,
            top: 0,
            bottom: 586,
        };
        let icon = RECT {
            left: 194,
            right: 218,
            top: 536,
            bottom: 560,
        };
        assert_eq!(anchor(work, Some(icon), true, 1.), (65, 116));
        assert_eq!(anchor(work, None, true, 1.), (10, 166));
        assert_eq!(anchor(work, None, false, 1.), (1592, 166));
        let left = RECT {
            left: 0,
            right: 12,
            ..icon
        };
        assert_eq!(anchor(work, Some(left), false, 1.).0, 10);
    }
    #[core::prelude::v1::test]
    fn original_wave_and_gain() {
        let pcm = crate::sound::wave(crate::sound::Cue::Notice, 70);
        assert!(pcm.len() > 44);
    }
    #[core::prelude::v1::test]
    fn notice_pause_preserves_remaining_lifetime() {
        let mut n = Notice::new(1, "test".into());
        let t = n.born;
        n.hover(true, t + Duration::from_secs(2));
        assert_eq!(n.leave(t + Duration::from_secs(10)), 0.);
        n.hover(false, t + Duration::from_secs(10));
        assert!((n.leave(t + Duration::from_millis(12925)) - 0.5).abs() < 0.01);
        assert_eq!(n.leave(t + Duration::from_millis(13051)), 1.);
    }
}
