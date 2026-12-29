use crate::annee::Past;
use crate::text::{ago, d1, d2, fr, pct1};
use crate::{good, ms, opt, ss, stat, GsData, GsGame, GsLine, GsList, GsMode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SITE: &str = "https://kairo.ethone.dev/api/stats-pubg";
const HOST: &str = "https://api.pubg.com";
const FRESH: Duration = Duration::from_secs(300);
const MATCHES: usize = 12;
const MODES: [(&str, &str); 3] = [("solo", "Solo"), ("duo", "Duo"), ("squad", "Squad")];
const MAPS: [(&str, &str); 11] = [
    ("Baltic_Main", "Erangel"),
    ("Erangel_Main", "Erangel"),
    ("Desert_Main", "Miramar"),
    ("Savage_Main", "Sanhok"),
    ("DihorOtok_Main", "Vikendi"),
    ("Summerland_Main", "Karakin"),
    ("Chimera_Main", "Paramo"),
    ("Heaven_Main", "Haven"),
    ("Tiger_Main", "Taego"),
    ("Kiki_Main", "Deston"),
    ("Neon_Main", "Rondo"),
];

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

pub fn valid(name: &str) -> bool {
    (3..=32).contains(&name.chars().count()) && name.chars().all(|c| c.is_alphanumeric() || "-_ .".contains(c))
}

fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 90 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
}

type Kept = HashMap<String, (Instant, Value)>;
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn fake() -> Option<String> {
    std::env::var("KAIRO_PUBG_HOST").ok().filter(|h| h.starts_with("http://127.0.0.1:"))
}

async fn ask(base: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    let bad = || "format".to_string();
    let url = if query.is_empty() { reqwest::Url::parse(base) } else { reqwest::Url::parse_with_params(base, query) }.map_err(|_| bad())?;
    let res = crate::jeux_stats::client().get(url).header("accept", "application/vnd.api+json").send().await.map_err(|_| "réseau".to_string())?;
    if !res.status().is_success() {
        return Err(res.status().as_u16().to_string());
    }
    serde_json::from_str(&res.text().await.map_err(|_| "réseau".to_string())?).map_err(|_| bad())
}

fn my_match(v: &Value, id: &str) -> Option<Value> {
    let a = &v["data"]["attributes"];
    let all = v["included"].as_array()?;
    let me = all.iter().find(|x| x["type"] == "participant" && x["attributes"]["stats"]["playerId"] == id)?;
    let s = &me["attributes"]["stats"];
    let teams = all.iter().filter(|x| x["type"] == "roster").count();
    Some(json!({"at": a["createdAt"], "mode": a["gameMode"], "map": a["mapName"], "kind": a["matchType"], "secs": a["duration"], "teams": teams,
        "place": s["winPlace"], "kills": s["kills"], "damage": s["damageDealt"], "assists": s["assists"], "alive": s["timeSurvived"], "downs": s["DBNOs"],
        "walk": s["walkDistance"], "ride": s["rideDistance"]}))
}

pub async fn load(name: &str, plat: &str) -> Result<Value, String> {
    let name = name.trim();
    if !valid(name) {
        return Err("404".into());
    }
    let plat = if ["steam", "psn", "xbox"].contains(&plat) { plat } else { "steam" };
    let slot = format!("{plat}:{name}");
    if let Some(v) = KEPT.lock().unwrap().as_ref().and_then(|k| k.get(&slot)).filter(|x| x.0.elapsed() < FRESH).map(|x| x.1.clone()) {
        return Ok(v);
    }
    let (site, host) = match fake() {
        Some(h) => (format!("{h}/api/stats-pubg"), h),
        None => (SITE.to_string(), HOST.to_string()),
    };
    let mut v = ask(&site, &[("name", name), ("plat", plat)]).await?;
    let id = v["id"].as_str().filter(|i| plain_id(i)).ok_or("format")?.to_string();
    let mut set = tokio::task::JoinSet::new();
    for (i, m) in v["matches"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|m| plain_id(m)).take(MATCHES).enumerate() {
        let (path, id) = (format!("{host}/shards/{plat}/matches/{m}"), id.clone());
        set.spawn(async move { (i, ask(&path, &[]).await.ok().and_then(|v| my_match(&v, &id))) });
    }
    let mut games = set.join_all().await;
    games.sort_by_key(|g| g.0);
    v["games"] = games.into_iter().filter_map(|g| g.1).collect();
    if v["games"] != json!([]) || v["matches"].as_array().is_none_or(Vec::is_empty) {
        KEPT.lock().unwrap().get_or_insert_with(HashMap::new).insert(slot, (Instant::now(), v.clone()));
    }
    Ok(v)
}

