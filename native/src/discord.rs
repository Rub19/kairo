use crate::{on_ui, spawn, App};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const APP_ID: &str = "1584943298768797878";
const LOL_ART: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/profile-icons/29.jpg";
const VALO_ART: &str = "https://media.valorant-api.com/gamemodes/96bd3920-4f36-d026-2b28-c683eb0bcac5/displayicon.png";
const TOLD: &str = "rw-discord-dit";
static STATE: AtomicU8 = AtomicU8::new(0);

pub fn status() -> &'static str {
    if APP_ID.is_empty() {
        return tr!("Pas encore active : il manque l'identifiant de l'application Discord de Kairo.", "Not active yet: Kairo's Discord application ID is missing.");
    }
    match STATE.load(Ordering::SeqCst) {
        1 => tr!("Connecté à Discord. Ton profil montre le jeu ouvert, et rien quand aucun jeu n'est lancé.", "Connected to Discord. Your profile shows the game you have open, and nothing when no game is running."),
        2 => tr!("Discord n'est pas ouvert sur ce PC.", "Discord isn't open on this PC."),
        _ => tr!("Montre sur ton profil Discord le jeu ouvert, son mode et ton score.", "Shows the game you have open on your Discord profile, with its mode and your score."),
    }
}

fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = op.to_le_bytes().to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out
}

fn reply(pipe: &mut File) -> Option<(u32, Value)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
    let mut body = vec![0; len.min(1 << 20)];
    pipe.read_exact(&mut body).ok()?;
    Some((u32::from_le_bytes(head[..4].try_into().ok()?), serde_json::from_slice(&body).ok()?))
}

fn connect() -> Option<File> {
    (0..10).find_map(|n| {
        let mut pipe = File::options().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;
        pipe.write_all(&frame(0, &json!({"v": 1, "client_id": APP_ID}))).ok()?;
        reply(&mut pipe).filter(|r| r.0 == 1).map(|_| pipe)
    })
}

pub fn game_art(game: &str) -> &'static str {
    match game {
        "tft" => "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/profile-icons/4568.jpg",
        "cs2" => "https://cdn.cloudflare.steamstatic.com/steam/apps/730/library_600x900.jpg",
        "fortnite" => "https://fortnite-api.com/images/cosmetics/br/cid_349_athena_commando_m_banana/icon.png",
        "apex" => "https://cdn.cloudflare.steamstatic.com/steam/apps/1172470/library_600x900.jpg",
        "dota" => "https://cdn.cloudflare.steamstatic.com/steam/apps/570/library_600x900.jpg",
        "pubg" => "https://cdn.cloudflare.steamstatic.com/steam/apps/578080/library_600x900.jpg",
        "rivals" => "https://cdn.cloudflare.steamstatic.com/steam/apps/2767030/library_600x900.jpg",
        "deadlock" => "https://cdn.cloudflare.steamstatic.com/steam/apps/1422450/logo_2x.png",
        "rocket" => "https://cdn.cloudflare.steamstatic.com/steam/apps/252950/library_600x900.jpg",
        "cod" => "https://cdn.cloudflare.steamstatic.com/steam/apps/1938090/library_600x900.jpg",
        "spire" => "https://cdn.cloudflare.steamstatic.com/steam/apps/2868840/library_600x900.jpg",
        "wot" => "https://cdn.cloudflare.steamstatic.com/steam/apps/1407200/library_600x900.jpg",
        "osu" => "https://assets.ppy.sh/beatmaps/1/covers/card.jpg",
        "minecraft" => "https://mc-heads.net/head/MHF_Steve/256",
        "echecs" => "https://images.chesscomfiles.com/uploads/v1/images_users/tiny_mce/SamCopeland/phpmeXx6V.png",
        "tetrio" => "https://tetr.io/res/logo.png",
        _ => "",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Show {
    title: String,
    mode: String,
    map: String,
    state: String,
    who: String,
    score: String,
    rank: String,
    art: String,
    small: String,
    key: String,
    since: i64,
}

fn join(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

fn activity(s: &Show, since: i64) -> Value {
    let details = join(&[&s.title, &s.mode, &s.map]);
    let state = if s.score.is_empty() { join(&[&s.state, &s.who]) } else if s.who.is_empty() { s.score.clone() } else { join(&[&s.who, &s.score]) };
    let mut a = json!({"details": details, "state": state});
    if since > 0 {
        a["timestamps"] = json!({"start": since});
    }
    if !s.art.is_empty() {
        a["assets"] = json!({"large_image": s.art, "large_text": join(&[if s.who.is_empty() { &s.title } else { &s.who }, &s.rank])});
        if !s.small.is_empty() {
            a["assets"]["small_image"] = json!(s.small);
            a["assets"]["small_text"] = json!(if s.map.is_empty() { &s.title } else { &s.map });
        }
    }
    a
}

const LOL_BUSY: [&str; 4] = ["ChampSelect", "GameStart", "InProgress", "Reconnect"];

fn pick<'a>(open: &[(&'a str, i64)], lol: &str, valo: &str) -> Option<(&'a str, i64)> {
    let find = |g: &str| open.iter().find(|x| x.0 == g).copied();
    find("lol")
        .filter(|_| LOL_BUSY.contains(&lol))
        .or_else(|| find("valo").filter(|_| ["PREGAME", "INGAME"].contains(&valo)))
        .or_else(|| open.iter().rev().find(|x| x.0 != "lol").copied())
        .or_else(|| find("lol"))
}

