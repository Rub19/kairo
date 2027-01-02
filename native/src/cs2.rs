use crate::text::fr;
use crate::{ms, on_ui, ss, stat, App, JeuxBar, JeuxData, JeuxGun};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PORT: u16 = 47931;
const FILE: &str = "gamestate_integration_kairo.cfg";
const MAX: usize = 1 << 20;

static LAST: Mutex<Option<(Instant, Value, Value)>> = Mutex::new(None);
static TRACK: Mutex<Option<Track>> = Mutex::new(None);
const SAVED: &str = "rw-cs2-parties";
const SEEN_IDS: &str = "rw-cs2-vus";

pub fn seen_steam() -> Vec<String> {
    crate::store::load(SEEN_IDS).unwrap_or_default()
}

pub fn note_seen_steam(ids: &[String]) {
    let mut cur = seen_steam();
    let mut changed = false;
    for id in ids {
        if id.starts_with("7656") && id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit()) && !cur.contains(id) {
            cur.insert(0, id.clone());
            changed = true;
        }
    }
    if changed {
        cur.truncate(50);
        crate::store::save(SEEN_IDS, &cur);
    }
}

pub fn vac_summary(v: &Value) -> Option<crate::GsList> {
    let players = v["players"].as_array()?;
    let banned: Vec<&Value> = players.iter().filter(|p| p["VACBanned"] == true || p["NumberOfGameBans"].as_i64().unwrap_or(0) > 0).collect();
    if banned.is_empty() {
        return Some(crate::GsList {
            title: ss(tr!("Alertes bans (VAC / jeu)", "Ban alerts (VAC / game)")),
            note: ss(tf!("{} joueurs récents vérifiés : aucun ban détecté.", "{} recent players checked: no bans found.", players.len())),
            lines: ms(vec![crate::GsLine { title: ss(tr!("Joueurs vérifiés", "Checked players")), value: ss(players.len().to_string()), tone: 1, ..Default::default() }]),
        });
    }
    let lines: Vec<crate::GsLine> = banned
        .iter()
        .take(5)
        .map(|p| {
            let days = p["DaysSinceLastBan"].as_i64().unwrap_or(0);
            let id = p["SteamId"].as_str().unwrap_or_default();
            crate::GsLine { title: ss(format!("…{}", &id[id.len().saturating_sub(6)..])), sub: ss(tf!("Dernier ban il y a {days} j", "Last ban {days} d ago")), value: ss(if p["VACBanned"] == true { "VAC" } else { tr!("Jeu", "Game") }), tone: crate::good(false), ..Default::default() }
        })
        .collect();
    Some(crate::GsList { title: ss(tr!("Alertes bans (VAC / jeu)", "Ban alerts (VAC / game)")), note: ss(tf!("{} joueur(s) banni(s) sur {} croisés.", "{} banned player(s) out of {} met.", banned.len(), players.len())), lines: ms(lines) })
}

pub fn coaching(all: &[Played]) -> Option<crate::GsList> {
    if all.is_empty() {
        return None;
    }
    let n = all.len() as f64;
    let avg_d = all.iter().map(|g| g.deaths as f64).sum::<f64>() / n;
    let (kills_h, heads) = all.iter().filter_map(|g| g.heads.map(|h| (g.kills, h))).fold((0i64, 0i64), |a, b| (a.0 + b.0, a.1 + b.1));
    let mut lines = vec![crate::GsLine {
        title: ss(tr!("Morts moyennes", "Average deaths")),
        sub: ss(if avg_d >= 18.0 { tr!("Essaie de jouer plus près de tes coéquipiers pour les trades.", "Try playing closer to teammates for trades.") } else { tr!("Bonne survie générale sur tes parties.", "Solid survival across your matches.") }),
        value: ss(crate::text::d1(avg_d)),
        tone: crate::good(avg_d < 18.0),
        ..Default::default()
    }];
    if kills_h >= 10 {
        let hs = heads as f64 / kills_h as f64;
        lines.push(crate::GsLine {
            title: ss(tr!("Taux tête (HS%)", "Headshot rate")),
            sub: ss(if hs < 0.35 { tr!("Place ton viseur à hauteur de tête avant de décaler.", "Keep crosshair at head height before peeking.") } else { tr!("Très bon placement de viseur.", "Strong crosshair placement.") }),
            value: ss(crate::text::pct0(hs)),
            tone: crate::good(hs >= 0.35),
            bar: hs as f32,
            ..Default::default()
        });
    }
    let top_gun = all.iter().flat_map(|g| g.weapons.iter()).fold(BTreeMap::<String, i64>::new(), |mut m, (k, v)| {
        *m.entry(k.clone()).or_default() += *v;
        m
    });
    if let Some((gun, k)) = top_gun.into_iter().max_by_key(|x| x.1) {
        lines.push(crate::GsLine { title: ss(tr!("Arme la plus rentable", "Most reliable weapon")), sub: ss(tf!("{k} éliminations suivies", "{k} tracked kills")), value: ss(pretty(&gun)), ..Default::default() });
    }
    Some(crate::GsList { title: ss(tr!("Axes de progression CS2", "CS2 improvement summary")), note: ss(tr!("Calculé uniquement à partir de tes parties enregistrées.", "Computed only from your tracked matches.")), lines: ms(lines) })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub who: String,
    pub start: i64,
    pub end: i64,
    pub map: String,
    pub mode: String,
    pub us: i64,
    pub them: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub mvps: i64,
    pub score: i64,
    pub heads: Option<i64>,
    pub weapons: BTreeMap<String, i64>,
    pub rounds: Vec<(i64, bool)>,
}

