use crate::lang::Tr;
use crate::page_jeux::Line;
use crate::page_profile::{iconed, toned, txt};
use crate::text::{ago, d1, fr};
use crate::{ms, ss, stat, GsData, GsLine, GsList, GsMode};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const API: &str = "https://api.mojang.com/users/profiles/minecraft";
pub const VERSIONS: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";
pub const TIERS: &str = "https://mctiers.net/api/v2";

pub const MODES: [(&str, &str); 9] = [("vanilla", "Vanilla"), ("sword", "Sword"), ("uhc", "UHC"), ("pot", "Pot"), ("nethop", "NethPot"), ("smp", "SMP"), ("axe", "Axe"), ("mace", "Mace"), ("spear", "Spear")];

pub const SUB: &str = "https://subtiers.net/api/v2";

pub const SUB_MODES: [(&str, &str); 12] = [("dia_crystal", "Diamond Vanilla"), ("dia_smp", "Diamond SMP"), ("og_vanilla", "OG Vanilla"), ("trident", "Trident"), ("elytra", "Elytra"), ("bed", "Bed"), ("bow", "Bow"), ("minecart", "Minecart"), ("creeper", "Creeper"), ("speed", "Speed"), ("debuff", "DeBuff"), ("manhunt", "Manhunt")];

const WORDS: [(&str, Tr); 52] = [
    ("stone", Tr("Pierre", "Stone")),
    ("deepslate", Tr("Ardoise des abîmes", "Deepslate")),
    ("cobblestone", Tr("Pierres", "Cobblestone")),
    ("dirt", Tr("Terre", "Dirt")),
    ("grass_block", Tr("Bloc d'herbe", "Grass Block")),
    ("sand", Tr("Sable", "Sand")),
    ("gravel", Tr("Gravier", "Gravel")),
    ("netherrack", Tr("Netherrack", "Netherrack")),
    ("andesite", Tr("Andésite", "Andesite")),
    ("diorite", Tr("Diorite", "Diorite")),
    ("granite", Tr("Granite", "Granite")),
    ("tuff", Tr("Tuf", "Tuff")),
    ("coal_ore", Tr("Minerai de charbon", "Coal Ore")),
    ("iron_ore", Tr("Minerai de fer", "Iron Ore")),
    ("copper_ore", Tr("Minerai de cuivre", "Copper Ore")),
    ("gold_ore", Tr("Minerai d'or", "Gold Ore")),
    ("diamond_ore", Tr("Minerai de diamant", "Diamond Ore")),
    ("deepslate_diamond_ore", Tr("Minerai de diamant des abîmes", "Deepslate Diamond Ore")),
    ("deepslate_iron_ore", Tr("Minerai de fer des abîmes", "Deepslate Iron Ore")),
    ("redstone_ore", Tr("Minerai de redstone", "Redstone Ore")),
    ("ancient_debris", Tr("Débris antiques", "Ancient Debris")),
    ("obsidian", Tr("Obsidienne", "Obsidian")),
    ("oak_log", Tr("Bûche de chêne", "Oak Log")),
    ("birch_log", Tr("Bûche de bouleau", "Birch Log")),
    ("spruce_log", Tr("Bûche de sapin", "Spruce Log")),
    ("oak_leaves", Tr("Feuilles de chêne", "Oak Leaves")),
    ("short_grass", Tr("Herbe", "Short Grass")),
    ("wheat", Tr("Blé", "Wheat")),
    ("sugar_cane", Tr("Canne à sucre", "Sugar Cane")),
    ("end_stone", Tr("Pierre de l'End", "End Stone")),
    ("torch", Tr("Torche", "Torch")),
    ("zombie", Tr("Zombie", "Zombie")),
    ("skeleton", Tr("Squelette", "Skeleton")),
    ("creeper", Tr("Creeper", "Creeper")),
    ("spider", Tr("Araignée", "Spider")),
    ("cave_spider", Tr("Araignée venimeuse", "Cave Spider")),
    ("enderman", Tr("Enderman", "Enderman")),
    ("witch", Tr("Sorcière", "Witch")),
    ("slime", Tr("Slime", "Slime")),
    ("drowned", Tr("Noyé", "Drowned")),
    ("husk", Tr("Zombie momifié", "Husk")),
    ("phantom", Tr("Phantom", "Phantom")),
    ("blaze", Tr("Blaze", "Blaze")),
    ("ghast", Tr("Ghast", "Ghast")),
    ("piglin", Tr("Piglin", "Piglin")),
    ("zombified_piglin", Tr("Piglin zombifié", "Zombified Piglin")),
    ("warden", Tr("Warden", "Warden")),
    ("ender_dragon", Tr("Ender Dragon", "Ender Dragon")),
    ("cow", Tr("Vache", "Cow")),
    ("pig", Tr("Cochon", "Pig")),
    ("sheep", Tr("Mouton", "Sheep")),
    ("chicken", Tr("Poule", "Chicken")),
];

