use crate::{on_ui, App};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

const APP_ID: &str = "1584943298768797878";
const TOLD: &str = "rw-discord-dit";
static STATE: AtomicU8 = AtomicU8::new(0);

pub fn status() -> &'static str {
    if APP_ID.is_empty() {
        return tr!("Pas encore active : il manque l'identifiant de l'application Discord de Kairo.", "Not active yet: Kairo's Discord application ID is missing.");
    }
    match STATE.load(Ordering::SeqCst) {
        1 => tr!("Connecté à Discord. Ton profil montre ta sélection, ta partie et ton champion.", "Connected to Discord. Your profile shows your draft, your game and your champion."),
        2 => tr!("Discord n'est pas ouvert sur ce PC.", "Discord isn't open on this PC."),
        _ => tr!("Montre sur ton profil Discord ce que tu fais : salon, sélection, partie et champion.", "Shows what you're doing on your Discord profile: lobby, draft, game and champion."),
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
        "minecraft" => "https://www.minecraft.net/content/dam/games/minecraft/key-art/Vanilla-PMP_Collection-Carousel-0_Buzzy-Bees_1280x768.jpg",
        "echecs" => "https://images.chesscomfiles.com/uploads/v1/images_users/tiny_mce/SamCopeland/phpmeXx6V.png",
        "tetrio" => "https://tetr.io/res/logo.png",
        _ => "",
    }
}

pub fn activity_rich(game: &str, phase: &str, champ: Option<(&str, &str)>, score: &str, map: &str, rank: &str, map_icon: &str, since: i64) -> Value {
    let mut a = activity(game, phase, champ, score, since);
    if !map.is_empty() {
        let base = a["details"].as_str().unwrap_or_default().to_string();
        a["details"] = json!(format!("{base} · {map}"));
    }
    if let Some((name, _)) = champ {
        if !score.is_empty() {
            let clean = score.replace(" à ", "–").replace(" to ", "–");
            a["state"] = json!(format!("{name} · {clean}"));
        } else if matches!((game, phase), ("valo", "INGAME") | ("lol" | "tft", "InProgress" | "GameStart" | "Reconnect")) {
            a["state"] = json!(format!("{} · {name}", tr!("En partie", "In game")));
        } else if matches!((game, phase), ("valo", "PREGAME") | ("lol" | "tft", "ChampSelect")) {
            a["state"] = json!(format!("{} · {name}", tr!("Sélection", "Select")));
        }
        if !rank.is_empty() {
            a["assets"]["large_text"] = json!(format!("{name} · {rank}"));
        }
    } else {
        let art = game_art(game);
        if !art.is_empty() {
            a["assets"] = json!({"large_image": art, "large_text": a["details"].as_str().unwrap_or("Kairo")});
            if !rank.is_empty() {
                a["assets"]["large_text"] = json!(format!("{} · {rank}", a["details"].as_str().unwrap_or("Kairo")));
            }
        }
        if !score.is_empty() {
            let base = a["state"].as_str().unwrap_or_default().replace(", ", " · ");
            a["state"] = json!(if base.contains(&score) { base } else { format!("{base} · {score}") });
        } else if !rank.is_empty() {
            let base = a["state"].as_str().unwrap_or_default().to_string();
            if !base.contains(rank) {
                a["state"] = json!(format!("{base} · {rank}"));
            }
        }
    }
    if !map_icon.is_empty() {
        if !a["assets"].is_object() {
            a["assets"] = json!({});
        }
        a["assets"]["small_image"] = json!(map_icon);
        a["assets"]["small_text"] = json!(if !map.is_empty() { map } else if !rank.is_empty() { rank } else { "Kairo" });
    } else if !rank.is_empty() && a["assets"].is_object() {
        a["assets"]["small_text"] = json!(rank);
    }
    a
}

