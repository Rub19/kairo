use crate::annee::Past;
use crate::lang::Tr;
use crate::cs2::{mode as cs_mode, place, pretty, Played};
use crate::text::{ago, d1, d2, fr, now_ms, pct0, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, stat, store, App, GsData, GsGame, GsLine, GsList, GsMode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const DL: &str = "https://api.deadlock-api.com/v1";
const RELAY: &str = "https://kairo.ethone.dev/api/stats-";
const BASE_ID: i64 = 76_561_197_960_265_728;
const DAY: i64 = 86_400_000;

#[derive(Default)]
pub struct StatsState {
    game: String,
    data: HashMap<&'static str, Arc<Value>>,
    err: String,
    busy: bool,
    edit: bool,
    recent: bool,
    fn_span: String,
    plat: String,
    msg: String,
    seq: u64,
    who: Option<i64>,
    other: Option<Account>,
}

impl StatsState {
    fn account(&self) -> Account {
        self.other.clone().unwrap_or_else(|| account(&self.game))
    }

    fn me(&self) -> Option<i64> {
        match &self.other {
            Some(o) => o.name.parse().ok().filter(|_| ["cs2", "deadlock", "dota"].contains(&self.game.as_str())),
            None => crate::page_jeux::steam_id(),
        }
    }

    fn ready(&self) -> bool {
        self.other.is_some() || ready(&self.game)
    }

    fn route(&self) -> Option<String> {
        let (page, o) = (crate::joueurs::page(&self.game)?, self.other.as_ref()?);
        Some(if self.me().is_some() { format!("{page}/j:{}", o.name) } else { format!("{page}/j:{}:{}", o.plat, enc(&o.name)) })
    }
}

pub fn enc(x: &str) -> String {
    x.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn dec(x: &str) -> String {
    let b = x.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], x.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn platforms(game: &str) -> &'static [(&'static str, &'static str)] {
    guide(game).map_or(&[], |g| g.plats)
}

fn other(game: &str, x: &str) -> Account {
    match x.split_once(':') {
        Some((plat, name)) if !["cs2", "deadlock", "dota"].contains(&game) => Account { name: dec(name), plat: plat.into() },
        _ => Account { name: x.into(), plat: String::new() },
    }
}

pub fn show(a: &mut App, game: &str, arg: Option<String>) {
    match arg.as_deref().and_then(|x| x.strip_prefix("j:")) {
        Some(x) => open_as(a, game, None, Some(other(game, x))),
        None => open(a, game, arg.and_then(|x| x.parse().ok())),
    }
}

pub async fn steam_number(name: &str) -> Option<i64> {
    let xml = ask(address(&format!("https://steamcommunity.com/id/{name}"), &[("xml", "1")])?, None).await.ok()?;
    crate::dota::number_of(tag(&xml, "steamID64")?)
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Account {
    name: String,
    plat: String,
}

struct Guide {
    title: Tr,
    text: Tr,
    steps: [Tr; 3],
    link: &'static str,
    name: Tr,
    plats: &'static [(&'static str, &'static str)],
}

const STEAM: Guide = Guide {
    title: Tr("Tes vraies stats Counter-Strike", "Your real Counter-Strike stats"),
    text: Tr("Kairo lit déjà ces stats pour toi : aucune clé à saisir. Il lit tes kills, ta précision, tes armes et tes cartes depuis tes débuts.", "Kairo already reads these stats for you: no key needed. It reads your kills, accuracy, weapons and maps since you started."),
    steps: [Tr("Garde Steam ouvert sur ce PC.", "Keep Steam open on this PC."), Tr("Mets « Détails des jeux » en public dans ton profil Steam.", "Set \"Game details\" to public in your Steam profile."), Tr("Kairo charge tes stats CS2 et FACEIT automatiquement.", "Kairo loads your CS2 and FACEIT stats automatically.")],
    link: "",
    name: Tr("", ""),
    plats: &[],
};
const FORTNITE: Guide = Guide {
    title: Tr("Voir tes stats Fortnite", "See your Fortnite stats"),
    text: Tr("Écris ton pseudo Epic, c'est tout. Aucune clé à saisir : tes stats doivent seulement être publiques dans Fortnite.", "Type your Epic name, that's all. No key needed: your stats only need to be public in Fortnite."),
    steps: [Tr("Dans Fortnite, ouvre les paramètres de confidentialité du compte.", "In Fortnite, open the account privacy settings."), Tr("Rends tes stats de carrière publiques.", "Make your career stats public."), Tr("Écris ton pseudo Epic ici et valide.", "Type your Epic name here and confirm.")],
    link: "",
    name: Tr("Ton pseudo Epic", "Your Epic name"),
    plats: &[("epic", "Epic"), ("psn", "PlayStation"), ("xbl", "Xbox")],
};
const APEX: Guide = Guide {
    title: Tr("Voir ton rang et tes légendes", "See your rank and legends"),
    text: Tr("Écris ton pseudo EA, c'est tout. Aucune clé à saisir : les stats passent par le relais Kairo.", "Type your EA name, that's all. No key needed: stats go through the Kairo relay."),
    steps: [Tr("Écris ton pseudo EA, même si tu joues sur Steam.", "Type your EA name, even if you play on Steam."), Tr("Choisis ta plateforme.", "Pick your platform."), Tr("Valide pour charger ton rang et tes légendes.", "Confirm to load your rank and legends.")],
    link: "",
    name: Tr("Ton pseudo EA", "Your EA name"),
    plats: &[("PC", "PC"), ("PS4", "PlayStation"), ("X1", "Xbox")],
};
const RIVALS: Guide = Guide {
    title: Tr("Voir ton rang et tes héros", "See your rank and heroes"),
    text: Tr("Écris ton pseudo, c'est tout. Les stats viennent de rivalstracker.com.", "Type your name, that's all. The stats come from rivalstracker.com."),
    steps: [Tr("Écris ton pseudo ou ton numéro de joueur.", "Type your name or your player number."), Tr("Ton profil doit être public dans le jeu.", "Your profile must be public in the game."), Tr("Kairo montre ton rang, tes héros et tes dernières parties.", "Kairo shows your rank, your heroes and your latest games.")],
    link: "",
    name: Tr("Ton pseudo ou ton numéro de joueur", "Your name or player number"),
    plats: &[],
};

const PUBG: Guide = Guide {
    title: Tr("Voir tes stats PUBG", "See your PUBG stats"),
    text: Tr("Écris ton pseudo PUBG, c'est tout. Les stats sont les données officielles du jeu.", "Type your PUBG name, that's all. The stats are the game's official data."),
    steps: [Tr("Écris ton pseudo exactement comme dans le jeu, avec les majuscules.", "Type your name exactly as in the game, with capital letters."), Tr("Choisis ta plateforme.", "Pick your platform."), Tr("Kairo montre ton rang, tes modes et tes dernières parties.", "Kairo shows your rank, your modes and your latest games.")],
    link: "",
    name: Tr("Ton pseudo PUBG", "Your PUBG name"),
    plats: &[("steam", "Steam"), ("psn", "PlayStation"), ("xbox", "Xbox")],
};

const DOTA: Guide = Guide {
    title: Tr("Voir les stats d'un joueur Dota 2", "See a Dota 2 player's stats"),
    text: Tr("Sans rien écrire, Kairo prend le compte Steam de ce PC. Écris un pseudo pour chercher un autre joueur. Les stats viennent d'OpenDota.", "If you leave this empty, Kairo uses this PC's Steam account. Type a name to look for another player. The stats come from OpenDota."),
    steps: [Tr("Écris un pseudo Steam, un numéro d'ami Dota ou le lien d'un profil Steam.", "Type a Steam name, a Dota friend ID or a Steam profile link."), Tr("Si plusieurs joueurs ont ce pseudo, choisis le bon dans la liste.", "If several players share that name, pick the right one from the list."), Tr("Dans Dota 2, coche « Rendre disponibles les données des matchs publics » : sinon tes parties restent cachées.", "In Dota 2, turn on \"Expose Public Match Data\": otherwise your games stay hidden.")],
    link: "",
    name: Tr("Pseudo, numéro d'ami ou lien Steam", "Name, friend ID or Steam link"),
    plats: &[],
};

fn dota_target(who: Option<i64>, acc: &Account, me: Option<i64>) -> Option<i64> {
    who.or_else(|| crate::dota::number_of(&acc.name)).or_else(|| crate::dota::number_of(&acc.plat)).or(me.filter(|_| acc.name.is_empty()))
}

const TETRIO: Guide = Guide {
    title: Tr("Voir ton rang TETR.IO", "See your TETR.IO rank"),
    text: Tr("Écris ton pseudo TETR.IO, c'est tout. Ces données sont publiques.", "Type your TETR.IO name, that's all. This data is public."),
    steps: [Tr("Écris ton pseudo exact.", "Type your exact name."), Tr("Joue en Tetra League pour avoir un rang.", "Play Tetra League to get a rank."), Tr("Kairo montre ton rang, tes records et tes derniers duels.", "Kairo shows your rank, your records and your latest duels.")],
    link: "",
    name: Tr("Ton pseudo TETR.IO", "Your TETR.IO name"),
    plats: &[],
};

const CHESS: Guide = Guide {
    title: Tr("Voir ton classement d'échecs", "See your chess rating"),
    text: Tr("Écris ton pseudo Chess.com ou Lichess, c'est tout. Ces données sont publiques.", "Type your Chess.com or Lichess name, that's all. This data is public."),
    steps: [Tr("Choisis ton site.", "Pick your site."), Tr("Écris ton pseudo.", "Type your name."), Tr("Kairo montre ton classement, tes cadences et tes dernières parties.", "Kairo shows your rating, your time controls and your latest games.")],
    link: "",
    name: Tr("Ton pseudo", "Your name"),
    plats: &[("chesscom", "Chess.com"), ("lichess", "Lichess")],
};

const WOT: Guide = Guide {
    title: Tr("Voir tes stats World of Tanks", "See your World of Tanks stats"),
    text: Tr("Écris ton pseudo Wargaming, c'est tout. Aucune clé à saisir : les stats passent par le relais Kairo.", "Type your Wargaming nickname, that's all. No key needed: stats go through the Kairo relay."),
    steps: [Tr("Choisis ta région (Europe, Amérique du Nord ou Asie).", "Pick your region (Europe, North America or Asia)."), Tr("Écris ton pseudo exact.", "Type your exact nickname."), Tr("Kairo montre ta note, ton winrate et tes chars les plus joués.", "Kairo shows your rating, win rate and most played tanks.")],
    link: "",
    name: Tr("Ton pseudo World of Tanks", "Your World of Tanks nickname"),
    plats: &[("eu", "Europe"), ("na", "Amérique du Nord"), ("asia", "Asie")],
};

const OSU: Guide = Guide {
    title: Tr("Voir tes stats osu!", "See your osu! stats"),
    text: Tr("Écris ton pseudo osu!, c'est tout. Aucune clé à saisir : les stats passent par le relais Kairo.", "Type your osu! username, that's all. No key needed: stats go through the Kairo relay."),
    steps: [Tr("Choisis ton mode (osu!, taiko, catch ou mania).", "Pick your mode (osu!, taiko, catch or mania)."), Tr("Écris ton pseudo exact.", "Type your exact username."), Tr("Kairo montre ton rang, tes PP, ta précision et tes meilleurs scores.", "Kairo shows your rank, PP, accuracy and top plays.")],
    link: "",
    name: Tr("Ton pseudo osu!", "Your osu! username"),
    plats: &[("osu", "osu!"), ("taiko", "taiko"), ("fruits", "catch"), ("mania", "mania")],
};

const WOW: Guide = Guide {
    title: Tr("Voir un profil Battle.net", "See a Battle.net profile"),
    text: Tr("Écris ton royaume et ton personnage, c'est tout. Les données viennent de Blizzard.", "Type your realm and your character, that's all. Data comes from Blizzard."),
    steps: [Tr("Choisis ta région (EU, US, KR ou TW).", "Pick your region (EU, US, KR or TW)."), Tr("Écris Royaume-Personnage, par exemple Hyjal-Thrall.", "Type Realm-Character, such as Hyjal-Thrall."), Tr("Autres jeux : sc2:1:numéro, d3:Tag#1234 ou hs:nom de carte.", "Other games: sc2:1:number, d3:Tag#1234 or hs:card name.")],
    link: "",
    name: Tr("Royaume-Personnage", "Realm-Character"),
    plats: &[("eu", "Europe"), ("us", "US"), ("kr", "KR"), ("tw", "TW")],
};

const MINECRAFT: Guide = Guide {
    title: Tr("Voir un profil Minecraft", "See a Minecraft profile"),
    text: Tr("Écris ton pseudo Minecraft (Java). Aucune clé à saisir : Kairo lit ton profil public, tes tiers PvP et tes mondes sur ce PC.", "Type your Minecraft (Java) username. No key needed: Kairo reads your public profile, your PvP tiers and your worlds on this PC."),
    steps: [Tr("Écris ton pseudo Minecraft exact.", "Type your exact Minecraft username."), Tr("Kairo montre tes tiers et ta place sur mctiers.net.", "Kairo shows your tiers and your place on mctiers.net."), Tr("Ton temps de jeu, tes blocs et tes morts viennent de tes mondes solo.", "Your play time, blocks and deaths come from your single-player worlds.")],
    link: "",
    name: Tr("Ton pseudo Minecraft", "Your Minecraft username"),
    plats: &[],
};

fn guide(game: &str) -> Option<&'static Guide> {
    match game {
        "echecs" => Some(&CHESS),
        "tetrio" => Some(&TETRIO),
        "dota" => Some(&DOTA),
        "pubg" => Some(&PUBG),
        "wot" => Some(&WOT),
        "osu" => Some(&OSU),
        "wow" => Some(&WOW),
        "minecraft" => Some(&MINECRAFT),
        "cs2" => Some(&STEAM),
        "fortnite" => Some(&FORTNITE),
        "apex" => Some(&APEX),
        "rivals" => Some(&RIVALS),
        _ => None,
    }
}

fn key_slot(game: &str) -> String {
    format!("rw-cle-{}", if game == "cs2" { "steam" } else { game })
}

fn account_slot(game: &str) -> String {
    format!("rw-joueur-{game}")
}

fn key_of(game: &str) -> Option<String> {
    store::get(&key_slot(game)).filter(|k| !k.is_empty())
}

fn account(game: &str) -> Account {
    store::load(&account_slot(game)).unwrap_or_default()
}

fn ready(game: &str) -> bool {
    if game == "dota" && crate::page_jeux::steam_id().is_some() {
        return true;
    }
    match guide(game) {
        Some(g) => g.name.is_empty() || !account(game).name.is_empty(),
        None => true,
    }
}

fn masked(key: &str) -> String {
    let n = key.chars().count();
    if n < 12 {
        return "••••".into();
    }
    format!("••••{}", key.chars().skip(n - 4).collect::<String>())
}

fn valid_key(key: &str) -> bool {
    (8..=200).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}

#[derive(Clone)]
enum Job {
    Keep(String),
    Json(reqwest::Url, Option<(&'static str, String)>),
    Profile(i64),
    Badges(i64, &'static str),
    Heroes,
    Chess(String, String),
    Pubg(String, String),
    Rivals(String),
}

struct Source {
    key: &'static str,
    disk: String,
    job: Job,
    must: bool,
}

fn address(base: &str, query: &[(&str, &str)]) -> Option<reqwest::Url> {
    reqwest::Url::parse_with_params(base, query).ok()
}

fn sources(st: &StatsState) -> Vec<Source> {
    let game = st.game.as_str();
    let me = st.me();
    let mut out = vec![];
    let keep = |key, url: String| Source { key, disk: format!("json:{url}"), job: Job::Keep(url), must: false };
    let mut json = |key: &'static str, disk: String, url: Option<reqwest::Url>, head: Option<(&'static str, String)>, must: bool| {
        if let Some(url) = url {
            out.push(Source { key, disk, job: Job::Json(url, head), must });
        }
    };
    let key = key_of(game).filter(|_| st.ready());
    let acc = st.account();
    match (game, me, &key) {
        ("echecs", _, _) if st.ready() => out.push(Source { key: "joueur", disk: format!("stats:echecs:{}:{}", acc.plat, acc.name), job: Job::Chess(acc.plat.clone(), acc.name.trim().to_string()), must: true }),
        ("pubg", _, _) if st.ready() => out.push(Source { key: "joueur", disk: format!("stats:pubg:{}:{}", acc.plat, acc.name), job: Job::Pubg(acc.name.clone(), acc.plat.clone()), must: true }),
        ("wot", _, _) if st.ready() && crate::wot::valid(acc.name.trim()) => {
            json("joueur", format!("stats:wot:{}:{}", acc.plat, acc.name), address(&format!("{RELAY}wot"), &[("name", acc.name.trim()), ("region", acc.plat.as_str())]), None, true);
        }
        ("osu", _, _) if st.ready() && crate::osu::valid(acc.name.trim()) => {
            json("joueur", format!("stats:osu:{}:{}", acc.plat, acc.name), address(&format!("{RELAY}osu"), &[("name", acc.name.trim()), ("mode", acc.plat.as_str())]), None, true);
        }
        ("wow", _, _) if st.ready() => {
            match crate::wow::parse_target(&acc.name) {
                Some(crate::wow::Target::Wow(realm, name)) => {
                    json("joueur", format!("stats:wow:{}:{realm}:{name}:{}", acc.plat, crate::lang::full()), address(&format!("{RELAY}bnet"), &[("game", "wow"), ("lang", if crate::lang::en() { "en" } else { "fr" }), ("region", acc.plat.as_str()), ("realm", realm.as_str()), ("name", name.as_str())]), None, true);
                }
                Some(crate::wow::Target::Sc2(realm, id)) => {
                    json("joueur", format!("stats:sc2:{}:{realm}:{id}", acc.plat), address(&format!("{RELAY}bnet"), &[("game", "sc2"), ("region", acc.plat.as_str()), ("realm", realm.as_str()), ("name", id.as_str())]), None, true);
                }
                Some(crate::wow::Target::D3(tag)) => {
                    json("joueur", format!("stats:d3:{}:{tag}", acc.plat), address(&format!("{RELAY}bnet"), &[("game", "d3"), ("region", acc.plat.as_str()), ("name", tag.as_str())]), None, true);
                }
                Some(crate::wow::Target::Hs(q)) => {
                    json("joueur", format!("stats:hs:{}:{q}", acc.plat), address(&format!("{RELAY}bnet"), &[("game", "hs"), ("region", acc.plat.as_str()), ("name", q.as_str())]), None, true);
                }
                None => {}
            }
        }
        ("minecraft", _, _) => {
            let name = acc.name.trim();
            if crate::minecraft::valid(name) {
                json("joueur", format!("stats:mc:{name}"), address(&format!("{}/{}", crate::minecraft::API, enc(name)), &[]), None, false);
                json("tiers", format!("stats:mctiers:{name}"), address(&format!("{}/profile/by-name/{}", crate::minecraft::TIERS, enc(name)), &[]), None, false);
                json("sous", format!("stats:subtiers:{name}"), address(&format!("{}/profile/by-name/{}", crate::minecraft::SUB, enc(name)), &[]), None, false);
            }
            out.push(keep("versions", crate::minecraft::VERSIONS.to_string()));
        }
        ("deadlock", Some(id), _) => {
            let who = id.to_string();
            json("moi", format!("stats:dl:moi:{id}"), address(&format!("{DL}/players/steam"), &[("account_ids", who.as_str())]), None, false);
            json("rang", format!("stats:dl:rang:{id}"), address(&format!("{DL}/players/{id}/rank"), &[]), None, false);
            json("parties", format!("stats:dl:parties:{id}"), address(&format!("{DL}/players/{id}/match-history"), &[]), None, true);
            json("precision", format!("stats:dl:heros:{id}"), address(&format!("{DL}/players/hero-stats"), &[("account_ids", who.as_str())]), None, false);
            out.push(keep("heros", format!("{DL}/assets/heroes?language={}&only_active=true", crate::lang::full())));
            out.push(keep("rangs", format!("{DL}/assets/ranks?language={}", crate::lang::full())));
        }
        ("tetrio", _, _) if st.ready() => {
            let name = acc.name.trim().to_lowercase();
            let base = if crate::tetrio::valid(&name) { format!("{}/{name}", crate::tetrio::API) } else { format!("{}/-", crate::tetrio::API) };
            for (key, path, must) in [("joueur", "", true), ("ligue", "/summaries/league", true), ("sprint", "/summaries/40l", false), ("blitz", "/summaries/blitz", false), ("zenith", "/summaries/zenith", false), ("parties", "/records/league/recent?limit=20", false)] {
                json(key, format!("stats:tetrio:{key}:{name}"), address(&format!("{base}{path}"), &[]), None, must);
            }
        }
        ("dota", _, _) => {
            use crate::dota::API;
            if let Some(id) = dota_target(st.who, &acc, me) {
                let base = format!("{API}/players/{id}");
                let (span, query): (&str, Vec<(&str, &str)>) = if st.recent { ("30", vec![("significant", "0"), ("date", "30")]) } else { ("", vec![("significant", "0")]) };
                json("joueur", format!("stats:dota:joueur:{id}"), address(&base, &[]), None, true);
                let mut fields = vec![("limit", "20"), ("significant", "0")];
                fields.extend(["hero_id", "player_slot", "radiant_win", "game_mode", "kills", "deaths", "assists", "duration", "start_time", "item_0", "item_1", "item_2", "item_3", "item_4", "item_5"].map(|f| ("project", f)));
                json("parties", format!("stats:dota:liste:{id}"), address(&format!("{base}/matches"), &fields), None, false);
                for (key, path) in [("bilan", "wl"), ("miens", "heroes"), ("totaux", "totals"), ("modes", "counts")] {
                    json(key, format!("stats:dota:{key}:{id}:{span}"), address(&format!("{base}/{path}"), &query), None, key == "bilan");
                }
                out.push(keep("heros", format!("{API}/heroStats")));
                out.push(keep("objets", format!("{API}/constants/items")));
            } else if !acc.name.is_empty() {
                json("recherche", format!("stats:dota:recherche:{}", acc.name), address(&format!("{API}/search"), &[("q", acc.name.as_str())]), None, true);
            }
        }
        ("fortnite", _, Some(k)) => {
            let (win, start, end) = fn_window(&st.fn_span);
            let mut q = vec![("name", acc.name.as_str()), ("accountType", acc.plat.as_str()), ("timeWindow", win)];
            if let (Some(s), Some(e)) = (start.as_deref(), end.as_deref()) {
                q.extend([("startTime", s), ("endTime", e)]);
            }
            json("joueur", format!("stats:fn3:{}:{}:{win}:{}:{}", acc.plat, acc.name, start.as_deref().unwrap_or(""), end.as_deref().unwrap_or("")), address("https://fortnite-api.com/beta/stats/br/v3", &q), Some(("Authorization", k.clone())), true);
        }
        ("fortnite", _, None) if st.ready() => {
            let (win, start, end) = fn_window(&st.fn_span);
            let mut q = vec![("name", acc.name.as_str()), ("plat", acc.plat.as_str()), ("span", win)];
            if let (Some(s), Some(e)) = (start.as_deref(), end.as_deref()) {
                q.extend([("start", s), ("end", e)]);
            }
            json("joueur", format!("stats:fn3:{}:{}:{win}:{}:{}", acc.plat, acc.name, start.as_deref().unwrap_or(""), end.as_deref().unwrap_or("")), address(&format!("{RELAY}fortnite-v3"), &q), None, true);
        }
        ("apex", _, None) if st.ready() => json("joueur", format!("stats:apex:{}:{}", acc.plat, acc.name), address(&format!("{RELAY}apex"), &[("name", acc.name.as_str()), ("plat", acc.plat.as_str())]), None, true),
        ("rivals", _, _) if st.ready() => {
            out.push(Source { key: "joueur", disk: format!("stats:rivals:{}", acc.name), job: Job::Rivals(acc.name.clone()), must: true });
            out.push(Source { key: "heros", disk: "json:plus:rivals".into(), job: Job::Heroes, must: false });
        }
        ("cs2", Some(id), None) => {
            let who = (id + BASE_ID).to_string();
            for part in ["joueur", "heures"] {
                json(part, format!("stats:{}:{id}", if part == "joueur" { "cs2" } else { part }), address(&format!("{RELAY}cs2"), &[("id", who.as_str()), ("part", part)]), None, part == "joueur");
            }
        }
        ("apex", _, Some(k)) => json("joueur", format!("stats:apex:{}:{}", acc.plat, acc.name), address("https://api.apexlegendsstatus.com/bridge", &[("player", acc.name.as_str()), ("platform", acc.plat.as_str())]), Some(("Authorization", k.clone())), true),
        ("cs2", Some(id), Some(k)) => {
            let who = (id + BASE_ID).to_string();
            json("joueur", format!("stats:cs2:{id}"), address("https://api.steampowered.com/ISteamUserStats/GetUserStatsForGame/v2/", &[("appid", "730"), ("steamid", who.as_str())]), Some(("x-webapi-key", k.clone())), true);
            json("heures", format!("stats:heures:{id}"), address("https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/", &[("steamid", who.as_str()), ("include_played_free_games", "1")]), Some(("x-webapi-key", k.clone())), false);
        }
        _ => {}
    }
    if let Some(id) = me.filter(|_| game == "cs2") {
        if let Some(url) = address(&format!("{RELAY}faceit"), &[("id", (id + BASE_ID).to_string().as_str())]) {
            out.push(Source { key: "faceit", disk: format!("stats:faceit:{id}"), job: Job::Json(url, None), must: false });
        }
        let seen = crate::cs2::seen_steam();
        if !seen.is_empty() {
            let joined = seen.join(",");
            if let Some(url) = address("https://kairo.ethone.dev/api/steam-bans", &[("ids", joined.as_str())]) {
                out.push(Source { key: "bans", disk: format!("stats:cs2bans:{id}"), job: Job::Json(url, None), must: false });
            }
        }
    }
    if let Some(id) = me.filter(|_| ["cs2", "apex", "rivals"].contains(&game)) {
        out.push(Source { key: "steam", disk: format!("stats:steam:{id}"), job: Job::Profile(id), must: false });
        if game != "cs2" {
            let app = if game == "apex" { "1172470" } else { "2767030" };
            out.push(Source { key: "succes", disk: format!("stats:succes:{app}:{id}"), job: Job::Badges(id, app), must: false });
        } else {
            out.push(keep("armes", "https://raw.githubusercontent.com/ByMykel/CSGO-API/main/public/api/en/base_weapons.json".into()));
        }
    }
    out
}

pub fn client() -> &'static reqwest::Client {
    static WEB: OnceLock<reqwest::Client> = OnceLock::new();
    WEB.get_or_init(|| reqwest::Client::builder().user_agent("Kairo").redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(6)).timeout(Duration::from_secs(25)).build().unwrap_or_default())
}

pub async fn ask(url: reqwest::Url, head: Option<(&'static str, String)>) -> Result<String, String> {
    let from = url.origin().ascii_serialization();
    let mut req = client().get(url);
    if let Some((name, value)) = head {
        req = req.header(name, value);
    }
    let res = req.send().await.map_err(|_| {
        crate::etat::note(&from, false);
        "réseau".to_string()
    })?;
    let status = res.status();
    crate::etat::note(&from, crate::etat::works(status.as_u16()));
    if !status.is_success() {
        return Err(status.as_u16().to_string());
    }
    res.text().await.map_err(|_| "réseau".to_string())
}

async fn run(job: Job) -> Result<Value, String> {
    let bad = || "format".to_string();
    match job {
        Job::Keep(url) => crate::net::json_url(&url).await,
        Job::Chess(site, name) => {
            use crate::echecs;
            if !echecs::valid(&name) {
                return Err("404".into());
            }
            let page = |url: String, head| async move { ask(address(&url, &[]).ok_or_else(bad)?, head).await };
            let read = |t: String| serde_json::from_str::<Value>(&t).map_err(|_| bad());
            if site == "lichess" {
                let user = read(page(format!("https://lichess.org/api/user/{name}"), None).await?)?;
                let games = match address(&format!("https://lichess.org/api/games/user/{name}"), &[("max", "20"), ("moves", "true"), ("opening", "true")]) {
                    Some(u) => ask(u, Some(("accept", "application/x-ndjson".into()))).await.unwrap_or_default(),
                    None => String::new(),
                };
                return Ok(echecs::lichess(&user, &games));
            }
            let base = format!("https://api.chess.com/pub/player/{}", name.to_lowercase());
            let player = read(page(base.clone(), None).await?)?;
            let stats = read(page(format!("{base}/stats"), None).await?)?;
            let list = page(format!("{base}/games/archives"), None).await.ok().and_then(|t| read(t).ok()).unwrap_or_default();
            let mut months = vec![];
            for url in list["archives"].as_array().into_iter().flatten().rev().filter_map(Value::as_str).filter(|u| u.starts_with("https://api.chess.com/pub/player/")).take(2) {
                if let Some(m) = page(url.to_string(), None).await.ok().and_then(|t| read(t).ok()) {
                    months.push(m);
                }
                if months.iter().map(|m| m["games"].as_array().map_or(0, Vec::len)).sum::<usize>() >= 20 {
                    break;
                }
            }
            Ok(echecs::chesscom(&player, &stats, &months))
        }
        Job::Pubg(name, plat) => crate::pubg::load(&name, &plat).await,
        Job::Rivals(name) => {
            let relay = match address(&format!("{RELAY}rivals"), &[("name", name.as_str())]) {
                Some(u) => ask(u, None).await.and_then(|t| serde_json::from_str(&t).map_err(|_| bad())),
                None => Err(bad()),
            };
            match relay {
                Err(e) if passing(&e) => crate::rivals::load(&name).await,
                r => r,
            }
        }
        Job::Heroes => crate::jeux_plus::load("rivals").await,
        Job::Json(url, head) => {
            let mut v: Value = serde_json::from_str(&ask(url, head).await?).map_err(|_| bad())?;
            if let Some(o) = v.as_object_mut().filter(|o| o.contains_key("discord_id")) {
                o.retain(|k, _| k != "discord_id" && k != "tests");
            }
            if v["Error"].is_string() { Err("404".into()) } else { Ok(v) }
        }
        Job::Profile(id) => {
            let url = address(&format!("https://steamcommunity.com/profiles/{}", id + BASE_ID), &[("xml", "1")]).ok_or_else(bad)?;
            steam_profile(&ask(url, None).await?).ok_or_else(bad)
        }
        Job::Badges(id, app) => {
            let url = address(&format!("https://steamcommunity.com/profiles/{}/stats/{app}", id + BASE_ID), &[("xml", "1")]).ok_or_else(bad)?;
            steam_badges(&ask(url, None).await?).ok_or_else(bad)
        }
    }
}

fn passing(e: &str) -> bool {
    matches!(e.split(' ').next().unwrap_or_default(), "500" | "502" | "503" | "504" | "520" | "522" | "524")
}

fn explain(game: &str, e: &str) -> String {
    match e.split(' ').next().unwrap_or_default() {
        "401" => tr!("Le service des stats a refusé l'accès. Réessaie plus tard.", "The stats service refused access. Try again later.").into(),
        "403" if game == "fortnite" => tr!("Tes stats Fortnite sont privées. Dans le jeu, ouvre les paramètres de confidentialité du compte et rends tes stats de carrière publiques.", "Your Fortnite stats are private. In the game, open the account privacy settings and make your career stats public.").into(),
        "403" if game == "cs2" => tr!("Steam refuse l'accès. Mets « Détails des jeux » en public dans la confidentialité de ton profil Steam.", "Steam refused access. Set \"Game details\" to public in your Steam profile privacy settings.").into(),
        "403" => tr!("Le site des stats refuse l'accès. Vérifie que ton profil est bien public.", "The stats site refused access. Check that your profile is public.").into(),
        "404" if game == "pubg" => tr!("Joueur introuvable. Écris ton pseudo avec les mêmes majuscules que dans le jeu, et vérifie ta plateforme.", "Player not found. Type your name with the same capital letters as in the game, and check your platform.").into(),
        "404" => tr!("Joueur introuvable. Vérifie ton pseudo et ta plateforme.", "Player not found. Check your name and platform.").into(),
        "501" if game == "pubg" => tr!("PUBG n'est pas encore ouvert sur le site Kairo. Réessaie plus tard.", "PUBG isn't available on the Kairo site yet. Try again later.").into(),
        "501" => tr!("Ces stats ne sont pas encore disponibles sur le serveur Kairo. Réessaie plus tard.", "These stats aren't available on the Kairo server yet. Try again later.").into(),
        "429" => tr!("Trop de demandes d'un coup. Attends une minute, puis réessaie.", "Too many requests at once. Wait a minute, then try again.").into(),
        "format" => tr!("Le site a répondu quelque chose d'inattendu. Réessaie plus tard.", "The site returned something unexpected. Try again later.").into(),
        "502" if game == "rivals" => tr!("RivalsTracker refuse les demandes de Kairo en ce moment. Ce n'est pas ton pseudo : réessaie plus tard.", "RivalsTracker is refusing Kairo's requests right now. It's not your name: try again later.").into(),
        c if c.len() == 3 && c.starts_with('5') => tr!("Le site des stats est en panne. Réessaie plus tard.", "The stats site is down. Try again later.").into(),
        "réseau" => tr!("Pas de réseau, ou le site ne répond pas.", "No network, or the site isn't responding.").into(),
        _ => tr!("Le chargement a échoué. Réessaie plus tard.", "Loading failed. Try again later.").into(),
    }
}

fn choose(who: Option<i64>) {
    let acc = account("dota");
    if let (Some(id), false) = (who, acc.name.is_empty()) {
        if dota_target(None, &acc, None).is_none() {
            store::save(&account_slot("dota"), &Account { plat: id.to_string(), ..acc });
        }
    }
}

pub fn open(a: &mut App, game: &str, who: Option<i64>) {
    if game == "dota" {
        choose(who);
    }
    open_as(a, game, who, None);
}

fn open_as(a: &mut App, game: &str, who: Option<i64>, other: Option<Account>) {
    let recent = a.gs.recent && a.gs.game == game;
    let acc = account(game);
    let plat = if acc.plat.is_empty() { guide(game).and_then(|g| g.plats.first()).map(|p| p.0.to_string()).unwrap_or_default() } else { acc.plat };
    a.gs = StatsState { game: game.into(), seq: a.gs.seq + 1, recent, plat, who, other, ..Default::default() };
    a.data().set_gs_key(ss(""));
    a.data().set_gs_name(ss(acc.name));
    load(a);
}

fn load(a: &mut App) {
    let list = sources(&a.gs);
    a.gs.busy = list.iter().any(|s| s.must);
    let (seq, game) = (a.gs.seq, a.gs.game.clone());
    render(a);
    if list.is_empty() {
        return;
    }
    spawn(async move {
        let disks: Vec<(&'static str, String)> = list.iter().map(|s| (s.key, s.disk.clone())).collect();
        let old = tokio::task::spawn_blocking(move || disks.into_iter().filter_map(|(k, d)| Some((k, crate::net::disk_json(&d)?))).collect::<Vec<_>>()).await.unwrap_or_default();
        on_ui(move |a| {
            if a.gs.seq == seq && !old.is_empty() {
                for (k, v) in old {
                    a.gs.data.entry(k).or_insert_with(|| Arc::new(v));
                }
                render(a);
            }
        });
        let mut set = tokio::task::JoinSet::new();
        for s in list {
            set.spawn(async move {
                let own = !matches!(s.job, Job::Keep(_) | Job::Heroes);
                let mut got = run(s.job.clone()).await;
                for wait in [2, 5] {
                    if !s.must || !got.as_ref().is_err_and(|e| passing(e)) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                    got = run(s.job.clone()).await;
                }
                if let (true, Ok(v)) = (own, &got) {
                    let (path, v) = (crate::images::disk(&s.disk), v.clone());
                    let _ = tokio::task::spawn_blocking(move || crate::net::write_json(&path, &v)).await;
                }
                (s.key, s.must, got)
            });
        }
        let got = set.join_all().await;
        on_ui(move |a| {
            if a.gs.seq != seq {
                return;
            }
            a.gs.busy = false;
            let fine = got.iter().all(|x| !x.1 || x.2.is_ok());
            for (k, must, r) in got {
                match r {
                    Ok(v) => {
                        a.gs.data.insert(k, Arc::new(v));
                    }
                    Err(e) if must && a.gs.other.is_some() && e.starts_with("403") => a.gs.err = tr!("Ce joueur garde ses stats privées.", "This player keeps their stats private.").into(),
                    Err(e) if must && a.gs.other.is_some() && e.starts_with("404") => a.gs.err = tr!("Joueur introuvable. Vérifie le pseudo et la plateforme.", "Player not found. Check the name and platform.").into(),
                    Err(e) if must => a.gs.err = explain(&game, &e),
                    Err(_) => {}
                }
            }
            if fine {
                learn(&a.gs);
            }
            render(a);
            if let Some(route) = a.gs.route().filter(|_| fine) {
                let shown = a.data().get_gs();
                let name = match &a.gs.other {
                    Some(o) if a.gs.me().is_none() => o.name.clone(),
                    _ => shown.name.to_string(),
                };
                let name = if name == "Counter-Strike 2" { tr!("Compte Steam", "Steam account").into() } else { name };
                crate::joueurs::keep(&game, &route, &name, &shown.avatar);
                a.render_tabs();
            }
            if fine && a.gs.other.is_none() && a.gs.who.is_none() && !a.gs.data.contains_key("recherche") {
                let shown = a.data().get_gs();
                keep_account(a, &game, &shown.name, "", &shown.avatar);
            }
        });
    });
}

pub fn keep_account(a: &App, game: &str, name: &str, sub: &str, icon: &str) {
    let new = [name, sub, icon].map(String::from);
    if !name.is_empty() && store::load::<[String; 3]>(&format!("rw-compte-{game}")).as_ref() != Some(&new) {
        store::save(&format!("rw-compte-{game}"), &new);
        a.render_shell();
    }
}

pub fn current(game: &str) -> Option<String> {
    Some(account(game)).filter(|a| !a.name.is_empty() && !["cs2", "dota", "deadlock"].contains(&game)).map(|a| format!("{}:{}", a.plat, a.name))
}

pub fn switch_to(game: &str, id: &str) {
    if let Some((plat, name)) = id.split_once(':') {
        store::save(&account_slot(game), &Account { name: name.into(), plat: plat.into() });
        store::remove(&[format!("rw-compte-{game}")]);
    }
}

pub fn owner(game: &str) -> Option<String> {
    let me = crate::page_jeux::steam_id();
    match game {
        "deadlock" => me.map(|i| i.to_string()),
        "cs2" => me.map(|i| (i + BASE_ID).to_string()),
        "dota" => dota_target(None, &account(game), me).map(|i| i.to_string()),
        _ => Some(account(game)).filter(|a| !a.name.is_empty()).map(|a| format!("{}:{}", a.plat, a.name.trim().to_lowercase())),
    }
}

fn past(game: &str, get: &dyn Fn(&str) -> Arc<Value>) -> Vec<(Past, String)> {
    let who = |v: &Value| if truth(v) { 1 } else { 2 };
    let int = |v: &Value| num(v) as i64;
    let named = |names: &HashMap<String, (String, String)>, m: &Value| names.get(&m["hero_id"].to_string()).cloned().unwrap_or_default();
    match game {
        "deadlock" => {
            let names = heroes(&get("heros"));
            list(&get("parties"))
                .filter(|m| dl_counts(m))
                .map(|m| {
                    let (name, icon) = named(&names, m);
                    (Past { at: int(&m["start_time"]) * 1000, win: if m["match_result"] == m["player_team"] { 1 } else { 2 }, name, k: int(&m["player_kills"]), d: int(&m["player_deaths"]), a: int(&m["player_assists"]), secs: int(&m["match_duration_s"]) }, icon)
                })
                .collect()
        }
        "dota" => {
            let names = crate::dota::heroes(&get("heros"));
            list(&get("parties"))
                .map(|m| {
                    let (name, icon) = named(&names, m);
                    (Past { at: int(&m["start_time"]) * 1000, win: if dota_won(m) { 1 } else { 2 }, name, k: int(&m["kills"]), d: int(&m["deaths"]), a: int(&m["assists"]), secs: int(&m["duration"]) }, icon)
                })
                .collect()
        }
        "rivals" => {
            let faces = get("heros");
            list(&get("joueur")["match_history"])
                .filter(|m| m.is_object())
                .map(|m| {
                    let x = &m["player_performance"];
                    let known = &faces["heroes"][x["hero_id"].as_i64().map(|i| i.to_string()).unwrap_or_else(|| text(&x["hero_id"]).to_string())];
                    let name = known["name"].as_str().map(String::from).unwrap_or_else(|| crate::jeux_plus::title_case(text(&x["hero_name"])));
                    (Past { at: int(&m["match_time_stamp"]) * 1000, win: who(&x["is_win"]), name, k: int(&x["kills"]), d: int(&x["deaths"]), a: int(&x["assists"]), secs: num(&m["match_duration"]).max(num(&m["duration"])) as i64 }, text(&known["image"]).to_string())
                })
                .collect()
        }
        "pubg" => crate::pubg::past(&get("joueur")),
        "tetrio" => crate::tetrio::past(&get("joueur"), &get("parties")),
        "echecs" => {
            let v = get("joueur");
            let seen = if v["seen"].is_array() { &v["seen"] } else { &v["games"] };
            list(seen).map(|g| (Past { at: int(&g["at"]), win: int(&g["result"]), name: crate::echecs::speed(text(&g["mode"])).into(), ..Default::default() }, String::new())).collect()
        }
        _ => vec![],
    }
}

fn learn(st: &StatsState) {
    let game = st.game.as_str();
    let Some(who) = owner(game).filter(|_| st.who.is_none() && st.other.is_none() && !st.data.contains_key("recherche")) else { return };
    let get = |k: &str| st.data.get(k).cloned().unwrap_or_default();
    if game == "fortnite" && st.fn_span.is_empty() {
        let d = &get("joueur")["data"];
        let (m, w) = fn_totals(d);
        crate::annee::totals(game, &who, [m, w]);
        return;
    }
    crate::annee::learn(game, &who, past(game, &get).into_iter().filter(|p| p.0.at > 0).collect());
}

async fn fetch(game: &'static str) {
    let st = StatsState { game: game.into(), plat: account(game).plat, ..Default::default() };
    let mut data = HashMap::new();
    for s in sources(&st).into_iter().filter(|s| s.must || ["parties", "heros"].contains(&s.key)) {
        let own = !matches!(s.job, Job::Keep(_) | Job::Heroes);
        match run(s.job).await {
            Ok(v) => {
                if own {
                    let (path, v) = (crate::images::disk(&s.disk), v.clone());
                    let _ = tokio::task::spawn_blocking(move || crate::net::write_json(&path, &v)).await;
                }
                data.insert(s.key, Arc::new(v));
            }
            Err(_) if s.must => return,
            Err(_) => {}
        }
    }
    learn(&StatsState { data, ..st });
}

pub async fn dota_year(year: i32) {
    let Some(id) = owner("dota") else { return };
    let days = (now_ms() - chrono::NaiveDate::from_ymd_opt(year, 1, 1).and_then(|d| d.and_hms_opt(0, 0, 0)).map_or(0, |d| d.and_utc().timestamp_millis())) / DAY + 1;
    let days = days.to_string();
    let mut fields = vec![("significant", "0"), ("date", days.as_str())];
    fields.extend(["hero_id", "player_slot", "radiant_win", "kills", "deaths", "assists", "duration", "start_time"].map(|f| ("project", f)));
    let Some(url) = address(&format!("{}/players/{id}/matches", crate::dota::API), &fields) else { return };
    let (all, names) = tokio::join!(run(Job::Json(url, None)), run(Job::Keep(format!("{}/heroStats", crate::dota::API))));
    let (Ok(all), Ok(names)) = (all, names) else { return };
    let (all, names) = (Arc::new(all), Arc::new(names));
    crate::annee::learn("dota", &id, past("dota", &|k| if k == "heros" { names.clone() } else { all.clone() }));
}

const TRACKED: [&str; 13] = ["deadlock", "dota", "rivals", "echecs", "tetrio", "fortnite", "pubg", "cs2", "apex", "wot", "osu", "wow", "minecraft"];

pub fn after(game: &str) {
    if game == "lol" || game == "valo" {
        let g = game.to_string();
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(120)).await;
            crate::public::forget();
            if g == "lol" && crate::public::saved("lol").is_some() {
                let _ = crate::public::lol("/lol-summoner/v1/current-summoner").await;
            } else if g == "valo" && crate::public::saved("valo").is_some() {
                let _ = crate::public::valo("pd", "/account-xp/v1/players/me", None).await;
            }
        });
        return;
    }
    let Some(game) = TRACKED.into_iter().find(|g| *g == game && ready(g)) else { return };
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(120)).await;
        fetch(game).await;
    });
}