static QUEUE: Mutex<(String, bool)> = Mutex::new((String::new(), false));

pub fn lol_queue_label(id: i64) -> &'static str {
    match id {
        420 => tr!("Classé Solo/Duo", "Ranked Solo/Duo"),
        440 => tr!("Classé Flex", "Ranked Flex"),
        400 => tr!("Normale", "Normal"),
        480 => tr!("Jeu rapide", "Swiftplay"),
        490 => tr!("Partie rapide", "Quickplay"),
        450 => "ARAM",
        2400 => tr!("ARAM du chaos", "ARAM: Mayhem"),
        1700 | 1710 | 1750 => "Arena",
        _ => "",
    }
}

fn queue_of(s: &Value) -> (String, bool) {
    let q = &s["gameData"]["queue"];
    let id = q["id"].as_i64().unwrap_or(0);
    let tft = crate::overlay::is_tft_live(None, Some(s));
    let known = if tft { Some(crate::history::tft_queue(id)).filter(|n| *n != "TFT").unwrap_or_default() } else { lol_queue_label(id) };
    let name = if !known.is_empty() {
        known
    } else if id > 0 {
        q["description"].as_str().unwrap_or_default()
    } else if s["gameData"]["isCustomGame"] == true {
        tr!("Personnalisée", "Custom")
    } else {
        ""
    };
    (name.trim().into(), tft)
}

fn lol_state(phase: &str) -> &'static str {
    match phase {
        "ChampSelect" => tr!("Sélection des champions", "Champion select"),
        "GameStart" | "InProgress" | "Reconnect" => tr!("En partie", "In game"),
        "Matchmaking" | "ReadyCheck" => tr!("En file d'attente", "In queue"),
        "Lobby" => tr!("Dans le salon", "In the lobby"),
        "WaitingForStats" | "PreEndOfGame" | "EndOfGame" => tr!("Fin de partie", "Game over"),
        _ => tr!("Dans le client", "In the client"),
    }
}

