use crate::store::{save_settings, settings};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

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
    crate::with_app(|a| a.toast(tr!("Timer Spike 45 s lancé (Ctrl+Maj+S)", "45s Spike timer started (Ctrl+Shift+S)")));
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(38));
        let _ = slint::invoke_from_event_loop(|| { crate::with_app(|a| a.toast(tr!("Spike : 7 secondes (dernier moment pour désamorcer)", "Spike: 7 seconds (last call to defuse)"))); });
        std::thread::sleep(std::time::Duration::from_secs(7));
        let _ = slint::invoke_from_event_loop(|| { crate::with_app(|a| a.toast(tr!("Spike : explosion", "Spike: detonated"))); });
    });
}

fn mini_toggle() {
    crate::with_app(|a| crate::page_misc::toggle_mini(a));
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        let _ = RegisterHotKey(std::ptr::null_mut(), 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'O'));
        let _ = RegisterHotKey(std::ptr::null_mut(), 2, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'S'));
        let _ = RegisterHotKey(std::ptr::null_mut(), 3, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(b'M'));
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                match msg.wParam {
                    1 => { let _ = slint::invoke_from_event_loop(toggle); }
                    2 => { let _ = slint::invoke_from_event_loop(spike_timer); }
                    3 => { let _ = slint::invoke_from_event_loop(mini_toggle); }
                    _ => {}
                }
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
