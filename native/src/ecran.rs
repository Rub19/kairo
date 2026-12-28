use crate::{net, ss, App};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub static SEEN: AtomicBool = AtomicBool::new(false);
const EXCLUSIVE: i32 = 3;
const SECTION: &str = "[/Script/ShooterGame.ShooterGameUserSettings]";
const MODES: [&str; 3] = ["FullscreenMode", "LastConfirmedFullscreenMode", "PreferredFullscreenMode"];

#[link(name = "shell32")]
extern "system" {
    fn SHQueryUserNotificationState(state: *mut i32) -> i32;
}

pub fn exclusive() -> bool {
    let mut state = 0;
    unsafe { SHQueryUserNotificationState(&mut state) == 0 && state == EXCLUSIVE }
}

pub fn raise() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    if crate::offscreen() {
        return;
    }
    let title: Vec<u16> = "Kairo overlay\0".encode_utf16().collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), title.as_ptr());
        if !h.is_null() {
            SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).map(str::trim)
}

fn valo_full(text: &str) -> bool {
    text.contains(SECTION) && value(text, MODES[0]).or_else(|| value(text, MODES[1])) == Some("0")
}

fn lol_full(text: &str) -> bool {
    value(text, "WindowMode") == Some("0")
}

fn valo_fixed(text: &str) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let missing = value(text, MODES[0]).is_none();
    text.split_inclusive('\n')
        .map(|l| {
            let name = l.split('=').next().unwrap_or_default().trim();
            if MODES.contains(&name) {
                format!("{name}=1{end}")
            } else if missing && l.trim() == SECTION {
                format!("{SECTION}{end}{}=1{end}", MODES[0])
            } else {
                l.to_string()
            }
        })
        .collect()
}

fn lol_fixed(text: &str) -> String {
    text.split_inclusive('\n').map(|l| if l.trim() == "WindowMode=0" { l.replacen("=0", "=2", 1) } else { l.to_string() }).collect()
}

fn files(valo: bool) -> Vec<PathBuf> {
    if !valo {
        return vec![PathBuf::from("C:/Riot Games/League of Legends/Config/game.cfg")];
    }
    let Some(dir) = std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("VALORANT/Saved/Config")) else { return vec![] };
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path().join("WindowsClient/GameUserSettings.ini")).filter(|p| p.is_file()).collect()
}

fn wrong(valo: bool) -> Vec<(PathBuf, String)> {
    files(valo).into_iter().filter_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t))).filter(|(_, t)| if valo { valo_full(t) } else { lol_full(t) }).collect()
}

pub fn notice(valo: bool) -> slint::SharedString {
    let count = if net::faked() { usize::from(std::env::var_os("KAIRO_PLEIN").is_some()) } else { wrong(valo).len() };
    ss(match (count, valo) {
        (0, _) => String::new(),
        (_, false) => tr!("League est en plein écran exclusif : Windows cache tous les overlays. Le mode sans bordure a la même image, et l'overlay s'affiche.", "League is in exclusive fullscreen: Windows hides every overlay. Borderless looks the same, and the overlay shows.").into(),
        (1, _) => tr!("VALORANT est en plein écran exclusif sur un de tes comptes : Windows cache tous les overlays. Le fenêtré plein écran a la même image, et l'overlay s'affiche.", "VALORANT is in exclusive fullscreen on one of your accounts: Windows hides every overlay. Windowed fullscreen looks the same, and the overlay shows.").into(),
        (n, _) => tf!("VALORANT est en plein écran exclusif sur {n} de tes comptes : Windows cache tous les overlays. Le fenêtré plein écran a la même image, et l'overlay s'affiche.", "VALORANT is in exclusive fullscreen on {n} of your accounts: Windows hides every overlay. Windowed fullscreen looks the same, and the overlay shows."),
    })
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    std::fs::copy(path, path.with_file_name(format!("{name}.kairo-sauvegarde")))?;
    let tmp = path.with_file_name(format!("{name}.kairo-tmp"));
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

pub fn fix(a: &mut App, valo: bool) {
    if net::readonly() || net::faked() {
        a.toast(crate::text::friendly_error("LECTURE_SEULE"));
        return;
    }
    if net::process_running(if valo { "VALORANT-Win64-Shipping.exe" } else { "League of Legends.exe" }) {
        a.toast(tr!("Ferme d'abord le jeu, puis réessaie.", "Close the game first, then try again."));
        return;
    }
    let done: std::io::Result<Vec<()>> = wrong(valo).iter().map(|(p, t)| write(p, &if valo { valo_fixed(t) } else { lol_fixed(t) })).collect();
    match done {
        Ok(_) => a.toast(tr!("C'est réglé. Relance le jeu, l'overlay s'affichera", "Done. Restart the game and the overlay will show")),
        Err(e) => a.toast(tf!("Impossible de modifier le réglage du jeu : {e}", "Can't change the game setting: {e}")),
    }
}

pub fn left_game() {
    if SEEN.swap(false, Ordering::SeqCst) {
        crate::on_ui(|a| a.toast(tr!("Ton jeu est en plein écran exclusif : l'overlay peut rester caché. Va dans Overlays pour le corriger", "Your game is in exclusive fullscreen: the overlay may stay hidden. Open Overlays to fix it")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_screen_becomes_borderless() {
        let old = format!("{SECTION}\r\nVolume=0\r\nLastConfirmedFullscreenMode=0\r\nPreferredFullscreenMode=1\r\n");
        let new = valo_fixed(&old);
        assert!(valo_full(&old) && !valo_full(&new));
        assert_eq!(new, format!("{SECTION}\r\nFullscreenMode=1\r\nVolume=0\r\nLastConfirmedFullscreenMode=1\r\nPreferredFullscreenMode=1\r\n"));
        assert_eq!(valo_fixed(&new), new);
        assert!(!valo_full("FullscreenMode=0"));
        assert_eq!(lol_fixed("[General]\nWindowMode=0\nHeight=1080\n"), "[General]\nWindowMode=2\nHeight=1080\n");
        assert!(lol_full("WindowMode=0\n") && !lol_full("WindowMode=2\n"));
    }
}
