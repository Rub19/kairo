use crate::history::{merge_games, Game};
use crate::net::{self, disk_json, write_json};
use crate::store;
use crate::valo_api::seen_players;
use crate::App;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const LOL_ID: &str = "rw-riot-id";
const VALO_ID: &str = "rw-riot-valo";
const REGIONS: [&str; 14] = ["euw", "eune", "na", "kr", "br", "tr", "jp", "lan", "las", "oce", "me", "vn", "sg", "tw"];
const PUBLIC_ID: i64 = 1 << 52;
const KEEP: Duration = Duration::from_secs(120);
const SUMMONER: &str = "lcu:/lol-summoner/v2/summoners/puuid/";
const ME: &str = "lcu:/lol-summoner/v1/current-summoner";
const GG: &str = "gg:";

type Kept = HashMap<String, Arc<tokio::sync::Mutex<Option<(Instant, Result<Value, String>)>>>>;

fn kept() -> &'static Mutex<Kept> {
    static K: OnceLock<Mutex<Kept>> = OnceLock::new();
    K.get_or_init(Default::default)
}

pub fn forget() {
    kept().lock().unwrap().clear();
}

pub fn is_public(game: i64) -> bool {
    game >= PUBLIC_ID
}

async fn ask(tool: &str, args: Value) -> Result<Value, String> {
    let key = format!("{tool}{args}");
    let cell = kept().lock().unwrap().entry(key.clone()).or_default().clone();
    let mut cell = cell.lock().await;
    if let Some((_, r)) = cell.as_ref().filter(|c| c.0.elapsed() < KEEP) {
        return r.clone();
    }
    let r = async {
        let t = net::opgg(tool, &args).await?;
        match t.trim_start().chars().next() {
            Some('[' | '{') => serde_json::from_str(&t).map_err(|e| e.to_string()),
            _ => crate::opgg_parse::parse_opgg(&t),
        }
    }
    .await;
    let file = format!("public:{key}");
    let r = match r {
        Ok(v) => {
            write_json(&crate::images::disk(&file), &v);
            Ok(v)
        }
        Err(e) => disk_json(&file).ok_or(e),
    };
    *cell = Some((Instant::now(), r.clone()));
    r
}

fn split(id: &str) -> Option<(String, String)> {
    let (n, t) = id.trim().split_once('#')?;
    let (n, t) = (n.trim(), t.trim());
    (!n.is_empty() && !t.is_empty()).then(|| (n.to_string(), t.to_string()))
}

pub fn saved(game: &str) -> Option<(String, String)> {
    let get = |k: &str| store::get(k).and_then(|x| split(&x));
    if game == "valo" {
        get(VALO_ID).or_else(|| get(LOL_ID))
    } else {
        get(LOL_ID).or_else(|| get(VALO_ID))
    }
}

pub fn remember(game: &str, name: &str, tag: &str) {
    let key = if game == "valo" { VALO_ID } else { LOL_ID };
    if !name.is_empty() && !tag.is_empty() {
        store::set(key, format!("{name}#{tag}"));
        if game != "valo" {
            crate::comptes::note("lol", &format!("{name}#{tag}"));
        }
    }
}

pub fn use_id(a: &mut App, game: &str, id: &str) {
    let Some((n, t)) = split(id) else { return };
    remember(game, &n, &t);
    forget();
    if game == "valo" {
        crate::riot_web::free();
        a.vself = None;
    } else {
        a.self_ = None;
    }
}

pub fn ask_text(game: &str) -> String {
    match saved(game) {
        Some((n, t)) => tf!("Kairo ne trouve pas {n}#{t}. Vérifie le pseudo, le tag et ta connexion.", "Kairo can't find {n}#{t}. Check the name, the tag and your connection."),
        None => tr!("Écris ton Riot ID, avec le tag. Pas besoin d'ouvrir le jeu.", "Type your Riot ID, with the tag. No need to open the game.").into(),
    }
}

pub fn valo_cached_name(puuid: &str) -> Option<(String, String)> {
    if puuid.is_empty() || crate::net::faked() {
        return None;
    }
    disk_json(&format!("public:valo:{puuid}"))
        .and_then(|v| {
            let n = v["gameName"].as_str()?;
            let t = v["tagLine"].as_str()?;
            (!n.is_empty()).then(|| (n.to_string(), t.to_string()))
        })
        .or_else(|| seen_players().into_iter().find(|s| s.puuid == puuid && !s.name.is_empty()).map(|s| (s.name, s.tag)))
}

pub fn remember_valo(puuid: &str, name: &str, tag: &str) {
    remember("valo", name, tag);
    crate::comptes::note_sync(puuid);
    write_json(&crate::images::disk(&format!("public:valo:{puuid}")), &json!({"gameName": name, "tagLine": tag}));
}

fn same(a: &Value, id: &(String, String)) -> bool {
    a["gameName"].as_str().unwrap_or_default().to_lowercase() == id.0.to_lowercase() && a["tagLine"].as_str().unwrap_or_default().to_lowercase() == id.1.to_lowercase()
}

fn int(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|x| x as i64)).unwrap_or(0)
}