pub fn activity(game: &str, phase: &str, champ: Option<(&str, &str)>, score: &str, since: i64) -> Value {
    let (title, state) = match (game, phase) {
        ("valo", "PREGAME") => ("VALORANT", tr!("Sélection des agents", "Agent select")),
        ("valo", "INGAME") => ("VALORANT", tr!("En partie", "In game")),
        ("valo", _) => ("VALORANT", tr!("Dans les menus", "In the menus")),
        ("lol" | "tft", "ChampSelect") => ("League of Legends", tr!("Sélection des champions", "Champion select")),
        ("lol" | "tft", "InProgress" | "GameStart" | "Reconnect") => ("League of Legends", tr!("En partie", "In game")),
        ("lol" | "tft", "Matchmaking" | "ReadyCheck") => ("League of Legends", tr!("En file d'attente", "In queue")),
        ("lol" | "tft", "Lobby") => ("League of Legends", tr!("Dans le salon", "In the lobby")),
        ("tft", _) => ("Teamfight Tactics", tr!("Regarde ses parties", "Looking at their games")),
        ("deadlock", _) => ("Deadlock", tr!("Regarde les héros", "Looking at heroes")),
        ("dota", _) => ("Dota 2", tr!("Regarde les héros", "Looking at heroes")),
        ("tetrio", _) => ("TETR.IO", tr!("Regarde ses duels", "Looking at their duels")),
        ("echecs", _) => (tr!("Échecs", "Chess"), tr!("Regarde ses parties", "Looking at their games")),
        ("pubg", _) => ("PUBG", tr!("Regarde ses parties", "Looking at their games")),
        ("wot", _) => ("World of Tanks", tr!("Regarde ses chars", "Looking at their tanks")),
        ("osu", _) => ("osu!", tr!("Regarde ses scores", "Looking at their plays")),
        ("wow", _) => ("World of Warcraft", tr!("Regarde son personnage", "Looking at their character")),
        ("minecraft", _) => ("Minecraft", tr!("Regarde son profil", "Looking at their profile")),
        ("cod", _) => ("Call of Duty", tr!("Prépare ses classes", "Building classes")),
        ("spire", _) => ("Slay the Spire 2", tr!("Regarde ses parties", "Looking at their runs")),
        ("rocket", _) => ("Rocket League", tr!("Regarde ses parties", "Looking at their games")),
        ("rivals", _) => ("Marvel Rivals", tr!("Regarde les héros", "Looking at heroes")),
        ("apex", _) => ("Apex Legends", tr!("Regarde les légendes", "Looking at legends")),
        ("cs2", _) => ("Counter-Strike 2", tr!("Regarde les skins", "Looking at skins")),
        ("fortnite", _) => ("Fortnite", tr!("Regarde la boutique", "Looking at the shop")),
        _ => ("League of Legends", tr!("Regarde ses stats", "Looking at their stats")),
    };
    let mut a = json!({"details": title, "state": state, "timestamps": {"start": since}});
    if let Some((name, icon)) = champ {
        a["state"] = json!(format!("{state}, {name}"));
        a["assets"] = json!({"large_image": icon, "large_text": name});
    }
    if !score.is_empty() {
        a["state"] = json!(format!("{}, {score}", a["state"].as_str().unwrap_or_default()));
    }
    a
}

type Wanted = (String, String, Option<(String, String)>, String, String, String, String);

pub fn lol_queue_label(id: i64) -> &'static str {
    match id {
        420 => tr!("Classé Solo/Duo", "Ranked Solo/Duo"),
        440 => tr!("Classé Flex", "Ranked Flex"),
        400 => tr!("Normale", "Normal"),
        490 => tr!("Partie rapide", "Quickplay"),
        450 => "ARAM",
        2400 => tr!("ARAM du chaos", "ARAM: Mayhem"),
        1700 | 1710 | 1750 => "Arena",
        _ => tr!("Faille de l'invocateur", "Summoner's Rift"),
    }
}