pub fn daily() {
    if ["KAIRO_E2E", "KAIRO_SCRIPT", "KAIRO_FAKE"].iter().any(|k| std::env::var(k).is_ok()) {
        return;
    }
    spawn(async {
        tokio::time::sleep(std::time::Duration::from_secs(90)).await;
        loop {
            crate::annee::sweep();
            if !crate::jeu_lance::PLAYING.load(std::sync::atomic::Ordering::SeqCst) {
                if crate::public::saved("lol").is_some() {
                    crate::public::forget();
                    let _ = crate::public::lol("/lol-summoner/v1/current-summoner").await;
                }
                if crate::public::saved("valo").is_some() {
                    let _ = crate::public::valo("pd", "/account-xp/v1/players/me", None).await;
                }
            }
            for game in TRACKED {
                if !crate::jeu_lance::PLAYING.load(std::sync::atomic::Ordering::SeqCst) && ready(game) {
                    fetch(game).await;
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(12 * 3600)).await;
        }
    });
}

fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let s = &xml[from..];
    let s = s[..s.find(&format!("</{name}>"))?].trim();
    Some(s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(s))
}

fn plain(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}

fn steam_profile(xml: &str) -> Option<Value> {
    let xml = &xml[xml.find("<profile>")?..];
    Some(json!({"name": plain(tag(xml, "steamID")?), "avatar": tag(xml, "avatarFull"), "public": tag(xml, "privacyState") == Some("public")}))
}

