use crate::{offscreen, store};
use std::path::{Path, PathBuf};

const TRIES: &str = "demarrage.txt";
const ERROR: &str = "erreur.txt";
const LIMIT: u32 = 2;
const HELP: &str = "https://github.com/Rub19/kairo/issues";
const LOOK: [&str; 4] = ["rw-settings", "rw-window", "rw-tabs", "rw-game"];

fn file(name: &str) -> PathBuf {
    store::data_dir().join(name)
}

fn tries(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join(TRIES)).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

fn note_start(dir: &Path) -> u32 {
    let n = tries(dir).saturating_add(1);
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(TRIES), n.to_string());
    n - 1
}

pub fn started() {
    let _ = std::fs::remove_file(file(TRIES));
}

fn hint(error: &str) -> &'static str {
    let low = error.to_lowercase();
    if ["opengl", "glutin", "wgl", "egl", "graphics", "femtovg", "renderer"].iter().any(|w| low.contains(w)) {
        tr!("Ta carte graphique ne répond pas. Mets à jour son pilote, puis redémarre ton PC.", "Your graphics card isn't responding. Update its driver, then restart your PC.")
    } else {
        tr!("Redémarre ton PC, puis réessaie. Si ça continue, réinstalle Kairo : tes données sont gardées.", "Restart your PC, then try again. If it keeps happening, reinstall Kairo: your data is kept.")
    }
}

fn without_home(text: &str, home: &str) -> String {
    if home.len() < 4 { text.to_string() } else { text.replace(home, "%USERPROFILE%").replace(&home.replace('\\', "/"), "%USERPROFILE%") }
}

fn windows() -> String {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let read = |k: &str| key.as_ref().ok().and_then(|x| x.get_value::<String, _>(k).ok()).unwrap_or_default();
    format!("{} {}", read("DisplayVersion"), read("CurrentBuild"))
}

pub fn report() -> String {
    let last = std::fs::read_to_string(file(ERROR)).unwrap_or_default();
    let last = if last.trim().is_empty() { tr!("aucune", "none").to_string() } else { last };
    let kept = std::fs::metadata(file("store.json")).map(|m| m.len() / 1024).unwrap_or(0);
    tf!("Kairo {}\nWindows {}\nDonnées : {kept} Ko\nDernière erreur : {last}", "Kairo {}\nWindows {}\nData: {kept} KB\nLast error: {last}", crate::update::VERSION, windows())
}

fn ask(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Kairo"));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES }
}

pub fn watch() {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let main = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        let text = without_home(&info.to_string(), &home);
        eprintln!("{text}");
        let _ = std::fs::write(file(ERROR), format!("{}\n{text}\n", chrono::Local::now().format("%Y-%m-%d %H:%M")));
        let starting = file(TRIES).exists();
        if offscreen() || cfg!(test) || !starting || std::thread::current().id() != main {
            return;
        }
        let _ = std::fs::remove_file(file(TRIES));
        let line = tf!("Kairo n'a pas pu démarrer.\n\n{}\n\nOuvrir la page d'aide ? Le détail du problème sera copié.", "Kairo couldn't start.\n\n{}\n\nOpen the help page? The details will be copied.", hint(&text));
        if ask(&line) {
            let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(report()));
            let _ = crate::net::open_url(HELP);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }));
}

pub fn check() {
    let failed = note_start(&store::data_dir());
    if failed < LIMIT || offscreen() {
        return;
    }
    let text = tr!(
        "Kairo s'est fermé pendant ses derniers démarrages.\n\nRepartir avec les réglages d'origine ? Tes parties, tes notes et tes comptes sont gardés.",
        "Kairo closed during its last few starts.\n\nGo back to the original settings? Your games, notes and accounts are kept."
    );
    if ask(text) {
        reset();
    }
}

fn reset() {
    let _ = std::fs::copy(file("store.json"), file("store.avant-secours.json"));
    store::remove(&LOOK.map(String::from));
    store::flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_starts_that_never_finished() {
        let dir = std::env::temp_dir().join(format!("kairo-secours-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((note_start(&dir), note_start(&dir), note_start(&dir)), (0, 1, 2));
        std::fs::write(dir.join(TRIES), "abc").unwrap();
        assert_eq!(note_start(&dir), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hides_the_user_folder_and_names_the_cause() {
        assert_eq!(without_home(r"C:\Users\bob\x C:/Users/bob/y", r"C:\Users\bob"), r"%USERPROFILE%\x %USERPROFILE%/y");
        assert_eq!(without_home("abc", ""), "abc");
        assert_ne!(hint("glutin: no OpenGL context"), hint("index out of bounds"));
    }
}