pub fn valid(name: &str) -> bool {
    let n = name.len();
    (3..=16).contains(&n) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn word(key: &str) -> String {
    let key = key.trim_start_matches("minecraft:");
    WORDS.iter().find(|x| x.0 == key).map(|x| x.1.get().to_string()).unwrap_or_else(|| crate::jeux_plus::title_case(&key.replace([':', '_'], " ")))
}

#[derive(Clone, Default)]
struct World {
    name: String,
    at: i64,
    hours: f64,
    deaths: f64,
    mobs: f64,
    km: f64,
    mined: HashMap<String, f64>,
    killed: HashMap<String, f64>,
    by: HashMap<String, f64>,
}

impl World {
    fn read(&mut self, v: &Value) {
        let s = &v["stats"];
        let all = |k: &str| -> HashMap<String, f64> { s[k].as_object().into_iter().flatten().map(|(k, n)| (k.clone(), num(n))).collect() };
        let c = all("minecraft:custom");
        let one = |k: &str| c.get(&format!("minecraft:{k}")).copied().unwrap_or(0.0);
        self.hours = one("play_time").max(one("play_one_minute")) / 72_000.0;
        self.deaths = one("deaths");
        self.mobs = one("mob_kills");
        self.km = c.iter().filter(|x| x.0.ends_with("_one_cm") && !x.0.ends_with(":fall_one_cm")).map(|x| x.1).sum::<f64>() / 100_000.0;
        self.mined = all("minecraft:mined");
        self.killed = all("minecraft:killed");
        self.by = all("minecraft:killed_by");
    }
}

fn mine_of(world: &Path, id: &str) -> Option<PathBuf> {
    let files: Vec<PathBuf> = ["players/stats", "stats"].iter().filter_map(|d| std::fs::read_dir(world.join(d)).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    let owner = |p: &PathBuf| p.file_stem().map(|x| x.to_string_lossy().replace('-', "").to_lowercase()).unwrap_or_default();
    files.iter().find(|p| !id.is_empty() && owner(p) == id).or(files.first().filter(|_| files.len() == 1)).cloned()
}

fn homes() -> Vec<PathBuf> {
    if let Some(d) = std::env::var_os("KAIRO_MINECRAFT_DIR") {
        return vec![d.into()];
    }
    if crate::net::faked() {
        return vec![];
    }
    let at = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    let (app, user) = (at("APPDATA"), at("USERPROFILE"));
    let mut out = vec![app.join(".minecraft/saves")];
    for (root, tails) in [(app.join("PrismLauncher/instances"), &[".minecraft/saves", "minecraft/saves"][..]), (app.join("ModrinthApp/profiles"), &["saves"]), (user.join("curseforge/minecraft/Instances"), &["saves"])] {
        for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
            out.extend(tails.iter().map(|t| e.path().join(t)));
        }
    }
    out
}

#[derive(Default)]
struct Journal {
    path: PathBuf,
    read: u64,
    server: String,
}

static JOURNAL: Mutex<Option<Journal>> = Mutex::new(None);

fn journals() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = homes().iter().filter_map(|h| h.parent().map(|p| p.join("logs/latest.log"))).collect();
    if !crate::net::faked() {
        let lunar = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".lunarclient");
        let list = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path());
        all.extend(list(lunar.join("logs/game")).filter(|p| p.extension().is_some_and(|x| x == "log")));
        all.extend(list(lunar.join("profiles")).map(|p| p.join("logs/latest.log")));
    }
    all
}