fn steam_badges(xml: &str) -> Option<Value> {
    let xml = &xml[xml.find("<playerstats>")?..];
    let all: Vec<Value> = xml
        .split("<achievement ")
        .skip(1)
        .filter_map(|p| Some(json!({"done": p.starts_with("closed=\"1\""), "icon": tag(p, "iconClosed"), "name": plain(tag(p, "name")?), "text": plain(tag(p, "description").unwrap_or_default()), "at": tag(p, "unlockTimestamp").and_then(|t| t.parse::<i64>().ok())})))
        .collect();
    Some(json!({"public": tag(xml, "privacyState") == Some("public"), "hours": tag(xml, "hoursPlayed").and_then(|h| h.replace(',', "").parse::<f64>().ok()), "all": all}))
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.replace(',', "").parse().ok())).or_else(|| v.get("value").map(num)).unwrap_or(0.0)
}

fn truth(v: &Value) -> bool {
    v.as_bool().or_else(|| v["is_win"].as_bool()).unwrap_or(false)
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Sum {
    n: f64,
    w: f64,
    k: f64,
    d: f64,
    a: f64,
}

impl Sum {
    fn add(&mut self, w: bool, k: f64, d: f64, a: f64) {
        self.n += 1.0;
        self.w += f64::from(u8::from(w));
        self.k += k;
        self.d += d;
        self.a += a;
    }

    fn wr(&self) -> f64 {
        self.w / self.n.max(1.0)
    }

    fn kd(&self) -> f64 {
        self.k / self.d.max(1.0)
    }

    fn kda(&self) -> f64 {
        (self.k + self.a) / self.d.max(1.0)
    }

    fn mode(&self, title: &str) -> GsMode {
        GsMode { art: Default::default(), game: Default::default(), title: ss(title), sub: ss(count(self.n, tr!("partie", "game"))), value: ss(pct0(self.wr())), label: ss(tr!("de victoires", "win rate")), tone: good(self.wr() >= 0.5), bar: self.wr() as f32, stats: ms(vec![stat(d2(self.kda()), "KDA", 0), stat(d1(self.k / self.n.max(1.0)), "Kills", 0), stat(d1(self.d / self.n.max(1.0)), tr!("Morts", "Deaths"), 0)]) }
    }
}

pub fn count(n: f64, word: &str) -> String {
    format!("{} {word}{}", fr(n as i64), crate::lang::s(n as usize))
}

fn sorted(all: Vec<(String, Sum)>) -> Vec<(String, Sum)> {
    let mut all = all;
    all.sort_by(|x, y| y.1.n.total_cmp(&x.1.n).then(x.0.cmp(&y.0)));
    all
}

fn group<T>(items: &[T], name: impl Fn(&T) -> String, add: impl Fn(&T, &mut Sum)) -> Vec<(String, Sum)> {
    let mut all: HashMap<String, Sum> = HashMap::new();
    for x in items {
        add(x, all.entry(name(x)).or_default());
    }
    sorted(all.into_iter().collect())
}

fn dl_mode(m: &Value) -> &'static str {
    match (m["game_mode"].as_i64(), m["match_mode"].as_i64()) {
        (Some(4), _) => tr!("Bagarre de rue", "Street Brawl"),
        (_, Some(4)) => tr!("Classé", "Ranked"),
        _ => "Normal",
    }
}

fn dl_counts(m: &Value) -> bool {
    !matches!(m["match_mode"].as_i64(), Some(2 | 3 | 5 | 6)) && m["player_match_outcome"] != 5
}

fn dl_add(m: &Value, s: &mut Sum) {
    s.add(m["match_result"] == m["player_team"], num(&m["player_kills"]), num(&m["player_deaths"]), num(&m["player_assists"]));
}

fn heroes(v: &Value) -> HashMap<String, (String, String)> {
    list(v).map(|h| (h["id"].to_string(), (text(&h["name"]).to_string(), text(&h["images"]["icon_image_small"]).to_string()))).collect()
}