#[derive(Default)]
struct Track {
    who: String,
    map: String,
    start: i64,
    round: i64,
    kills: i64,
    round_heads: i64,
    heads: i64,
    whole: bool,
    over: bool,
    weapons: BTreeMap<String, i64>,
    me: Value,
    gear: Option<i64>,
    score: Option<(i64, i64)>,
    rounds: Vec<(i64, bool)>,
}

pub fn games() -> Vec<Played> {
    crate::store::load(SAVED).unwrap_or_default()
}

const GEAR: [i64; 3] = [1500, 3500, i64::MAX];

fn purse(gear: i64) -> usize {
    GEAR.iter().position(|m| gear < *m).unwrap_or(2)
}

fn by_purse(all: &[Played]) -> [(usize, usize); 3] {
    let mut out = [(0, 0); 3];
    for (gear, won) in all.iter().flat_map(|p| p.rounds.iter()) {
        let x = &mut out[purse(*gear)];
        x.0 += 1;
        x.1 += usize::from(*won);
    }
    out
}

pub fn economy(all: &[Played]) -> Option<crate::GsList> {
    let names = [tr!("Équipement léger", "Light loadout"), tr!("Équipement moyen", "Medium loadout"), tr!("Équipement complet", "Full loadout")];
    let limits = [tr!("moins de 1 500 $", "under $1,500"), tr!("de 1 500 à 3 500 $", "$1,500 to $3,500"), tr!("plus de 3 500 $", "over $3,500")];
    let lines: Vec<crate::GsLine> = by_purse(all)
        .into_iter()
        .enumerate()
        .filter(|x| x.1 .0 >= 5)
        .map(|(i, (n, won))| {
            let r = won as f64 / n as f64;
            crate::GsLine { title: ss(names[i]), sub: ss(tf!("{}, {n} manches", "{}, {n} rounds", limits[i])), value: ss(crate::text::pct0(r)), note: ss(tr!("gagnées", "won")), tone: crate::good(r >= 0.5), bar: r as f32, ..Default::default() }
        })
        .collect();
    (!lines.is_empty()).then(|| crate::GsList { title: ss(tr!("Ton argent et tes manches", "Your money and your rounds")), note: ss(tr!("Tes victoires selon la valeur de ton équipement au début de la manche.", "Your wins by loadout value at the start of the round.")), lines: ms(lines) })
}

pub fn premier_maps(all: &[Played]) -> Option<crate::GsList> {
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for g in all {
        if g.map.is_empty() || g.us == g.them {
            continue;
        }
        let e = by.entry(place(&g.map)).or_default();
        e.0 += 1;
        e.1 += usize::from(g.us > g.them);
    }
    let mut rows: Vec<(String, usize, usize, f64)> = by.into_iter().filter(|x| x.1 .0 >= 2).map(|(m, (n, w))| (m, n, w, w as f64 / n as f64)).collect();
    rows.sort_by(|a, b| b.3.total_cmp(&a.3).then_with(|| b.1.cmp(&a.1)));
    let lines: Vec<crate::GsLine> = rows
        .into_iter()
        .take(7)
        .map(|(m, n, w, r)| {
            let note = if r >= 0.6 { tr!("À jouer", "Pick") } else if r <= 0.4 { tr!("À bannir", "Ban") } else { tr!("Neutre", "Even") };
            crate::GsLine { title: ss(m), sub: ss(tf!("{w}V {d}D ({n} parties)", "{w}W {d}L ({n} games)", d = n - w)), value: ss(crate::text::pct0(r)), note: ss(note), tone: crate::good(r >= 0.5), bar: r as f32, ..Default::default() }
        })
        .collect();
    (!lines.is_empty()).then(|| crate::GsList { title: ss(tr!("Bans et picks Premier", "Premier bans and picks")), note: ss(tr!("Classé d'après tes victoires sur les cartes jouées au moins 2 fois.", "Ranked by your wins on maps played at least twice.")), lines: ms(lines) })
}