async fn profile_in(region: &str, name: &str, tag: &str) -> Result<Value, String> {
    let s = "data.summoner.";
    let fields = [format!("{s}{{puuid,game_name,tagline,level,profile_image_url}}"), format!("{s}league_stats[].{{game_type,win,lose}}"), format!("{s}league_stats[].tier_info.{{tier,division,lp}}")];
    let v = ask("lol_get_summoner_profile", json!({"game_name": name, "tag_line": tag, "region": region, "desired_output_fields": fields})).await?;
    let s = v["data"]["summoner"].clone();
    if s["puuid"].is_string() {
        Ok(s)
    } else {
        Err("404 joueur".into())
    }
}

fn region_key(name: &str, tag: &str) -> String {
    format!("public:region:{}#{}", name.to_lowercase(), tag.to_lowercase())
}

pub fn my_region() -> String {
    let id = disk_json(ME).and_then(|m| Some((m["gameName"].as_str()?.to_string(), m["tagLine"].as_str()?.to_string()))).or_else(|| saved("lol"));
    id.and_then(|(n, t)| disk_json(&region_key(&n, &t))).and_then(|v| v.as_str().map(String::from)).filter(|r| REGIONS.contains(&r.as_str())).unwrap_or_else(|| "euw".into())
}

pub fn note_region(region: &str, id: &str) {
    if let Some((n, t)) = split(id) {
        write_json(&crate::images::disk(&region_key(&n, &t)), &json!(region));
    }
}

async fn region_of(name: &str, tag: &str) -> Option<String> {
    let key = region_key(name, tag);
    if let Some(r) = disk_json(&key).and_then(|v| v.as_str().map(String::from)) {
        return Some(r);
    }
    let gate = Arc::new(tokio::sync::Semaphore::new(5));
    let mut set = tokio::task::JoinSet::new();
    for r in REGIONS {
        let (gate, name, tag) = (gate.clone(), name.to_string(), tag.to_string());
        set.spawn(async move {
            let _p = gate.acquire().await.ok()?;
            profile_in(r, &name, &tag).await.ok().map(|p| (int(&p["level"]), r))
        });
    }
    let mut best: Option<(i64, &str)> = None;
    while let Some(x) = set.join_next().await {
        if let Ok(Some(x)) = x {
            best = best.max(Some(x));
        }
    }
    let r = best?.1.to_string();
    write_json(&crate::images::disk(&key), &json!(r));
    Some(r)
}

fn icon_id(url: &str) -> i64 {
    let file = url.rsplit('/').next().unwrap_or_default().split('.').next().unwrap_or_default();
    file.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

fn summoner_json(p: &Value, puuid: &str) -> Value {
    json!({"puuid": puuid, "gameName": p["game_name"], "tagLine": p["tagline"], "summonerLevel": int(&p["level"]), "profileIconId": icon_id(p["profile_image_url"].as_str().unwrap_or_default()), "summonerId": 0})
}

fn queue_map(p: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for l in p["league_stats"].as_array().into_iter().flatten() {
        let key = match l["game_type"].as_str().unwrap_or_default() {
            "SOLORANKED" => "RANKED_SOLO_5x5",
            "FLEXRANKED" => "RANKED_FLEX_SR",
            "ARENA" => "CHERRY",
            _ => continue,
        };
        let t = &l["tier_info"];
        let Some(tier) = t["tier"].as_str().filter(|x| !x.is_empty()) else { continue };
        let division = ["I", "II", "III", "IV"].get((int(&t["division"]) - 1).max(0) as usize).copied().unwrap_or("I");
        out.insert(key.into(), json!({"queueType": key, "tier": tier, "division": division, "leaguePoints": int(&t["lp"]), "wins": int(&l["win"]), "losses": int(&l["lose"])}));
    }
    json!({ "queueMap": out })
}

fn number_of(id: &str) -> i64 {
    let h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    PUBLIC_ID | (h & (PUBLIC_ID as u64 - 1)) as i64
}

fn millis(v: &Value) -> i64 {
    v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis()).unwrap_or(0)
}

fn queue_id(kind: &str) -> i64 {
    match kind {
        "SOLORANKED" => 420,
        "FLEXRANKED" => 440,
        "NORMAL" => 400,
        "ARAM" => 450,
        "CLASH" => 700,
        "ARENA" => 1700,
        "URF" => 900,
        "BOT" => 830,
        k if k.contains("ARAM") => 2400,
        _ => 0,
    }
}