fn wanted(a: &App) -> Wanted {
    let lol = a.phase.clone().unwrap_or_default();
    let valo = a.vph.clone().filter(|_| a.vopen).unwrap_or_default();
    let game = if ["ChampSelect", "InProgress", "GameStart", "Reconnect"].contains(&lol.as_str()) {
        if a.game == "tft" { "tft" } else { "lol" }
    } else if ["PREGAME", "INGAME"].contains(&valo.as_str()) {
        "valo"
    } else {
        &a.game
    }
    .to_string();
    if game == "valo" {
        let live = a.valo.live.as_ref().filter(|_| ["PREGAME", "INGAME"].contains(&valo.as_str()));
        let agent = live.zip(a.valo.d.as_ref()).and_then(|(l, d)| {
            let me = l.players.iter().find(|p| Some(&p.puuid) == a.vself.as_ref())?;
            let x = d.agents.get(&me.agent.to_lowercase())?;
            Some((x.name.clone(), x.icon.clone()))
        });
        let map_name = live.zip(a.valo.d.as_ref()).and_then(|(l, d)| d.maps.get(&l.map).map(|m| m.0.clone())).unwrap_or_default();
        let mode_name = live.map(|l| crate::valo_api::queue_label(&l.queue).to_string()).filter(|q| !q.is_empty()).unwrap_or_default();
        let map = match (mode_name.is_empty(), map_name.is_empty()) {
            (false, false) => format!("{mode_name} · {map_name}"),
            (false, true) => mode_name,
            (true, false) => map_name,
            (true, true) => String::new(),
        };
        let map_icon = live
            .zip(a.valo.d.as_ref())
            .and_then(|(l, d)| {
                d.places
                    .values()
                    .find(|p| p.url == l.map)
                    .map(|p| if !p.splash.is_empty() { p.splash.clone() } else if !p.icon.is_empty() { p.icon.clone() } else { p.mini.clone() })
            })
            .unwrap_or_default();
        let rank = a.vself.as_ref().and_then(|p| a.valo.ranks.get(p)).filter(|r| r.tier > 2).zip(a.valo.d.as_ref()).and_then(|(r, d)| d.tiers.get(&r.tier).map(|t| t.name.clone())).unwrap_or_default();
        let score = live.and_then(|l| l.score).filter(|_| valo == "INGAME").map(|(x, y)| format!("{x}–{y}")).unwrap_or_default();
        let s = crate::store::settings();
        let rank = if s.discord_show_rank { rank } else { String::new() };
        let score = if s.discord_show_score { score } else { String::new() };
        let map = if s.discord_show_map { map } else { String::new() };
        let map_icon = if s.discord_show_map { map_icon } else { String::new() };
        return (game, valo, agent, score, map, rank, map_icon);
    }
    let phase = lol;
    let busy = ["ChampSelect", "InProgress", "GameStart"].contains(&phase.as_str());
    let id = crate::ov_extra::lobby().list.iter().find(|p| p.me).map(|p| p.champ).filter(|c| *c > 0 && phase != "ChampSelect");
    let champ = id.filter(|_| busy).zip(a.d.as_ref()).and_then(|(id, d)| Some((d.champs.get(&id)?.name.clone(), crate::lol::img_champ(d, id))));
    let score = crate::overlay::now().filter(|_| champ.is_some()).map(|n| n.score).unwrap_or_default();
    let rank = a.profile.ranks.get("RANKED_SOLO_5x5").map(|q| format!("{} {}", q.tier, q.division).trim().to_string()).unwrap_or_default();
    let map = if busy && game == "lol" { lol_queue_label(crate::ov_extra::lobby().queue).to_string() } else { String::new() };
    let map_icon = match game.as_str() {
        "lol" | "tft" => a.self_.as_ref().zip(a.d.as_ref()).map(|(s, d)| crate::lol::img_icon(d, s.profile_icon_id)).unwrap_or_default(),
        _ => String::new(),
    };
    let s = crate::store::settings();
    let score = if s.discord_show_score { score } else { String::new() };
    let rank = if s.discord_show_rank { rank } else { String::new() };
    let map = if s.discord_show_map { map } else { String::new() };
    let map_icon = if s.discord_show_map { map_icon } else { String::new() };
    (game, phase, champ, score, map, rank, map_icon)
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
        let mut last = None;
        let mut since = 0;
        let mut spoken = crate::lang::en();
        loop {
            std::thread::sleep(Duration::from_secs(if STATE.load(Ordering::SeqCst) == 2 { 15 } else { 5 }));
            if crate::store::get(TOLD).is_none() {
                on_ui(|a| ask(a));
            }
            if !crate::store::settings().discord_rpc {
                (pipe, last) = (None, None);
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
                last = None;
            }
            STATE.store(if pipe.is_some() { 1 } else { 2 }, Ordering::SeqCst);
            let Some(p) = pipe.as_mut().filter(|_| last.as_ref() != Some(&now) || spoken != crate::lang::en()) else { continue };
            since = if last.is_none() || last.as_ref().is_some_and(|l: &Wanted| l.1 != now.1) { chrono::Local::now().timestamp() } else { since };
            let act_time = if crate::store::settings().discord_show_time { since } else { 0 };
            let act = activity_rich(&now.0, &now.1, now.2.as_ref().map(|c| (c.0.as_str(), c.1.as_str())), &now.3, &now.4, &now.5, &now.6, act_time);
            let msg = json!({"cmd": "SET_ACTIVITY", "nonce": since.to_string(), "args": {"pid": std::process::id(), "activity": act}});
            if p.write_all(&frame(1, &msg)).is_ok() && reply(p).is_some() {
                last = Some(now);
                spoken = crate::lang::en();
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
    fn frames_and_text() {
        let f = frame(1, &json!({"a": 1}));
        assert_eq!((&f[..8], &f[8..]), (&[1, 0, 0, 0, 7, 0, 0, 0][..], &b"{\"a\":1}"[..]));
        let a = activity("lol", "InProgress", Some(("Ahri", "https://x/a.png")), "3/1/7", 5);
        assert_eq!((a["state"].as_str(), a["assets"]["large_image"].as_str()), (Some("En partie, Ahri, 3/1/7"), Some("https://x/a.png")));
        assert_eq!(activity("valo", "PREGAME", None, "", 1)["state"], "Sélection des agents");
        assert_eq!(activity("deadlock", "", None, "", 1)["details"], "Deadlock");
        let rich = activity_rich("valo", "INGAME", Some(("Reyna", "https://x/r.png")), "9 à 11", "Abyss", "Diamant 2", "https://x/abyss.png", 9);
        assert_eq!(rich["details"].as_str(), Some("VALORANT · Abyss"));
        assert_eq!(rich["state"].as_str(), Some("Reyna · 9–11"));
        assert_eq!(rich["assets"]["large_image"].as_str(), Some("https://x/r.png"));
        assert_eq!(rich["assets"]["large_text"].as_str(), Some("Reyna · Diamant 2"));
        assert_eq!(rich["assets"]["small_image"].as_str(), Some("https://x/abyss.png"));
        assert_eq!(rich["assets"]["small_text"].as_str(), Some("Abyss"));
        let lol_rich = activity_rich("lol", "InProgress", Some(("Ahri", "https://x/ahri.png")), "8/2/6", "Faille de l'invocateur", "Émeraude II", "https://x/icon.png", 9);
        assert_eq!(lol_rich["details"].as_str(), Some("League of Legends · Faille de l'invocateur"));
        assert_eq!(lol_rich["state"].as_str(), Some("Ahri · 8/2/6"));
        assert_eq!(lol_rich["assets"]["large_text"].as_str(), Some("Ahri · Émeraude II"));
        assert_eq!(lol_rich["assets"]["small_text"].as_str(), Some("Faille de l'invocateur"));
        let idle = activity_rich("fortnite", "", None, "", "", "Niveau 42", "", 9);
        assert_eq!(idle["state"].as_str(), Some("Regarde la boutique · Niveau 42"));
        assert!(!idle["assets"]["large_image"].as_str().unwrap_or_default().is_empty());
        assert!(!game_art("tft").is_empty() && !game_art("cs2").is_empty() && !game_art("osu").is_empty());
        assert_eq!(lol_queue_label(420), "Classé Solo/Duo");
        assert_eq!(lol_queue_label(450), "ARAM");
        assert_eq!(lol_queue_label(0), "Faille de l'invocateur");
    }
}