pub fn installed() -> bool {
    folder().is_some()
}

pub fn is_linked() -> bool {
    linked().is_some()
}

fn track(slot: &mut Option<Track>, v: &Value, now: i64) -> Option<Played> {
    let n = |x: &Value| x.as_i64().unwrap_or(0);
    let map = &v["map"];
    if !map.is_object() || map["phase"] == "warmup" {
        *slot = None;
        return None;
    }
    let (who, name, round, over) = (v["provider"]["steamid"].as_str()?, map["name"].as_str()?, n(&map["round"]), map["phase"] == "gameover");
    if slot.as_ref().is_some_and(|t| t.who != who || t.map != name || round < t.round || (t.over && !over)) {
        *slot = None;
    }
    let me = &v["player"];
    if me["steamid"] == who {
        let (kills, heads) = (n(&me["match_stats"]["kills"]), n(&me["state"]["round_killhs"]));
        let t = slot.get_or_insert_with(|| Track { who: who.into(), map: name.into(), start: now, kills, round_heads: heads, whole: kills == 0, ..Default::default() });
        if kills > t.kills {
            let held = me["weapons"].as_object().into_iter().flatten().map(|(_, w)| w).find(|w| w["state"] != "holstered").and_then(|w| w["name"].as_str());
            if let Some(w) = held {
                *t.weapons.entry(w.into()).or_default() += kills - t.kills;
            }
        }
        t.heads += if heads >= t.round_heads { heads - t.round_heads } else { heads };
        (t.kills, t.round_heads, t.me) = (kills, heads, me.clone());
    }
    let t = slot.as_mut()?;
    if let Some(players) = v["allplayers"].as_object() {
        let ids: Vec<String> = players.keys().filter(|k| k.as_str() != who).cloned().collect();
        if !ids.is_empty() {
            note_seen_steam(&ids);
        }
    }
    if t.gear.is_none() && v["round"]["phase"] == "live" && me["steamid"] == who {
        t.gear = me["state"]["equip_value"].as_i64().filter(|x| *x > 0);
    }
    let sides = (n(&map["team_ct"]["score"]), n(&map["team_t"]["score"]));
    let now_score = if t.me["team"] == "T" { (sides.1, sides.0) } else { sides };
    if let Some(old) = t.score.filter(|o| now_score.0 + now_score.1 > o.0 + o.1) {
        if let Some(gear) = t.gear.take().filter(|_| now_score.0 + now_score.1 == old.0 + old.1 + 1) {
            t.rounds.push((gear, now_score.0 > old.0));
        }
    }
    t.score = Some(now_score);
    (t.round, t.over) = (round, over);
    if !over {
        return None;
    }
    let (ct, terro) = (n(&map["team_ct"]["score"]), n(&map["team_t"]["score"]));
    let (us, them) = if t.me["team"] == "T" { (terro, ct) } else { (ct, terro) };
    let s = &t.me["match_stats"];
    Some(Played { who: t.who.clone(), start: t.start, end: now, map: t.map.clone(), mode: map["mode"].as_str().unwrap_or_default().into(), us, them, kills: n(&s["kills"]), deaths: n(&s["deaths"]), assists: n(&s["assists"]), mvps: n(&s["mvps"]), score: n(&s["score"]), heads: t.whole.then_some(t.heads), weapons: t.weapons.clone(), rounds: t.rounds.clone() })
}

fn add(all: &mut Vec<Played>, mut p: Played) -> bool {
    if let Some(old) = all.iter_mut().find(|o| o.start == p.start && o.who == p.who) {
        p.end = old.end;
        let new = *old != p;
        *old = p;
        return new;
    }
    all.push(p);
    let extra = all.len().saturating_sub(500);
    all.drain(..extra);
    true
}

fn record(v: &Value) -> bool {
    let done = TRACK.lock().ok().and_then(|mut t| track(&mut t, v, crate::text::now_ms()));
    let Some(p) = done else { return false };
    let mut all = games();
    let new = add(&mut all, p);
    if new {
        crate::store::save(SAVED, &all);
    }
    new
}

