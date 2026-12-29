use crate::{on_ui, spawn, App};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub static PLAYING: AtomicBool = AtomicBool::new(false);
static LEAGUE: AtomicBool = AtomicBool::new(false);

const PROGRAMS: [(&str, &str); 52] = [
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
    ("cod.exe", "cod"),
    ("cod24-cod.exe", "cod"),
    ("cod23-cod.exe", "cod"),
    ("cod22-cod.exe", "cod"),
    ("ModernWarfare.exe", "cod"),
    ("BlackOpsColdWar.exe", "cod"),
    ("Vanguard.exe", "cod"),
    ("s2_mp64_ship.exe", "cod"),
    ("s2_sp64_ship.exe", "cod"),
    ("h1_mp64_ship.exe", "cod"),
    ("h1_sp64_ship.exe", "cod"),
    ("iw7_ship.exe", "cod"),
    ("BlackOps3.exe", "cod"),
    ("s1_mp64_ship.exe", "cod"),
    ("s1_sp64_ship.exe", "cod"),
    ("iw6mp64_ship.exe", "cod"),
    ("iw6sp64_ship.exe", "cod"),
    ("t6mp.exe", "cod"),
    ("t6zm.exe", "cod"),
    ("t6sp.exe", "cod"),
    ("iw5mp.exe", "cod"),
    ("iw5sp.exe", "cod"),
    ("BlackOps.exe", "cod"),
    ("BlackOpsMP.exe", "cod"),
    ("iw4mp.exe", "cod"),
    ("iw4sp.exe", "cod"),
    ("CoDWaW.exe", "cod"),
    ("CoDWaWmp.exe", "cod"),
    ("iw3mp.exe", "cod"),
    ("iw3sp.exe", "cod"),
    ("CoD2MP_s.exe", "cod"),
    ("CoD2SP_s.exe", "cod"),
    ("CoDUOMP.exe", "cod"),
    ("CoDUOSP.exe", "cod"),
    ("CoDMP.exe", "cod"),
    ("CoDSP.exe", "cod"),
];

pub fn opened(before: &[&'static str], now: &[&'static str]) -> Option<&'static str> {
    now.iter().find(|g| !before.contains(g)).copied()
}

fn playing(now: &[&str]) -> bool {
    now.iter().any(|g| !["lol", "valo"].contains(g))
}

fn running() -> Vec<&'static str> {
    let names = crate::net::process_names();
    LEAGUE.store(names.iter().any(|n| n.eq_ignore_ascii_case("League of Legends.exe")), Ordering::SeqCst);
    PROGRAMS.iter().filter(|(exe, _)| names.iter().any(|n| n.eq_ignore_ascii_case(exe))).map(|x| x.1).collect()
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
        let mut watch = crate::seances::Watch::default();
        loop {
            let now = tokio::task::spawn_blocking(running).await.unwrap_or_default();
            if let Some(g) = opened(&before, &now) {
                on_ui(move |a| follow(a, g));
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
    fn only_a_new_game_counts() {
        assert_eq!(opened(&[], &["lol"]), Some("lol"));
        assert_eq!(opened(&["lol"], &["lol", "valo"]), Some("valo"));
        assert_eq!(opened(&["lol", "valo"], &["lol"]), None);
        assert!(playing(&["lol", "cs2"]) && !playing(&["lol", "valo"]) && !playing(&[]));
    }
}