fn last_server(text: &str) -> Option<String> {
    text.lines().rev().find_map(|l| {
        let said = l.rsplit_once("INFO]: ")?.1;
        if said.starts_with("Starting integrated minecraft server") {
            return Some(String::new());
        }
        let (host, port) = said.strip_prefix("Connecting to ")?.split_once(", ")?;
        port.trim().parse::<u16>().ok()?;
        Some(host.trim().trim_end_matches('.').to_lowercase())
    })
}

const HOME_HOSTS: [&str; 16] = ["aternos.me", "aternos.host", "exaroton.me", "minehut.gg", "ngrok.io", "ngrok-free.app", "playit.gg", "joinmc.link", "ply.gg", "no-ip.org", "ddns.net", "hopto.org", "zapto.org", "duckdns.org", "e4mc.link", "local"];

fn shown_host(host: &str) -> bool {
    let named = host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) && host.chars().any(|c| c.is_ascii_alphabetic());
    named && !HOME_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

static ICONS: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

pub fn icon(server: &str) -> Option<String> {
    let url = format!("https://eu.mc-api.net/v3/server/favicon/{server}");
    let mut known = ICONS.lock().unwrap_or_else(|e| e.into_inner());
    let known = known.get_or_insert_with(HashMap::new);
    if let Some(ok) = known.get(server) {
        return ok.then_some(url);
    }
    known.insert(server.into(), false);
    let server = server.to_string();
    crate::spawn(async move {
        let got = crate::net::net().web.get(url).send().await;
        if got.is_ok_and(|r| r.status().is_success()) {
            ICONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(server, true);
        }
    });
    None
}

pub fn server() -> String {
    use std::io::{Read, Seek, SeekFrom};
    let newest = journals().into_iter().filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).max_by_key(|x| x.0);
    let Some((_, path)) = newest else { return String::new() };
    let mut slot = JOURNAL.lock().unwrap_or_else(|e| e.into_inner());
    let j = slot.get_or_insert_with(Journal::default);
    if j.path != path {
        *j = Journal { path, ..Default::default() };
    }
    let Ok(mut f) = std::fs::File::open(&j.path) else { return String::new() };
    if f.metadata().map_or(0, |m| m.len()) < j.read {
        j.read = 0;
    }
    let mut new = vec![];
    if f.seek(SeekFrom::Start(j.read)).is_ok() && f.take(64 << 20).read_to_end(&mut new).is_ok() {
        let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        if let Some(s) = last_server(&String::from_utf8_lossy(&new[..whole])) {
            j.server = s;
        }
        j.read += whole as u64;
    }
    if shown_host(&j.server) { j.server.clone() } else { String::new() }
}

fn worlds(homes: &[PathBuf], id: &str) -> Vec<World> {
    let mut found: Vec<(i64, PathBuf)> = homes
        .iter()
        .filter_map(|h| std::fs::read_dir(h).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let p = e.path();
            let at = std::fs::metadata(p.join("level.dat")).or_else(|_| e.metadata()).ok()?.modified().ok()?;
            Some((at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64, p))
        })
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    found
        .into_iter()
        .take(60)
        .map(|(at, p)| {
            let mut w = World { name: p.file_name().unwrap_or_default().to_string_lossy().into(), at, ..Default::default() };
            let file = mine_of(&p, id).filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() < 8_000_000));
            if let Some(v) = file.and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()) {
                w.read(&v);
            }
            w
        })
        .collect()
}