fn folder() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("KAIRO_CS2_DIR") {
        return Some(d.into());
    }
    steam_folders().iter().map(|d| d.join("steamapps/common/Counter-Strike Global Offensive/game/csgo/cfg")).find(|p| p.is_dir())
}

pub fn steam_folders() -> Vec<PathBuf> {
    let Some(steam) = crate::page_jeux::steam_dir() else { return vec![] };
    let mut all = libraries(&std::fs::read_to_string(format!("{steam}/steamapps/libraryfolders.vdf")).unwrap_or_default());
    all.push(steam);
    all.into_iter().map(PathBuf::from).collect()
}

fn libraries(vdf: &str) -> Vec<String> {
    vdf.lines().filter_map(|l| {
        let w: Vec<&str> = l.split('"').collect();
        (w.get(1) == Some(&"path")).then(|| w.get(3).map(|p| p.replace("\\\\", "/"))).flatten()
    }).collect()
}

fn token(cfg: &str) -> Option<String> {
    cfg.lines().find(|l| l.contains("\"token\"")).and_then(|l| l.split('"').nth(3)).filter(|t| !t.is_empty()).map(String::from)
}

fn config(token: &str) -> String {
    format!("\"Kairo\"\n{{\n  \"uri\" \"http://127.0.0.1:{PORT}\"\n  \"timeout\" \"3.0\"\n  \"buffer\" \"0.2\"\n  \"throttle\" \"0.5\"\n  \"heartbeat\" \"15.0\"\n  \"auth\"\n  {{\n    \"token\" \"{token}\"\n  }}\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"round\" \"1\"\n    \"player_id\" \"1\"\n    \"player_state\" \"1\"\n    \"player_weapons\" \"1\"\n    \"player_match_stats\" \"1\"\n  }}\n}}\n")
}

fn linked() -> Option<String> {
    token(&std::fs::read_to_string(folder()?.join(FILE)).ok()?)
}

pub fn listen() {
    static ON: AtomicBool = AtomicBool::new(false);
    if linked().is_none() || ON.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let Ok(server) = std::net::TcpListener::bind(("127.0.0.1", PORT)) else {
            ON.store(false, Ordering::SeqCst);
            return;
        };
        for mut s in server.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let got = body(&mut s);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            if let Some(v) = got.filter(|v| trusted(v, linked().as_deref())) {
                let saved = record(&v);
                keep(v);
                on_ui(move |a| {
                    if saved && a.page() == "c-stats" {
                        crate::jeux_stats::render(a);
                    }
                    if a.page() == "c-direct" {
                        crate::page_jeux::render(a);
                    }
                });
            }
        }
    });
}

fn trusted(v: &Value, token: Option<&str>) -> bool {
    token.is_some_and(|t| v["auth"]["token"] == t)
}

fn body(s: &mut impl Read) -> Option<Value> {
    let (mut all, mut part) = (vec![], [0u8; 8192]);
    loop {
        let n = s.read(&mut part).ok()?;
        all.extend_from_slice(&part[..n]);
        if n == 0 || all.len() > MAX {
            return None;
        }
        let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&all[..at]).to_ascii_lowercase();
        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:"))?.trim().parse().ok()?;
        if len > MAX {
            return None;
        }
        if all.len() >= at + 4 + len {
            return serde_json::from_slice(&all[at + 4..at + 4 + len]).ok();
        }
    }
}

