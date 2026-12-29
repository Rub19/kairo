use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};

pub const APPS: [u32; 25] = [1_938_090, 4_435_490, 1_962_663, 3_606_480, 4_384_550, 3_595_270, 3_595_230, 2_000_950, 1_985_810, 1_985_820, 476_600, 393_080, 292_730, 311_210, 209_650, 209_160, 202_970, 42_700, 42_680, 10_180, 10_090, 7_940, 2_640, 2_630, 2_620];
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub app: u32,
    pub ready: bool,
    pub size: u64,
    pub minutes: i64,
    pub last: i64,
    pub battlenet: bool,
}

fn pair(line: &str) -> Option<(&str, &str)> {
    let w: Vec<&str> = line.split('"').collect();
    (w.len() == 5).then(|| (w[1], w[3]))
}

fn manifest(app: u32, acf: &str) -> Found {
    let get = |k: &str| acf.lines().filter_map(pair).find(|x| x.0.eq_ignore_ascii_case(k)).and_then(|x| x.1.parse::<u64>().ok()).unwrap_or(0);
    Found { app, ready: get("StateFlags") & 4 != 0, size: get("SizeOnDisk"), ..Default::default() }
}

fn played(vdf: &str) -> Vec<(u32, i64, i64)> {
    let (mut path, mut head, mut out): (Vec<&str>, &str, Vec<(u32, i64, i64)>) = (vec![], "", vec![]);
    for l in vdf.lines().map(str::trim) {
        match l {
            "{" => path.push(head),
            "}" => {
                path.pop();
            }
            _ => {
                let Some((k, v)) = pair(l) else {
                    head = l.trim_matches('"');
                    continue;
                };
                let [.., up, id] = path[..] else { continue };
                let Some(app) = id.parse().ok().filter(|i| up.eq_ignore_ascii_case("apps") && APPS.contains(i)) else { continue };
                if out.last().is_none_or(|x| x.0 != app) {
                    out.push((app, 0, 0));
                }
                if let (Some(x), Ok(n)) = (out.last_mut(), v.parse()) {
                    match k.to_ascii_lowercase().as_str() {
                        "playtime" => x.1 = n,
                        "lastplayed" => x.2 = n,
                        _ => {}
                    }
                }
            }
        }
    }
    out
}

fn battlenet_app(name: &str, maker: &str) -> Option<u32> {
    if !maker.to_lowercase().contains("battle.net") && !maker.to_lowercase().contains("activision") && !maker.to_lowercase().contains("blizzard") {
        return None;
    }
    match name.trim().replace('®', "").to_lowercase().as_str() {
        "call of duty" => Some(1_938_090),
        "call of duty: modern warfare" | "call of duty modern warfare" => Some(2_000_950),
        "call of duty: black ops cold war" | "call of duty black ops cold war" => Some(1_985_810),
        "call of duty: vanguard" | "call of duty vanguard" => Some(1_985_820),
        _ => None,
    }
}

fn battlenet() -> Vec<u32> {
    let mut out = vec![];
    for bits in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
        let Ok(all) = winreg::RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ | bits) else { continue };
        for k in all.enum_keys().flatten().filter_map(|k| all.open_subkey(k).ok()) {
            let read = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let app = battlenet_app(&read("DisplayName"), &format!("{} {}", read("Publisher"), read("UninstallString")));
            out.extend(app.filter(|_| !read("UninstallString").contains("steam://")));
        }
    }
    out
}

fn merge(manifests: Vec<Found>, times: &[(u32, i64, i64)], battlenet: &[u32]) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    for f in manifests {
        match out.iter_mut().find(|x| x.app == f.app) {
            Some(x) if f.ready && !x.ready => *x = f,
            Some(_) => {}
            None => out.push(f),
        }
    }
    for app in battlenet {
        if !out.iter().any(|x| x.app == *app && x.ready) {
            out.retain(|x| x.app != *app);
            out.push(Found { app: *app, ready: true, battlenet: true, ..Default::default() });
        }
    }
    for (app, minutes, last) in times {
        match out.iter_mut().find(|x| x.app == *app) {
            Some(x) => (x.minutes, x.last) = (*minutes, *last),
            None => out.push(Found { app: *app, minutes: *minutes, last: *last, ..Default::default() }),
        }
    }
    out.sort_by_key(|x| APPS.iter().position(|a| *a == x.app));
    out
}

fn read_all(folders: &[PathBuf], local: Option<&Path>, battlenet: &[u32]) -> Vec<Found> {
    let manifests = folders.iter().flat_map(|d| APPS.iter().filter_map(move |app| Some(manifest(*app, &std::fs::read_to_string(d.join(format!("steamapps/appmanifest_{app}.acf"))).ok()?)))).collect();
    let raw = local.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    merge(manifests, &played(&String::from_utf8_lossy(&raw)), battlenet)
}

pub fn found() -> Vec<Found> {
    if let Some(d) = std::env::var_os("KAIRO_COD_DIR").map(PathBuf::from) {
        return read_all(std::slice::from_ref(&d), Some(&d.join("localconfig.vdf")), &[]);
    }
    if crate::net::faked() {
        return vec![];
    }
    let local = crate::page_jeux::steam_dir().zip(crate::page_jeux::steam_id()).map(|(d, me)| PathBuf::from(format!("{d}/userdata/{me}/config/localconfig.vdf")));
    read_all(&crate::cs2::steam_folders(), local.as_deref(), &battlenet())
}

pub fn launch(app: u32) -> Result<(), String> {
    if !APPS.contains(&app) {
        return Err(tr!("jeu inconnu", "unknown game").into());
    }
    if crate::net::readonly() || crate::net::faked() {
        return Ok(());
    }
    std::process::Command::new("cmd").args(["/C", "start", "", &format!("steam://rungameid/{app}")]).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_files_are_read() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("e2e/cod-pc");
        let l = read_all(std::slice::from_ref(&d), Some(&d.join("localconfig.vdf")), &[]);
        assert_eq!(l[0], Found { app: 1_938_090, ready: true, size: 163_208_757_248, minutes: 5430, last: 1_798_300_800, battlenet: false });
        let bo3 = l.iter().find(|x| x.app == 311_210).unwrap();
        assert_eq!((bo3.ready, bo3.minutes), (false, 754));
        let old = l.iter().find(|x| x.app == 10_180).unwrap();
        assert_eq!((old.ready, old.size, old.minutes), (false, 0, 1260));
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn battlenet_completes_steam() {
        assert_eq!(battlenet_app("Call of Duty", "Blizzard Entertainment"), Some(1_938_090));
        assert_eq!((battlenet_app("Call of Duty", "Valve"), battlenet_app("Overwatch", "Blizzard Entertainment")), (None, None));
        let half = Found { app: 1_938_090, size: 9, ..Default::default() };
        let full = Found { ready: true, ..half.clone() };
        assert_eq!(merge(vec![half.clone(), full.clone()], &[], &[1_938_090]), [full]);
        let l = merge(vec![half], &[(1_938_090, 60, 5)], &[1_938_090]);
        assert_eq!((l.len(), l[0].battlenet, l[0].ready, l[0].minutes), (1, true, true, 60));
    }

    #[test]
    fn only_known_games_start() {
        assert!(launch(730).is_err() && APPS.contains(&4_435_490));
    }
}