type Kept = Option<(Instant, String, Arc<Vec<World>>)>;

fn local(id: &str) -> Arc<Vec<World>> {
    static KEPT: Mutex<Kept> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, _, w)) = kept.as_ref().filter(|k| k.0.elapsed() < Duration::from_secs(60) && k.1 == id) {
        return w.clone();
    }
    let w = Arc::new(worlds(&homes(), id));
    *kept = Some((Instant::now(), id.into(), w.clone()));
    w
}

fn best(all: &[World], of: fn(&World) -> &HashMap<String, f64>, title: &str, note: &str) -> Option<GsList> {
    let mut sum: HashMap<&str, f64> = HashMap::new();
    for (k, n) in all.iter().flat_map(of) {
        *sum.entry(k).or_default() += n;
    }
    let mut list: Vec<(&str, f64)> = sum.into_iter().filter(|x| x.1 > 0.0).collect();
    list.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(y.0)));
    let top = list.first()?.1;
    let lines = list.iter().take(8).map(|(k, n)| GsLine { title: ss(word(k)), value: ss(fr(*n as i64)), bar: (n / top) as f32, ..Default::default() }).collect();
    Some(GsList { title: ss(title), note: ss(note), lines: ms(lines) })
}

fn hours(h: f64) -> String {
    if h >= 10.0 { format!("{} h", fr(h as i64)) } else { format!("{} h", d1(h)) }
}

fn tier(v: &Value) -> Option<(i64, i64)> {
    let of = |t: &str, p: &str| Some((v[t].as_i64().filter(|t| (1..=5).contains(t))?, v[p].as_i64()?.clamp(0, 1)));
    let now = of("tier", "pos")?;
    Some(if v["retired"] == true { of("peak_tier", "peak_pos").map_or(now, |p| p.min(now)) } else { now })
}

fn tier_name((t, p): (i64, i64)) -> String {
    format!("{}{t}", if p == 0 { "HT" } else { "LT" })
}

fn points((t, p): (i64, i64)) -> f64 {
    [60.0, 45.0, 30.0, 20.0, 10.0, 6.0, 4.0, 3.0, 2.0, 1.0][((t - 1) * 2 + p) as usize]
}

fn tone(t: i64) -> i32 {
    match t {
        1 => 1,
        2 => 3,
        3 => 0,
        _ => 4,
    }
}

fn fights(v: &Value, modes: &[(&str, &str)]) -> Vec<GsMode> {
    let mut all: Vec<(f64, GsMode)> = modes
        .iter()
        .filter_map(|(k, name)| {
            let r = &v["rankings"][*k];
            let t = tier(r)?;
            let at = r["attained"].as_i64().unwrap_or(0) * 1000;
            let sub = if r["retired"] == true { tr!("Retiré de ce mode", "Retired from this mode").into() } else if at > 0 { ago(at) } else { String::new() };
            Some((points(t), GsMode { title: ss(name), sub: ss(sub), value: ss(tier_name(t)), label: ss(tf!("{} points", "{} points", points(t) as i64)), bar: (points(t) / 60.0) as f32, ..Default::default() }))
        })
        .collect();
    all.sort_by(|x, y| y.0.total_cmp(&x.0));
    all.into_iter().map(|x| x.1).collect()
}

fn head(uuid: &str) -> String {
    format!("https://mc-heads.net/avatar/{uuid}/64")
}