fn deadlock(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, recent: bool, now: i64) {
    let (me, history, names, rank, ranks) = (get("moi"), get("parties"), heroes(&get("heros")), get("rang"), get("rangs"));
    out.name = ss(me[0]["personaname"].as_str().unwrap_or(tr!("Ton compte Steam", "Your Steam account")));
    out.avatar = ss(text(&me[0]["avatarfull"]));
    let badge = rank["badge"].as_i64().unwrap_or(0);
    if let Some(r) = list(&ranks).find(|r| badge > 0 && r["tier"].as_i64() == Some(badge / 10)) {
        out.rank = ss(format!("{} {}", text(&r["name"]), badge % 10));
        out.rank_sub = ss(tr!("Rang actuel", "Current rank"));
        out.badge = ss(text(&r["images"]["large"]));
    }
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), !recent), opt("gs-span:30", tr!("30 derniers jours", "Last 30 days"), recent)]);
    let games: Vec<&Value> = list(&history).filter(|m| dl_counts(m) && (!recent || num(&m["start_time"]) as i64 * 1000 > now - 30 * DAY)).collect();
    if games.is_empty() {
        if history.is_array() {
            (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if recent { tr!("Rien sur les 30 derniers jours. Regarde depuis tes débuts.", "Nothing in the last 30 days. Try all time.") } else { tr!("deadlock-api.com ne connaît pas encore de partie pour ton compte Steam. Joue une partie, puis reviens.", "deadlock-api.com has no games for your Steam account yet. Play a game, then come back.") }));
        }
        return;
    }
    let mut all = Sum::default();
    games.iter().for_each(|m| dl_add(m, &mut all));
    let total = |k: &str| games.iter().map(|m| num(&m[k])).sum::<f64>();
    let minutes = (total("match_duration_s") / 60.0).max(1.0);
    out.sub = ss(tf!("{}, {} heures en partie", "{}, {} hours in game", count(all.n, tr!("partie", "game")), fr((minutes / 60.0) as i64)));
    out.big = stat(pct1(all.wr()), tr!("de victoires", "win rate"), good(all.wr() >= 0.5));
    let mut stats = vec![stat(d2(all.kda()), "KDA", 0), stat(format!("{} / {} / {}", d1(all.k / all.n), d1(all.d / all.n), d1(all.a / all.n)), tr!("Par partie", "Per game"), 0), stat(fr((total("net_worth") / minutes) as i64), tr!("Âmes par minute", "Souls per minute"), 0)];
    let souls = total("net_worth") / minutes;
    out.score = crate::score::badge(&[all.wr() * 100.0, crate::score::part(all.kda(), 3.0), crate::score::part(souls, 1000.0)]);
    let shots = get("precision");
    let weight: f64 = list(&shots).map(|h| num(&h["matches_played"])).sum();
    if weight > 0.0 && !recent {
        stats.push(stat(pct0(list(&shots).map(|h| num(&h["accuracy"]) * num(&h["matches_played"])).sum::<f64>() / weight), tr!("Précision", "Accuracy"), 0));
    }
    out.stats = ms(stats);
    out.strip = ms(games.iter().take(20).map(|m| m["match_result"] == m["player_team"]).collect());
    out.modes = ms(group(&games, |m| dl_mode(m).into(), |m, s| dl_add(m, s)).iter().map(|(k, s)| s.mode(k)).collect());
    let by = group(&games, |m| m["hero_id"].to_string(), |m, s| dl_add(m, s));
    let top = by.first().map(|x| x.1.n).unwrap_or(1.0);
    out.right = ms(vec![GsList {
        title: ss(tr!("Tes héros", "Your heroes")),
        note: ss(tr!("Les plus joués d'abord.", "Most played first.")),
        lines: ms(by.iter().take(12).filter_map(|(id, s)| {
            let (name, icon) = names.get(id)?;
            Some(GsLine { icon: ss(icon), title: ss(name), sub: ss(format!("{}, KDA {}", count(s.n, tr!("partie", "game")), d2(s.kda()))), value: ss(pct0(s.wr())), note: ss(tr!("victoires", "wins")), tone: good(s.wr() >= 0.5), bar: (s.n / top) as f32, route: ss(format!("d-heros-fiche/{id}")), ..Default::default() })
        }).collect()),
    }]);
    let none = (String::from(tr!("Héros", "Hero")), String::new());
    out.games = ms(games.iter().take(20).map(|m| {
        let (id, won) = (m["hero_id"].to_string(), m["match_result"] == m["player_team"]);
        let (name, icon) = names.get(&id).unwrap_or(&none);
        let mut one = Sum::default();
        dl_add(m, &mut one);
        GsGame { icon: ss(icon), title: ss(name), sub: ss(format!("{}, {}", dl_mode(m), ago(num(&m["start_time"]) as i64 * 1000))), kda: ss(format!("{} / {} / {}", one.k, one.d, one.a)), kd: ss(format!("KDA {}", d2(one.kda()))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(crate::text::mmss(num(&m["match_duration_s"]))), route: ss(format!("d-heros-fiche/{id}")), ..Default::default() }
    }).collect());
    out.note = ss(tr!("Données de deadlock-api.com, trouvées avec ton numéro Steam. Les parties privées et contre l'ordinateur ne comptent pas.", "Data from deadlock-api.com, found with your Steam number. Private games and games against bots don't count."));
}

fn dota_search(out: &mut GsData, found: &Value) {
    let lines: Vec<GsLine> = list(found)
        .filter_map(|p| Some((p["account_id"].as_i64()?, p)))
        .take(12)
        .map(|(id, p)| GsLine {
            icon: ss(text(&p["avatarfull"])),
            title: ss(p["personaname"].as_str().unwrap_or(tr!("Joueur", "Player"))),
            sub: ss(since(&p["last_match_time"]).map(|t| tf!("Dernière partie : {}", "Last game: {}", ago(t))).unwrap_or_else(|| tr!("Aucune partie connue", "No known games").into())),
            note: ss(format!("n° {id}")),
            route: ss(format!("o-stats/{id}")),
            ..Default::default()
        })
        .collect();
    if lines.is_empty() {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucun joueur trouvé", "No player found")), ss(tr!("Vérifie le pseudo Steam, ou écris le numéro d'ami affiché dans le profil Dota 2.", "Check the Steam name, or type the friend ID shown on the Dota 2 profile.")));
    } else {
        out.left = ms(vec![GsList { title: ss(tr!("Quel joueur cherches-tu ?", "Which player are you looking for?")), note: ss(tr!("Clique sur le bon compte.", "Click the right account.")), lines: ms(lines) }]);
    }
}

fn since(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.timestamp_millis())
}

fn dota_won(m: &Value) -> bool {
    (num(&m["player_slot"]) < 128.0) == (m["radiant_win"] == true)
}

fn dota(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, recent: bool, now: i64) {
    let (me, record, own, names) = (get("joueur"), get("bilan"), get("miens"), crate::dota::heroes(&get("heros")));
    if me.is_null() {
        return;
    }
    out.name = ss(me["profile"]["personaname"].as_str().unwrap_or(tr!("Joueur Dota 2", "Dota 2 player")));
    out.avatar = ss(text(&me["profile"]["avatarfull"]));
    let rank = me["rank_tier"].as_i64().unwrap_or(0);
    if let Some((name, sub)) = crate::dota::medal(rank, me["leaderboard_rank"].as_i64()) {
        (out.rank, out.rank_sub, out.badge) = (ss(name), ss(sub), ss(crate::dota::medal_image(rank)));
    }
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), !recent), opt("gs-span:30", tr!("30 derniers jours", "Last 30 days"), recent)]);
    out.note = ss(tr!("Données d'OpenDota, trouvées avec le numéro Steam du joueur. Les parties jouées avec l'option de partage coupée n'y sont pas.", "Data from OpenDota, found with the player's Steam number. Games played with match sharing turned off aren't included."));
    let (wins, losses) = (num(&record["win"]), num(&record["lose"]));
    let n = wins + losses;
    if n < 1.0 {
        if record.is_object() {
            (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie publique", "No public games")), ss(if recent { tr!("Rien sur les 30 derniers jours. Regarde depuis les débuts.", "Nothing in the last 30 days. Try all time.") } else { tr!("Dans les options de Dota 2, coche « Rendre disponibles les données des matchs publics ». Les prochaines parties apparaîtront ici.", "In the Dota 2 options, turn on \"Expose Public Match Data\". The next games will show up here.") }));
        }
        return;
    }
    let totals = get("totaux");
    let total = |k: &str| list(&totals).find(|t| t["field"] == k).map(|t| (num(&t["sum"]), num(&t["n"]))).unwrap_or_default();
    let mean = |k: &str| total(k).0 / total(k).1.max(1.0);
    let hours = total("duration").0 / 3600.0;
    out.sub = ss(if hours >= 1.0 { tf!("{}, {} heures en partie", "{}, {} hours in game", count(n, tr!("partie", "game")), fr(hours as i64)) } else { count(n, tr!("partie", "game")) });
    out.big = stat(pct1(wins / n), tr!("de victoires", "win rate"), good(wins / n >= 0.5));
    if total("kills").1 > 0.0 {
        let (k, d, a) = (total("kills").0, total("deaths").0, total("assists").0);
        let gold = mean("gold_per_min");
        out.score = crate::score::badge(&[Some(wins / n * 100.0), Some(crate::score::part((k + a) / d.max(1.0), 3.0)), (gold > 0.0).then(|| crate::score::part(gold, 450.0))].into_iter().flatten().collect::<Vec<_>>());
        out.stats = ms(vec![stat(crate::dota::ratio(k, d, a), "KDA", 0), stat(format!("{} / {} / {}", d1(mean("kills")), d1(mean("deaths")), d1(mean("assists"))), tr!("Par partie", "Per game"), 0), stat(fr(mean("gold_per_min") as i64), tr!("Or par minute", "Gold per minute"), 0), stat(fr(mean("last_hits") as i64), tr!("Derniers coups", "Last hits"), 0)]);
    }
    let kinds = get("modes");
    let mut modes: HashMap<&'static str, (f64, f64)> = HashMap::new();
    for (id, m) in kinds["game_mode"].as_object().into_iter().flatten() {
        let e = modes.entry(crate::dota::mode(id)).or_default();
        *e = (e.0 + num(&m["games"]), e.1 + num(&m["win"]));
    }
    let mut modes: Vec<(&str, f64, f64)> = modes.into_iter().map(|(k, (g, w))| (k, g, w)).filter(|m| m.1 > 0.0).collect();
    modes.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(y.0)));
    out.modes = ms(modes.iter().take(4).map(|(name, g, w)| GsMode { art: Default::default(), game: Default::default(), title: ss(name), sub: ss(count(*g, tr!("partie", "game"))), value: ss(pct0(w / g)), label: ss(tr!("de victoires", "win rate")), tone: good(w / g >= 0.5), bar: (w / g) as f32, stats: ms(vec![stat(fr(*w as i64), tr!("Victoires", "Wins"), 0), stat(fr((g - w) as i64), tr!("Défaites", "Losses"), 0)]) }).collect());
    let mut best: Vec<&Value> = list(&own).filter(|h| num(&h["games"]) > 0.0).collect();
    best.sort_by(|x, y| num(&y["games"]).total_cmp(&num(&x["games"])));
    let top = best.first().map(|h| num(&h["games"])).unwrap_or(1.0);
    let lines: Vec<GsLine> = best
        .iter()
        .filter_map(|h| {
            let (g, w) = (num(&h["games"]), num(&h["win"]));
            let (name, icon) = names.get(&h["hero_id"].to_string())?;
            Some(GsLine { icon: ss(icon), wide: true, title: ss(name), sub: ss(count(g, tr!("partie", "game"))), value: ss(pct0(w / g)), note: ss(tr!("victoires", "wins")), tone: good(w / g >= 0.5), bar: (g / top) as f32, route: ss(format!("o-heros-fiche/{}", h["hero_id"])), ..Default::default() })
        })
        .take(12)
        .collect();
    if !lines.is_empty() {
        out.right = ms(vec![GsList { title: ss(tr!("Tes héros", "Your heroes")), note: ss(tr!("Clique sur un héros pour voir sa fiche.", "Click a hero to see their page.")), lines: ms(lines) }]);
    }
    let all = get("parties");
    let games: Vec<&Value> = list(&all).filter(|m| !recent || num(&m["start_time"]) as i64 * 1000 > now - 30 * DAY).take(20).collect();
    let items = crate::dota::items(&get("objets"));
    out.strip = ms(games.iter().map(|m| dota_won(m)).collect());
    let none = (String::from(tr!("Héros", "Hero")), String::new());
    out.games = ms(games.iter().map(|m| {
        let (id, won) = (m["hero_id"].to_string(), dota_won(m));
        let (name, icon) = names.get(&id).unwrap_or(&none);
        let (k, d, s) = (num(&m["kills"]), num(&m["deaths"]), num(&m["assists"]));
        let bag = (0..6).filter_map(|i| items.get(&m[format!("item_{i}")].as_i64()?)).map(ss).collect();
        GsGame { items: ms(bag), icon: ss(icon), title: ss(name), sub: ss(format!("{}, {} min, {}", crate::dota::mode(&m["game_mode"].to_string()), (num(&m["duration"]) / 60.0).round(), ago(num(&m["start_time"]) as i64 * 1000))), kda: ss(format!("{k} / {d} / {s}")), kd: ss(format!("KDA {}", crate::dota::ratio(k, d, s))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(crate::text::mmss(num(&m["duration"]))), route: ss(format!("o-heros-fiche/{id}")), ..Default::default() }
    }).collect());
}

fn fn_window(span: &str) -> (&'static str, Option<String>, Option<String>) {
    let today = chrono::Utc::now().date_naive();
    match span {
        "season" => ("season", None, None),
        "7" => ("custom", Some((today - chrono::Duration::days(7)).format("%Y-%m-%d").to_string()), Some(today.format("%Y-%m-%d").to_string())),
        "30" => ("custom", Some((today - chrono::Duration::days(30)).format("%Y-%m-%d").to_string()), Some(today.format("%Y-%m-%d").to_string())),
        _ => ("lifetime", None, None),
    }
}

fn fn_br_summary(d: &Value) -> Option<&Value> {
    list(&d["battleRoyale"]["summary"]).find(|s| s["family"] == "br")
}

fn fn_totals(d: &Value) -> (i64, i64) {
    if let Some(s) = fn_br_summary(d) {
        let o = &s["overall"];
        return (num(&o["matchesPlayed"]) as i64, num(&o["wins"]) as i64);
    }
    let o = &d["stats"]["all"]["overall"];
    (num(&o["matches"]) as i64, num(&o["wins"]) as i64)
}

fn fn_line(title: &str, v: &Value) -> Option<GsLine> {
    let n = num(&v["matches"]).max(num(&v["matchesPlayed"]));
    let wins = num(&v["wins"]);
    let kd = if v["calculated"]["kd"].is_number() { num(&v["calculated"]["kd"]) } else { num(&v["kd"]) };
    (n > 0.0).then(|| GsLine { title: ss(title), sub: ss(format!("{}, {}", count(n, tr!("partie", "game")), count(wins, tr!("victoire", "win")))), value: ss(d2(kd)), note: ss("K/D"), tone: good(kd >= 1.0), ..Default::default() })
}

fn fn_playlist(raw: &str, family: &str) -> String {
    let s = raw.to_lowercase().replace("playlist_", "");
    if s == "defaultsolo" { return "Solo".into(); }
    if s == "defaultduo" { return "Duo".into(); }
    if s == "defaultsquad" { return tr!("Section", "Squad").into(); }
    if s == "trios" { return "Trio".into(); }
    let mut parts: Vec<&str> = vec![];
    if family == "br_arena" || s.contains("habanero") {
        parts.push(tr!("Classé / Arène", "Ranked / Arena"));
    } else if s.contains("showdown") || s.contains("tournament") {
        parts.push(tr!("Tournoi", "Tournament"));
    }
    if s.contains("blastberry") { parts.push("Reload"); }
    if s.contains("nobuild") { parts.push(tr!("Zéro const.", "Zero Build")); }
    if s.contains("50v50") {
        parts.push("50v50");
    } else if s.contains("solo") {
        parts.push("Solo");
    } else if s.contains("duo") {
        parts.push("Duo");
    } else if s.contains("trio") {
        parts.push("Trio");
    } else if s.contains("squad") {
        parts.push(tr!("Section", "Squad"));
    }
    if parts.is_empty() {
        let pretty = s.replace('_', " ");
        return pretty.chars().take(1).map(|c| c.to_ascii_uppercase()).chain(pretty.chars().skip(1)).collect();
    }
    parts.join(" · ")
}

fn fn_group_key(raw: &str, family: &str) -> Option<&'static str> {
    if family != "br" {
        return None;
    }
    let s = raw.to_lowercase();
    if s.contains("showdown") || s.contains("tournament") {
        return None;
    }
    if s.contains("blastberry") {
        return Some("reload");
    }
    if s.contains("nobuild") {
        return Some("nobuild");
    }
    if s.contains("defaultsolo") {
        Some("solo")
    } else if s.contains("defaultduo") {
        Some("duo")
    } else if s.contains("trios") {
        Some("trio")
    } else if s.contains("defaultsquad") {
        Some("squad")
    } else {
        None
    }
}

