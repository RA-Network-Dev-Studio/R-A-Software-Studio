use std::{io, ptr, time::Duration};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
            RegisterClipboardFormatW, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        Ole::CF_UNICODETEXT,
        SystemInformation::GetTickCount,
    },
    UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
};
use zeroize::Zeroizing;

pub const CLIPBOARD_LIFETIME: Duration = Duration::from_secs(30);

fn remaining(timeout: Duration, now: u32, last_input: u32) -> Duration {
    timeout.saturating_sub(Duration::from_millis(now.wrapping_sub(last_input) as u64))
}
pub fn idle_remaining(timeout: Duration) -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: the structure has the required size and remains live during the call.
    unsafe {
        if GetLastInputInfo(&mut last) == 0 {
            timeout
        } else {
            remaining(timeout, GetTickCount(), last.dwTime)
        }
    }
}
struct Clipboard;
impl Clipboard {
    fn open(owner: HWND) -> io::Result<Self> {
        // SAFETY: owner is the studio window or NULL when clearing.
        if unsafe { OpenClipboard(owner) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self)
        }
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: paired with OpenClipboard on the same thread.
        unsafe {
            CloseClipboard();
        }
    }
}
fn publish(format: u32, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: the clipboard is open on this thread. On success Windows owns the allocation.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let data = GlobalLock(handle);
        if data.is_null() {
            let error = io::Error::last_os_error();
            GlobalFree(handle);
            return Err(error);
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast::<u8>(), bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle).is_null() {
            let error = io::Error::last_os_error();
            let original = GlobalLock(handle);
            if !original.is_null() {
                ptr::write_bytes(original.cast::<u8>(), 0, bytes.len());
                GlobalUnlock(handle);
            }
            GlobalFree(handle);
            return Err(error);
        }
    }
    Ok(())
}
pub fn write(owner: HWND, value: &str) -> io::Result<u32> {
    if value.contains('\0') {
        return Err(io::Error::other("Clipboard text contains NUL"));
    }
    let bytes = Zeroizing::new(
        value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let exclusion: Vec<_> = "ExcludeClipboardContentFromMonitorProcessing"
        .encode_utf16()
        .chain([0])
        .collect();
    let clipboard = Clipboard::open(owner)?;
    // SAFETY: exclusion is NUL-terminated and the clipboard is open.
    let format = unsafe { RegisterClipboardFormatW(exclusion.as_ptr()) };
    if format == 0 || unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    publish(format, &0_u32.to_le_bytes())?;
    publish(u32::from(CF_UNICODETEXT), &bytes)?;
    // SAFETY: the sequence is read before another application can open the clipboard.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    drop(clipboard);
    Ok(sequence)
}
fn should_clear(original: u32, current: u32, elapsed: Duration) -> bool {
    original != 0 && original == current && elapsed >= CLIPBOARD_LIFETIME
}
pub fn clear(sequence: u32, elapsed: Duration) -> io::Result<()> {
    let _clipboard = Clipboard::open(ptr::null_mut())?;
    // SAFETY: checking and clearing occur while the clipboard is locked to this thread.
    unsafe {
        if should_clear(sequence, GetClipboardSequenceNumber(), elapsed) && EmptyClipboard() == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn timeout_and_clipboard_expiry_boundaries() {
    let limit = Duration::from_secs(300);
    assert_eq!(remaining(limit, 300_001, 1), Duration::ZERO);
    assert_eq!(remaining(limit, 299_999, 0), Duration::from_millis(1));
    assert_eq!(
        remaining(limit, 50, u32::MAX - 49),
        limit - Duration::from_millis(100)
    );
    assert!(!should_clear(7, 7, Duration::from_secs(29)));
    assert!(should_clear(7, 7, Duration::from_secs(30)));
    assert!(!should_clear(7, 8, Duration::from_secs(31)));
}
