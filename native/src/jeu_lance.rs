use crate::{on_ui, spawn, App};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub static PLAYING: AtomicBool = AtomicBool::new(false);
static LEAGUE: AtomicBool = AtomicBool::new(false);
static OPEN: Mutex<Vec<(&str, i64)>> = Mutex::new(vec![]);
static MINECRAFT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

pub fn open_games() -> Vec<(&'static str, i64)> {
    #[cfg(feature = "e2e")]
    if let Ok(g) = std::env::var("KAIRO_OPEN") {
        return PROGRAMS.iter().filter(|x| x.1 == g).map(|x| (x.1, 1_700_000_000)).take(1).collect();
    }
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn league_match() -> bool {
    LEAGUE.load(Ordering::SeqCst)
}

pub fn minecraft_now() -> (String, String) {
    MINECRAFT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn note_open(list: &mut Vec<(&'static str, i64)>, now: &[&'static str], at: i64) {
    list.retain(|x| now.contains(&x.0));
    for g in now {
        if !list.iter().any(|x| x.0 == *g) {
            list.push((g, at));
        }
    }
}

fn also_open(names: &[String]) -> Vec<&'static str> {
    let has = |exe: &str| names.iter().any(|n| n.eq_ignore_ascii_case(exe));
    let window = if has("javaw.exe") { crate::net::window_title("javaw.exe", &["Minecraft", "Lunar Client", "Badlion"]) } else { None };
    let minecraft = window.is_some() || has("Minecraft.Windows.exe");
    *MINECRAFT.lock().unwrap_or_else(|e| e.into_inner()) = window.map(|(pid, title)| {
        let online = title.contains(" - ") || crate::net::in_online_game(pid);
        (title, if online { crate::minecraft::server() } else { String::new() })
    }).unwrap_or_default();
    [(minecraft, "minecraft"), (has("TETR.IO.exe"), "tetrio"), (league_match(), "lol")].into_iter().filter(|x| x.0).map(|x| x.1).collect()
}

const PROGRAMS: [(&str, &str); 17] = [
    ("LeagueClientUx.exe", "lol"),
    ("VALORANT-Win64-Shipping.exe", "valo"),
    ("cs2.exe", "cs2"),
    ("deadlock.exe", "deadlock"),
    ("project8.exe", "deadlock"),
    ("FortniteClient-Win64-Shipping.exe", "fortnite"),
    ("r5apex.exe", "apex"),
    ("r5apex_dx12.exe", "apex"),
    ("Marvel-Win64-Shipping.exe", "rivals"),
    ("dota2.exe", "dota"),
    ("RocketLeague.exe", "rocket"),
    ("SlayTheSpire2.exe", "spire"),
    ("TslGame.exe", "pubg"),
    ("WorldOfTanks.exe", "wot"),
    ("osu!.exe", "osu"),
    ("Wow.exe", "wow"),
    ("WowClassic.exe", "wow"),
];

const CODS: [(&str, &str); 32] = [
    ("ModernWarfare.exe", "mw19"),
    ("BlackOpsColdWar.exe", "cw"),
    ("Vanguard.exe", "vg"),
    ("s2_mp64_ship.exe", "wwii"),
    ("s2_sp64_ship.exe", "wwii"),
    ("h1_mp64_ship.exe", "mwr"),
    ("h1_sp64_ship.exe", "mwr"),
    ("iw7_ship.exe", "iw"),
    ("BlackOps3.exe", "bo3"),
    ("s1_mp64_ship.exe", "aw"),
    ("s1_sp64_ship.exe", "aw"),
    ("iw6mp64_ship.exe", "ghosts"),
    ("iw6sp64_ship.exe", "ghosts"),
    ("t6mp.exe", "bo2"),
    ("t6zm.exe", "bo2"),
    ("t6sp.exe", "bo2"),
    ("iw5mp.exe", "mw3"),
    ("iw5sp.exe", "mw3"),
    ("BlackOps.exe", "bo1"),
    ("BlackOpsMP.exe", "bo1"),
    ("iw4mp.exe", "mw2"),
    ("iw4sp.exe", "mw2"),
    ("CoDWaW.exe", "waw"),
    ("CoDWaWmp.exe", "waw"),
    ("iw3mp.exe", "cod4"),
    ("iw3sp.exe", "cod4"),
    ("CoD2MP_s.exe", "cod2"),
    ("CoD2SP_s.exe", "cod2"),
    ("CoDUOMP.exe", "uo"),
    ("CoDUOSP.exe", "uo"),
    ("CoDMP.exe", "cod1"),
    ("CoDSP.exe", "cod1"),
];

static COD: Mutex<&str> = Mutex::new("");

pub fn cod_now() -> &'static str {
    *COD.lock().unwrap_or_else(|e| e.into_inner())
}

fn cod_of(exe: &str) -> Option<&'static str> {
    if let Some(x) = CODS.iter().find(|x| x.0.eq_ignore_ascii_case(exe)) {
        return Some(x.1);
    }
    let low = exe.to_ascii_lowercase();
    if low == "cod.exe" {
        return Some("hq");
    }
    let base = low.strip_suffix(".exe")?;
    let base = base.strip_suffix("-cod").unwrap_or(base);
    let year = ["cod", "mp", "sp"].iter().find_map(|p| base.strip_prefix(p)).filter(|y| y.len() == 2)?;
    match year.parse::<u32>().ok()? {
        22 => Some("mwii"),
        23 => Some("mwiii"),
        24 => Some("bo6"),
        25 => Some("bo7"),
        26 => Some("mw4"),
        n if n > 26 && low.ends_with("-cod.exe") => Some("hq"),
        _ => None,
    }
}