fn fortnite_v3(out: &mut GsData, d: &Value, span: &str) {
    let mut bp_rows: Vec<&Value> = list(&d["battlePass"]).collect();
    bp_rows.sort_by(|a, b| num(&b["season"]).total_cmp(&num(&a["season"])));
    if let Some(cur) = bp_rows.iter().find(|b| b["isCurrent"].as_bool() == Some(true)).or(bp_rows.first()) {
        let lvl = num(&cur["level"]) as i64;
        if lvl > 0 {
            let ch = num(&cur["chapter"]) as i64;
            let cs = num(&cur["chapterSeason"]) as i64;
            out.rank = ss(tf!("Niveau {}", "Level {}", fr(lvl)));
            out.rank_sub = ss(if ch > 0 && cs > 0 { tf!("Passe Ch. {ch} S. {cs}", "Pass Ch. {ch} S. {cs}") } else { tr!("Passe de combat", "Battle pass").into() });
        }
    }
    let Some(br) = fn_br_summary(d) else {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if !span.is_empty() { tr!("Rien sur cette période. Essaie depuis tes débuts.", "Nothing in this period. Try all time.") } else { tr!("Ce compte n'a pas encore de stats en Battle Royale.", "This account has no Battle Royale stats yet.") }));
        return;
    };
    let o = &br["overall"];
    let calc = &o["calculated"];
    let n = num(&o["matchesPlayed"]);
    if n < 1.0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if !span.is_empty() { tr!("Rien sur cette période. Essaie depuis tes débuts.", "Nothing in this period. Try all time.") } else { tr!("Ce compte n'a pas encore de stats en Battle Royale.", "This account has no Battle Royale stats yet.") }));
        return;
    }
    let wins = num(&o["wins"]);
    let kills = num(&o["kills"]);
    let wr = if calc["winRate"].is_number() { num(&calc["winRate"]) / 100.0 } else { wins / n };
    let deaths = if calc["deaths"].is_number() { num(&calc["deaths"]) } else { (n - wins).max(0.0) };
    let kd = if calc["kd"].is_number() { num(&calc["kd"]) } else { kills / deaths.max(1.0) };
    let kpm = if calc["killsPerMatch"].is_number() { num(&calc["killsPerMatch"]) } else { kills / n };
    out.sub = ss(tf!("{}, {} heures de jeu", "{}, {} hours played", count(n, tr!("partie", "game")), fr((num(&o["minutesPlayed"]) / 60.0) as i64)));
    out.score = crate::score::badge(&[crate::score::part(wr, 0.05), crate::score::part(kd, 1.0), crate::score::part(kpm, 1.5)]);
    out.big = stat(fr(wins as i64), if wins >= 2.0 { tr!("Tops 1", "Wins") } else { tr!("Top 1", "Win") }, 0);
    out.stats = ms(vec![stat(pct1(wr), tr!("de victoires", "win rate"), 0), stat(d2(kd), "K/D", good(kd >= 1.0)), stat(fr(kills as i64), "Kills", 0), stat(d1(kpm), tr!("Kills par partie", "Kills per game"), 0), stat(fr(num(&o["playersOutlived"]) as i64), tr!("Joueurs battus", "Players beaten"), 0)]);
    let mut grouped: HashMap<&'static str, (f64, f64, f64, f64)> = HashMap::new();
    let mut by_playlist: HashMap<String, (f64, f64, f64, bool)> = HashMap::new();
    let (mut arena_m, mut arena_w, mut arena_k) = (0.0, 0.0, 0.0);
    let (mut tourn_m, mut tourn_w, mut tourn_k) = (0.0, 0.0, 0.0);
    for e in list(&d["battleRoyale"]["entries"]) {
        let fam = text(&e["family"]);
        let raw = text(&e["playlist"]);
        let (em, ew, ek) = (num(&e["matchesPlayed"]), num(&e["wins"]), num(&e["kills"]));
        if em <= 0.0 {
            continue;
        }
        let low_p = raw.to_lowercase();
        let is_arena = fam == "br_arena" || low_p.contains("habanero");
        let is_tourn = low_p.contains("showdown") || low_p.contains("tournament");
        if is_arena {
            arena_m += em;
            arena_w += ew;
            arena_k += ek;
        } else if is_tourn {
            tourn_m += em;
            tourn_w += ew;
            tourn_k += ek;
        }
        if let Some(gk) = fn_group_key(raw, fam) {
            let good_top = num(&e["top10"]).max(num(&e["top5"])).max(num(&e["top3"]));
            let slot = grouped.entry(gk).or_default();
            *slot = (slot.0 + em, slot.1 + ew, slot.2 + ek, slot.3 + good_top);
        }
        let label = fn_playlist(raw, fam);
        let slot = by_playlist.entry(label).or_insert((0.0, 0.0, 0.0, is_arena || is_tourn));
        *slot = (slot.0 + em, slot.1 + ew, slot.2 + ek, slot.3);
    }
    let titles = [("solo", "Solo"), ("duo", "Duo"), ("trio", "Trio"), ("squad", tr!("Section", "Squad")), ("nobuild", tr!("Zéro const.", "Zero Build")), ("reload", "Reload")];
    let mut modes: Vec<(f64, GsMode)> = titles
        .iter()
        .filter_map(|(k, title)| {
            let &(gm, gw, gk, gt) = grouped.get(k)?;
            if gm < 1.0 {
                return None;
            }
            let gwr = gw / gm;
            let gkd = gk / (gm - gw).max(1.0);
            Some((gm, GsMode { art: Default::default(), game: Default::default(), title: ss(title), sub: ss(count(gm, tr!("partie", "game"))), value: ss(fr(gw as i64)), label: ss(tf!("tops 1, soit {}", "wins, or {}", pct1(gwr))), tone: 0, bar: (gt / gm).clamp(0.0, 1.0) as f32, stats: ms(vec![stat(fr(gt as i64), tr!("Top placements", "Top finishes"), 0), stat(d2(gkd), "K/D", 0), stat(fr(gk as i64), "Kills", 0)]) }))
        })
        .collect();
    modes.sort_by(|x, y| y.0.total_cmp(&x.0));
    out.modes = ms(modes.into_iter().take(6).map(|m| m.1).collect());
    let pads: Vec<GsLine> = list(&br["inputs"])
        .filter_map(|x| {
            let name = match text(&x["input"]) {
                "keyboardMouse" => tr!("Clavier et souris", "Keyboard and mouse"),
                "gamepad" => tr!("Manette", "Controller"),
                "touch" => tr!("Écran tactile", "Touchscreen"),
                other => other,
            };
            fn_line(name, x)
        })
        .collect();
    let mut left_lists = vec![];
    if !pads.is_empty() {
        left_lists.push(GsList { title: ss(tr!("Selon ta façon de jouer", "By input device")), note: ss(""), lines: ms(pads) });
    }
    let bp_lines: Vec<GsLine> = bp_rows
        .iter()
        .take(10)
        .filter_map(|b| {
            let lvl = num(&b["level"]) as i64;
            if lvl <= 0 {
                return None;
            }
            let (ch, cs, prog) = (num(&b["chapter"]) as i64, num(&b["chapterSeason"]) as i64, num(&b["progress"]) as i64);
            let title = if ch > 0 && cs > 0 { tf!("Chapitre {ch} · Saison {cs}", "Chapter {ch} · Season {cs}") } else { tf!("Saison {}", "Season {}", num(&b["season"]) as i64) };
            let sub = if b["isCurrent"].as_bool() == Some(true) { tr!("En cours", "Current") } else { "" };
            Some(GsLine { title: ss(title), sub: ss(sub), value: ss(tf!("Niv. {lvl}", "Lv. {lvl}")), note: ss(format!("{prog} %")), ..Default::default() })
        })
        .collect();
    if !bp_lines.is_empty() {
        left_lists.push(GsList { title: ss(tr!("Passe de combat par saison", "Battle pass by season")), note: ss(tr!("Historique de tes saisons (Stats V3).", "Your season history (Stats V3).")), lines: ms(bp_lines) });
    }
    out.left = ms(left_lists);
    let mut right_lists = vec![];
    let mut comp_lines = vec![];
    if let Some(ar) = list(&d["battleRoyale"]["summary"]).find(|s| s["family"] == "br_arena") {
        let m = num(&ar["overall"]["matchesPlayed"]).max(arena_m);
        if m > 0.0 {
            let w = num(&ar["overall"]["wins"]).max(arena_w);
            let k = num(&ar["overall"]["kills"]).max(arena_k);
            let kd_s = if k > 0.0 { d2(k / (m - w).max(1.0)) } else { "-".into() };
            comp_lines.push(GsLine { title: ss(tr!("Classé / Arène", "Ranked / Arena")), sub: ss(format!("{}, {}", count(m, tr!("partie", "game")), count(w, tr!("victoire", "win")))), value: ss(kd_s), note: ss("K/D"), ..Default::default() });
        }
    } else if arena_m > 0.0 {
        comp_lines.push(GsLine { title: ss(tr!("Classé / Arène", "Ranked / Arena")), sub: ss(format!("{}, {}", count(arena_m, tr!("partie", "game")), count(arena_w, tr!("victoire", "win")))), value: ss(d2(arena_k / (arena_m - arena_w).max(1.0))), note: ss("K/D"), ..Default::default() });
    }
    if tourn_m > 0.0 {
        comp_lines.push(GsLine { title: ss(tr!("Tournois (Showdown)", "Tournaments (Showdown)")), sub: ss(format!("{}, {}", count(tourn_m, tr!("partie", "game")), count(tourn_w, tr!("victoire", "win")))), value: ss(d2(tourn_k / (tourn_m - tourn_w).max(1.0))), note: ss("K/D"), ..Default::default() });
    }
    if !comp_lines.is_empty() {
        right_lists.push(GsList { title: ss(tr!("Arène et tournois", "Arena and tournaments")), note: ss(""), lines: ms(comp_lines) });
    }
    let mut pls: Vec<(String, f64, f64, f64)> = by_playlist.into_iter().map(|(k, v)| (k, v.0, v.1, v.2)).collect();
    pls.sort_by(|a, b| b.1.total_cmp(&a.1));
    let pl_lines: Vec<GsLine> = pls
        .into_iter()
        .take(12)
        .map(|(name, pm, pw, pk)| {
            let pkd = pk / (pm - pw).max(1.0);
            GsLine { title: ss(name), sub: ss(format!("{}, {}", count(pm, tr!("partie", "game")), count(pw, tr!("victoire", "win")))), value: ss(d2(pkd)), note: ss("K/D"), tone: good(pkd >= 1.0), ..Default::default() }
        })
        .collect();
    if !pl_lines.is_empty() {
        right_lists.push(GsList { title: ss(tr!("Playlists détaillées", "Playlist breakdown")), note: ss(tr!("Top 12 des modes les plus joués.", "Top 12 most played playlists.")), lines: ms(pl_lines) });
    }
    out.right = ms(right_lists);
    out.note = ss(tr!("Données Fortnite-API Stats V3 Beta (playlists, arène, tournois et historique du passe de combat).", "Data from Fortnite-API Stats V3 Beta (playlists, arena, tournaments and battle pass history)."));
}

fn fortnite(out: &mut GsData, v: &Value, span: &str) {
    let d = &v["data"];
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), span.is_empty()), opt("gs-span:season", tr!("Cette saison", "This season"), span == "season"), opt("gs-span:30", tr!("30 jours", "30 days"), span == "30"), opt("gs-span:7", tr!("7 jours", "7 days"), span == "7")]);
    if !d.is_object() {
        return;
    }
    out.name = ss(text(&d["account"]["name"]));
    if d["battleRoyale"].is_object() || d["battlePass"].is_array() {
        fortnite_v3(out, d, span);
        return;
    }
    let level = num(&d["battlePass"]["level"]);
    if level > 0.0 {
        out.rank = ss(tf!("Niveau {}", "Level {}", fr(level as i64)));
        out.rank_sub = ss(tr!("Passe de combat", "Battle pass"));
    }
    let all = &d["stats"]["all"];
    let o = &all["overall"];
    let n = num(&o["matches"]);
    if n < 1.0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if !span.is_empty() { tr!("Rien pour cette saison. Regarde depuis tes débuts.", "Nothing this season. Try all time.") } else { tr!("Ce compte n'a pas encore de stats en Battle Royale.", "This account has no Battle Royale stats yet.") }));
        return;
    }
    out.sub = ss(tf!("{}, {} heures de jeu", "{}, {} hours played", count(n, tr!("partie", "game")), fr((num(&o["minutesPlayed"]) / 60.0) as i64)));
    let (wr, kd, per) = (num(&o["winRate"]) / 100.0, num(&o["kd"]), num(&o["kills"]) / n);
    out.score = crate::score::badge(&[crate::score::part(wr, 0.05), crate::score::part(kd, 1.0), crate::score::part(per, 1.5)]);
    out.big = stat(fr(num(&o["wins"]) as i64), if num(&o["wins"]) >= 2.0 { tr!("Tops 1", "Wins") } else { tr!("Top 1", "Win") }, 0);
    out.stats = ms(vec![stat(pct1(num(&o["winRate"]) / 100.0), tr!("de victoires", "win rate"), 0), stat(d2(num(&o["kd"])), "K/D", good(num(&o["kd"]) >= 1.0)), stat(fr(num(&o["kills"]) as i64), "Kills", 0), stat(d1(num(&o["killsPerMatch"])), tr!("Kills par partie", "Kills per game"), 0), stat(fr(num(&o["playersOutlived"]) as i64), tr!("Joueurs battus", "Players beaten"), 0)]);
    let mut modes: Vec<(f64, GsMode)> = [("solo", "Solo", "top10", "Top 10"), ("duo", "Duo", "top5", "Top 5"), ("squad", tr!("Section", "Squad"), "top3", "Top 3")]
        .iter()
        .filter_map(|(k, title, top, label)| {
            let m = &all[*k];
            let (n, wr) = (num(&m["matches"]), num(&m["winRate"]) / 100.0);
            (n > 0.0).then(|| (n, GsMode { art: Default::default(), game: Default::default(), title: ss(title), sub: ss(count(n, tr!("partie", "game"))), value: ss(fr(num(&m["wins"]) as i64)), label: ss(tf!("tops 1, soit {}", "wins, or {}", pct1(wr))), tone: 0, bar: (num(&m[*top]) / n) as f32, stats: ms(vec![stat(fr(num(&m[*top]) as i64), label, 0), stat(d2(num(&m["kd"])), "K/D", 0), stat(fr(num(&m["kills"]) as i64), "Kills", 0)]) }))
        })
        .collect();
    modes.sort_by(|x, y| y.0.total_cmp(&x.0));
    out.modes = ms(modes.into_iter().map(|m| m.1).collect());
    let pads: Vec<GsLine> = [("keyboardMouse", tr!("Clavier et souris", "Keyboard and mouse")), ("gamepad", tr!("Manette", "Controller")), ("touch", tr!("Écran tactile", "Touchscreen"))].iter().filter_map(|(k, t)| fn_line(t, &d["stats"][*k]["overall"])).collect();
    if !pads.is_empty() {
        out.left = ms(vec![GsList { title: ss(tr!("Selon ta façon de jouer", "By input device")), note: ss(""), lines: ms(pads) }]);
    }
    out.note = ss(tr!("Données de fortnite-api.com. La barre d'un mode montre tes bons classements. Epic ne donne ni les armes ni les parties une par une.", "Data from fortnite-api.com. Each mode's bar shows your good placements. Epic shares neither weapons nor individual games."));
}

fn fields(v: &Value) -> Vec<(String, f64)> {
    let one = |key: &str, x: &Value| {
        let name = x["name"].as_str().map(String::from).unwrap_or_else(|| key.replace('_', " "));
        (num(x) > 0.0 && key != "ImgAssets").then(|| (name, num(x)))
    };
    let v = if v["data"].is_null() { v } else { &v["data"] };
    let mut out: Vec<(String, f64)> = match v {
        Value::Array(l) => l.iter().filter_map(|x| one("", x)).collect(),
        Value::Object(m) => m.iter().filter_map(|(k, x)| one(k, x)).collect(),
        _ => vec![],
    };
    out.retain(|x| !x.0.is_empty());
    out.sort_by(|x, y| y.1.total_cmp(&x.1));
    out
}

const APEX_WORDS: [(&str, Tr); 9] = [("Kills", Tr("Kills", "Kills")), ("Damage", Tr("Dégâts", "Damage")), ("Wins", Tr("Victoires", "Wins")), ("Games played", Tr("Parties", "Games")), ("Headshots", Tr("Tirs à la tête", "Headshots")), ("Top 3", Tr("Top 3", "Top 3")), ("Revives", Tr("Réanimations", "Revives")), ("Executions", Tr("Exécutions", "Executions")), ("Winning Kills", Tr("Kills gagnants", "Winning kills"))];