#[derive(Default)]
struct Sum {
    games: f64,
    wins: f64,
    top10: f64,
    kills: f64,
    damage: f64,
    heads: f64,
    longest: f64,
    most: f64,
}

fn sum(v: &Value, mode: &str) -> Sum {
    let mut t = Sum::default();
    for (k, m) in v.as_object().into_iter().flatten().filter(|(k, _)| mode.is_empty() || k.split('-').next() == Some(mode)) {
        if !MODES.iter().any(|x| k.starts_with(x.0)) {
            continue;
        }
        t.games += num(&m["roundsPlayed"]);
        t.wins += num(&m["wins"]);
        t.top10 += num(&m["top10s"]);
        t.kills += num(&m["kills"]);
        t.damage += num(&m["damageDealt"]);
        t.heads += num(&m["headshotKills"]);
        t.longest = t.longest.max(num(&m["longestKill"]));
        t.most = t.most.max(num(&m["roundMostKills"]));
    }
    t
}

fn tier(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "bronze" => "Bronze",
        "silver" => tr!("Argent", "Silver"),
        "gold" => tr!("Or", "Gold"),
        "platinum" => tr!("Platine", "Platinum"),
        "crystal" => tr!("Cristal", "Crystal"),
        "diamond" => tr!("Diamant", "Diamond"),
        "master" => tr!("Maître", "Master"),
        "survivor" => "Survivor",
        _ => "",
    }
}

fn rank_of(v: &Value) -> Option<(String, String)> {
    let m = v.as_object()?.values().filter(|m| !tier(text(&m["currentTier"]["tier"])).is_empty()).max_by(|a, b| num(&a["currentRankPoint"]).total_cmp(&num(&b["currentRankPoint"])))?;
    let (t, sub) = (tier(text(&m["currentTier"]["tier"])), text(&m["currentTier"]["subTier"]));
    let top = ["master", "survivor"].contains(&text(&m["currentTier"]["tier"]).to_lowercase().as_str());
    Some((if sub.is_empty() || top { t.into() } else { format!("{t} {sub}") }, tf!("{} RP en classé", "{} RP in ranked", fr(num(&m["currentRankPoint"]) as i64))))
}

fn when(v: &Value) -> i64 {
    chrono::DateTime::parse_from_rfc3339(text(v)).map_or(0, |d| d.timestamp_millis())
}

fn map(id: &str) -> String {
    MAPS.iter().find(|m| m.0 == id).map(|m| m.1.to_string()).unwrap_or_else(|| id.trim_end_matches("_Main").replace('_', " "))
}

fn mode(id: &str) -> String {
    let base = MODES.iter().find(|m| id.split('-').any(|p| p == m.0)).map(|m| m.1).unwrap_or("Arcade");
    if id.ends_with("-fpp") { format!("{base} FPP") } else { base.into() }
}

fn count(n: f64) -> String {
    if n >= 2.0 { tf!("{} parties", "{} games", fr(n as i64)) } else { tf!("{} partie", "{} game", fr(n as i64)) }
}

pub fn past(v: &Value) -> Vec<(Past, String)> {
    v["games"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| (Past { at: when(&g["at"]), win: if num(&g["place"]) == 1.0 { 1 } else { 2 }, name: map(text(&g["map"])), k: num(&g["kills"]) as i64, a: num(&g["assists"]) as i64, secs: num(&g["alive"]) as i64, ..Default::default() }, String::new()))
        .collect()
}

