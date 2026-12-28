use crate::{ms, ss, with_app, App, Theme, TrayRow, TrayWindow};
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;
use std::ffi::c_void;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub fn show_window() {
    let _ = slint::invoke_from_event_loop(|| {
        with_app(|a| {
            a.ui.window().set_minimized(false);
            let _ = a.ui.show();
            a.ui.window().with_winit_window(|w| w.focus_window());
        });
    });
}

#[link(name = "kernel32")]
extern "system" {
    fn HeapSetInformation(heap: *mut c_void, class: i32, info: *const c_void, len: usize) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn K32EmptyWorkingSet(process: *mut c_void) -> i32;
    fn K32GetProcessMemoryInfo(process: *mut c_void, info: *mut Usage, size: u32) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct Usage {
    size: u32,
    faults: u32,
    sizes: [usize; 8],
    private: usize,
}

pub fn memory() -> u64 {
    let size = std::mem::size_of::<Usage>() as u32;
    let mut u = Usage { size, ..Default::default() };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut u, size) };
    if ok == 0 { 0 } else { u.private as u64 }
}

const HEAP_OPTIMIZE_RESOURCES: i32 = 3;

pub fn free_heap() {
    let info = [1u32, 0];
    unsafe {
        HeapSetInformation(std::ptr::null_mut(), HEAP_OPTIMIZE_RESOURCES, info.as_ptr().cast(), std::mem::size_of_val(&info));
    }
}

pub fn rest() {
    free_heap();
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn hide_window(a: &App) {
    crate::images::mark();
    let api = a.ui.global::<crate::Api>();
    api.set_rev(api.get_rev() + 1);
    crate::overlay::bump();
    slint::Timer::single_shot(std::time::Duration::from_millis(50), || {
        if let Some(ui) = with_app(|a| a.ui.clone_strong()) {
            let _ = ui.hide();
        }
        crate::images::trim(0);
        rest();
    });
}

thread_local! {
    static MENU: std::cell::RefCell<Option<TrayWindow>> = const { std::cell::RefCell::new(None) };
    static TRAY: std::cell::RefCell<Option<TrayIcon>> = const { std::cell::RefCell::new(None) };
}

fn painted() -> Option<Icon> {
    Icon::from_rgba(crate::logo::small(32).into_raw(), 32, 32).ok()
}

pub fn repaint() {
    TRAY.with_borrow(|t| {
        if let Some(t) = t {
            let _ = t.set_icon(painted());
        }
    });
}

pub fn close() {
    TRAY.take();
}

pub fn start() {
    TRAY.set(build());
}

fn rows(a: &App) -> Vec<TrayRow> {
    let row = |key: &str, label: &str, path: &str, line: bool| TrayRow { key: ss(key), label: ss(label), note: ss(""), path: ss(path), line };
    let mut out = vec![row("", tr!("Ouvrir Kairo", "Open Kairo"), crate::HOME, false)];
    if let Some((k, label, path)) = crate::nav(&a.game).iter().find(|n| n.2 == crate::LIVE) {
        out.push(TrayRow { note: ss(crate::annee::label(&a.game)), ..row(&format!("go:{k}"), &label.to_string(), path, false) });
    }
    out.push(row("go:semaine", tr!("Ta semaine", "Your week"), crate::CHART, false));
    out.push(row(if a.game == "valo" { "go:v-overlays" } else { "go:overlays" }, "Overlays", crate::DECKS, false));
    out.push(row("go:reglages/general", tr!("Paramètres", "Settings"), crate::GEAR, false));
    out.push(row("quit", tr!("Quitter Kairo", "Quit Kairo"), "M8 2v6M4.6 4.2a5.2 5.2 0 1 0 6.8 0", true));
    out
}

fn place(at: (i32, i32), size: (i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32) {
    let (left, top, width, height) = area;
    let x = if at.0 + size.0 > left + width { at.0 - size.0 } else { at.0 };
    let y = if at.1 - size.1 < top { at.1 } else { at.1 - size.1 };
    (x.clamp(left, (left + width - size.0).max(left)), y.clamp(top, (top + height - size.1).max(top)))
}

fn shut() {
    slint::Timer::single_shot(std::time::Duration::ZERO, || {
        if let Some(w) = MENU.take() {
            let _ = w.hide();
        }
    });
}

fn pick(key: &str) {
    shut();
    if key == "quit" {
        let _ = slint::quit_event_loop();
        return;
    }
    show_window();
    let key = key.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        with_app(|a| {
            if !key.is_empty() {
                crate::dispatch_pub(a, &key);
            }
        });
    });
}