fn person(p: &Value, id: usize, who: (&str, &str, &str)) -> (Value, Value) {
    let s = &p["stats"];
    let (lane, role) = match p["position"].as_str().unwrap_or_default() {
        "TOP" => ("TOP", "SOLO"),
        "JUNGLE" => ("JUNGLE", "NONE"),
        "MID" => ("MIDDLE", "SOLO"),
        "ADC" => ("BOTTOM", "CARRY"),
        "SUPPORT" => ("BOTTOM", "SUPPORT"),
        _ => ("", ""),
    };
    let mut stats = json!({
        "win": s["result"] == "WIN", "kills": int(&s["kill"]), "deaths": int(&s["death"]), "assists": int(&s["assist"]), "champLevel": int(&s["champion_level"]),
        "totalMinionsKilled": int(&s["minion_kill"]), "neutralMinionsKilled": int(&s["neutral_minion_kill"]), "goldEarned": int(&s["gold_earned"]),
        "totalDamageDealtToChampions": int(&s["total_damage_dealt_to_champions"]), "totalDamageTaken": int(&s["total_damage_taken"]), "totalHeal": int(&s["total_heal"]),
        "largestCriticalStrike": int(&s["largest_critical_strike"]), "largestMultiKill": int(&s["largest_multi_kill"]), "largestKillingSpree": int(&s["largest_killing_spree"]), "wardsPlaced": int(&s["ward_place"]),
        "visionWardsBoughtInGame": int(&s["vision_wards_bought_in_game"]), "timeCCingOthers": int(&s["time_ccing_others"]),
        "perk0": int(&p["rune"]["primary_rune_id"]), "perkPrimaryStyle": int(&p["rune"]["primary_page_id"]), "perkSubStyle": int(&p["rune"]["secondary_page_id"]),
    });
    for (i, x) in p["items"].as_array().into_iter().flatten().take(6).enumerate() {
        stats[format!("item{i}")] = json!(int(x));
    }
    let (name, tag) = (p["summoner"]["game_name"].as_str().unwrap_or_default(), p["summoner"]["tagline"].as_str().unwrap_or_default());
    let me = name.eq_ignore_ascii_case(who.1) && tag.eq_ignore_ascii_case(who.2);
    let puuid = if me { who.0 } else { p["summoner"]["puuid"].as_str().unwrap_or_default() };
    let part = json!({
        "participantId": id, "teamId": if p["team_key"] == "RED" { 200 } else { 100 }, "championId": int(&p["champion_id"]),
        "spell1Id": int(&p["spells"][0]), "spell2Id": int(&p["spells"][1]), "stats": stats, "timeline": {"lane": lane, "role": role},
    });
    (part, json!({"participantId": id, "player": {"puuid": puuid, "gameName": name, "tagLine": tag, "summonerName": name}}))
}

fn game_json(g: &Value, who: (&str, &str, &str)) -> Value {
    let inside = g["teams"].as_array().into_iter().flatten().flat_map(|t| t["participants"].as_array().into_iter().flatten());
    let (parts, ids): (Vec<Value>, Vec<Value>) = g["participants"].as_array().into_iter().flatten().chain(inside).enumerate().map(|(i, p)| person(p, i + 1, who)).unzip();
    let teams: Vec<Value> = g["teams"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let s = &t["game_stat"];
            let v = |k: &str| int(&s[k]);
            json!({
                "teamId": if t["key"] == "RED" { 200 } else { 100 }, "win": if s["is_win"] == true { "Win" } else { "Fail" }, "towerKills": v("tower_kill"), "inhibitorKills": v("inhibitor_kill"),
                "dragonKills": v("dragon_kill"), "baronKills": v("baron_kill"), "riftHeraldKills": v("rift_herald_kill"), "hordeKills": v("horde_kill"),
                "bans": t["banned_champions"].as_array().into_iter().flatten().map(|c| json!({"championId": int(c)})).collect::<Vec<_>>(),
            })
        })
        .collect();
    let seconds = int(&g["game_length_second"]);
    let map = match g["game_map"].as_str().unwrap_or_default() {
        "SUMMONERS_RIFT" => 11,
        "HOWLING_ABYSS" => 12,
        _ => 30,
    };
    json!({
        "gameId": number_of(g["id"].as_str().unwrap_or_default()), "gameCreation": millis(&g["created_at"]) - seconds * 1000, "gameDuration": seconds,
        "queueId": queue_id(g["game_type"].as_str().unwrap_or_default()), "mapId": map, "participants": parts, "participantIdentities": ids, "teams": teams,
    })
}

fn who(puuid: &str) -> Option<(String, String)> {
    let v = disk_json(&format!("{SUMMONER}{puuid}")).or_else(|| disk_json(ME).filter(|m| m["puuid"] == puuid))?;
    split(&format!("{}#{}", v["gameName"].as_str()?, v["tagLine"].as_str()?))
}

fn region_from(platform: &str) -> Option<&'static str> {
    let p = platform.to_lowercase();
    let p = p.trim_end_matches(|c: char| c.is_ascii_digit());
    let r = match p {
        "eun" => "eune",
        "la" if platform.ends_with('1') => "lan",
        "la" => "las",
        "oc" => "oce",
        x => x,
    };
    REGIONS.into_iter().find(|x| *x == r)
}

pub fn note_players(game: &Value) {
    if net::faked() {
        return;
    }
    for x in game["participantIdentities"].as_array().into_iter().flatten() {
        let pl = &x["player"];
        let get = |k: &str| pl[k].as_str().unwrap_or_default();
        let (id, name, tag) = (get("puuid"), get("gameName"), get("tagLine"));
        if name.is_empty() || tag.is_empty() || who(id).is_some() {
            continue;
        }
        note(id, &json!({"puuid": id, "gameName": name, "tagLine": tag, "profileIconId": pl["profileIcon"], "summonerId": pl["summonerId"]}));
        if let Some(r) = region_from(get("currentPlatformId")).or(region_from(get("platformId"))) {
            let file = crate::images::disk(&region_key(name, tag));
            if !file.exists() {
                write_json(&file, &json!(r));
            }
        }
    }
}