pub fn stats(out: &mut GsData, v: &Value, recent: bool) {
    out.periods = ms(vec![opt("gs-span:", tr!("Depuis tes débuts", "All time"), !recent), opt("gs-span:30", tr!("Cette saison", "This season"), recent)]);
    if !v["name"].is_string() {
        return;
    }
    out.name = ss(text(&v["name"]));
    if let Some((rank, sub)) = rank_of(&v["ranked"]) {
        (out.rank, out.rank_sub) = (ss(rank), ss(sub));
    }
    let list = v["games"].as_array().cloned().unwrap_or_default();
    out.games = ms(list
        .iter()
        .map(|g| {
            let (place, teams) = (num(&g["place"]) as i64, num(&g["teams"]) as i64);
            let kind = if text(&g["kind"]) == "competitive" { tr!(", classé", ", ranked") } else { "" };
            GsGame {
                title: ss(map(text(&g["map"]))),
                sub: ss(format!("{}{kind}, {}", mode(text(&g["mode"])), ago(when(&g["at"])))),
                kda: ss(if num(&g["kills"]) >= 2.0 { format!("{} kills", num(&g["kills"])) } else { format!("{} kill", num(&g["kills"])) }),
                kd: ss(tf!("{} dégâts", "{} damage", fr(num(&g["damage"]).round() as i64))),
                score: ss(if teams > 0 { format!("{place} / {teams}") } else { place.to_string() }),
                result: if place == 1 { 1 } else if place <= 10 { 0 } else { 2 },
                result_text: ss(if place == 1 { tr!("Victoire", "Victory") } else if place <= 10 { "Top 10" } else { tr!("Éliminé", "Eliminated") }),
                ..Default::default()
            }
        })
        .collect());
    out.note = ss(tr!("Données officielles de PUBG, lues par le site Kairo. PUBG ne garde les parties que 14 jours. PUBG, PLAYERUNKNOWN’S BATTLEGROUNDS et leurs logos sont des marques de PUBG Corporation ou de ses filiales. Kairo n’est pas lié à PUBG.", "Official PUBG data, read by the Kairo site. PUBG only keeps games for 14 days. PUBG, PLAYERUNKNOWN’S BATTLEGROUNDS and all related logos are trademarks of PUBG Corporation or its affiliates. Kairo is not affiliated with PUBG."));
    let data = if recent { &v["season"] } else { &v["life"] };
    let t = sum(data, "");
    if t.games < 1.0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No games found")), ss(if recent { tr!("Rien pour cette saison. Regarde depuis tes débuts.", "Nothing this season. Try all time.") } else { tr!("Joue une partie, puis reviens ici.", "Play a game, then come back here.") }));
        return;
    }
    out.sub = ss(count(t.games));
    out.big = stat(fr(t.wins as i64), if t.wins >= 2.0 { tr!("Victoires", "Wins") } else { tr!("Victoire", "Win") }, 0);
    let deaths = (t.games - t.wins).max(1.0);
    let (wr, top, kd, damage) = (t.wins / t.games, t.top10 / t.games, t.kills / deaths, t.damage / t.games);
    out.score = crate::score::badge(&[crate::score::part(wr, 0.05), crate::score::part(top, 0.35), crate::score::part(kd, 1.0), crate::score::part(damage, 200.0)]);
    out.stats = ms(vec![
        stat(pct1(t.wins / t.games), tr!("de victoires", "win rate"), 0),
        stat(pct1(t.top10 / t.games), "Top 10", 0),
        stat(d2(t.kills / deaths), "K/D", good(t.kills >= deaths)),
        stat(fr((t.damage / t.games).round() as i64), tr!("Dégâts par partie", "Damage per game"), 0),
    ]);
    let mut modes: Vec<(f64, GsMode)> = MODES
        .iter()
        .filter_map(|(k, title)| {
            let m = sum(data, k);
            (m.games > 0.0).then(|| {
                let top = m.top10 / m.games;
                (m.games, GsMode { art: Default::default(), game: Default::default(), title: ss(title), sub: ss(count(m.games)), value: ss(fr(m.wins as i64)), label: ss(tf!("victoires, soit {}", "wins, or {}", pct1(m.wins / m.games))), tone: 0, bar: top as f32, stats: ms(vec![stat(d1(m.kills / m.games), tr!("Kills par partie", "Kills per game"), 0), stat(pct1(top), "Top 10", 0)]) })
            })
        })
        .collect();
    modes.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.modes = ms(modes.into_iter().map(|m| m.1).collect());
    let line = |title: &str, value: String| GsLine { title: ss(title), value: ss(value), ..Default::default() };
    let share = if t.kills > 0.0 { t.heads / t.kills } else { 0.0 };
    let mut right = vec![GsList {
        title: ss(tr!("Tes records", "Your records")),
        note: ss(""),
        lines: ms(vec![line(tr!("Kills en une partie", "Kills in a game"), fr(t.most as i64)), line(tr!("Kill le plus loin", "Longest kill"), format!("{} m", fr(t.longest.round() as i64))), line(tr!("Kills à la tête", "Headshot kills"), pct1(share)), line(tr!("Kills au total", "Total kills"), fr(t.kills as i64))]),
    }];
    if !list.is_empty() {
        let mut by_map: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
        let (mut alive, mut dist, mut top, mut dmg) = (0.0, 0.0, 0.0, 0.0);
        for g in &list {
            let e = by_map.entry(map(text(&g["map"]))).or_default();
            e.0 += 1.0;
            if num(&g["place"]) == 1.0 {
                e.1 += 1.0;
            }
            if num(&g["place"]) <= 10.0 {
                e.2 += 1.0;
                top += 1.0;
            }
            let gd = num(&g["damage"]);
            e.3 += gd;
            dmg += gd;
            alive += num(&g["alive"]);
            dist += num(&g["walk"]) + num(&g["ride"]);
        }
        let n = list.len() as f64;
        let mins = (alive / n / 60.0).round() as i64;
        let km = dist / n / 1000.0;
        right.push(GsList {
            title: ss(tr!("Bilan de survie", "Survival summary")),
            note: ss(tf!("Sur tes {} dernières parties.", "Across your last {} games.", list.len())),
            lines: ms(vec![
                line(tr!("Survie moyenne", "Average survival"), format!("{mins} min")),
                line(tr!("Top 10 récent", "Recent top 10"), pct1(top / n)),
                line(tr!("Dégâts moyens", "Average damage"), fr((dmg / n).round() as i64)),
                line(tr!("Distance moyenne", "Average distance"), format!("{} km", d1(km))),
            ]),
        });
        let mut maps: Vec<(String, f64, f64, f64, f64)> = by_map.into_iter().map(|(k, v)| (k, v.0, v.1, v.2, v.3)).collect();
        maps.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        right.push(GsList {
            title: ss(tr!("Tes cartes récentes", "Your recent maps")),
            note: ss(""),
            lines: ms(maps
                .into_iter()
                .map(|(name, games, wins, tops, dmgs)| GsLine {
                    title: ss(name),
                    sub: ss(tf!("{} · {} dég./partie", "{} · {} dmg/game", count(games), fr((dmgs / games).round() as i64))),
                    value: ss(pct1(tops / games)),
                    note: ss(if wins >= 1.0 { tf!("{} vict.", "{} win", fr(wins as i64)) } else { "Top 10".into() }),
                    tone: good(tops / games >= 0.35),
                    bar: (tops / games) as f32,
                    ..Default::default()
                })
                .collect()),
        });
    }
    out.right = ms(right);
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn sample() -> Value {
        let m = json!({"roundsPlayed": 10, "wins": 2, "top10s": 5, "kills": 16, "damageDealt": 2500.0, "headshotKills": 4, "longestKill": 312.4, "roundMostKills": 7});
        json!({"name": "Joueur", "season": {}, "life": {"solo": m, "squad-fpp": m, "duo": {"roundsPlayed": 0}}, "ranked": {"squad": {"currentTier": {"tier": "Gold", "subTier": "3"}, "currentRankPoint": 2250}},
            "games": [{"at": "2026-12-20T18:00:00Z", "mode": "squad-fpp", "map": "Baltic_Main", "place": 1, "teams": 16, "kills": 4, "damage": 512.6, "alive": 1800}, {"at": "2026-12-20T17:00:00Z", "mode": "solo", "map": "Neuve_Main", "place": 44, "teams": 90, "kills": 0, "damage": 0, "alive": 200}]})
    }

    #[test]
    fn all_modes_are_added_up() {
        let mut out = GsData::default();
        stats(&mut out, &sample(), false);
        assert_eq!((out.big.value.as_str(), out.modes.row_count(), out.rank.as_str()), ("4", 2, "Or 3"));
        let s: Vec<String> = out.stats.iter().map(|x| x.value.to_string()).collect();
        assert_eq!(s, ["20,0%", "50,0%", "2,00", "250"]);
        let g: Vec<(String, i32)> = out.games.iter().map(|g| (g.title.to_string(), g.result)).collect();
        assert_eq!(g, [("Erangel".to_string(), 1), ("Neuve".into(), 2)]);
        assert_eq!(out.right.row_count(), 3);
    }

    #[test]
    fn an_empty_season_says_so() {
        let mut out = GsData::default();
        stats(&mut out, &sample(), true);
        assert!(!out.tip_title.is_empty() && out.big.value.is_empty() && out.games.row_count() == 2);
        let mut none = GsData::default();
        stats(&mut none, &Value::Null, true);
        assert!(none.name.is_empty());
    }

    #[test]
    fn only_my_line_is_read_from_a_match() {
        let v = json!({"data": {"attributes": {"mapName": "Desert_Main", "gameMode": "solo"}}, "included": [{"type": "roster"}, {"type": "roster"}, {"type": "participant", "attributes": {"stats": {"playerId": "account.x", "kills": 9}}}, {"type": "participant", "attributes": {"stats": {"playerId": "account.moi", "kills": 3, "winPlace": 2}}}]});
        let m = my_match(&v, "account.moi").unwrap();
        assert_eq!((&m["kills"], &m["place"], &m["teams"]), (&json!(3), &json!(2), &json!(2)));
        assert!(my_match(&v, "account.autre").is_none());
    }

    #[test]
    fn odd_names_never_reach_the_address() {
        assert!(valid("Rub-19_x") && !valid("a") && !valid("a/../b") && !valid("x?y=1"));
        assert!(plain_id("account.0123ab") && !plain_id("a/b") && !plain_id(""));
    }
}