pub fn menu(at: (i32, i32)) {
    if let Some(w) = MENU.take() {
        let _ = w.hide();
    }
    let Some((list, look)) = with_app(|a| (rows(a), (a.ui.global::<Theme>().get_skin(), a.data().get_logo()))) else { return };
    let Ok(win) = TrayWindow::new() else { return };
    win.global::<Theme>().set_skin(look.0);
    win.global::<crate::Data>().set_logo(look.1);
    win.set_version(ss(env!("CARGO_PKG_VERSION")));
    win.set_rows(ms(list));
    win.on_pick(|k| pick(&k));
    win.window().on_winit_window_event(|_, e| {
        use winit::event::WindowEvent;
        let esc = matches!(e, WindowEvent::KeyboardInput { event, .. } if event.logical_key == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape));
        if esc || matches!(e, WindowEvent::Focused(false)) {
            shut();
        }
        slint::winit_030::EventResult::Propagate
    });
    win.window().set_position(slint::PhysicalPosition::new(-20000, -20000));
    crate::OVERLAY_NEXT.store(true, std::sync::atomic::Ordering::SeqCst);
    let _ = win.show();
    crate::OVERLAY_NEXT.store(false, std::sync::atomic::Ordering::SeqCst);
    MENU.set(Some(win));
    slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
        MENU.with_borrow(|m| {
            let Some(win) = m else { return };
            win.window().with_winit_window(|w: &winit::window::Window| {
                if crate::offscreen() {
                    return;
                }
                let near = w.available_monitors().find(|m| {
                    let (p, s) = (m.position(), m.size());
                    (p.x..p.x + s.width as i32).contains(&at.0) && (p.y..p.y + s.height as i32).contains(&at.1)
                });
                let Some(m) = near.or_else(|| w.primary_monitor()) else { return };
                let (p, s, size) = (m.position(), m.size(), w.outer_size());
                let (x, y) = place(at, (size.width as i32, size.height as i32), (p.x, p.y, s.width as i32, s.height as i32));
                w.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
                w.focus_window();
            });
        });
    });
}

#[cfg(feature = "e2e")]
pub fn snapshot(path: &str) {
    menu((0, 0));
    let path = path.to_string();
    slint::Timer::single_shot(std::time::Duration::from_millis(900), move || {
        MENU.with_borrow(|m| match m.as_ref().map(|w| w.window().take_snapshot()) {
            Some(Ok(s)) => {
                let _ = image::save_buffer(path, s.as_bytes(), s.width(), s.height(), image::ColorType::Rgba8);
            }
            r => eprintln!("menu : {:?}", r.map(|r| r.map(|_| ()))),
        });
    });
}

fn build() -> Option<TrayIcon> {
    let icon = painted()?;
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, position, .. } = e {
            match button {
                MouseButton::Left => show_window(),
                MouseButton::Right => {
                    let _ = slint::invoke_from_event_loop(move || menu((position.x as i32, position.y as i32)));
                }
                _ => {}
            }
        }
    }));
    TrayIconBuilder::new().with_tooltip("Kairo").with_icon(icon).build().ok()
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn the_menu_stays_on_the_screen() {
        let screen = (0, 0, 1920, 1080);
        assert_eq!(place((1800, 1060), (256, 300), screen), (1544, 760));
        assert_eq!(place((100, 1060), (256, 300), screen), (100, 760));
        assert_eq!(place((100, 10), (256, 300), screen), (100, 10));
        assert_eq!(place((-50, 500), (256, 300), (-1920, 0, 1920, 1080)), (-306, 200));
    }
}