fn apex_known(v: &Value) -> Vec<(&'static str, f64)> {
    let mut l = fields(v);
    l.sort_by_key(|x| !x.0.starts_with("Career "));
    let mut out: Vec<(&'static str, f64)> = vec![];
    for (name, n) in l {
        let name = name.trim_start_matches("Career ").trim_start_matches("BR ");
        let Some(word) = APEX_WORDS.iter().find(|w| w.0.eq_ignore_ascii_case(name)).map(|w| w.1.get()) else { continue };
        if out.iter().all(|x| x.0 != word) {
            out.push((word, n));
        }
    }
    out
}

fn https(url: &str) -> String {
    url.replacen("http://", "https://", 1)
}

fn apex(out: &mut GsData, v: &Value) {
    let g = &v["global"];
    if !g.is_object() {
        return;
    }
    out.name = ss(text(&g["name"]));
    let r = &g["rank"];
    let name = text(&r["rankName"]);
    if !name.is_empty() {
        let fr_name = [("Rookie", tr!("Débutant", "Rookie")), ("Bronze", "Bronze"), ("Silver", tr!("Argent", "Silver")), ("Gold", tr!("Or", "Gold")), ("Platinum", tr!("Platine", "Platinum")), ("Diamond", tr!("Diamant", "Diamond")), ("Master", tr!("Maître", "Master")), ("Apex Predator", tr!("Prédateur", "Predator")), ("Unranked", tr!("Non classé", "Unranked"))].iter().find(|x| x.0 == name).map_or(name, |x| x.1);
        let div = num(&r["rankDiv"]) as i64;
        out.rank = ss(if div > 0 { format!("{fr_name} {div}") } else { fr_name.into() });
        out.rank_sub = ss(format!("{} points", fr(num(&r["rankScore"]) as i64)));
        out.badge = ss(https(text(&r["rankImg"])));
    }
    let selected = v["realtime"]["selectedLegend"].as_str().unwrap_or(text(&v["legends"]["selected"]["LegendName"]));
    out.sub = ss(if selected.is_empty() { String::new() } else { tf!("Légende choisie : {selected}", "Selected legend: {selected}") });
    out.big = stat(fr(num(&g["level"]) as i64), tr!("Niveau", "Level"), 0);
    let points = num(&r["rankScore"]);
    if points > 0.0 {
        out.score = crate::score::badge(&[crate::score::part(points, 9000.0)]);
    }
    out.stats = ms(apex_known(&v["total"]).into_iter().take(5).map(|(word, n)| stat(fr(n as i64), word, 0)).collect());
    let mut legends: Vec<(f64, GsLine)> = v["legends"]["all"].as_object().into_iter().flatten().filter(|x| x.0 != "Global").filter_map(|(name, l)| {
        let f = apex_known(l);
        let kills = tr!("Kills", "Kills");
        let main = f.iter().find(|x| x.0 == kills).or(f.first())?;
        let rest = f.iter().filter(|x| x.0 != main.0).take(3).map(|x| format!("{} {}", x.0, fr(x.1 as i64))).collect::<Vec<_>>().join(", ");
        let order = if main.0 == kills { 1e12 + main.1 } else { main.1 };
        Some((order, GsLine { icon: ss(https(text(&l["ImgAssets"]["icon"]))), title: ss(name), sub: ss(rest), value: ss(fr(main.1 as i64)), note: ss(main.0), ..Default::default() }))
    }).collect();
    legends.sort_by(|x, y| y.0.total_cmp(&x.0));
    if !legends.is_empty() {
        out.left = ms(vec![GsList { title: ss(tr!("Tes légendes", "Your legends")), note: ss(tr!("Apex montre seulement les compteurs affichés sur ta bannière. Change-les dans le jeu pour en voir plus.", "Apex only exposes the trackers shown on your banner. Change them in game to see more.")), lines: ms(legends.into_iter().take(16).map(|l| l.1).collect()) }]);
    }
}

fn rivals(out: &mut GsData, v: &Value, faces: &Value) {
    let p = &v["player"];
    if !p.is_object() {
        return;
    }
    out.name = ss(p["name"].as_str().unwrap_or(text(&v["name"])));
    if truth(&v["isPrivate"]) || truth(&p["isPrivate"]) {
        (out.tip_title, out.tip_text) = (ss(tr!("Profil privé", "Private profile")), ss(tr!("Rends ton profil public dans les réglages de Marvel Rivals, puis réessaie.", "Make your profile public in the Marvel Rivals settings, then try again.")));
    }
    let rank = text(&p["rank"]["rank"]);
    if !rank.is_empty() && !rank.starts_with("Invalid") {
        out.rank = ss(rank);
        out.rank_sub = ss(tr!("Rang actuel", "Current rank"));
    }
    let o = &v["overall_stats"];
    let one = |k: &str| {
        let s = &o[k];
        Sum { n: num(&s["total_matches"]), w: num(&s["total_wins"]), k: num(&s["total_kills"]), d: num(&s["total_deaths"]), a: num(&s["total_assists"]) }
    };
    let (ranked, quick) = (one("ranked"), one("unranked"));
    let all = Sum { n: ranked.n + quick.n, w: ranked.w + quick.w, k: ranked.k + quick.k, d: ranked.d + quick.d, a: ranked.a + quick.a };
    let level = num(&p["level"]) as i64;
    out.sub = ss(if level > 0 { tf!("Niveau {level}, {}", "Level {level}, {}", count(all.n, tr!("partie", "game"))) } else { count(all.n, tr!("partie", "game")) });
    if all.n > 0.0 {
        out.big = stat(pct1(all.wr()), tr!("de victoires", "win rate"), good(all.wr() >= 0.5));
        out.score = crate::score::badge(&[all.wr() * 100.0, crate::score::part(all.kda(), 3.0)]);
        out.stats = ms(vec![stat(d2(all.kda()), "KDA", 0), stat(fr(all.k as i64), "Kills", 0), stat(fr(all.a as i64), tr!("Aides", "Assists"), 0), stat(fr((num(&o["ranked"]["total_mvp"]) + num(&o["unranked"]["total_mvp"])) as i64), "MVP", 0)]);
    }
    out.modes = ms(sorted(vec![(tr!("Classé", "Ranked").into(), ranked), (tr!("Partie rapide", "Quick Match").into(), quick)]).iter().filter(|m| m.1.n > 0.0).map(|(k, s)| s.mode(k)).collect());
    let face = |h: &Value| {
        let known = &faces["heroes"][h["hero_id"].as_i64().map(|i| i.to_string()).unwrap_or_else(|| text(&h["hero_id"]).to_string())];
        let name = known["name"].as_str().map(String::from).unwrap_or_else(|| crate::jeux_plus::title_case(text(&h["hero_name"])));
        (if name.is_empty() { tr!("Nouveau héros", "New hero").to_string() } else { name }, text(&known["image"]).to_string())
    };
    let mut by: HashMap<String, (Sum, String)> = HashMap::new();
    for h in list(&v["heroes_ranked"]).chain(list(&v["heroes_unranked"])).filter(|h| h.is_object()) {
        let (name, icon) = face(h);
        let e = by.entry(name).or_insert_with(|| (Sum::default(), icon));
        e.0.n += num(&h["matches"]);
        e.0.w += num(&h["wins"]);
        e.0.k += num(&h["kills"]);
        e.0.d += num(&h["deaths"]);
        e.0.a += num(&h["assists"]);
    }
    let icons: HashMap<String, String> = by.iter().map(|(k, x)| (k.clone(), x.1.clone())).collect();
    let by = sorted(by.into_iter().map(|(k, x)| (k, x.0)).filter(|x| x.1.n > 0.0).collect());
    let top = by.first().map(|x| x.1.n).unwrap_or(1.0);
    let lines: Vec<GsLine> = by.iter().take(12).map(|(name, s)| GsLine { icon: ss(&icons[name]), title: ss(name), sub: ss(format!("{}, KDA {}", count(s.n, tr!("partie", "game")), d2(s.kda()))), value: ss(pct0(s.wr())), note: ss(tr!("victoires", "wins")), tone: good(s.wr() >= 0.5), bar: (s.n / top) as f32, ..Default::default() }).collect();
    let games: Vec<&Value> = list(&v["match_history"]).filter(|m| m.is_object()).collect();
    out.strip = ms(games.iter().take(20).map(|m| truth(&m["player_performance"]["is_win"])).collect());
    out.games = ms(games.iter().take(20).map(|m| {
        let x = &m["player_performance"];
        let (name, icon) = face(x);
        let won = truth(&x["is_win"]);
        let mut s = Sum::default();
        s.add(won, num(&x["kills"]), num(&x["deaths"]), num(&x["assists"]));
        let long = num(&m["match_duration"]).max(num(&m["duration"]));
        let kind = match m["game_mode_id"].as_i64() {
            Some(1) => tr!("Partie rapide", "Quick Match"),
            Some(2) => tr!("Classé", "Ranked"),
            _ => tr!("Partie", "Game"),
        };
        GsGame { icon: ss(icon), title: ss(name), sub: ss(format!("{kind}, {}", ago(num(&m["match_time_stamp"]) as i64 * 1000))), kda: ss(format!("{} / {} / {}", s.k, s.d, s.a)), kd: ss(format!("KDA {}", d2(s.kda()))), score: ss(if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }), result: good(won), result_text: ss(if long > 0.0 { crate::text::mmss(long) } else { String::new() }), ..Default::default() }
    }).collect());
    if !lines.is_empty() {
        let card = vec![GsList { title: ss(tr!("Tes héros", "Your heroes")), note: ss(tr!("Les plus joués d'abord.", "Most played first.")), lines: ms(lines) }];
        if games.is_empty() {
            out.left = ms(card);
        } else {
            out.right = ms(card);
        }
    }
}

fn badges(v: &Value) -> Option<GsList> {
    let all: Vec<&Value> = list(&v["all"]).collect();
    let mut done: Vec<&Value> = all.iter().copied().filter(|x| x["done"] == true).collect();
    if all.is_empty() || done.is_empty() {
        return None;
    }
    done.sort_by_key(|x| std::cmp::Reverse(x["at"].as_i64().unwrap_or(0)));
    let lines = done.iter().take(10).map(|x| GsLine { icon: ss(text(&x["icon"])), title: ss(text(&x["name"])), sub: ss(text(&x["text"])), note: ss(x["at"].as_i64().map(|t| ago(t * 1000)).unwrap_or_default()), ..Default::default() }).collect();
    let played = num(&v["hours"]);
    let lately = if played > 0.0 { tf!(" {} heures de jeu ces 2 semaines.", " {} hours played these 2 weeks.", d1(played)) } else { String::new() };
    Some(GsList { title: ss(tf!("Succès Steam : {} sur {}", "Steam achievements: {} of {}", done.len(), all.len())), note: ss(tf!("Les derniers débloqués. Les textes sont en anglais.{lately}", "The latest unlocked.{lately}")), lines: ms(lines) })
}

fn hours(v: &Value, app: i64) -> Option<(f64, f64)> {
    list(&v["response"]["games"]).find(|g| g["appid"].as_i64() == Some(app)).map(|g| (num(&g["playtime_forever"]) / 60.0, num(&g["playtime_2weeks"]) / 60.0))
}

const NOT_GUNS: [&str; 6] = ["headshot", "enemy_weapon", "enemy_blinded", "knife_fight", "against_zoomed_sniper", "decoy"];

fn cs_numbers(v: &Value) -> HashMap<String, f64> {
    list(&v["playerstats"]["stats"]).map(|s| (text(&s["name"]).to_string(), num(&s["value"]))).collect()
}

fn cs_sane(n: &HashMap<String, f64>) -> bool {
    let at = |k: &str| n.get(k).copied().unwrap_or(0.0);
    at("total_wins") <= at("total_rounds_played")
}

fn cs_guns(n: &HashMap<String, f64>) -> Vec<(String, f64, Option<f64>)> {
    let mut out: Vec<(String, f64, Option<f64>)> = n
        .iter()
        .filter_map(|(k, kills)| {
            let gun = k.strip_prefix("total_kills_").filter(|g| !NOT_GUNS.contains(g) && *kills > 0.0)?;
            let shots = n.get(&format!("total_shots_{gun}")).copied().filter(|s| *s > 0.0);
            Some((gun.to_string(), *kills, shots.map(|s| n.get(&format!("total_hits_{gun}")).copied().unwrap_or(0.0) / s)))
        })
        .collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    out
}

fn cs_maps(n: &HashMap<String, f64>) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = n.iter().filter_map(|(k, rounds)| k.strip_prefix("total_rounds_map_").filter(|_| *rounds >= 10.0).map(|m| (m.to_string(), *rounds, n.get(&format!("total_wins_map_{m}")).copied().unwrap_or(0.0)))).filter(|m| m.2 <= m.1).collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    out
}

pub fn outcome(p: &Played) -> i32 {
    match p.us.cmp(&p.them) {
        _ if p.mode == "deathmatch" || p.mode.starts_with("gungame") => 0,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Less => 2,
        std::cmp::Ordering::Equal => 0,
    }
}

fn counter_strike(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, games: &[Played]) {
    let n = cs_numbers(&get("joueur"));
    let icons: HashMap<String, String> = list(&get("armes")).filter_map(|w| Some((text(&w["id"]).strip_prefix("base_weapon-weapon_")?.to_string(), text(&w["image"]).to_string()))).collect();
    let at = |k: &str| n.get(k).copied().unwrap_or(0.0);
    let gun_line = |gun: &str, kills: f64, top: f64, sub: String| {
        let gun = gun.trim_start_matches("weapon_");
        GsLine { icon: ss(icons.get(gun).map(String::as_str).unwrap_or_default()), wide: true, title: ss(pretty(gun)), sub: ss(sub), value: ss(fr(kills as i64)), note: ss("kills"), bar: (kills / top.max(1.0)) as f32, ..Default::default() }
    };
    let add = |p: &Played, s: &mut Sum| s.add(outcome(p) == 1, p.kills as f64, p.deaths as f64, p.assists as f64);
    let mut own = Sum::default();
    games.iter().for_each(|p| add(p, &mut own));
    let time = hours(&get("heures"), 730);
    let (mut left, mut right) = (vec![], vec![]);
    if n.is_empty() {
        if own.n > 0.0 {
            let decided = games.iter().filter(|p| outcome(p) != 0).count() as f64;
            out.sub = ss(tf!("{} suivie{} par Kairo", "{} tracked{:.0} by Kairo", count(own.n, tr!("partie", "game")), crate::lang::s(own.n as usize)));
            out.big = stat(d2(own.kd()), "K/D", good(own.kd() >= 1.0));
            let mut stats = vec![stat(d1(own.k / own.n), tr!("Kills par partie", "Kills per game"), 0), stat(d1(own.a / own.n), tr!("Aides par partie", "Assists per game"), 0)];
            if decided > 0.0 {
                stats.insert(0, stat(pct0(own.w / decided), tr!("de victoires", "win rate"), good(own.w / decided >= 0.5)));
            }
            let mut parts = vec![crate::score::part(own.kd(), 1.0)];
            if decided > 0.0 {
                parts.push(own.w / decided * 100.0);
            }
            let known: Vec<&Played> = games.iter().filter(|p| p.heads.is_some() && p.kills > 0).collect();
            if !known.is_empty() {
                let (heads, kills) = (known.iter().filter_map(|p| p.heads).sum::<i64>() as f64, known.iter().map(|p| p.kills).sum::<i64>() as f64);
                stats.push(stat(pct0((heads / kills).min(1.0)), tr!("Tirs à la tête", "Headshots"), 0));
                parts.push(crate::score::part(heads / kills, 0.45));
            }
            out.score = crate::score::badge(&parts);
            out.stats = ms(stats);
        }
    } else {
        let (kills, deaths) = (at("total_kills"), at("total_deaths").max(1.0));
        out.sub = ss(match time {
            Some((all, two)) if all >= 1.0 => tf!("{} heures de jeu, dont {} ces 2 semaines", "{} hours played, including {} these 2 weeks", fr(all as i64), d1(two)),
            _ => tf!("{} manches jouées", "{} rounds played", fr(at("total_rounds_played") as i64)),
        });
        let sane = cs_sane(&n);
        let mut stats = vec![stat(pct0(at("total_kills_headshot") / kills.max(1.0)), tr!("Tirs à la tête", "Headshots"), 0), stat(pct0(at("total_shots_hit") / at("total_shots_fired").max(1.0)), tr!("Précision", "Accuracy"), 0), stat(fr(at("total_mvps") as i64), "MVP", 0)];
        if sane {
            out.big = stat(d2(kills / deaths), "K/D", good(kills >= deaths));
            let (heads, hit, won) = (at("total_kills_headshot") / kills.max(1.0), at("total_shots_hit") / at("total_shots_fired").max(1.0), at("total_wins") / at("total_rounds_played").max(1.0));
            out.score = crate::score::badge(&[crate::score::part(kills / deaths, 1.0), won * 100.0, crate::score::part(heads, 0.45), crate::score::part(hit, 0.2)]);
            stats.insert(0, stat(fr(kills as i64), "Kills", 0));
            stats.push(stat(pct0(at("total_wins") / at("total_rounds_played").max(1.0)), tr!("Manches gagnées", "Rounds won"), 0));
        } else {
            out.big = stat(fr(kills as i64), "Kills", 0);
        }
        out.stats = ms(stats);
        if at("last_match_rounds") > 0.0 {
            let (k, d) = (at("last_match_kills"), at("last_match_deaths"));
            right.push(GsList { title: ss(tr!("Ta dernière partie", "Your last game")), note: ss(tr!("D'après Steam.", "From Steam.")), lines: ms(vec![
                GsLine { title: ss(tr!("Kills et morts", "Kills and deaths")), sub: ss(format!("K/D {}", d2(k / d.max(1.0)))), value: ss(format!("{k} / {d}")), tone: good(k >= d), ..Default::default() },
                GsLine { title: ss(tr!("Dégâts par manche", "Damage per round")), sub: ss(count(at("last_match_rounds"), tr!("manche", "round"))), value: ss(fr((at("last_match_damage") / at("last_match_rounds")) as i64)), ..Default::default() },
                GsLine { title: ss("MVP"), value: ss(at("last_match_mvps").to_string()), ..Default::default() },
            ]) });
        }
        let guns = cs_guns(&n);
        let top = guns.first().map(|g| g.1).unwrap_or(1.0);
        left.push(GsList { title: ss(tr!("Tes armes", "Your weapons")), note: ss(tr!("Depuis tes débuts, d'après Steam.", "All time, from Steam.")), lines: ms(guns.iter().take(12).map(|(g, k, hit)| gun_line(g, *k, top, hit.map(|h| tf!("Précision {}", "Accuracy {}", pct0(h))).unwrap_or_default())).collect()) });
        let maps = cs_maps(&n);
        if !maps.is_empty() {
            right.push(GsList { title: ss(tr!("Tes cartes", "Your maps")), note: ss(tr!("Part des manches gagnées.", "Share of rounds won.")), lines: ms(maps.iter().take(10).map(|(m, rounds, wins)| GsLine { title: ss(place(m)), sub: ss(count(*rounds, tr!("manche", "round"))), value: ss(pct0(wins / rounds)), tone: good(wins / rounds >= 0.5), bar: (wins / rounds) as f32, ..Default::default() }).collect()) });
        }
    }
    if !games.is_empty() {
        out.strip = ms(games.iter().rev().filter(|p| outcome(p) != 0).take(20).map(|p| outcome(p) == 1).collect());
        out.modes = ms(group(games, |p| cs_mode(&p.mode).to_string(), add).iter().take(4).map(|(k, s)| {
            let free = games.iter().filter(|p| cs_mode(&p.mode) == k).all(|p| outcome(p) == 0);
            let mut m = s.mode(k);
            if free {
                (m.value, m.label, m.tone, m.bar) = (ss(d2(s.kd())), ss("K/D"), 0, (s.kd() / 2.0) as f32);
            }
            m
        }).collect());
        out.games = ms(games.iter().rev().take(20).map(|p| {
            let (kd, end) = (p.kills as f64 / p.deaths.max(1) as f64, outcome(p));
            GsGame { title: ss(place(&p.map)), sub: ss(format!("{}, {}", cs_mode(&p.mode), ago(p.end))), kda: ss(format!("{} / {} / {}", p.kills, p.deaths, p.assists)), kd: ss(format!("K/D {}", d2(kd))), kd_tone: good(kd >= 1.0), score: ss(if p.us + p.them > 0 { tf!("{} à {}", "{} to {}", p.us, p.them) } else { String::new() }), result: end, result_text: ss(match end { 1 => tr!("Victoire", "Victory"), 2 => tr!("Défaite", "Defeat"), _ if p.mode == "deathmatch" => "", _ => tr!("Égalité", "Tie") }), ..Default::default() }
        }).collect());
        let mut held: HashMap<&str, i64> = HashMap::new();
        games.iter().flat_map(|p| &p.weapons).for_each(|(w, k)| *held.entry(w).or_default() += k);
        let mut held: Vec<(&str, i64)> = held.into_iter().collect();
        held.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(y.0)));
        if let Some(top) = held.first().map(|h| h.1 as f64).filter(|_| n.is_empty()) {
            right.push(GsList { title: ss(tr!("Tes armes", "Your weapons")), note: ss(tr!("L'arme en main au moment du kill, dans les parties suivies par Kairo.", "The weapon in hand at the time of the kill, in games tracked by Kairo.")), lines: ms(held.iter().take(10).map(|(w, k)| gun_line(w, *k as f64, top, String::new())).collect()) });
        }
    }
    let bans = cs_bans(games);
    if !bans.is_empty() {
        right.insert(0, GsList { title: ss(tr!("Quelle carte bannir ?", "Which map to ban?")), note: ss(tr!("Tes victoires en Premier et en Compétitif, avec Kairo ouvert. 3 parties au moins par carte.", "Your Premier and Competitive wins, with Kairo open. At least 3 games per map.")), lines: ms(bans) });
    }
    if let Some(l) = cs_faceit(&get("faceit")) {
        right.insert(0, l);
    }
    (out.left, out.right) = (ms(left), ms(right));
    out.note = ss(if n.is_empty() || cs_sane(&n) {
        tr!("Le jeu ne donne pas ton rang ni ta note Premier. Les parties récentes sont celles jouées avec Kairo ouvert.", "The game doesn't share your rank or Premier rating. Recent games are the ones played with Kairo open.")
    } else {
        tr!("Certains compteurs Steam de ce compte se contredisent : Kairo cache le K/D et les victoires calculés avec. Le jeu ne donne pas ton rang ni ta note Premier.", "Some Steam counters of this account contradict each other: Kairo hides the K/D and wins computed from them. The game doesn't share your rank or Premier rating.")
    });
}