fn keep(v: Value) {
    let Ok(mut last) = LAST.lock() else { return };
    let mine = v["player"]["steamid"] == v["provider"]["steamid"];
    let own = if mine { v["player"].clone() } else { last.take().filter(|_| v["map"].is_object()).map(|l| l.2).unwrap_or_default() };
    *last = Some((Instant::now(), v, own));
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brief {
    pub mode: String,
    pub map: String,
    pub score: String,
}

fn brief_of(v: &Value, me: &Value) -> Option<Brief> {
    let map = &v["map"];
    if !map.is_object() {
        return None;
    }
    let n = |x: &Value| x.as_i64().unwrap_or(0);
    let kind = map["mode"].as_str().unwrap_or_default();
    let (ct, t) = (n(&map["team_ct"]["score"]), n(&map["team_t"]["score"]));
    let mut parts = vec![];
    if map["phase"] == "warmup" {
        parts.push(phase(v).to_string());
    } else if !["deathmatch", "gungameprogressive"].contains(&kind) {
        parts.push(if me["team"] == "T" { format!("{t}–{ct}") } else { format!("{ct}–{t}") });
    }
    let s = &me["match_stats"];
    if s.is_object() {
        parts.push(format!("{}/{}/{}", n(&s["kills"]), n(&s["deaths"]), n(&s["assists"])));
    }
    Some(Brief { mode: mode(kind).into(), map: place(map["name"].as_str().unwrap_or_default()), score: parts.join(" · ") })
}

pub fn brief() -> Option<Brief> {
    let last = LAST.lock().ok()?.clone().filter(|l| l.0.elapsed() < Duration::from_secs(40))?;
    brief_of(&last.1, &last.2)
}

pub fn show(out: &mut JeuxData, guns: &Value) {
    out.search = false;
    let ask = |out: &mut JeuxData, title: &str, text: &str, button: &str, key: &str| {
        (out.empty, out.error, out.button, out.key) = (ss(title), ss(text), ss(button), ss(key));
    };
    if folder().is_none() {
        return ask(out, tr!("Counter-Strike 2 n'est pas installé", "Counter-Strike 2 isn't installed"), tr!("Installe le jeu avec Steam, puis reviens ici.", "Install the game with Steam, then come back here."), tr!("Réessayer", "Retry"), "retry");
    }
    if linked().is_none() {
        return ask(out, tr!("Relier Counter-Strike 2", "Link Counter-Strike 2"), &tf!("Kairo ajoute un petit fichier de réglage, {FILE}, dans le dossier cfg du jeu. C'est la méthode officielle de Valve : le jeu envoie lui-même ton score à Kairo. Supprime ce fichier pour arrêter.", "Kairo adds a small config file, {FILE}, to the game's cfg folder. This is Valve's official method: the game itself sends your score to Kairo. Delete this file to stop."), tr!("Relier le jeu", "Link the game"), "cs2-link");
    }
    let last = LAST.lock().ok().and_then(|l| l.clone()).filter(|l| l.0.elapsed() < Duration::from_secs(40) && l.1["map"].is_object());
    match last {
        Some((_, v, me)) => fill(out, &v, &me, guns),
        None => ask(out, tr!("Aucune partie en cours", "No game in progress"), tr!("Lance une partie : ton score s'affiche ici tout seul. Si le jeu était déjà ouvert quand tu l'as relié, redémarre-le.", "Start a game: your score shows up here on its own. If the game was already open when you linked it, restart it."), tr!("Actualiser", "Refresh"), "retry"),
    }
}

pub fn mode(m: &str) -> &str {
    match m {
        "competitive" => tr!("Compétitif", "Competitive"),
        "premier" => "Premier",
        "casual" => tr!("Occasionnel", "Casual"),
        "deathmatch" => tr!("Match à mort", "Deathmatch"),
        "scrimcomp2v2" => "Wingman",
        "gungameprogressive" => tr!("Course à l'armement", "Arms Race"),
        _ => tr!("Partie", "Game"),
    }
}

fn phase(v: &Value) -> &'static str {
    match (v["map"]["phase"].as_str().unwrap_or_default(), v["round"]["phase"].as_str().unwrap_or_default(), v["round"]["bomb"].as_str().unwrap_or_default()) {
        ("warmup", ..) => tr!("Échauffement", "Warmup"),
        ("intermission", ..) => tr!("Mi-temps", "Halftime"),
        ("gameover", ..) => tr!("Partie terminée", "Game over"),
        (_, "live", "planted") => tr!("Bombe posée", "Bomb planted"),
        (_, _, "defused") => tr!("Bombe désamorcée", "Bomb defused"),
        (_, _, "exploded") => tr!("Bombe explosée", "Bomb exploded"),
        (_, "freezetime", _) => tr!("Achats", "Buy phase"),
        (_, "over", _) => tr!("Manche terminée", "Round over"),
        _ => tr!("Manche en cours", "Round in progress"),
    }
}