fn lol(a: &App, phase: &str) -> Show {
    let waiting = LOL_BUSY.contains(&phase) || ["Matchmaking", "ReadyCheck", "Lobby"].contains(&phase);
    let (mode, tft) = if waiting { QUEUE.lock().unwrap_or_else(|e| e.into_inner()).clone() } else { Default::default() };
    let tft = tft || (!waiting && a.game == "tft");
    let mut s = Show { title: if tft { "Teamfight Tactics" } else { "League of Legends" }.into(), mode, state: lol_state(phase).into(), key: phase.into(), ..Default::default() };
    if waiting {
        spawn(async {
            if let Ok(v) = crate::net::get("/lol-gameflow/v1/session").await {
                *QUEUE.lock().unwrap_or_else(|e| e.into_inner()) = queue_of(&v);
            }
        });
    }
    s.art = if tft { game_art("tft").into() } else { LOL_ART.into() };
    if tft {
        return s;
    }
    let me = a.self_.as_ref();
    if let Some((m, d)) = me.zip(a.d.as_ref()) {
        s.small = crate::lol::img_icon(d, m.profile_icon_id);
    }
    if let Some(q) = a.profile.ranks.get("RANKED_SOLO_5x5").filter(|q| !q.tier.is_empty() && me.is_some_and(|m| m.puuid == a.profile.sum.puuid)) {
        s.rank = crate::lol::rank_label(Some(q));
    }
    if ["InProgress", "Reconnect"].contains(&phase) {
        let id = crate::ov_extra::lobby().list.iter().find(|p| p.me).map(|p| p.champ).filter(|c| *c > 0);
        if let Some((name, art)) = id.zip(a.d.as_ref()).and_then(|(id, d)| Some((d.champs.get(&id)?.name.clone(), crate::lol::img_champ(d, id)))) {
            (s.who, s.art) = (name, art);
            s.score = crate::overlay::now().map(|n| n.score).unwrap_or_default();
        }
    }
    s
}

fn valo(a: &App, phase: &str) -> Show {
    let state = match phase {
        "PREGAME" => tr!("Sélection des agents", "Agent select"),
        "INGAME" => tr!("En partie", "In game"),
        _ => tr!("Dans les menus", "In the menus"),
    };
    let mut s = Show { title: "VALORANT".into(), state: state.into(), key: phase.into(), art: VALO_ART.into(), ..Default::default() };
    let Some(d) = a.valo.d.as_ref() else { return s };
    s.rank = a.vself.as_ref().and_then(|p| a.valo.ranks.get(p)).filter(|r| r.tier > 2).and_then(|r| d.tiers.get(&r.tier)).map(|t| t.name.clone()).unwrap_or_default();
    let Some(l) = a.valo.live.as_ref().filter(|_| ["PREGAME", "INGAME"].contains(&phase)) else { return s };
    s.mode = crate::valo_api::queue_label(&l.queue);
    s.map = d.maps.get(&l.map).map(|m| m.0.clone()).unwrap_or_default();
    s.small = d.places.values().find(|p| p.url == l.map).and_then(|p| [&p.splash, &p.icon, &p.mini].into_iter().find(|x| !x.is_empty()).cloned()).unwrap_or_default();
    if let Some(x) = l.players.iter().find(|p| Some(&p.puuid) == a.vself.as_ref()).and_then(|me| d.agents.get(&me.agent.to_lowercase())) {
        (s.who, s.art) = (x.name.clone(), x.icon.clone());
    }
    if let Some((us, them)) = l.score.filter(|_| phase == "INGAME") {
        s.score = format!("{us}–{them}");
    }
    s
}

fn minecraft(title: &str) -> (String, String) {
    let clean = title.replace('*', "");
    let (name, mode) = clean.split_once(" - ").unwrap_or((&clean, ""));
    let name = name.split(" (").next().unwrap_or_default().trim();
    let mode = mode.split(" (").next().unwrap_or_default().trim();
    (if name.starts_with("Minecraft") { name.into() } else { "Minecraft".into() }, mode.into())
}

fn other(game: &str) -> Show {
    let mut s = Show { title: crate::annee::label(game).into(), state: tr!("En jeu", "Playing").into(), art: game_art(game).into(), ..Default::default() };
    match game {
        "cs2" => {
            if let Some(b) = crate::cs2::brief() {
                s.key = b.map.clone();
                if b.menu {
                    s.state = tr!("Dans les menus", "In the menus").into();
                } else {
                    (s.mode, s.map, s.score, s.state) = (b.mode, b.map, b.score, tr!("En partie", "In game").into());
                }
            }
        }
        "rocket" => {
            if let Some((mode, map, score)) = crate::rocket::brief() {
                s.key = map.clone();
                (s.mode, s.map, s.score, s.state) = (mode, map, score, tr!("En partie", "In game").into());
            }
        }
        "cod" => {
            let (title, art) = crate::cod::shown(crate::jeu_lance::cod_now());
            s.title = title;
            if !art.is_empty() {
                s.art = art;
            }
        }
        "minecraft" => (s.title, s.mode) = minecraft(&crate::jeu_lance::minecraft_title()),
        _ => {}
    }
    s
}

