use crate::store::{save_settings, settings};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, SetTimer, MSG, WM_HOTKEY, WM_TIMER};

static IN_VALO: AtomicBool = AtomicBool::new(false);

pub fn in_valo(on: bool) {
    IN_VALO.store(on, Ordering::SeqCst);
}

pub fn toggled(on: bool) -> &'static str {
    if on { tr!("Overlays affichés (Ctrl+Maj+O pour les cacher)", "Overlays shown (Ctrl+Shift+O to hide them)") } else { tr!("Overlays cachés (Ctrl+Maj+O pour les remettre)", "Overlays hidden (Ctrl+Shift+O to bring them back)") }
}

fn toggle() {
    let mut s = settings();
    s.ov_enabled = !s.ov_enabled;
    save_settings(&s);
    let on = s.ov_enabled;
    crate::with_app(|a| {
        a.toast(toggled(on));
        crate::page_misc::render_overlays(a);
    });
}

fn spike_timer() {
    crate::with_app(|a| {
        crate::page_valo::action(a, "vlive-spike");
    });
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        let none = std::ptr::null_mut();
        let _ = RegisterHotKey(none, 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'O'));
        SetTimer(none, 0, 1000, None);
        let mut held = false;
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, none, 0, 0) > 0 {
            match (msg.message, msg.wParam) {
                (WM_TIMER, _) => {
                    let want = IN_VALO.load(Ordering::SeqCst);
                    if want != held {
                        held = if want { RegisterHotKey(none, 2, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'S')) != 0 } else { UnregisterHotKey(none, 2) == 0 };
                    }
                }
                (WM_HOTKEY, 1) => {
                    let _ = slint::invoke_from_event_loop(toggle);
                }
                (WM_HOTKEY, 2) => {
                    let _ = slint::invoke_from_event_loop(spike_timer);
                }
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toast_says_how_to_undo() {
        assert!(toggled(true).contains("cacher") && toggled(false).contains("remettre"));
    }
}