fn known(p: &Value) -> Option<(&str, String, String)> {
    let (name, uuid) = (text(&p["name"]), text(&p["uuid"]));
    (valid(name) && uuid.len() <= 40 && uuid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')).then(|| (name, head(uuid), format!("m-stats/j::{name}")))
}

pub fn ranking(pages: &[&Value]) -> Vec<Line> {
    pages
        .iter()
        .flat_map(|v| v.as_array().into_iter().flatten())
        .enumerate()
        .filter_map(|(i, p)| {
            let (name, icon, route) = known(p)?;
            let mut top: Vec<((i64, i64), &str)> = MODES.iter().filter_map(|(k, n)| Some((tier(&p["rankings"][*k])?, *n))).collect();
            top.sort();
            let text_ = top.iter().take(3).map(|(t, n)| format!("{n} {}", tier_name(*t))).collect::<Vec<_>>().join(", ");
            Some(Line { name: name.into(), group: String::new(), route, nums: vec![i as f64], cells: vec![iconed(name, icon), txt(text(&p["region"])), txt(text_), toned(fr(num(&p["points"]) as i64), 1)] })
        })
        .collect()
}

pub fn mode_ranking(v: &Value) -> Vec<Line> {
    let mut all: Vec<((i64, i64), &Value)> = (1..=5).flat_map(|t| v[t.to_string()].as_array().into_iter().flatten().map(move |p| ((t, p["pos"].as_i64().unwrap_or(1).clamp(0, 1)), p))).collect();
    all.sort_by_key(|x| x.0);
    all.iter()
        .enumerate()
        .filter_map(|(i, (t, p))| {
            let (name, icon, route) = known(p)?;
            Some(Line { name: name.into(), group: String::new(), route, nums: vec![i as f64], cells: vec![iconed(name, icon), txt(text(&p["region"])), toned(tier_name(*t), tone(t.0)), txt(format!("{}", points(*t) as i64))] })
        })
        .collect()
}

pub fn sources(slug: &str) -> Vec<(&'static str, String, bool)> {
    let of = |base: &str, m: &str| vec![("mode", format!("{base}/mode/{m}?count=50"), true)];
    match (MODES.iter().find(|m| m.0 == slug), SUB_MODES.iter().find(|m| m.0 == slug)) {
        (Some(m), _) => of(TIERS, m.0),
        (_, Some(m)) => of(SUB, m.0),
        _ => vec![("un", format!("{TIERS}/mode/overall?count=50"), true), ("deux", format!("{TIERS}/mode/overall?count=50&from=50"), true)],
    }
}

pub fn stats(out: &mut GsData, get: &dyn Fn(&str) -> Arc<Value>, mine: bool) {
    let (p, ver, pvp) = (get("joueur"), get("versions"), get("tiers"));
    let (id, name) = (text(&p["id"]), text(&p["name"]));
    out.name = ss(if name.is_empty() { "Minecraft" } else { name });
    if !name.is_empty() {
        out.avatar = ss(format!("https://mc-heads.net/avatar/{id}/128"));
    }
    let latest = text(&ver["latest"]["release"]);
    out.sub = ss(if latest.is_empty() { String::new() } else { tf!("Dernière version du jeu : {latest}", "Latest game version: {latest}") });
    let all = if mine { local(&id.to_lowercase()) } else { Default::default() };
    let sum = |f: fn(&World) -> f64| all.iter().map(f).sum::<f64>();
    let played = sum(|w| w.hours);
    let score = num(&pvp["points"]);
    let modes = fights(&pvp, &MODES);
    if !modes.is_empty() {
        let place = pvp["overall"].as_i64().filter(|p| *p > 0 && score > 0.0);
        out.rank = ss(place.map(|p| tf!("N° {} en PvP", "No. {} in PvP", fr(p))).unwrap_or_default());
        out.rank_sub = ss(tf!("{} points MCTiers", "{} MCTiers points", fr(score as i64)));
    }
    if played > 0.0 {
        out.big = stat(hours(played), tr!("de jeu", "played"), 0);
        out.stats = ms(vec![
            stat(fr(sum(|w| w.mobs) as i64), tr!("Monstres tués", "Mobs killed"), 0),
            stat(fr(sum(|w| w.mined.values().sum()) as i64), tr!("Blocs minés", "Blocks mined"), 0),
            stat(fr(sum(|w| w.deaths) as i64), tr!("Morts", "Deaths"), 0),
            stat(format!("{} km", fr(sum(|w| w.km) as i64)), tr!("Parcourus", "Traveled"), 0),
        ]);
    } else if !modes.is_empty() {
        out.big = stat(fr(score as i64), "Points", 0);
        out.stats = ms(vec![stat(modes.len().to_string(), tr!("Modes classés", "Ranked modes"), 0), stat(text(&pvp["region"]), tr!("Région", "Region"), 0)]);
    } else if mine && !all.is_empty() {
        out.big = stat(all.len().to_string(), tr!("Mondes sur ce PC", "Worlds on this PC"), 0);
    }
    if !mine && name.is_empty() && p.is_null() {
        out.tip_title = ss(tr!("Joueur introuvable. Vérifie le pseudo : il faut un compte Minecraft Java.", "Player not found. Check the name: it must be a Minecraft Java account."));
    } else if modes.is_empty() && pvp.is_object() && !mine {
        out.tip_title = ss(tr!("Ce joueur n'a pas de tier sur MCTiers. Ses autres stats restent sur son PC.", "This player has no MCTiers tier. Their other stats stay on their PC."));
    }
    out.modes = ms(modes);
    let mut left = vec![];
    if !all.is_empty() {
        let lines = all
            .iter()
            .take(8)
            .map(|w| GsLine { title: ss(&w.name), sub: ss(ago(w.at)), value: ss(if w.hours > 0.0 { hours(w.hours) } else { "–".into() }), note: ss(if w.hours > 0.0 { tf!("{} morts", "{} deaths", fr(w.deaths as i64)) } else { String::new() }), ..Default::default() })
            .collect();
        left.push(GsList { title: ss(tr!("Tes mondes", "Your worlds")), note: ss(tr!("Lus sur ce PC, rien n'est envoyé.", "Read on this PC, nothing is sent.")), lines: ms(lines) });
    }
    left.extend(best(&all, |w| &w.mined, tr!("Tes blocs les plus minés", "Your most mined blocks"), ""));
    let small = get("sous");
    let others: Vec<GsLine> = fights(&small, &SUB_MODES).into_iter().map(|m| GsLine { title: m.title, sub: m.sub, value: m.value, bar: m.bar, ..Default::default() }).collect();
    let extra = (!others.is_empty()).then(|| GsList { title: ss("SubTiers"), note: ss(tf!("{} points dans les modes de subtiers.net.", "{} points in the subtiers.net modes.", fr(num(&small["points"]) as i64))), lines: ms(others) });
    let right: Vec<GsList> = [extra, best(&all, |w| &w.killed, tr!("Tes monstres tués", "Your mob kills"), ""), best(&all, |w| &w.by, tr!("Ce qui te tue", "What kills you"), "")].into_iter().flatten().collect();
    out.left = ms(left);
    out.right = ms(right);
    out.note = ss(tr!("Profil : Mojang. Tiers PvP : mctiers.net et subtiers.net. Temps de jeu, blocs et morts : tes mondes solo sur ce PC, car les serveurs gardent les leurs. Kairo n'est pas lié à Mojang ni à Microsoft.", "Profile: Mojang. PvP tiers: mctiers.net and subtiers.net. Play time, blocks and deaths: your single-player worlds on this PC, since servers keep their own. Kairo isn't affiliated with Mojang or Microsoft."));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    #[test]
    fn validates_usernames_and_builds_profile() {
        assert!(valid("Notch") && valid("Rub_19") && !valid("a") && !valid("a/b"));
        let mut out = GsData::default();
        let get = |k: &str| {
            Arc::new(match k {
                "joueur" => json!({"id": "069a79f444e94726a5befca90e38aaf5", "name": "Notch"}),
                "tiers" => json!({"region": "EU", "points": 90, "overall": 12, "rankings": {"sword": {"tier": 1, "pos": 0, "attained": 1, "retired": false}, "axe": {"tier": 3, "pos": 1, "peak_tier": 2, "peak_pos": 0, "retired": true}, "autre": {"tier": 1, "pos": 0}}}),
                _ => json!({"latest": {"release": "26.1"}}),
            })
        };
        stats(&mut out, &get, false);
        assert_eq!((out.name.as_str(), out.big.value.as_str(), out.modes.row_count(), out.left.row_count()), ("Notch", "90", 2, 0));
        assert_eq!((out.modes.row_data(0).unwrap().value.as_str(), out.modes.row_data(1).unwrap().value.as_str()), ("HT1", "HT2"));
    }

    #[test]
    fn the_server_comes_from_the_game_log() {
        let join = "[19:06:37] [Render thread/INFO]: Connecting to MC.Hypixel.net, 25565\n";
        assert_eq!(last_server(join).as_deref(), Some("mc.hypixel.net"));
        assert_eq!(last_server(&format!("{join}[19:08:00] [Server thread/INFO]: Starting integrated minecraft server version 1.21\n")).as_deref(), Some(""));
        assert_eq!(last_server("[19:06:37] [Render thread/INFO]: [CHAT] <Bob> Connecting to faux.net, 25565\n[1] [Render thread/INFO]: [voicechat] Connecting to x\n"), None);
        assert!(shown_host("mc.hypixel.net") && shown_host("play.cubecraft.net"));
        assert!(!["82.64.1.2", "localhost", "moi.aternos.me", "a.playit.gg", "::1", "a b.fr", ""].iter().any(|h| shown_host(h)));
    }

    #[test]
    fn worlds_are_read_from_disk() {
        let root = std::env::temp_dir().join(format!("kairo-mc-{}", std::process::id()));
        let id = "069a79f444e94726a5befca90e38aaf5";
        let file = |path: &str, hours: f64| {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, json!({"stats": {"minecraft:custom": {"minecraft:play_time": hours * 72000.0, "minecraft:deaths": 2, "minecraft:mob_kills": 30, "minecraft:walk_one_cm": 200000, "minecraft:fall_one_cm": 900000}, "minecraft:mined": {"minecraft:stone": 50, "mod:ruby_ore": 3}}}).to_string()).unwrap();
        };
        file("Ancien/stats/069a79f4-44e9-4726-a5be-fca90e38aaf5.json", 5.0);
        file("Ancien/stats/11111111-44e9-4726-a5be-fca90e38aaf5.json", 90.0);
        file("Nouveau/players/stats/069a79f4-44e9-4726-a5be-fca90e38aaf5.json", 2.0);
        std::fs::create_dir_all(root.join("Vide")).unwrap();
        let all = worlds(&[root.clone(), root.join("absent")], id);
        let none = worlds(std::slice::from_ref(&root), "");
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!((all.len(), all.iter().map(|w| w.hours).sum::<f64>(), all.iter().map(|w| w.km).sum::<f64>()), (3, 7.0, 4.0));
        assert_eq!(none.iter().map(|w| w.hours).sum::<f64>(), 2.0);
        let l = best(&all, |w| &w.mined, "x", "").unwrap().lines;
        assert_eq!((l.row_data(0).unwrap().value.as_str(), l.row_data(1).unwrap().title.as_str()), ("100", "Mod Ruby Ore"));
    }

    #[test]
    fn rankings_sort_by_tier() {
        let p = |n: &str, pos: i64| json!({"uuid": "7e8a77ca-daf1-4224-ae1d-2df8bab1eccb", "name": n, "region": "EU", "pos": pos});
        let l = mode_ranking(&json!({"2": [p("Trois", 0)], "1": [p("Deux", 1), p("Un_", 0), p("pas bon", 0)]}));
        assert_eq!(l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Un_", "Deux", "Trois"]);
        assert_eq!(l[0].route, "m-stats/j::Un_");
        assert_eq!(ranking(&[&json!([p("Un_", 0)]), &Value::Null]).len(), 1);
        assert!(sources("bow")[0].1.starts_with(SUB));
        assert_eq!((sources("sword").len(), sources("").len(), sources("x/y").len()), (1, 2, 2));
    }
}