fn cs_faceit(v: &Value) -> Option<GsList> {
    let at = |k: &str| num(&v[k]);
    if at("level") < 1.0 {
        return None;
    }
    let mut lines = vec![GsLine { title: ss(tf!("Niveau {}", "Level {}", at("level") as i64)), sub: ss(text(&v["name"])), value: ss(fr(at("elo") as i64)), note: ss("ELO"), ..Default::default() }];
    if at("matches") > 0.0 {
        lines.push(GsLine { title: ss(tr!("Victoires", "Wins")), sub: ss(count(at("matches"), tr!("partie", "game"))), value: ss(pct0(at("wins") / 100.0)), tone: good(at("wins") >= 50.0), bar: (at("wins") / 100.0) as f32, ..Default::default() });
        lines.push(GsLine { title: ss("K/D"), sub: ss(tf!("{} de tirs à la tête", "{} headshots", pct0(at("heads") / 100.0))), value: ss(d2(at("kd"))), tone: good(at("kd") >= 1.0), ..Default::default() });
    }
    lines.extend(list(&v["games"]).take(5).map(|g| {
        let when = num(&g["at"]) as i64;
        let score = text(&g["score"]).replace(" / ", " - ");
        GsLine { title: ss(place(text(&g["map"]))), sub: ss(if when > 0 { format!("{score}, {}", ago(when)) } else { score }), value: ss(format!("{} / {}", num(&g["kills"]), num(&g["deaths"]))), note: ss(if truth(&g["win"]) { tr!("gagnée", "won") } else { tr!("perdue", "lost") }), tone: if truth(&g["win"]) { 1 } else { 2 }, ..Default::default() }
    }));
    Some(GsList { title: ss("FACEIT"), note: ss(tr!("D'après FACEIT, avec ton compte Steam.", "From FACEIT, using your Steam account.")), lines: ms(lines) })
}

fn cs_bans(games: &[Played]) -> Vec<GsLine> {
    let mut maps: std::collections::BTreeMap<&str, (f64, f64)> = Default::default();
    for p in games.iter().filter(|p| ["premier", "competitive"].contains(&p.mode.as_str()) && outcome(p) != 0) {
        let m = maps.entry(p.map.as_str()).or_default();
        *m = (m.0 + 1.0, m.1 + f64::from(u8::from(outcome(p) == 1)));
    }
    let mut maps: Vec<(&str, f64, f64)> = maps.into_iter().filter(|x| x.1 .0 >= 3.0).map(|(k, (n, w))| (k, n, w / n)).collect();
    if maps.len() < 2 {
        return vec![];
    }
    maps.sort_by(|a, b| a.2.total_cmp(&b.2).then(b.1.total_cmp(&a.1)));
    let (low, high) = (maps[0].2, maps[maps.len() - 1].2);
    maps.iter()
        .enumerate()
        .map(|(i, (map, n, rate))| {
            let word = if low == high { "" } else if i == 0 { tr!("à bannir", "ban it") } else if *rate == high { tr!("à garder", "keep it") } else { "" };
            GsLine { title: ss(place(map)), sub: ss(count(*n, tr!("partie", "game"))), value: ss(pct0(*rate)), note: ss(word), tone: good(*rate >= 0.5), bar: *rate as f32, ..Default::default() }
        })
        .collect()
}

fn setup(out: &mut GsData, st: &StatsState, g: &Guide) {
    let key = key_of(&st.game);
    out.setup = st.edit || !st.ready();
    out.can_edit = !out.setup && st.other.is_none();
    out.can_cancel = st.edit;
    out.setup_title = ss(g.title);
    out.setup_text = ss(g.text);
    out.steps = ms(g.steps.iter().map(ss).collect());
    out.link = ss(g.link);
    out.link_text = ss(g.link.trim_start_matches("https://"));
    out.ask_name = !g.name.is_empty();
    out.name_hint = ss(g.name);
    out.platforms = ms(g.plats.iter().map(|(k, l)| opt(format!("gs-plat:{k}"), l, *k == st.plat)).collect());
    out.key_saved = ss(key.map(|k| masked(&k)).unwrap_or_default());
    out.setup_error = ss(&st.msg);
    out.setup_foot = ss(if st.game == "minecraft" { tr!("Ton pseudo va seulement à Mojang, mctiers.net et subtiers.net.", "Your name only goes to Mojang, mctiers.net and subtiers.net.") } else if st.game == "tetrio" { tr!("Ton pseudo va seulement à TETR.IO.", "Your name only goes to TETR.IO.") } else if st.game == "echecs" { tr!("Ton pseudo va seulement au site choisi.", "Your name only goes to the site you pick.") } else if st.game == "dota" { tr!("Le pseudo ou le numéro va seulement à OpenDota.", "The name or number only goes to OpenDota.") } else { "" });
}

pub fn banner(game: &str) -> String {
    if ["echecs", "tetrio", "pubg", "wot", "osu", "wow", "minecraft"].contains(&game) {
        return format!("hd:500:70:50:cover:{game}-fond");
    }
    crate::jeux_plus::steam_app(game).map(|app| format!("hd:500:50:30:{}", crate::jeux_plus::banner(app))).unwrap_or_else(|| format!("hd:500:50:42:{}", crate::welcome::FORTNITE))
}