fn hide(mut s: Show, set: &crate::store::Settings) -> Show {
    if !set.discord_show_rank {
        s.rank.clear();
    }
    if !set.discord_show_score {
        s.score.clear();
    }
    if !set.discord_show_map {
        (s.mode, s.map, s.small) = Default::default();
    }
    s
}

fn wanted(a: &App) -> Option<Show> {
    let open = crate::jeu_lance::open_games();
    let lol_phase = match a.phase.as_deref() {
        None | Some("None") if crate::jeu_lance::league_match() => "InProgress",
        p => p.unwrap_or_default(),
    };
    let valo_phase = a.vph.as_deref().filter(|_| a.vopen).unwrap_or_default();
    let (game, at) = pick(&open, lol_phase, valo_phase)?;
    let mut s = match game {
        "lol" => lol(a, lol_phase),
        "valo" => valo(a, valo_phase),
        g => other(g),
    };
    s.key = format!("{game} {}", s.key);
    s.since = at;
    Some(hide(s, &crate::store::settings()))
}

fn start_of(old: &Option<(String, i64)>, s: &Show, now: i64) -> i64 {
    match old {
        Some((key, at)) if *key == s.key => *at,
        Some((key, _)) if key.split(' ').next() == s.key.split(' ').next() => now,
        _ => s.since,
    }
}

fn may_ask(told: bool, hidden: bool, busy: bool) -> bool {
    !told && !hidden && !busy
}

fn ask(a: &App) {
    let hidden = std::env::var("KAIRO_READONLY").is_ok() && std::env::var("KAIRO_DISCORD").is_err();
    let busy = crate::welcome::busy(a) || a.data().get_welcome().show;
    if !may_ask(crate::store::get(TOLD).is_some(), hidden, busy) {
        return;
    }
    crate::store::save(TOLD, &true);
    if !crate::store::settings().discord_rpc {
        turn(true);
        a.data().set_discord_ask(true);
    }
}

fn turn(on: bool) {
    let mut s = crate::store::settings();
    s.discord_rpc = on;
    crate::store::save_settings(&s);
}

pub fn action(a: &mut App, key: &str) -> bool {
    match key {
        "discord-keep" => a.data().set_discord_ask(false),
        "discord-off" => {
            turn(false);
            a.data().set_discord_ask(false);
            a.toast(tr!("Kairo ne s'affiche plus sur Discord. Tu peux le remettre dans les réglages.", "Kairo no longer shows on Discord. You can turn it back on in settings."));
        }
        _ => return false,
    }
    true
}

