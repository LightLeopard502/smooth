//! Virtual desktops. Windows has no public way to list or change them. Explorer keeps the list in the
//! registry, and its own shortcuts change them, so that is all that is used here.
use crate::util::{reg_bytes, reg_text};
use crate::Post;
use smooth_core::desktops::{self, Desktops};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

pub fn now() -> Desktops {
    let get = |n: &str| reg_bytes(HKEY_CURRENT_USER, KEY, n).unwrap_or_default();
    desktops::read(&get("VirtualDesktopIDs"), &get("CurrentVirtualDesktop"), |id| reg_text(HKEY_CURRENT_USER, &format!("{KEY}\\Desktops\\{id}"), "Name"))
}

/// Reports now and on every change; sleeps in between.
pub fn watch(post: Post<Desktops>) {
    crate::util::thread("desktops", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KEY), None, KEY_NOTIFY | KEY_READ, &mut k).is_err() {
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        let mut last = Desktops::default();
        loop {
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_err() {
                return;
            }
            let now = now();
            if now != last {
                last = now.clone();
                post(now);
            }
            if WaitForSingleObject(e, INFINITE) != WAIT_OBJECT_0 {
                return;
            }
        }
    });
}

static TURN: AtomicU64 = AtomicU64::new(0);

/// Go to a desktop, one step at a time. Another click on the way there takes over.
pub fn go(to: usize) {
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    crate::util::thread("desktop", move || {
        while TURN.load(SeqCst) == turn {
            let d = now();
            if d.at == to || to >= d.names.len() {
                return;
            }
            chord(if to > d.at { VK_RIGHT } else { VK_LEFT });
            let since = Instant::now();
            while now().at == d.at {
                // A window that runs as administrator keeps our keys away from Windows.
                if since.elapsed() > Duration::from_millis(1200) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    });
}
pub fn add() {
    chord(VK_D);
}

/// Win+Ctrl and a key.
fn chord(k: VIRTUAL_KEY) {
    let arrow = if k == VK_D { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_EXTENDEDKEY };
    let key = |v, up: bool, more: KEYBD_EVENT_FLAGS| crate::keys::flagged(v, more | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) });
    let win = KEYEVENTF_EXTENDEDKEY;
    let none = KEYBD_EVENT_FLAGS(0);
    unsafe {
        SendInput(
            &[key(VK_LWIN, false, win), key(VK_CONTROL, false, none), key(k, false, arrow), key(k, true, arrow), key(VK_CONTROL, true, none), key(VK_LWIN, true, win)],
            size_of::<INPUT>() as i32,
        );
    }
}