fn build(st: &StatsState) -> GsData {
    let get = |k: &str| st.data.get(k).cloned().unwrap_or_default();
    let game = st.game.as_str();
    let mut out = GsData { guest: st.other.is_some(), title: ss(if st.other.is_some() { tr!("Stats du joueur", "Player stats") } else { tr!("Mes stats", "My stats") }), banner: ss(banner(game)), error: ss(if st.edit { "" } else { st.err.as_str() }), ..Default::default() };
    let steam = get("steam");
    out.name = ss(steam["name"].as_str().unwrap_or(match game {
        "fortnite" => "Fortnite",
        "cs2" => "Counter-Strike 2",
        "apex" => "Apex Legends",
        "rivals" => "Marvel Rivals",
        "dota" => "Dota 2",
        "pubg" => "PUBG",
        "wot" => "World of Tanks",
        "osu" => "osu!",
        "wow" => "World of Warcraft",
        "minecraft" => "Minecraft",
        "rocket" => "Rocket League",
        "spire" => "Slay the Spire 2",
        "echecs" => tr!("Échecs", "Chess"),
        "tetrio" => "TETR.IO",
        _ => "Deadlock",
    }));
    out.avatar = ss(text(&steam["avatar"]));
    match game {
        "deadlock" => deadlock(&mut out, &get, st.recent, now_ms()),
        "fortnite" => fortnite(&mut out, &get("joueur"), &st.fn_span),
        "dota" if st.data.contains_key("recherche") => dota_search(&mut out, &get("recherche")),
        "dota" => {
            dota(&mut out, &get, st.recent, now_ms());
            use slint::Model;
            out.right = ms(out.right.iter().chain([crate::dota::objectives()]).collect());
        }
        "rocket" => crate::rocket::stats(&mut out),
        "spire" => crate::spire::stats(&mut out),
        "pubg" => crate::pubg::stats(&mut out, &get("joueur"), st.recent),
        "wot" => crate::wot::stats(&mut out, &get("joueur")),
        "osu" => crate::osu::stats(&mut out, &get("joueur")),
        "wow" => crate::wow::stats(&mut out, &get("joueur")),
        "minecraft" => crate::minecraft::stats(&mut out, &get, st.other.is_none()),
        "tetrio" => crate::tetrio::stats(&mut out, &get),
        "echecs" => crate::echecs::stats(&mut out, &get("joueur"), &st.account().plat, st.other.is_none()),
        "apex" => apex(&mut out, &get("joueur")),
        "rivals" => rivals(&mut out, &get("joueur"), &get("heros")),
        _ if st.other.is_some() => counter_strike(&mut out, &get, &[]),
        _ => {
            let me = crate::page_jeux::steam_id().map(|i| (i + BASE_ID).to_string()).unwrap_or_default();
            let games: Vec<Played> = crate::cs2::games().into_iter().filter(|p| me.is_empty() || p.who == me).collect();
            counter_strike(&mut out, &get, &games);
            if crate::cs2::installed() && !crate::cs2::is_linked() {
                (out.tip_title, out.tip_text, out.tip_button, out.tip_key) = (ss(tr!("Suis tes parties une par une", "Track your games one by one")), ss(tr!("Relie le jeu : Kairo garde alors ton score, tes kills et tes tirs à la tête après chaque partie. C'est la méthode officielle de Valve. Redémarre le jeu ensuite.", "Link the game: Kairo then keeps your score, kills and headshots after each game. This is Valve's official method. Restart the game afterwards.")), ss(tr!("Relier le jeu", "Link the game")), ss("cs2-link"));
            } else if games.is_empty() && crate::cs2::is_linked() {
                (out.tip_title, out.tip_text) = (ss(tr!("Le jeu est relié", "The game is linked")), ss(tr!("Joue avec Kairo ouvert : ta partie s'ajoute ici dès qu'elle se termine.", "Play with Kairo open: your game is added here as soon as it ends.")));
            } else if games.is_empty() && get("joueur").is_null() && !st.busy {
                (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie à montrer", "No games to show")), ss(tr!("Installe Counter-Strike 2 et ouvre Steam sur ce PC. Kairo trouve ton compte tout seul, puis garde tes parties.", "Install Counter-Strike 2 and open Steam on this PC. Kairo finds your account on its own, then keeps your games.")));
            }
        }
    }
    if let Some(card) = badges(&get("succes")) {
        use slint::Model;
        if out.left.row_count() == 0 && out.games.row_count() == 0 {
            out.left = ms(vec![card]);
        } else {
            out.right = ms(out.right.iter().chain([card]).collect());
        }
    }
    if ["apex", "rivals"].contains(&game) {
        let steam_closed = steam["public"] == false;
        out.note = ss(match (game, steam_closed) {
            _ if st.other.is_some() => if game == "apex" { tr!("Données d'Apex Legends Status.", "Data from Apex Legends Status.") } else { tr!("Données de rivalstracker.com.", "Data from rivalstracker.com.") },
            (_, true) => tr!("Ton profil Steam est privé : Kairo ne peut pas lire tes succès.", "Your Steam profile is private: Kairo can't read your achievements."),
            ("apex", _) => tr!("Données d'Apex Legends Status et de Steam. Les parties une par une ne sont pas ouvertes au public.", "Data from Apex Legends Status and Steam. Individual games aren't publicly available."),
            _ => tr!("Données de rivalstracker.com et de Steam.", "Data from rivalstracker.com and Steam."),
        });
    }
    if let Some(g) = guide(game) {
        setup(&mut out, st, g);
    } else if !["rocket", "spire"].contains(&game) && st.me().is_none() {
        out.error = ss(tr!("Ouvre Steam une première fois sur ce PC pour que Kairo trouve ton compte.", "Open Steam once on this PC so Kairo can find your account."));
    }
    if st.other.is_some() {
        use slint::Model;
        use crate::joueurs::of_them;
        let lists = |m: slint::ModelRc<GsList>| ms(m.iter().map(|l| GsList { title: ss(of_them(&l.title)), note: ss(of_them(&l.note)), ..l }).collect::<Vec<_>>());
        (out.left, out.right) = (lists(out.left), lists(out.right));
        out.tip_text = ss("");
        (out.tip_button, out.tip_key) = Default::default();
        out.games_title = ss(of_them(&out.games_title));
        out.note = ss(if st.err.is_empty() { of_them(&out.note) } else { String::new() });
        out.periods = ms(out.periods.iter().map(|o| crate::Opt { label: ss(of_them(&o.label)), ..o }).collect::<Vec<_>>());
        (out.button, out.button_key) = (ss(tr!("Revenir à mes stats", "Back to my stats")), ss(format!("go:{}", crate::joueurs::page(game).unwrap_or_default())));
    }
    let main = if game == "deadlock" { "parties" } else { "joueur" };
    out.loading |= st.busy && !st.data.contains_key(main) && !st.data.contains_key("recherche");
    out
}

pub fn render(a: &mut App) {
    let mut out = build(&a.gs);
    if a.gs.who.is_none() && a.gs.other.is_none() && !out.setup && !out.loading && out.error.is_empty() {
        use slint::Model;
        let now = crate::annee::year_of(now_ms());
        let games: Vec<_> = [now - 1, now].iter().flat_map(|y| crate::annee::of(a, *y, &a.gs.game).games).collect();
        if let Some(l) = crate::horaires::list(&games) {
            out.right = ms(out.right.iter().chain([l]).collect());
        }
        if a.gs.game == "cs2" {
            let cs_games = crate::cs2::games();
            let mut extra = vec![];
            if let Some(b) = a.gs.data.get("bans").and_then(|v| crate::cs2::vac_summary(v)) {
                extra.push(b);
            }
            extra.extend(crate::cs2::coaching(&cs_games));
            extra.extend(crate::cs2::premier_maps(&cs_games));
            extra.extend(crate::cs2::economy(&cs_games));
            if !extra.is_empty() {
                out.right = ms(out.right.iter().chain(extra).collect());
            }
        }
    }
    a.data().set_gs(out);
}

fn save(a: &mut App) {
    let game = a.gs.game.clone();
    let Some(g) = guide(&game) else { return };
    let key = a.data().get_gs_key().trim().to_string();
    let name = a.data().get_gs_name().trim().to_string();
    let own = game == "dota" && name.is_empty() && crate::page_jeux::steam_id().is_some();
    a.gs.msg = if !g.name.is_empty() && !own && (name.is_empty() || name.chars().count() > 64) {
        tr!("Écris ton pseudo.", "Type your name.").into()
    } else if !key.is_empty() && !valid_key(&key) {
        tr!("Cette clé n'a pas la bonne forme. Copie-la en entier, sans espace.", "This key doesn't have the right format. Copy all of it, without spaces.").into()
    } else {
        String::new()
    };
    if !a.gs.msg.is_empty() {
        return render(a);
    }
    if !key.is_empty() {
        store::set(&key_slot(&game), key);
    }
    if !g.name.is_empty() {
        let new = Account { name, plat: if game == "dota" { String::new() } else { a.gs.plat.clone() } };
        store::save(&account_slot(&game), &new);
        crate::comptes::note(&game, &format!("{}:{}", new.plat, new.name));
    }
    if game == "dota" && a.route() != "o-stats" {
        return a.go("o-stats");
    }
    open(a, &game, None);
}

pub fn action(a: &mut App, key: &str) -> bool {
    let (game, who, other) = (a.gs.game.clone(), a.gs.who, a.gs.other.clone());
    match key {
        "gs-save" => save(a),
        "gs-edit" => {
            a.gs.edit = true;
            render(a);
        }
        "gs-cancel" => open(a, &game, who),
        "gs-forget" => {
            store::remove(&[key_slot(&game)]);
            a.toast(tr!("Clé effacée de ce PC", "Key deleted from this PC"));
            open(a, &game, who);
        }
        _ => {
            if let Some(p) = key.strip_prefix("gs-plat:") {
                a.gs.plat = p.into();
                render(a);
            } else if let Some(s) = key.strip_prefix("gs-span:") {
                if game == "fortnite" {
                    a.gs.fn_span = s.into();
                }
                a.gs.recent = !s.is_empty();
                if ["fortnite", "dota"].contains(&game.as_str()) {
                    open_as(a, &game, who, other);
                } else {
                    render(a);
                }
            } else {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn cs_compteurs_impossibles() {
        let n = |wins: f64| HashMap::from([("total_wins".to_string(), wins), ("total_rounds_played".to_string(), 935.0), ("total_deaths".to_string(), 876.0), ("total_rounds_map_a".to_string(), 25.0), ("total_wins_map_a".to_string(), 115.0)]);
        assert!(cs_sane(&n(400.0)) && !cs_sane(&n(5307.0)));
        assert!(cs_maps(&n(400.0)).is_empty());
    }

    #[test]
    fn keys_stay_hidden() {
        assert_eq!((masked("abcd"), masked("0123456789abcdef")), ("••••".into(), "••••cdef".into()));
        assert!(valid_key("0123-4567") && !valid_key("court") && !valid_key("avec un espace"));
        assert!(address("https://api.steampowered.com/x", &[("steamid", "1")]).unwrap().as_str().ends_with("?steamid=1"));
    }

    #[test]
    fn steam_pages_are_read() {
        let p = steam_profile("<?xml?><profile>\n<steamID64>1</steamID64><steamID><![CDATA[A &amp; B]]></steamID><privacyState>public</privacyState><avatarFull><![CDATA[u]]></avatarFull></profile>").unwrap();
        assert_eq!(p, json!({"name": "A & B", "avatar": "u", "public": true}));
        assert!(steam_profile("<html></html>").is_none());
        let s = steam_badges("<playerstats><privacyState>public</privacyState><stats><hoursPlayed>1.5</hoursPlayed></stats><achievements><achievement closed=\"1\"><iconClosed><![CDATA[i]]></iconClosed><name><![CDATA[Un]]></name><description><![CDATA[x]]></description><unlockTimestamp>5</unlockTimestamp></achievement><achievement closed=\"0\"><name><![CDATA[Deux]]></name></achievement></achievements></playerstats>").unwrap();
        assert_eq!((s["hours"].as_f64(), s["all"][0]["at"].as_i64()), (Some(1.5), Some(5)));
        let card = badges(&s).unwrap();
        assert_eq!((card.title.as_str(), card.lines.row_count()), ("Succès Steam : 1 sur 2", 1));
    }

    #[test]
    fn deadlock_counts_real_games() {
        let game = |mode: i64, won: bool, at: i64| json!({"hero_id": 1, "game_mode": 1, "match_mode": mode, "match_result": 1, "player_team": i32::from(won), "player_kills": 6, "player_deaths": 2, "player_assists": 4, "net_worth": 30000, "match_duration_s": 1800, "start_time": at});
        let data = HashMap::from([("parties", json!([game(4, true, 100), game(1, false, 100), game(2, true, 100)])), ("heros", json!([{"id": 1, "name": "Abrams", "images": {"icon_image_small": "i"}}])), ("rang", json!({"badge": 116})), ("rangs", json!([{"tier": 11, "name": "Éternus", "images": {"large": "r"}}]))]);
        let get = |k: &str| Arc::new(data.get(k).cloned().unwrap_or_default());
        let mut out = GsData::default();
        deadlock(&mut out, &get, false, 0);
        assert_eq!((out.big.value.as_str(), out.rank.as_str(), out.modes.row_count(), out.games.row_count()), ("50,0%", "Éternus 6", 2, 2));
        assert_eq!(out.right.row_data(0).unwrap().lines.row_data(0).unwrap().title, "Abrams");
        let mut late = GsData::default();
        deadlock(&mut late, &get, true, 100 * DAY);
        assert_eq!(late.games.row_count(), 0);
    }

    #[test]
    fn dota_player() {
        let game = |slot: i64, radiant: bool, at: i64| json!({"item_0": 1, "item_1": 0, "item_2": 77, "hero_id": 1, "player_slot": slot, "radiant_win": radiant, "game_mode": 22, "kills": 6, "deaths": 2, "assists": 4, "duration": 1800, "start_time": at});
        let data = HashMap::from([
            ("joueur", json!({"profile": {"personaname": "J", "avatarfull": "a"}, "rank_tier": 42, "leaderboard_rank": null})),
            ("bilan", json!({"win": 3, "lose": 1})),
            ("miens", json!([{"hero_id": 2, "games": 1, "win": 0}, {"hero_id": 1, "games": 3, "win": 3}, {"hero_id": 9, "games": 0, "win": 0}])),
            ("totaux", json!([{"field": "kills", "n": 4, "sum": 20}, {"field": "deaths", "n": 4, "sum": 10}, {"field": "assists", "n": 4, "sum": 30}, {"field": "duration", "n": 4, "sum": 7200}])),
            ("modes", json!({"game_mode": {"1": {"games": 1, "win": 1}, "22": {"games": 2, "win": 1}, "23": {"games": 1, "win": 1}}})),
            ("parties", json!([game(0, true, 100), game(130, true, 100), game(130, false, 100)])),
            ("objets", json!({"blink": {"id": 1, "img": "/apps/dota2/images/dota_react/items/blink.png?t=1"}, "x": {"id": 5}})),
            ("heros", json!([{"id": 1, "name": "npc_dota_hero_axe", "localized_name": "Axe"}, {"id": 2, "name": "npc_dota_hero_lina", "localized_name": "Lina"}])),
        ]);
        let get = |k: &str| Arc::new(data.get(k).cloned().unwrap_or_default());
        let mut out = GsData::default();
        dota(&mut out, &get, false, 0);
        assert_eq!((out.name.as_str(), out.rank.as_str(), out.big.value.as_str(), out.stats.row_data(0).unwrap().value.as_str()), ("J", "Archon 2", "75,0%", "5,00"));
        assert_eq!((out.modes.row_count(), out.modes.row_data(0).unwrap().sub.as_str()), (2, "3 parties"));
        assert_eq!(out.right.row_data(0).unwrap().lines.row_data(0).unwrap().title, "Axe");
        assert_eq!(out.strip.iter().collect::<Vec<_>>(), [true, false, true]);
        assert!(out.games.row_data(0).unwrap().items.iter().eq([slint::SharedString::from("https://cdn.cloudflare.steamstatic.com/apps/dota2/images/dota_react/items/blink.png")]));
        let mut late = GsData::default();
        dota(&mut late, &get, true, 100 * DAY);
        assert_eq!(late.games.row_count(), 0);
        let mut hidden = GsData::default();
        dota(&mut hidden, &|k: &str| Arc::new(match k { "joueur" => json!({"profile": {"personaname": null}, "rank_tier": null}), "bilan" => json!({"win": 0, "lose": 0}), _ => Value::Null }), false, 0);
        assert!(!hidden.tip_title.is_empty() && hidden.rank.is_empty() && hidden.big.value.is_empty());
    }

    #[test]
    fn dota_search_and_choice() {
        let mut out = GsData::default();
        dota_search(&mut out, &json!([{"account_id": 7, "personaname": "A", "last_match_time": "2026-12-24T12:47:41.000Z"}, {"personaname": "sans numéro"}, {"account_id": 8, "personaname": "A"}]));
        let l = out.left.row_data(0).unwrap().lines;
        assert_eq!((l.row_count(), l.row_data(0).unwrap().route.as_str(), l.row_data(1).unwrap().sub.as_str()), (2, "o-stats/7", "Aucune partie connue"));
        let mut none = GsData::default();
        dota_search(&mut none, &json!([]));
        assert_eq!((none.left.row_count(), none.tip_title.is_empty()), (0, false));
        let acc = |name: &str, plat: &str| Account { name: name.into(), plat: plat.into() };
        assert_eq!(dota_target(None, &acc("", ""), Some(5)), Some(5));
        assert_eq!(dota_target(None, &acc("Pseudo", ""), Some(5)), None);
        assert_eq!(dota_target(None, &acc("Pseudo", "9"), Some(5)), Some(9));
        assert_eq!(dota_target(Some(3), &acc("Pseudo", "9"), Some(5)), Some(3));
    }

    #[test]
    fn fortnite_modes() {
        let m = json!({"matches": 100, "wins": 10, "winRate": 10.0, "kd": 1.5, "kills": 135, "killsPerMatch": 1.35, "minutesPlayed": 600, "top10": 40});
        let mut out = GsData::default();
        fortnite(&mut out, &json!({"data": {"account": {"name": "Joueur"}, "battlePass": {"level": 42}, "stats": {"all": {"overall": m, "solo": m, "duo": null}, "gamepad": {"overall": m}, "touch": null}}}), "");
        assert_eq!((out.name.as_str(), out.rank.as_str(), out.big.value.as_str(), out.modes.row_count(), out.left.row_count()), ("Joueur", "Niveau 42", "10", 1, 1));
    }

    #[test]
    fn only_passing_failures_are_tried_again() {
        assert!(passing("502 Bad Gateway") && passing("503") && !passing("501") && !passing("404 Not Found") && !passing("429") && !passing("format"));
    }

    #[test]
    fn apex_reads_both_shapes() {
        assert_eq!(fields(&json!({"data": [{"name": "BR Kills", "value": 12}, {"name": "X", "value": 0}]})), vec![("BR Kills".to_string(), 12.0)]);
        assert_eq!(fields(&json!({"kills": "7", "ImgAssets": {"icon": "i"}})), vec![("kills".to_string(), 7.0)]);
        let mut out = GsData::default();
        apex(&mut out, &json!({"global": {"name": "A", "level": 78, "rank": {"rankName": "Gold", "rankDiv": 2, "rankScore": 5400}}, "legends": {"all": {"Wraith": {"data": {"kills": {"name": "Kills", "value": 24}}, "ImgAssets": {"icon": "http://x/i.png"}}, "Octane": {"ImgAssets": {}}}}, "total": {"kills": {"name": "Kills", "value": 24}}}));
        assert_eq!((out.rank.as_str(), out.stats.row_count(), out.left.row_data(0).unwrap().lines.row_count()), ("Or 2", 1, 1));
        assert!((1..=100).contains(&out.score.score.parse::<i64>().unwrap()));
        assert_eq!(out.left.row_data(0).unwrap().lines.row_data(0).unwrap().icon, "https://x/i.png");
        let total = json!({"career_kills": {"name": "Career Kills", "value": 5166}, "specialEvent_kills": {"name": "BR Kills", "value": 6000}, "kd": {"name": "KD", "value": "5.91"}, "games_played": {"name": "BR Games played", "value": 304}});
        assert_eq!(apex_known(&total), vec![("Kills", 5166.0), ("Parties", 304.0)]);
    }

    #[test]
    fn rivals_joins_ranked_and_quick() {
        let hero = json!({"hero_id": 1018, "hero_name": "doctor strange", "matches": 10, "wins": 6, "kills": 50, "deaths": 20, "assists": 30});
        let side = json!({"total_matches": 10, "total_wins": 6, "total_kills": 50, "total_deaths": 20, "total_assists": 30, "total_mvp": 2});
        let mut out = GsData::default();
        rivals(&mut out, &json!({"player": {"name": "J", "level": "30", "rank": {"rank": "Gold 2"}}, "overall_stats": {"ranked": side, "unranked": side}, "heroes_ranked": [hero], "heroes_unranked": [hero, "x"], "match_history": [{"match_time_stamp": 1, "game_mode_id": 2, "player_performance": {"hero_id": 1018, "kills": 5, "deaths": 1, "assists": 2, "is_win": {"score": 1, "is_win": true}}}]}), &json!({"heroes": {"1018": {"name": "Doctor Strange", "image": "f"}}}));
        let line = out.right.row_data(0).unwrap().lines.row_data(0).unwrap();
        assert_eq!((line.title.as_str(), line.icon.as_str(), line.sub.as_str()), ("Doctor Strange", "f", "20 parties, KDA 4,00"));
        assert_eq!((out.big.value.as_str(), out.games.row_data(0).unwrap().result), ("60,0%", 1));
    }

    #[test]
    fn faceit_shows_only_with_a_level() {
        use slint::Model;
        assert!(cs_faceit(&Value::Null).is_none() && cs_faceit(&json!({"level": 0})).is_none());
        let l = cs_faceit(&json!({"name": "J", "level": 7, "elo": 1450, "matches": 120, "wins": 53, "kd": 1.12, "heads": 47, "games": [{"at": 0, "map": "de_mirage", "win": true, "kills": 20, "deaths": 15, "score": "13 / 8"}]})).unwrap();
        assert_eq!(l.lines.iter().map(|x| x.value.to_string()).collect::<Vec<_>>(), [fr(1450), pct0(0.53), d2(1.12), "20 / 15".to_string()]);
        assert_eq!(l.lines.row_data(3).unwrap().sub, "13 - 8");
    }

    #[test]
    fn the_map_to_ban_is_the_one_lost_most() {
        let play = |map: &str, mode: &str, us: i64| Played { map: map.into(), mode: mode.into(), us, them: 10, ..Default::default() };
        let mut games = vec![play("de_nuke", "premier", 13), play("de_nuke", "premier", 13), play("de_nuke", "competitive", 5)];
        assert!(cs_bans(&games).is_empty());
        games.extend([play("de_mirage", "premier", 3), play("de_mirage", "premier", 13), play("de_mirage", "premier", 4)]);
        games.extend([play("de_dust2", "premier", 1), play("de_mirage", "casual", 13), play("de_mirage", "premier", 10)]);
        let l = cs_bans(&games);
        assert_eq!(l.iter().map(|x| (x.value.to_string(), x.note.to_string(), x.tone)).collect::<Vec<_>>(), [("33%".into(), "à bannir".into(), 2), ("67%".into(), "à garder".into(), 1)]);
    }

    #[test]
    fn counter_strike_uses_steam_then_own_games() {
        let v = json!({"playerstats": {"stats": [{"name": "total_kills", "value": 200}, {"name": "total_deaths", "value": 100}, {"name": "total_kills_headshot", "value": 80}, {"name": "total_kills_ak47", "value": 90}, {"name": "total_shots_ak47", "value": 1000}, {"name": "total_hits_ak47", "value": 200}, {"name": "total_rounds_map_de_nuke", "value": 40}, {"name": "total_wins_map_de_nuke", "value": 22}]}});
        let n = cs_numbers(&v);
        assert_eq!((cs_guns(&n), cs_maps(&n)), (vec![("ak47".to_string(), 90.0, Some(0.2))], vec![("de_nuke".to_string(), 40.0, 22.0)]));
        let mut out = GsData::default();
        counter_strike(&mut out, &|k: &str| Arc::new(if k == "joueur" { v.clone() } else { Value::Null }), &[]);
        assert_eq!((out.big.value.as_str(), out.left.row_count(), out.right.row_count()), ("2,00", 1, 1));
        let p = Played { map: "de_nuke".into(), mode: "premier".into(), us: 13, them: 7, kills: 20, deaths: 10, heads: Some(10), weapons: [("weapon_ak47".to_string(), 12)].into(), ..Default::default() };
        let mut own = GsData::default();
        counter_strike(&mut own, &|_: &str| Arc::new(Value::Null), &[p]);
        assert_eq!((own.big.value.as_str(), own.games.row_data(0).unwrap().score.as_str(), own.right.row_count()), ("2,00", "13 à 7", 1));
        assert_eq!(hours(&json!({"response": {"games": [{"appid": 730, "playtime_forever": 6000}]}}), 730), Some((100.0, 0.0)));
    }

    #[test]
    fn fortnite_v3_and_v2_compatibility() {
        let v3 = json!({
            "data": {
                "account": {"name": "Ninja"},
                "battleRoyale": {
                    "summary": [
                        {
                            "family": "br",
                            "overall": {"kills": 200, "matchesPlayed": 50, "minutesPlayed": 600, "wins": 10, "playersOutlived": 1500, "calculated": {"deaths": 40, "kd": 5.0, "winRate": 20.0, "killsPerMatch": 4.0}},
                            "inputs": [{"input": "keyboardMouse", "matchesPlayed": 50, "wins": 10, "kills": 200, "calculated": {"kd": 5.0}}]
                        },
                        {
                            "family": "br_arena",
                            "overall": {"matchesPlayed": 13}
                        }
                    ],
                    "entries": [
                        {"family": "br", "playlist": "playlist_defaultsolo", "input": "keyboardMouse", "matchesPlayed": 30, "wins": 6, "kills": 120, "top10": 15},
                        {"family": "br", "playlist": "playlist_nobuildbr_duo", "input": "keyboardMouse", "matchesPlayed": 15, "wins": 3, "kills": 60, "top5": 8},
                        {"family": "br", "playlist": "playlist_showdownalt_duos", "input": "keyboardMouse", "matchesPlayed": 5, "wins": 1, "kills": 20}
                    ]
                },
                "battlePass": [
                    {"season": 42, "chapter": 7, "chapterSeason": 4, "isCurrent": true, "level": 37, "progress": 4},
                    {"season": 41, "chapter": 7, "chapterSeason": 3, "isCurrent": false, "level": 22, "progress": 56}
                ]
            }
        });
        let mut out3 = GsData::default();
        fortnite(&mut out3, &v3, "");
        assert_eq!(out3.name.as_str(), "Ninja");
        assert_eq!(out3.big.value.as_str(), "10");
        assert!(out3.rank.contains("37"));
        assert_eq!(out3.periods.row_count(), 4);
        assert_eq!(out3.modes.row_count(), 2);
        assert_eq!(out3.left.row_count(), 2);
        assert_eq!(out3.right.row_count(), 2);
        assert_eq!(fn_totals(&v3["data"]), (50, 10));
        let (win, s, e) = fn_window("7");
        assert!(win == "custom" && s.is_some() && e.is_some());
        let v2 = json!({"data": {"account": {"name": "Old"}, "battlePass": {"level": 12}, "stats": {"all": {"overall": {"matches": 20, "wins": 2, "winRate": 10.0, "kd": 1.5, "kills": 27, "killsPerMatch": 1.35, "minutesPlayed": 240, "playersOutlived": 800}, "solo": {"matches": 20, "wins": 2, "winRate": 10.0, "kd": 1.5, "kills": 27, "top10": 8}}}}});
        let mut out2 = GsData::default();
        fortnite(&mut out2, &v2, "season");
        assert_eq!((out2.name.as_str(), out2.big.value.as_str(), out2.modes.row_count()), ("Old", "2", 1));
    }
}
