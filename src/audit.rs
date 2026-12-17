// Only the opt-in, isolated Studio test profile may export its own client area.
use crate::shell::{Page, Studio};
use gpui::{Context, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{path::PathBuf, time::Duration};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    Storage::Xps::{PW_CLIENTONLY, PrintWindow},
    UI::WindowsAndMessaging::{GetClientRect, GetWindowThreadProcessId},
};

pub fn handle(w: &Window) -> Option<isize> {
    if let RawWindowHandle::Win32(raw) = HasWindowHandle::window_handle(w).ok()?.as_raw() {
        Some(raw.hwnd.get())
    } else {
        None
    }
}
fn capture(id: isize, path: PathBuf) -> anyhow::Result<()> {
    let hwnd = id as HWND;
    // SAFETY: Read only our window. The bitmap is deselected before readback and
    // every GDI allocation is released before returning to the async executor.
    let mut rect = RECT::default();
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        anyhow::ensure!(
            pid == std::process::id() && GetClientRect(hwnd, &mut rect) != 0,
            "window unavailable"
        );
    }
    let (w, h) = (rect.right, rect.bottom);
    anyhow::ensure!(w > 0 && h > 0 && w <= 8192 && h <= 8192, "invalid bounds");
    let mut data = vec![0u8; w as usize * h as usize * 4];
    let lines = unsafe {
        let dc = GetDC(hwnd);
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp);
        let painted = PrintWindow(hwnd, mem, PW_CLIENTONLY | 2);
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = if painted != 0 {
            GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                data.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(hwnd, dc);
        lines
    };
    anyhow::ensure!(lines == h, "capture failed");
    for p in data.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255
    }
    image::save_buffer(path, &data, w as u32, h as u32, image::ColorType::Rgba8)?;
    Ok(())
}
pub fn start(w: &Window, cx: &mut Context<Studio>) {
    if !std::env::args_os().any(|s| s == "--visual-audit") {
        return;
    }
    let Some(dir) = std::env::var_os("RA_STUDIO_DATA_DIR").map(PathBuf::from) else {
        return;
    };
    if !dir.starts_with(std::env::temp_dir()) || !dir.join("visual-test").is_file() {
        return;
    }
    let Some(hwnd) = handle(w) else { return };
    cx.spawn(async move |this, cx| {
        let locked = this.update(cx, |s, _| s.state.locked()).unwrap_or(true);
        let pages: &[&str] = if locked {
            &["auth", "language"]
        } else {
            &[
                "board",
                "compose",
                "compose-menu",
                "compose-selection",
                "chat",
                "chat-closed",
                "sync",
                "vault",
                "vault-editor",
                "timeline",
                "tools",
                "secrets",
                "encoding",
                "diagnostics",
                "center",
                "scan",
                "repair",
                "light-brand",
                "general",
                "language-menu",
                "notices",
                "security",
                "delete",
                "import",
                "network",
                "performance",
                "about",
                "search",
                "welcome",
                "alert",
                "overlay",
                "stack",
                "tray",
                "voice",
                "picker-loading",
                "picker-empty",
                "picker-grid",
                "feedback-menu",
                "feedback-form",
                "feedback-selection",
                "feedback-preview",
            ]
        };
        for &name in pages {
            if this
                .update(cx, |s, cx| {
                    if !locked {
                        s.feedback = None;
                        s.welcome = None;
                        s.search = false;
                        if name != "chat-closed" {
                            s.chat = false;
                        }
                        s.live.alerts.clear();
                        let page = match name {
                            "voice" | "picker-loading" | "picker-empty" | "picker-grid" => {
                                Page::Voice
                            }
                            "sync" => Page::Sync,
                            "vault" | "vault-editor" => Page::Vault,
                            "timeline" => Page::Timeline,
                            "tools" | "secrets" | "encoding" => Page::Tools,
                            "diagnostics" => Page::Diagnostics,
                            "center" | "scan" | "repair" => Page::Security,
                            "welcome" => Page::Welcome,
                            "language-menu" | "delete" | "import" | "general" | "notices"
                            | "security" | "network" | "performance" | "about" => Page::Settings,
                            _ => Page::Board,
                        };
                        s.navigate(page);
                        s.live.vault_editor = name == "vault-editor";
                        s.live.tool_tab = match name {
                            "secrets" => 1,
                            "encoding" => 2,
                            _ => 0,
                        };
                        s.tab = match name {
                            "notices" => 1,
                            "security" | "delete" | "import" => 2,
                            "network" => 3,
                            "performance" => 4,
                            "about" => 5,
                            _ => 0,
                        };
                        match name {
                            "delete" => s.state.mode = crate::account::Mode::Delete,
                            "import" => s.state.mode = crate::account::Mode::Import,
                            "feedback-selection" | "feedback-menu" | "feedback-form"
                            | "feedback-preview" => s.feedback_audit(name, cx),
                            "overlay" => s.preview_notice(cx),
                            "stack" => {
                                s.preview_notice(cx);
                                s.alert("מכשיר זמין".into(), cx);
                                s.alert("Snapshot".into(), cx)
                            }
                            "scan" => s.start_scan(cx),
                            "repair" => s.scan_with_repair(true, false, cx),
                            "light-brand" => {
                                let _ = s.state.store.put(crate::storage::THEME, "light");
                            }
                            "notices" => {
                                let _ = s.state.store.put(crate::storage::THEME, "dark");
                            }
                            "picker-loading" | "picker-empty" | "picker-grid" => {
                                s.audit_picker(name, &dir)
                            }
                            "language-menu" => s.state.language_open = true,
                            "compose-selection" => {
                                s.composer = true;
                                s.state.code = false;
                                s.state.input = Some(crate::account::Field::Body);
                                s.state.with_editor(crate::account::Field::Body, |e| {
                                    let _ = e.replace(
                                        "שלום Rust 123\nlet status = \"מוכן\";\nהמשך הבדיקה",
                                        10000,
                                    );
                                    e.anchor = "שלום ".len();
                                    e.cursor = e.text.len() - " הבדיקה".len();
                                });
                            }
                            "compose" | "compose-menu" => {
                                s.state.column_menu = name == "compose-menu";
                                s.composer = true;
                                s.state.code = false;
                                s.state.input = Some(crate::account::Field::Title);
                            }
                            "chat" | "chat-closed" => s.toggle_chat(),
                            "secrets" => s.generate_secret(false),
                            "search" => s.open_search(),
                            "tray" => s.desktop.toggle(cx),
                            "alert" => s.alert("התראת בדיקה".into(), cx),
                            _ => {}
                        }
                    } else {
                        s.state.language_open = name == "language"
                    }
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(
                    if matches!(name, "voice" | "scan" | "repair" | "welcome") {
                        2200
                    } else {
                        500
                    },
                ))
                .await;
            let id = if matches!(name, "overlay" | "stack") {
                this.update(cx, |s, cx| s.desktop.overlay_id(cx))
                    .ok()
                    .flatten()
            } else if name == "tray" {
                this.update(cx, |s, cx| s.desktop.popup_id(cx))
                    .ok()
                    .flatten()
            } else {
                Some(hwnd)
            };
            if let Some(id) = id {
                if matches!(name, "overlay" | "stack") {
                    eprintln!("toast {name} visible={}", unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(id as _)
                    });
                }
                let path = dir.join(format!("{name}.png"));
                if let Err(e) = cx
                    .background_executor()
                    .spawn(async move { capture(id, path) })
                    .await
                {
                    eprintln!("{name} {e}")
                }
            }
            if name == "tray" {
                let _ = this.update(cx, |s, cx| {
                    if s.desktop.popup_visible(cx) {
                        s.desktop.toggle(cx)
                    }
                });
            }
        }
        let _ = this.update(cx, |s, cx| {
            s.media.reset();
            cx.quit()
        });
    })
    .detach();
}