fn best_cod(names: &[String], shown: impl Fn(&str) -> bool) -> Option<&'static str> {
    let all: Vec<&str> = names.iter().filter(|n| shown(n)).filter_map(|n| cod_of(n)).collect();
    all.iter().find(|k| **k != "hq").or(all.first()).copied()
}

pub fn opened(before: &[&'static str], now: &[&'static str]) -> Option<&'static str> {
    now.iter().find(|g| !before.contains(g)).copied()
}

fn playing(now: &[&str]) -> bool {
    now.iter().any(|g| !["lol", "valo"].contains(g))
}

fn running() -> Vec<&'static str> {
    let names = crate::net::process_names();
    LEAGUE.store(names.iter().any(|n| n.eq_ignore_ascii_case("League of Legends.exe")), Ordering::SeqCst);
    let maybe = names.iter().any(|n| cod_of(n).is_some());
    let windows = if maybe { crate::net::window_programs() } else { vec![] };
    let cod = best_cod(&names, |n| windows.iter().any(|w| w.eq_ignore_ascii_case(n)));
    *COD.lock().unwrap_or_else(|e| e.into_inner()) = cod.unwrap_or_default();
    let all: Vec<&'static str> = PROGRAMS.iter().filter(|(exe, _)| names.iter().any(|n| n.eq_ignore_ascii_case(exe))).map(|x| x.1).chain(cod.map(|_| "cod")).collect();
    let shown: Vec<&'static str> = all.iter().copied().chain(also_open(&names)).collect();
    note_open(&mut OPEN.lock().unwrap_or_else(|e| e.into_inner()), &shown, chrono::Local::now().timestamp());
    all
}

fn follow(a: &mut App, game: &str) {
    if !crate::store::settings().follow_game || a.game == game || (game == "lol" && a.game == "tft") {
        return;
    }
    a.switch_game(game);
    let home = match game {
        "lol" => "accueil",
        "valo" => "v-accueil",
        g => crate::page_jeux::home(g).unwrap_or("accueil"),
    };
    a.go(home);
}

pub fn start() {
    if ["KAIRO_E2E", "KAIRO_SCRIPT", "KAIRO_FAKE"].iter().any(|k| std::env::var(k).is_ok()) {
        return;
    }
    spawn(async {
        let mut before: Vec<&'static str> = vec![];
        let mut steam: Option<i64> = None;
        let mut cod = "";
        let mut watch = crate::seances::Watch::default();
        loop {
            let now = tokio::task::spawn_blocking(running).await.unwrap_or_default();
            if let Some(g) = opened(&before, &now) {
                on_ui(move |a| follow(a, g));
            }
            let title = cod_now();
            if title != cod {
                cod = title;
                on_ui(move |a| crate::cod::started(a, title));
            }
            for g in before.iter().filter(|g| !now.contains(g)) {
                crate::jeux_stats::after(g);
            }
            crate::seances::keep(watch.see(&now, crate::text::now_ms()));
            PLAYING.store(playing(&now), Ordering::SeqCst);
            crate::temps::tick(&now.iter().copied().filter(|g| *g != "lol" || LEAGUE.load(Ordering::SeqCst)).collect::<Vec<_>>());
            before = now;
            let user = tokio::task::spawn_blocking(crate::page_jeux::steam_id).await.unwrap_or_default();
            if user.is_some() && user != steam {
                if steam.is_some() {
                    on_ui(|a| {
                        if ["deadlock", "cs2", "dota"].contains(&a.game.as_str()) {
                            a.toast(tr!("Nouveau compte Steam détecté", "New Steam account detected"));
                            a.reload();
                        }
                    });
                }
                steam = user;
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_call_of_duty_is_told_apart() {
        let of = |l: &[&str]| best_cod(&l.iter().map(|x| x.to_string()).collect::<Vec<_>>(), |_| true);
        assert_eq!((of(&["cod.exe", "cod25-cod.exe"]), of(&["COD26-COD.exe"]), of(&["sp24-cod.exe"])), (Some("bo7"), Some("mw4"), Some("bo6")));
        assert_eq!((of(&["cod.exe"]), of(&["iw3mp.exe"]), of(&["cod27-cod.exe"])), (Some("hq"), Some("cod4"), Some("hq")));
        assert_eq!((of(&["codex.exe"]), of(&["mp3.exe"]), of(&["code.exe"]), of(&["sp64.exe"])), (None, None, None, None));
        assert_eq!(best_cod(&["cod26-cod.exe".into()], |_| false), None);
    }

    #[test]
    fn open_games_keep_their_start_and_leave_when_closed() {
        let mut l = vec![];
        note_open(&mut l, &["lol"], 10);
        note_open(&mut l, &["lol", "cs2"], 20);
        assert_eq!(l, [("lol", 10), ("cs2", 20)]);
        note_open(&mut l, &["cs2", "cs2"], 30);
        assert_eq!(l, [("cs2", 20)]);
        note_open(&mut l, &[], 40);
        assert!(l.is_empty());
    }

    #[test]
    fn only_a_new_game_counts() {
        assert_eq!(opened(&[], &["lol"]), Some("lol"));
        assert_eq!(opened(&["lol"], &["lol", "valo"]), Some("valo"));
        assert_eq!(opened(&["lol", "valo"], &["lol"]), None);
        assert!(playing(&["lol", "cs2"]) && !playing(&["lol", "valo"]) && !playing(&[]));
    }
}