pub fn pretty(name: &str) -> String {
    let n = name.trim_start_matches("weapon_");
    let fixed = match n {
        "ak47" => "AK-47",
        "m4a1" => "M4A4",
        "m4a1_silencer" => "M4A1-S",
        "awp" => "AWP",
        "deagle" => "Desert Eagle",
        "usp_silencer" => "USP-S",
        "hkp2000" => "P2000",
        "sg556" => "SG 553",
        "ssg08" => "SSG 08",
        "hegrenade" => tr!("Grenade explosive", "HE grenade"),
        "flashbang" => tr!("Grenade flash", "Flashbang"),
        "smokegrenade" => tr!("Fumigène", "Smoke"),
        "molotov" => "Molotov",
        "incgrenade" => tr!("Grenade incendiaire", "Incendiary"),
        "decoy" => tr!("Leurre", "Decoy"),
        "c4" => tr!("Bombe C4", "C4 bomb"),
        "taser" => "Zeus",
        x if x.starts_with("knife") || x == "bayonet" => tr!("Couteau", "Knife"),
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.into();
    }
    if n.chars().any(|c| c.is_ascii_digit()) {
        return n.to_uppercase();
    }
    capital(n)
}

pub fn place(name: &str) -> String {
    let n = name.rsplit('/').next().unwrap_or(name);
    capital(n.split_once('_').map_or(n, |x| x.1))
}