pub fn note_valo(puuid: &str, name: &str, tag: &str) {
    let file = crate::images::disk(&format!("public:valo:{puuid}"));
    if !net::faked() && !file.exists() {
        write_json(&file, &json!({"gameName": name, "tagLine": tag}));
    }
}

pub fn note_valo_game(id: &str, players: &[String]) {
    static TURN: Mutex<()> = Mutex::new(());
    if net::faked() {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    for p in players.iter().filter(|p| !p.is_empty()) {
        let key = format!("public:valo-parties:{p}");
        let mut ids: Vec<String> = disk_json(&key).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        if !ids.iter().any(|x| x == id) {
            ids.push(id.into());
            write_json(&crate::images::disk(&key), &json!(ids));
        }
    }
}

fn shared() -> &'static Mutex<std::collections::HashSet<String>> {
    static S: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

pub fn only_shared(puuid: &str) -> bool {
    shared().lock().unwrap().contains(puuid)
}

fn valo_shared(puuid: &str) -> Option<Vec<Value>> {
    let ids: Vec<String> = serde_json::from_value(disk_json(&format!("public:valo-parties:{puuid}"))?).ok()?;
    let games = with_player(ids.iter().filter_map(|id| disk_json(&format!("valo:pd:/match-details/v1/matches/{id}:"))).collect(), puuid);
    (!games.is_empty()).then_some(games)
}

fn with_player(mut games: Vec<Value>, puuid: &str) -> Vec<Value> {
    games.retain(|m| m["lite"].is_null() && m["players"].as_array().into_iter().flatten().any(|p| p["subject"] == puuid));
    games.sort_by_key(|m| std::cmp::Reverse(int(&m["matchInfo"]["gameStartMillis"])));
    games
}

fn note(puuid: &str, v: &Value) {
    if !puuid.is_empty() {
        write_json(&crate::images::disk(&format!("{SUMMONER}{puuid}")), v);
    }
}

fn tft_games(v: &Value, puuid: &str) -> Value {
    let n = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0);
    let games: Vec<Value> = v["items"]["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["summary"].is_object())
        .map(|g| {
            let (i, me) = (&g["info"], &g["summary"]);
            let traits: Vec<Value> = me["traits"].as_array().into_iter().flatten().map(|t| json!({"name": t["name"], "num_units": t["numUnits"], "style": t["style"]})).collect();
            json!({"metadata": {"match_id": g["metadata"]["matchId"]}, "json": {"game_datetime": n(&i["gameDatetime"]) as i64, "game_length": n(&i["gameLength"]), "queue_id": n(&i["queueId"]) as i64, "participants": [{"puuid": puuid, "placement": me["placement"], "level": me["level"], "units": me["units"], "traits": traits}]}})
        })
        .collect();
    json!({ "games": games })
}

pub type Pro = (String, String, String, String);

fn pro_named(p: &Value, name: &str) -> bool {
    crate::text::fold(p["nickname"].as_str().unwrap_or_default()) == crate::text::fold(name)
}

pub async fn pros(name: &str, home: &str) -> Vec<Pro> {
    let mut regions = vec![home.to_string()];
    regions.extend(["euw", "kr", "na"].into_iter().filter(|r| *r != home).map(String::from));
    let mut set = tokio::task::JoinSet::new();
    for (i, region) in regions.into_iter().enumerate() {
        let name = name.to_string();
        set.spawn(async move { (i, pro(&name, &region).await) });
    }
    let mut found = set.join_all().await;
    found.sort_by_key(|x| x.0);
    let mut out: Vec<Pro> = vec![];
    for p in found.into_iter().filter_map(|x| x.1) {
        if out.iter().all(|o| (&o.0, &o.1) != (&p.0, &p.1)) {
            out.push(p);
        }
    }
    out
}

async fn pro(name: &str, region: &str) -> Option<Pro> {
    let v = ask("lol_get_pro_player_riot_id", json!({"player_name": name, "region": region, "return_suggestions": false})).await.ok()?;
    let p = Some(&v["data"]["player"]).filter(|p| pro_named(p, name))?;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let team = s(&p["team"]["name"]);
    let label = if team.is_empty() { s(&p["nickname"]) } else { format!("{} · {team}", s(&p["nickname"])) };
    Some((s(&p["riot_id"]["game_name"]), s(&p["riot_id"]["tagline"]), label, s(&p["region"]))).filter(|x| !x.0.is_empty() && !x.1.is_empty())
}

pub type Top = (String, String, String, i64, String);

pub async fn valo_top() -> Vec<Top> {
    static KEPT: tokio::sync::Mutex<Option<(Instant, Vec<Top>)>> = tokio::sync::Mutex::const_new(None);
    let mut kept = KEPT.lock().await;
    if let Some((_, l)) = kept.as_ref().filter(|k| k.0.elapsed() < Duration::from_secs(3600)) {
        return l.clone();
    }
    let mut set = tokio::task::JoinSet::new();
    for r in ["eu", "na", "ap", "kr", "br", "latam"] {
        set.spawn(async move { (r, ask("valorant_list_leaderboard", json!({"region": r, "desired_output_fields": ["data[].{gameName,tagLine,leaderboardRank,playerCardId}"]})).await.unwrap_or(Value::Null)) });
    }
    let mut out = vec![];
    for (r, v) in set.join_all().await {
        for p in v["data"].as_array().into_iter().flatten() {
            if let (Some(n), Some(t)) = (p["gameName"].as_str().filter(|n| !n.is_empty()), p["tagLine"].as_str().filter(|t| !t.is_empty())) {
                out.push((n.to_string(), t.to_string(), r.to_uppercase(), int(&p["leaderboardRank"]), p["playerCardId"].as_str().unwrap_or_default().to_string()));
            }
        }
    }
    out.sort_by_key(|p| p.3);
    if !out.is_empty() {
        *kept = Some((Instant::now(), out.clone()));
    }
    out
}

async fn lookup(name: &str, tag: &str) -> Option<Value> {
    let region = region_of(name, tag).await?;
    profile_in(&region, name, tag).await.ok()
}

pub async fn find(name: &str, tag: &str) -> Option<String> {
    let p = lookup(name, tag).await?;
    let puuid = p["puuid"].as_str()?.to_string();
    note(&puuid, &summoner_json(&p, &puuid));
    Some(puuid)
}

pub async fn lol(path: &str) -> Option<Value> {
    if path == "/lol-summoner/v1/current-summoner" {
        let known = disk_json(ME);
        let Some(id) = saved("lol") else { return known };
        if known.as_ref().is_some_and(|k| same(k, &id)) {
            return known;
        }
        let puuid = find(&id.0, &id.1).await?;
        return disk_json(&format!("{SUMMONER}{puuid}"));
    }
    if let Some(p) = path.strip_prefix("/lol-summoner/v2/summoners/puuid/") {
        let (n, t) = who(p)?;
        return Some(summoner_json(&lookup(&n, &t).await?, p));
    }
    if let Some(p) = path.strip_prefix("/lol-ranked/v1/ranked-stats/") {
        let (n, t) = who(p)?;
        let v = queue_map(&lookup(&n, &t).await?);
        write_json(&crate::images::disk(&format!("lcu:{path}")), &v);
        return Some(v);
    }
    if let Some((p, query)) = path.strip_prefix("/lol-match-history/v1/products/tft/").and_then(|x| x.split_once('/')) {
        if let Some(v) = disk_json(&format!("lcu:{path}")) {
            return Some(v);
        }
        if !query.contains("begin=0&") {
            return Some(json!({"games": []}));
        }
        let (n, t) = who(p)?;
        let region = region_of(&n, &t).await?;
        let id = profile_in(&region, &n, &t).await.ok()?["puuid"].clone();
        return Some(tft_games(&ask("tft_get_play_style", json!({"region": region, "puuid": id})).await.ok()?, p));
    }
    if let Some(p) = path.strip_prefix("/lol-match-history/v1/products/lol/").and_then(|x| x.split('/').next()) {
        let (n, t) = who(p)?;
        let region = region_of(&n, &t).await?;
        let v = ask("lol_list_summoner_matches", json!({"game_name": n, "tag_line": t, "region": region, "limit": 20, "desired_output_fields": ["data.game_history"]})).await.ok()?;
        let mut games = vec![];
        for g in v["data"]["game_history"].as_array().into_iter().flatten() {
            let out = game_json(g, (p, &n, &t));
            write_json(&crate::images::disk(&format!("public:game:{}", out["gameId"])), &json!({"id": g["id"], "at": g["created_at"], "region": region, "puuid": p, "name": n, "tag": t}));
            games.push(out);
        }
        let read = |v: Value| serde_json::from_value::<Vec<Game>>(v).unwrap_or_default();
        let kept = disk_json(&format!("lcu:{path}")).map(|v| read(v["games"]["games"].clone())).unwrap_or_default();
        let all = json!({"games": {"games": merge_games(read(json!(games)), kept, 200)}});
        write_json(&crate::images::disk(&format!("lcu:{path}")), &all);
        return Some(all);
    }
    if let Some(id) = path.strip_prefix("/lol-match-history/v1/games/").and_then(|x| x.parse::<i64>().ok()).filter(|id| is_public(*id)) {
        let o = disk_json(&format!("public:game:{id}"))?;
        let args = json!({"region": o["region"], "game_id": o["id"], "created_at": o["at"], "desired_output_fields": ["data.game_detail"]});
        let v = crate::opgg::call("lol_get_summoner_game_detail", args).await.ok()?;
        let s = |k: &str| o[k].as_str().unwrap_or_default().to_string();
        let out = game_json(&v["data"]["game_detail"], (&s("puuid"), &s("name"), &s("tag")));
        for x in out["participantIdentities"].as_array().into_iter().flatten() {
            let pl = &x["player"];
            let puuid = pl["puuid"].as_str().unwrap_or_default();
            if who(puuid).is_none() {
                note(puuid, pl);
                write_json(&crate::images::disk(&region_key(pl["gameName"].as_str().unwrap_or_default(), pl["tagLine"].as_str().unwrap_or_default())), &o["region"]);
            }
        }
        return Some(out);
    }
    if path == "/lol-game-queues/v1/queues" {
        return net::json_url(&format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/{}/v1/queues.json", crate::lang::cdragon())).await.ok();
    }
    None
}

fn valo_who(puuid: &str) -> Option<(String, String)> {
    match puuid.strip_prefix(GG) {
        Some(id) => split(id),
        None => disk_json(&format!("public:valo:{puuid}")).and_then(|v| split(&format!("{}#{}", v["gameName"].as_str()?, v["tagLine"].as_str()?))).or_else(|| seen_players().into_iter().find(|s| s.puuid == puuid).map(|s| (s.name, s.tag))),
    }
}

async fn valo_matches(puuid: &str) -> Option<Vec<Value>> {
    let list = valo_online(puuid).await.filter(|l| !l.is_empty());
    let known = if list.is_none() { valo_shared(puuid) } else { None };
    let mut only = shared().lock().unwrap();
    if known.is_some() {
        only.insert(puuid.into());
    } else {
        only.remove(puuid);
    }
    list.or(known)
}

async fn valo_online(puuid: &str) -> Option<Vec<Value>> {
    let (n, t) = valo_who(puuid)?;
    let v = ask("valorant_list_player_matches", json!({"game_name": n, "tag_line": t})).await.ok()?;
    let maps = net::json_url("https://valorant-api.com/v1/maps?language=fr-FR").await.ok()?;
    let urls: HashMap<String, String> = maps["data"].as_array().into_iter().flatten().filter_map(|m| Some((m["uuid"].as_str()?.to_lowercase(), m["mapUrl"].as_str()?.to_string()))).collect();
    let mut out: Vec<Value> = v.as_array()?.iter().map(|m| valo_match(m, puuid, &urls)).collect();
    out.sort_by_key(|m| std::cmp::Reverse(int(&m["matchInfo"]["gameStartMillis"])));
    Some(out)
}

fn valo_match(m: &Value, puuid: &str, urls: &HashMap<String, String>) -> Value {
    let me = m["puuid"].as_str().unwrap_or_default();
    let i = |k: &str| int(&m[k]);
    let queue = m["queueId"].as_str().unwrap_or_default();
    let alone = queue == "deathmatch";
    let rounds = i("rounds").max(1);
    let team = |x: i64| if x == 1 { "Red" } else { "Blue" };
    let players: Vec<Value> = m["players"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let id = p["puuid"].as_str().unwrap_or_default();
            let mine = id == me;
            let subject = if mine { puuid } else { id };
            json!({
                "subject": subject, "teamId": if alone { subject } else { team(int(&p["teamId"])) }, "characterId": p["characterId"].as_str().unwrap_or_default().to_lowercase(),
                "competitiveTier": if mine { i("tierId") } else { 0 }, "partyId": "",
                "stats": {"score": int(&p["score"]), "roundsPlayed": rounds, "kills": if mine { i("kills") } else { 0 }, "deaths": if mine { i("deaths") } else { 0 }, "assists": if mine { i("assists") } else { 0 }},
            })
        })
        .collect();
    let (won, draw, mine) = (m["won"] == true, m["draw"] == true, team(i("teamId")));
    let result: Vec<i64> = m["roundResults"].as_str().unwrap_or_default().split(':').filter_map(|x| x.trim().parse().ok()).collect();
    let teams: Vec<Value> = if alone {
        vec![json!({"teamId": puuid, "won": won, "roundsWon": 0, "roundsPlayed": 1})]
    } else {
        let (hi, lo) = result.first().zip(result.get(1)).map(|(a, b)| (*a.max(b), *a.min(b))).unwrap_or((i("wonRounds").max(rounds - i("wonRounds")), i("wonRounds").min(rounds - i("wonRounds"))));
        let (own, foe) = if won { (hi, lo) } else { (lo, hi) };
        vec![json!({"teamId": mine, "won": won && !draw, "roundsWon": own, "roundsPlayed": rounds}), json!({"teamId": if mine == "Red" { "Blue" } else { "Red" }, "won": !won && !draw, "roundsWon": foe, "roundsPlayed": rounds})]
    };
    let hits = [i("headShots"), i("bodyShots"), i("legShots")];
    let mut mk = [0; 6];
    mk[5] = i("aceCount");
    mk[3] = (i("multiKills") - i("aceCount")).max(0);
    json!({
        "matchInfo": {
            "matchId": m["matchId"], "mapId": urls.get(&m["mapId"].as_str().unwrap_or_default().to_lowercase()), "gameLengthMillis": i("gameLengthMillis"), "gameStartMillis": millis(&m["gameStartDateTime"]),
            "queueID": queue, "seasonId": m["seasonId"].as_str().unwrap_or_default().to_lowercase(),
        },
        "players": players, "teams": teams,
        "lite": {"who": puuid, "adr": i("damage") as f64 / rounds as f64, "hits": hits, "fk": i("firstKills"), "fd": i("firstDeaths"), "kast": i("kastRounds") as f64 / rounds as f64, "mk": mk, "dmg": i("damage")},
    })
}

fn valo_rank(list: &[Value], puuid: &str) -> Value {
    let mut seasons: HashMap<String, Vec<(i64, bool)>> = HashMap::new();
    for m in list.iter().filter(|m| m["matchInfo"]["queueID"] == "competitive") {
        let Some(me) = m["players"].as_array().into_iter().flatten().find(|p| p["subject"] == puuid) else { continue };
        let won = m["teams"].as_array().into_iter().flatten().any(|t| t["teamId"] == me["teamId"] && t["won"] == true);
        seasons.entry(m["matchInfo"]["seasonId"].as_str().unwrap_or_default().into()).or_default().push((int(&me["competitiveTier"]), won));
    }
    let info: serde_json::Map<String, Value> = seasons
        .into_iter()
        .map(|(id, l)| {
            let mut by: HashMap<String, i64> = HashMap::new();
            for (t, _) in l.iter().filter(|x| x.1 && x.0 > 2) {
                *by.entry(t.to_string()).or_default() += 1;
            }
            let wins = l.iter().filter(|x| x.1).count();
            (id, json!({"CompetitiveTier": l[0].0, "RankedRating": -1, "NumberOfWinsWithPlacements": wins, "NumberOfGames": l.len(), "WinsByTier": by}))
        })
        .collect();
    json!({"QueueSkills": {"competitive": {"SeasonalInfoBySeasonID": info}}})
}

pub async fn valo(host: &str, path: &str, body: Option<&Value>) -> Option<Value> {
    if host == "session" {
        let known = disk_json("valo:session::").filter(|k| k["puuid"].as_str().is_some_and(|p| !p.is_empty()));
        if known.is_some() && store::get(VALO_ID).is_none() {
            return known;
        }
        let Some((n, t)) = saved("valo") else { return known };
        let real = known.filter(|k| k["puuid"].as_str().and_then(valo_who).is_some_and(|w| w.0.eq_ignore_ascii_case(&n) && w.1.eq_ignore_ascii_case(&t)));
        return Some(real.unwrap_or_else(|| json!({"puuid": format!("{GG}{n}#{t}")})));
    }
    if path.starts_with("/content-service/") {
        let v = net::json_url("https://valorant-api.com/v1/seasons?language=fr-FR").await.ok()?;
        let now = crate::text::now_ms();
        let list: Vec<Value> = v["data"].as_array()?.iter().filter(|x| x["type"].as_str().is_some_and(|t| t.ends_with("Act"))).map(|x| json!({"ID": x["uuid"], "Type": "act", "IsActive": millis(&x["startTime"]) <= now && now < millis(&x["endTime"])})).collect();
        return Some(json!({ "Seasons": list }));
    }
    if path.starts_with("/name-service/") {
        let list: Vec<Value> = body?.as_array()?.iter().filter_map(|p| p.as_str()).filter_map(|p| valo_who(p).map(|(n, t)| json!({"Subject": p, "GameName": n, "TagLine": t}))).collect();
        return Some(json!(list));
    }
    if let Some(rest) = path.strip_prefix("/match-history/v1/history/") {
        let (p, query) = rest.split_once('?').unwrap_or((rest, ""));
        let arg = |k: &str| query.split('&').find_map(|x| x.strip_prefix(k));
        if arg("startIndex=") != Some("0") {
            return None;
        }
        let list = valo_matches(p).await?;
        let mut rows: Vec<(i64, Value)> = vec![];
        for m in &list {
            let info = &m["matchInfo"];
            let file = format!("valo:pd:/match-details/v1/matches/{}:", info["matchId"].as_str().unwrap_or_default());
            if disk_json(&file).is_none_or(|x| !x["lite"].is_null()) {
                write_json(&crate::images::disk(&file), m);
            }
            if arg("queue=").is_none_or(|q| info["queueID"] == q) {
                rows.push((int(&info["gameStartMillis"]), info["matchId"].clone()));
            }
        }
        for x in disk_json(&format!("valo:pd:{path}:")).iter().flat_map(|v| v["History"].as_array().into_iter().flatten()) {
            if !rows.iter().any(|r| r.1 == x["MatchID"]) {
                rows.push((int(&x["GameStartTime"]), x["MatchID"].clone()));
            }
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.0));
        return Some(json!({"History": rows.into_iter().map(|r| json!({"MatchID": r.1, "GameStartTime": r.0})).collect::<Vec<_>>()}));
    }
    if let Some(p) = path.strip_prefix("/mmr/v1/players/").filter(|p| !p.contains('/')) {
        let fresh = valo_rank(&valo_matches(p).await?, p);
        let known = disk_json(&format!("valo:pd:{path}:"));
        let empty = fresh["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"].as_object().is_none_or(|o| o.is_empty());
        return if empty { known } else { Some(known.unwrap_or(fresh)) };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_games_follow_the_player() {
        let game = |at: i64, who: &str, lite: Value| json!({"matchInfo": {"gameStartMillis": at, "queueID": "competitive", "seasonId": "s"}, "lite": lite, "players": [{"subject": who, "teamId": "Red", "competitiveTier": 12}], "teams": [{"teamId": "Blue", "won": false}, {"teamId": "Red", "won": true}]});
        let l = with_player(vec![game(1, "ami", Value::Null), game(3, "ami", Value::Null), game(2, "autre", Value::Null), game(4, "ami", json!({}))], "ami");
        assert_eq!(l.iter().map(|m| int(&m["matchInfo"]["gameStartMillis"])).collect::<Vec<_>>(), [3, 1]);
        let r = valo_rank(&l, "ami");
        let act = &r["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"]["s"];
        assert_eq!((int(&act["CompetitiveTier"]), int(&act["NumberOfWinsWithPlacements"])), (12, 2));
    }

    #[test]
    fn platforms_give_the_region() {
        assert_eq!(["EUW1", "EUN1", "KR", "LA1", "LA2", "OC1", "VN2", "?"].map(region_from), [Some("euw"), Some("eune"), Some("kr"), Some("lan"), Some("las"), Some("oce"), Some("vn"), None]);
    }

    #[test]
    fn tft_shapes() {
        let v = json!({"items": {"data": [{"metadata": {"matchId": "EUW1_1"}, "info": {"gameDatetime": "1798313099633", "gameLength": "2111.4", "queueId": "1100"}, "summary": {"placement": 4, "level": 8, "traits": [{"name": "DA_EDM19", "numUnits": 2, "style": 4}], "units": [{"characterId": "DA_Lillia19", "rarity": 0, "tier": 3}]}}, {"summary": null}]}});
        let g = crate::history::parse_tft_games(&tft_games(&v, "moi"), "moi");
        assert_eq!((g.len(), g[0].placement, g[0].queue_id, g[0].at, g[0].units.len(), g[0].traits[0].num_units), (1, 4, 1100, 1_798_313_099_633, 1, 2));
    }

    #[test]
    fn lol_shapes() {
        let g = json!({"id": "abc=", "created_at": "2026-12-22T23:31:57+09:00", "game_map": "SUMMONERS_RIFT", "game_type": "SOLORANKED", "game_length_second": 942,
            "participants": [{"summoner": {"puuid": "x", "game_name": "Posty", "tagline": "Herta"}, "champion_id": 103, "team_key": "RED", "position": "MID", "items": [1056, 3171], "spells": [12, 4], "rune": {"primary_rune_id": 8112},
                "stats": {"kill": 5, "death": 1, "assist": 3, "minion_kill": 143, "neutral_minion_kill": null, "result": "WIN"}}],
            "teams": [{"key": "RED", "game_stat": {"is_win": true, "tower_kill": 3}, "banned_champions": [53]}]});
        let out: crate::history::Game = serde_json::from_value(game_json(&g, ("moi", "posty", "herta"))).unwrap();
        assert!(is_public(out.game_id) && out.game_id < 1 << 53);
        assert_eq!(out.game_id, number_of("abc="));
        assert_eq!((out.queue_id, out.map_id, out.game_duration), (420, 11, 942));
        assert_eq!(out.game_creation, millis(&json!("2026-12-22T14:16:15+00:00")));
        let p = out.find("moi").unwrap();
        assert_eq!((p.champion_id, p.team_id, crate::history::cs(&p.stats)), (103, 200, 143.0));
        assert!(crate::history::win(p));
        assert_eq!(out.teams[0]["towerKills"], 3);
        let q = queue_map(&json!({"league_stats": [{"game_type": "SOLORANKED", "win": 9, "lose": 4, "tier_info": {"tier": "GOLD", "division": 2, "lp": 40}}, {"game_type": "FLEXRANKED", "tier_info": {"tier": null}}]}));
        assert_eq!(q["queueMap"]["RANKED_SOLO_5x5"]["division"], "II");
        assert!(q["queueMap"]["RANKED_FLEX_SR"].is_null());
        assert_eq!(icon_id("https://x/profile_icons/profileIcon6621.jpg"), 6621);
    }

    #[test]
    fn valo_shapes() {
        let m = json!({"puuid": "a", "seasonId": "S", "matchId": "m1", "queueId": "competitive", "gameStartDateTime": "2026-12-20T15:43:48+00:00", "gameLengthMillis": 1000, "characterId": "C", "mapId": "M", "tierId": 21,
            "roundResults": "13:7", "won": false, "draw": false, "kills": 20, "deaths": 10, "assists": 5, "score": 5000, "damage": 3000, "rounds": 20, "teamId": 1, "headShots": 10, "bodyShots": 30, "legShots": 0, "firstKills": 3, "firstDeaths": 2, "kastRounds": 15, "aceCount": 0, "multiKills": 2,
            "players": [{"puuid": "a", "teamId": 1, "characterId": "C", "score": 5000}, {"puuid": "b", "teamId": 2, "characterId": "D", "score": 4000}]});
        let j = valo_match(&m, "moi", &HashMap::from([("m".to_string(), "/Game/M".to_string())]));
        let v: crate::valo_api::VMatch = serde_json::from_value(j.clone()).unwrap();
        assert_eq!(v.match_info.map_id, "/Game/M");
        assert_eq!(crate::valo_api::v_score(&v, "Red"), "7 - 13");
        let s = &v.stats()["moi"];
        assert_eq!((s.acs, s.adr, s.hs, s.kast, s.fk), (250.0, 150.0, 0.25, 0.75, 3));
        assert!(v.lite.is_some());
        let r = valo_rank(&[j], "moi");
        assert_eq!(crate::valo_api::parse_rank(&r, "s").tier, 21);
    }
}