pub fn start() {
    if APP_ID.is_empty() {
        return;
    }
    std::thread::spawn(|| {
        let mut pipe: Option<File> = None;
        let mut sent: Option<Value> = None;
        let mut clock: Option<(String, i64)> = None;
        loop {
            std::thread::sleep(Duration::from_secs(if STATE.load(Ordering::SeqCst) == 2 { 15 } else { 5 }));
            if crate::store::get(TOLD).is_none() {
                on_ui(|a| ask(a));
            }
            if !crate::store::settings().discord_rpc {
                (pipe, sent) = (None, None);
                STATE.store(0, Ordering::SeqCst);
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            on_ui(move |a| {
                let _ = tx.send(wanted(a));
            });
            let Ok(now) = rx.recv_timeout(Duration::from_secs(5)) else { continue };
            if pipe.is_none() {
                pipe = connect();
                sent = None;
            }
            STATE.store(if pipe.is_some() { 1 } else { 2 }, Ordering::SeqCst);
            let body = match &now {
                Some(s) => {
                    let since = start_of(&clock, s, chrono::Local::now().timestamp());
                    clock = Some((s.key.clone(), since));
                    activity(s, if crate::store::settings().discord_show_time { since } else { 0 })
                }
                None => {
                    clock = None;
                    Value::Null
                }
            };
            let Some(p) = pipe.as_mut().filter(|_| sent.as_ref().unwrap_or(&Value::Null) != &body) else { continue };
            let msg = json!({"cmd": "SET_ACTIVITY", "nonce": chrono::Local::now().timestamp_millis().to_string(), "args": {"pid": std::process::id(), "activity": body}});
            if p.write_all(&frame(1, &msg)).is_ok() && reply(p).is_some() {
                sent = Some(body);
            } else {
                pipe = None;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_once_and_never_in_game() {
        assert!(may_ask(false, false, false));
        assert!(!may_ask(true, false, false) && !may_ask(false, true, false) && !may_ask(false, false, true));
    }

    #[test]
    fn only_an_open_game_is_shown() {
        assert_eq!(pick(&[], "InProgress", "INGAME"), None);
        assert_eq!(pick(&[("lol", 1)], "", ""), Some(("lol", 1)));
        assert_eq!(pick(&[("cs2", 1), ("lol", 2)], "Lobby", ""), Some(("cs2", 1)));
        assert_eq!(pick(&[("cs2", 1), ("lol", 2)], "InProgress", ""), Some(("lol", 2)));
        assert_eq!(pick(&[("valo", 1), ("cod", 2)], "", "INGAME"), Some(("valo", 1)));
        assert_eq!(pick(&[("valo", 1), ("cod", 2)], "", ""), Some(("cod", 2)));
        let s = |key: &str| Show { key: key.into(), since: 5, ..Default::default() };
        assert_eq!(start_of(&None, &s("cod "), 50), 5);
        assert_eq!(start_of(&Some(("cod ".into(), 5)), &s("cod "), 50), 5);
        assert_eq!(start_of(&Some(("valo PREGAME".into(), 9)), &s("valo INGAME"), 50), 50);
        assert_eq!(start_of(&Some(("cs2 ".into(), 9)), &s("cod "), 50), 5);
    }

    #[test]
    fn score_and_mode_are_written() {
        let f = frame(1, &json!({"a": 1}));
        assert_eq!((&f[..8], &f[8..]), (&[1, 0, 0, 0, 7, 0, 0, 0][..], &b"{\"a\":1}"[..]));
        let s = Show { title: "VALORANT".into(), mode: "Compétition".into(), map: "Abyss".into(), state: "En partie".into(), who: "Reyna".into(), score: "9–11".into(), rank: "Diamant 2".into(), art: "r".into(), small: "m".into(), ..Default::default() };
        let a = activity(&s, 9);
        assert_eq!((a["details"].as_str(), a["state"].as_str()), (Some("VALORANT · Compétition · Abyss"), Some("Reyna · 9–11")));
        assert_eq!((a["assets"]["large_text"].as_str(), a["assets"]["small_text"].as_str(), a["timestamps"]["start"].as_i64()), (Some("Reyna · Diamant 2"), Some("Abyss"), Some(9)));
        let set = crate::store::Settings { discord_show_rank: false, discord_show_score: false, discord_show_map: false, ..Default::default() };
        let b = activity(&hide(s, &set), 0);
        assert_eq!((b["details"].as_str(), b["state"].as_str()), (Some("VALORANT"), Some("En partie · Reyna")));
        assert!(b["timestamps"].is_null() && b["assets"]["small_image"].is_null());
    }

    #[test]
    fn modes_come_from_the_game() {
        let q = |id: i64, mode: &str, text: &str| queue_of(&json!({"gameData": {"queue": {"id": id, "gameMode": mode, "description": text}}}));
        assert_eq!((q(420, "CLASSIC", ""), q(1100, "TFT", "")), (("Classé Solo/Duo".into(), false), ("Classée".into(), true)));
        assert_eq!((q(900, "URF", "ARURF"), q(0, "", "")), (("ARURF".into(), false), (String::new(), false)));
        assert_eq!(minecraft("Minecraft* 1.21.4 - Multijoueur (serveur tiers)"), ("Minecraft 1.21.4".into(), "Multijoueur".into()));
        assert_eq!((minecraft(""), minecraft("Lunar Client 1.8.9 (v2)")), (("Minecraft".into(), String::new()), ("Minecraft".into(), String::new())));
        assert_eq!(crate::cod::shown("bo7").0, "Call of Duty: Black Ops 7");
        assert_eq!(crate::cod::shown("hq").0, "Call of Duty");
    }
}