fn capital(n: &str) -> String {
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn fill(out: &mut JeuxData, v: &Value, me: &Value, guns: &Value) {
    let n = |x: &Value| x.as_i64().unwrap_or(0);
    let (map, st, score) = (&v["map"], &me["state"], &me["match_stats"]);
    let name = place(map["name"].as_str().unwrap_or_default());
    let (ct, t) = (n(&map["team_ct"]["score"]), n(&map["team_t"]["score"]));
    let terro = me["team"] == "T";
    let (us, them) = if terro { (t, ct) } else { (ct, t) };
    out.title = ss(tf!("{name} : {us} à {them}", "{name}: {us} to {them}"));
    out.text = ss(tf!("{}, manche {}. {}. Tu joues {}.", "{}, round {}. {}. You play {}.", mode(map["mode"].as_str().unwrap_or_default()), n(&map["round"]) + 1, phase(v), if terro { tr!("terroriste", "Terrorist") } else { tr!("antiterroriste", "Counter-Terrorist") }));
    let (k, d) = (n(&score["kills"]), n(&score["deaths"]));
    let kd = k as f64 / d.max(1) as f64;
    out.stats = ms(vec![
        stat(format!("{k} / {d} / {}", n(&score["assists"])), "K / D / A", 0),
        stat(crate::text::d2(kd), "K/D", crate::good(kd >= 1.0)),
        stat(n(&score["mvps"]).to_string(), "MVP", 0),
        stat(n(&score["score"]).to_string(), "Score", 0),
        stat(n(&st["round_kills"]).to_string(), tr!("Kills de la manche", "Round kills"), 0),
        stat(n(&st["health"]).to_string(), tr!("Vie", "Health"), 0),
        stat(n(&st["armor"]).to_string(), tr!("Armure", "Armor"), 0),
        stat(format!("{} $", fr(n(&st["money"]))), tr!("Argent", "Silver"), 0),
        stat(format!("{} $", fr(n(&st["equip_value"]))), tr!("Équipement", "Loadout"), 0),
    ]);
    let gear = n(&st["equip_value"]);
    let (seen, won) = by_purse(&games())[purse(gear)];
    if gear > 0 && seen >= 10 {
        let r = won as f64 / seen as f64;
        out.text = ss(tf!("{} Avec un équipement comme celui-ci, tu gagnes {} de tes manches.", "{} With a loadout like this one, you win {} of your rounds.", out.text, crate::text::pct0(r)));
    }
    let mut held: Vec<&Value> = me["weapons"].as_object().into_iter().flatten().map(|(_, w)| w).collect();
    held.sort_by_key(|w| (w["state"] != "active", w["ammo_clip"].is_null()));
    out.guns = ms(held.into_iter().map(|w| {
        let (id, used) = (w["name"].as_str().unwrap_or_default(), w["state"] == "active");
        let full = guns.as_array().into_iter().flatten().find(|g| g["id"].as_str().and_then(|x| x.strip_prefix("base_weapon-")) == Some(id));
        let bars = w["ammo_clip"].as_i64().map(|c| {
            let max = w["ammo_clip_max"].as_i64().unwrap_or(c).max(1);
            vec![JeuxBar { label: ss(tr!("Chargeur", "Magazine")), value: ss(format!("{c} / {}", n(&w["ammo_reserve"]))), part: (c as f32 / max as f32).clamp(0.0, 1.0) }]
        });
        JeuxGun {
            image: ss(full.and_then(|g| g["image"].as_str()).unwrap_or_default()),
            name: ss(pretty(id)),
            ammo: ss(if used { tr!("En main", "In hand") } else { "" }),
            color: if used { slint::Color::from_rgb_u8(0x5f, 0xd4, 0xa8) } else { slint::Color::from_rgb_u8(0xde, 0x9b, 0x35) },
            bars: ms(bars.unwrap_or_default()),
            ..Default::default()
        }
    }).collect());
}

fn refresh(a: &mut App) {
    if a.page() == "c-stats" {
        crate::jeux_stats::render(a);
    } else {
        crate::page_jeux::render(a);
    }
}

pub fn link(a: &mut App) {
    let done = match folder() {
        Some(_) if crate::net::readonly() && std::env::var("KAIRO_CS2_DIR").is_err() => return,
        Some(d) => std::fs::write(d.join(FILE), config(&format!("{:016x}", std::hash::RandomState::new().build_hasher().finish()))),
        None => return,
    };
    if let Err(e) = done {
        a.toast(tr!("Impossible d'écrire dans le dossier du jeu", "Can't write to the game folder"));
        a.jeux.fail(tf!("Impossible d'écrire dans le dossier du jeu : {e}", "Can't write to the game folder: {e}"));
        return refresh(a);
    }
    listen();
    refresh(a);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_gives_mode_map_and_own_side_first() {
        let v = serde_json::json!({"map": {"mode": "premier", "name": "de_mirage", "phase": "live", "team_ct": {"score": 9}, "team_t": {"score": 11}}});
        let me = serde_json::json!({"team": "T", "match_stats": {"kills": 14, "deaths": 10, "assists": 3}});
        assert_eq!(brief_of(&v, &me), Some(Brief { mode: "Premier".into(), map: "Mirage".into(), score: "11–9 · 14/10/3".into() }));
        assert_eq!(brief_of(&serde_json::json!({}), &me), None);
    }
    use serde_json::json;

    #[test]
    fn only_the_current_token_is_trusted() {
        let v = json!({"auth": {"token": "neuf"}});
        assert!(trusted(&v, token(&config("neuf")).as_deref()));
        assert!(!trusted(&v, Some("ancien")) && !trusted(&v, None) && !trusted(&json!({}), Some("neuf")));
    }

    #[test]
    fn a_finished_game_is_kept_once() {
        let at = |phase: &str, round: i64, id: &str, kills: i64, heads: i64, weapon: &str| json!({"provider": {"steamid": "1"}, "map": {"name": "de_nuke", "mode": "premier", "phase": phase, "round": round, "team_ct": {"score": 13}, "team_t": {"score": 7}}, "player": {"steamid": id, "team": "CT", "match_stats": {"kills": kills, "deaths": 4}, "state": {"round_killhs": heads}, "weapons": {"w": {"name": weapon, "state": "active"}}}});
        let mut t = None;
        assert!(track(&mut t, &at("warmup", 0, "1", 9, 1, "weapon_awp"), 5).is_none() && t.is_none());
        for v in [at("live", 0, "1", 0, 0, "weapon_ak47"), at("live", 0, "1", 2, 1, "weapon_ak47"), at("live", 1, "1", 2, 0, "weapon_awp"), at("live", 1, "1", 3, 1, "weapon_awp"), at("live", 1, "2", 30, 5, "weapon_awp")] {
            assert!(track(&mut t, &v, 10).is_none());
        }
        let p = track(&mut t, &at("gameover", 20, "2", 30, 5, "weapon_awp"), 99).unwrap();
        assert_eq!((p.us, p.them, p.kills, p.heads, p.start, p.weapons["weapon_ak47"], p.weapons["weapon_awp"]), (13, 7, 3, Some(2), 10, 2, 1));
        let mut all = vec![];
        assert!(add(&mut all, p.clone()) && !add(&mut all, Played { end: 120, ..p }) && all.len() == 1);
        track(&mut t, &at("live", 0, "1", 6, 0, "weapon_awp"), 200);
        assert_eq!(track(&mut t, &at("gameover", 20, "1", 6, 0, "weapon_awp"), 300).unwrap().heads, None);
        assert_eq!((place("de_dust2"), place("workshop/12/de_aim_map")), ("Dust2".into(), "Aim_map".into()));
    }

    #[test]
    fn rounds_remember_the_loadout() {
        let at = |phase: &str, ct: i64, t: i64, gear: i64, map: &str| json!({"provider": {"steamid": "1"}, "map": {"name": "de_nuke", "mode": "premier", "phase": map, "round": ct + t, "team_ct": {"score": ct}, "team_t": {"score": t}}, "round": {"phase": phase}, "player": {"steamid": "1", "team": "CT", "match_stats": {"kills": 0}, "state": {"equip_value": gear}}});
        let mut t = None;
        for v in [at("freezetime", 0, 0, 200, "live"), at("live", 0, 0, 1000, "live"), at("live", 0, 0, 300, "live"), at("over", 1, 0, 300, "live"), at("live", 1, 0, 5000, "live"), at("over", 1, 1, 200, "live")] {
            assert!(track(&mut t, &v, 10).is_none());
        }
        let p = track(&mut t, &at("over", 1, 1, 200, "gameover"), 99).unwrap();
        assert_eq!(p.rounds, [(1000, true), (5000, false)]);
        assert_eq!(by_purse(&[p.clone()]), [(1, 1), (0, 0), (1, 0)]);
        assert!(economy(&[p.clone()]).is_none());
        let many = Played { rounds: vec![(2000, true); 6], ..p };
        assert!(economy(&[many]).is_some());
    }

    #[test]
    fn game_state_is_read_and_shown() {
        assert_eq!(token(&config("abc")), Some("abc".into()));
        assert_eq!(libraries("\"path\"\t\t\"D:\\\\Jeux\""), ["D:/Jeux"]);
        let v = json!({"provider": {"steamid": "1"}, "map": {"name": "de_dust2", "mode": "competitive", "round": 9, "team_ct": {"score": 3}, "team_t": {"score": 6}}, "round": {"phase": "live", "bomb": "planted"}, "player": {"steamid": "1", "team": "T", "match_stats": {"kills": 12, "deaths": 6}, "state": {"money": 4150}, "weapons": {"weapon_0": {"name": "weapon_ak47", "state": "active", "ammo_clip": 30, "ammo_reserve": 90}}}});
        let raw = v.to_string();
        let post = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n{raw}", raw.len());
        assert_eq!(body(&mut post.as_bytes()), Some(v.clone()));
        assert_eq!(body(&mut &b"POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n"[..]), None);
        keep(v.clone());
        let mut seen = v.clone();
        seen["player"] = json!({"steamid": "2", "match_stats": {"kills": 1}});
        keep(seen);
        let (_, now, me) = LAST.lock().unwrap().clone().unwrap();
        let mut out = JeuxData::default();
        fill(&mut out, &now, &me, &json!([{"id": "base_weapon-weapon_ak47", "image": "https://x.test/ak"}]));
        assert_eq!(out.title, "Dust2 : 6 à 3");
        assert!(out.text.contains("manche 10. Bombe posée. Tu joues terroriste"));
        use slint::Model;
        assert_eq!(out.stats.row_data(0).unwrap().value, "12 / 6 / 0");
        let gun = out.guns.row_data(0).unwrap();
        assert_eq!((gun.name.as_str(), gun.image.as_str(), gun.ammo.as_str()), ("AK-47", "https://x.test/ak", "En main"));
    }

    #[test]
    fn premier_maps_ranks_pick_and_ban() {
        use slint::Model;
        let g = |map: &str, us: i64, them: i64| Played { map: map.into(), us, them, ..Default::default() };
        let l = premier_maps(&[g("de_mirage", 13, 5), g("de_mirage", 13, 9), g("de_inferno", 4, 13), g("de_inferno", 8, 13), g("de_nuke", 13, 1)]).unwrap();
        let rows: Vec<(String, String)> = l.lines.iter().map(|x| (x.title.to_string(), x.note.to_string())).collect();
        assert_eq!(rows, [("Mirage".to_string(), "À jouer".to_string()), ("Inferno".to_string(), "À bannir".to_string())]);
    }

    #[test]
    fn vac_and_coaching_cards() {
        use slint::Model;
        let v = json!({"players": [{"SteamId": "76561198000000001", "VACBanned": true, "NumberOfGameBans": 0, "DaysSinceLastBan": 12}, {"SteamId": "76561198000000002", "VACBanned": false, "NumberOfGameBans": 0}]});
        let vac = vac_summary(&v).unwrap();
        assert_eq!(vac.lines.row_count(), 1);
        assert_eq!(vac.lines.row_data(0).unwrap().value.as_str(), "VAC");
        let mut weapons = BTreeMap::new();
        weapons.insert("weapon_ak47".into(), 14);
        let c = coaching(&[Played { kills: 20, deaths: 19, heads: Some(6), weapons, ..Default::default() }]).unwrap();
        assert_eq!(c.lines.row_count(), 3);
        assert_eq!(c.lines.row_data(2).unwrap().value.as_str(), "AK-47");
    }
}
