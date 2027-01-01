use crate::jeux_stats::{ask, dec, enc};
use crate::text::{ago, fold, fr, now_ms};
use crate::{on_ui, spawn, ss, store, App, SearchOpt};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(300);
const STEAM: [&str; 3] = ["cs2", "dota", "deadlock"];
const RIOT: [&str; 3] = ["lol", "tft", "valo"];
static LAST: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
pub struct Found {
    pub key: String,
    pub opt: SearchOpt,
}

fn found(key: String, name: &str, tag: &str, sub: String, icon: &str) -> Found {
    let letter = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    Found { key, opt: SearchOpt { label: ss(name), tag: ss(tag), sub: ss(sub), icon: ss(icon), letter: ss(letter), ..Default::default() } }
}

pub fn page(game: &str) -> Option<String> {
    ["deadlock", "fortnite", "cs2", "apex", "rivals", "dota", "pubg", "echecs", "tetrio", "wot", "osu", "wow", "minecraft"].contains(&game).then(|| format!("{}stats", crate::page_jeux::home(game).unwrap_or_default().get(..2).unwrap_or_default()))
}

pub fn possible(game: &str) -> bool {
    RIOT.contains(&game) || page(game).is_some()
}

fn slot(game: &str) -> String {
    format!("rw-vus-{game}")
}

pub fn seen(game: &str) -> Vec<Value> {
    store::load(&slot(game)).unwrap_or_default()
}

pub fn keep(game: &str, route: &str, name: &str, icon: &str) {
    let mut all = seen(game);
    all.retain(|x| x["route"] != route);
    all.insert(0, json!({"route": route, "name": name, "icon": icon, "at": now_ms()}));
    all.truncate(12);
    store::save(&slot(game), &all);
}

fn favs(game: &str) -> Vec<Value> {
    store::load(&format!("rw-fav-joueurs-{game}")).unwrap_or_default()
}

pub fn starred(game: &str, t: &str) -> Vec<Found> {
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
    favs(game).iter().filter(|x| t.is_empty() || fold(&format!("{}#{}", s(x, "name"), s(x, "tag"))).contains(t)).take(8).map(|x| found(s(x, "key"), &s(x, "name"), &s(x, "tag"), String::new(), &s(x, "icon"))).collect()
}

pub fn star(game: &str, key: &str, opt: &SearchOpt) {
    let mut all = favs(game);
    let n = all.len();
    all.retain(|x| x["key"] != key);
    if all.len() == n {
        all.insert(0, json!({"key": key, "name": opt.label.as_str(), "tag": opt.tag.as_str(), "icon": opt.icon.as_str()}));
        all.truncate(30);
    }
    store::save(&format!("rw-fav-joueurs-{game}"), &all);
}

fn person(key: &str) -> bool {
    key.starts_with("riot:") || key.starts_with("go:") && (key.contains("/j:") || ["go:v-profil/", "go:profil/", "go:t-profil/"].iter().any(|p| key.starts_with(p)))
}

pub fn arrange(game: &str, t: &str, keys: &mut Vec<String>, opts: &mut Vec<SearchOpt>) -> i32 {
    let starred_now = favs(game);
    let mut all: Vec<(u8, String, SearchOpt)> = vec![];
    for (k, mut o) in starred(game, t).into_iter().map(|f| (f.key, f.opt)).chain(keys.drain(..).zip(opts.drain(..))) {
        if all.iter().any(|x| x.1 == k) {
            continue;
        }
        let fav = starred_now.iter().any(|x| x["key"] == k);
        let sub = o.sub.as_str();
        let typed = [tr!("Chercher ", "Look up ")].iter().any(|w| sub.starts_with(w));
        let past = [tr!("Vu ", "Seen "), tr!("Croisé ", "Met "), tr!("Joueur récent", "Recent player"), tr!("Joueur épinglé", "Pinned player")].iter().any(|w| sub.starts_with(w));
        let group = if fav { 0 } else if !person(&k) && k.starts_with("go:") { if t.is_empty() { 2 } else { 1 } } else if past { if t.is_empty() { 1 } else { 2 } } else { 3 };
        o.star = if !person(&k) || typed && !fav { 0 } else { 1 + i32::from(fav) };
        o.head = ss(match group {
            0 => tr!("Favoris", "Favorites"),
            _ if !person(&k) && k.starts_with("go:") => if game == "valo" { tr!("Agents et cartes", "Agents and maps") } else { "Champions" },
            1 | 2 => tr!("Récents", "Recent"),
            _ => tr!("Joueurs", "Players"),
        });
        all.push((group, k, o));
    }
    all.sort_by_key(|x| x.0);
    all.truncate(12);
    let (mut last, mut heads) = (String::new(), 0);
    for (_, k, mut o) in all {
        if o.head == last.as_str() {
            o.head = ss("");
        } else {
            last = o.head.to_string();
            heads += 1;
        }
        keys.push(k);
        opts.push(o);
    }
    heads
}

pub fn name_of(route: &str) -> Option<String> {
    let game = crate::page_jeux::game_of(route)?;
    let known = seen(game).iter().find(|x| x["route"] == route).and_then(|x| x["name"].as_str().map(String::from));
    known.or_else(|| Some(route.split_once("/j:")?.1).filter(|_| !STEAM.contains(&game)).and_then(|x| x.split_once(':')).map(|x| dec(x.1)))
}

pub fn of_them(s: &str) -> String {
    let pairs = [("Tes", "Ses"), ("tes", "ses"), ("Ton", "Son"), ("ton", "son"), ("Ta", "Sa"), ("ta", "sa"), ("Your", "Their"), ("your", "their")];
    s.split(' ').map(|w| pairs.iter().find(|p| p.0 == w).map_or(w, |p| p.1)).collect::<Vec<_>>().join(" ")
}

pub fn direct(game: &str, q: &str) -> Vec<Found> {
    let Some(page) = page(game).filter(|_| !q.is_empty() && q.chars().count() <= 64) else { return vec![] };
    let look = tr!("Chercher ce joueur", "Look up this player");
    if STEAM.contains(&game) {
        if let Some(id) = crate::dota::number_of(q) {
            return vec![found(format!("go:{page}/j:{id}"), q, "", tr!("Numéro Steam", "Steam number").into(), "")];
        }
        let id = q.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let fits = (2..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        return fits.then(|| found(format!("steam:{page}:{id}"), id, "", tr!("Adresse Steam", "Steam address").into(), "")).into_iter().collect();
    }
    let plats = crate::jeux_stats::platforms(game);
    if plats.is_empty() {
        return vec![found(format!("go:{page}/j::{}", enc(q)), q, "", look.into(), "")];
    }
    plats.iter().map(|(key, name)| found(format!("go:{page}/j:{key}:{}", enc(q)), q, "", tf!("Chercher sur {}", "Look up on {}", name), "")).collect()
}

pub fn recent(game: &str, t: &str) -> Vec<Found> {
    seen(game)
        .iter()
        .filter(|x| t.is_empty() || fold(x["name"].as_str().unwrap_or_default()).contains(t))
        .take(6)
        .map(|x| found(format!("go:{}", x["route"].as_str().unwrap_or_default()), x["name"].as_str().unwrap_or_default(), "", tf!("Vu {}", "Seen {}", ago(x["at"].as_i64().unwrap_or(0))), x["icon"].as_str().unwrap_or_default()))
        .collect()
}

pub fn suggest(a: &mut App) {
    let seq = LAST.fetch_add(1, Ordering::SeqCst) + 1;
    let (game, q) = (a.game.clone(), a.search.q.trim().to_string());
    let least = if RIOT.contains(&game.as_str()) || game == "echecs" { 3 } else { 2 };
    let known = RIOT.contains(&game.as_str()) || STEAM.contains(&game.as_str()) || game == "echecs";
    a.search.busy = known && q.split('#').next().unwrap_or_default().trim().chars().count() >= least;
    if !a.search.busy {
        a.search.found.clear();
        return;
    }
    spawn(async move {
        tokio::time::sleep(PAUSE).await;
        if LAST.load(Ordering::SeqCst) != seq {
            return;
        }
        let list = fetch(&game, &q).await;
        on_ui(move |a| {
            if LAST.load(Ordering::SeqCst) == seq {
                (a.search.found, a.search.busy) = (list, false);
                if a.game == game {
                    crate::page_misc::run_search(a);
                }
            }
        });
    });
}

pub fn stop(a: &mut App) {
    LAST.fetch_add(1, Ordering::SeqCst);
    a.search.found.clear();
    a.search.busy = false;
}

pub fn clear(a: &mut App) {
    stop(a);
    a.search.q.clear();
    a.search.sel = 0;
    a.data().set_search_text(ss(""));
    a.data().set_search_open(false);
}

async fn read(base: &str, query: &[(&str, &str)]) -> Value {
    let Ok(url) = reqwest::Url::parse_with_params(base, query) else { return Value::Null };
    tokio::time::timeout(Duration::from_secs(8), ask(url, None)).await.ok().and_then(Result::ok).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

async fn fetch(game: &str, q: &str) -> Vec<Found> {
    match game {
        "dota" => dota(&read("https://api.opendota.com/api/search", &[("q", q)]).await, "o-stats"),
        "deadlock" => steam(&read("https://api.deadlock-api.com/v1/players/steam-search", &[("search_query", q)]).await, "d-stats"),
        "cs2" => {
            let one = [("search_query", q)];
            let two = [("q", q)];
            let (x, y) = tokio::join!(read("https://api.deadlock-api.com/v1/players/steam-search", &one), read("https://api.opendota.com/api/search", &two));
            let mut out: Vec<Found> = steam(&x, "c-stats").into_iter().take(4).collect();
            for f in dota(&y, "c-stats") {
                if out.iter().all(|o| o.key != f.key) {
                    out.push(Found { opt: SearchOpt { sub: ss(tr!("Compte Steam", "Steam account")), ..f.opt }, ..f });
                }
            }
            out.truncate(8);
            out
        }
        "echecs" => {
            let titled = async {
                let (gm, im, wgm) = tokio::join!(crate::net::json_url("https://api.chess.com/pub/titled/GM"), crate::net::json_url("https://api.chess.com/pub/titled/IM"), crate::net::json_url("https://api.chess.com/pub/titled/WGM"));
                [("GM", gm), ("IM", im), ("WGM", wgm)].into_iter().flat_map(|(t, v)| masters(&v.unwrap_or(Value::Null), t, q)).take(4).collect::<Vec<_>>()
            };
            let query = [("term", q), ("object", "true")];
            let (mut out, other) = tokio::join!(titled, read("https://lichess.org/api/player/autocomplete", &query));
            out.extend(lichess(&other).into_iter().take(5));
            out
        }
        _ => {
            let (name, tag) = q.split_once('#').unwrap_or((q, ""));
            let home = crate::public::my_region();
            let list = |region: String| {
                let name = name.trim().to_string();
                async move {
                    let v = summoners(&region, &name).await;
                    (region, v)
                }
            };
            let mut unranked: Vec<Found> = vec![];
            let known = async {
                if game == "valo" {
                    let q = fold(name.trim());
                    let top = crate::public::valo_top().await;
                    return top.into_iter().filter(|p| fold(&p.0).contains(&q) && fold(&p.1).starts_with(&fold(tag.trim()))).take(4).map(|(n, t, r, rank, card)| found(format!("go:v-profil/gg:{n}#{t}"), &n, &t, format!("Top {} · {r}", fr(rank)), &card_url(&card))).collect::<Vec<_>>();
                }
                if !tag.is_empty() {
                    return vec![];
                }
                let mut set = tokio::task::JoinSet::new();
                for (i, (n, t, label, r)) in crate::public::pros(name.trim(), &home).await.into_iter().enumerate() {
                    set.spawn(async move {
                        let v = summoners(&r, &n).await;
                        let hit = rows(&v["data"]).find(|p| fold(text(&p["game_name"])) == fold(&n) && fold(text(&p["tagline"])) == fold(&t)).cloned().unwrap_or(Value::Null);
                        let tier = text(&hit["solo_tier_info"]["tier"]);
                        let sub = if tier.is_empty() { format!("{label} · {}", r.to_uppercase()) } else { format!("{label} · {} · {}", r.to_uppercase(), crate::lol::title_tier(tier)) };
                        (power(&hit), i, found(format!("riot:{r}:{n}#{t}"), &n, &t, sub, text(&hit["profile_image_url"])))
                    });
                }
                let mut l = set.join_all().await;
                l.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
                unranked = l.iter().filter(|x| x.0 == 0).map(|x| x.2.clone()).collect();
                l.into_iter().filter(|x| x.0 > 0).map(|x| x.2).collect()
            };
            if game == "valo" {
                let word = [("keyword", q)];
                let (top, all, d) = tokio::join!(tokio::time::timeout(Duration::from_secs(8), known), read("https://valorant.op.gg/api/player/search", &word), crate::valo_api::vdata());
                let mut out = top.unwrap_or_default();
                for f in valorant(&all, |t| d.as_ref().ok().and_then(|d| d.tiers.get(&t)).map(|t| t.name.clone()).unwrap_or_default()) {
                    if out.iter().all(|o| o.key != f.key) {
                        out.push(f);
                    }
                }
                if out.is_empty() {
                    out = riot(&list(home).await.1, game, "", tag.trim());
                }
                out.truncate(8);
                return out;
            }
            let (first, (region, v)) = tokio::join!(tokio::time::timeout(Duration::from_secs(8), known), list(home.clone()));
            let mut out = first.unwrap_or_default();
            let add = |out: &mut Vec<Found>, more: Vec<Found>| {
                for f in more {
                    if out.iter().all(|o| o.key != f.key) {
                        out.push(f);
                    }
                }
            };
            add(&mut out, riot(&v, game, &region, tag.trim()));
            if out.len() < 3 {
                let mut set = tokio::task::JoinSet::new();
                for r in ["euw", "na", "kr"].into_iter().filter(|r| *r != home) {
                    set.spawn(list(r.to_string()));
                }
                let mut more = set.join_all().await;
                more.sort_by(|x, y| x.0.cmp(&y.0));
                for (region, v) in more {
                    add(&mut out, riot(&v, game, &region, tag.trim()).into_iter().take(3).collect());
                }
            }
            out.truncate(7);
            add(&mut out, unranked);
            out.truncate(8);
            out
        }
    }
}

async fn summoners(region: &str, name: &str) -> Value {
    read(&format!("https://lol-api-summoner.op.gg/api/v3/{region}/summoners"), &[("riot_id", name)]).await
}

fn power(p: &Value) -> i64 {
    let s = &p["solo_tier_info"];
    let n = |k: &str| s[k].as_i64().unwrap_or(0);
    match crate::lol::tier_index(text(&s["tier"])) {
        -1 => 0,
        t => (t + 1) * 100_000 + (4 - n("division")).max(0) * 1000 + n("lp"),
    }
}

fn rows(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn steam(v: &Value, page: &str) -> Vec<Found> {
    rows(v).filter_map(|p| Some(found(format!("go:{page}/j:{}", p["account_id"].as_i64()?), p["personaname"].as_str()?, "", tr!("Compte Steam", "Steam account").into(), text(&p["avatarfull"])))).take(8).collect()
}

fn dota(v: &Value, page: &str) -> Vec<Found> {
    rows(v)
        .filter_map(|p| {
            let last = chrono::DateTime::parse_from_rfc3339(text(&p["last_match_time"])).ok().map(|t| tf!("Joué {}", "Played {}", ago(t.timestamp_millis()))).unwrap_or_default();
            Some(found(format!("go:{page}/j:{}", p["account_id"].as_i64()?), p["personaname"].as_str()?, "", last, text(&p["avatarfull"])))
        })
        .take(8)
        .collect()
}

fn lichess(v: &Value) -> Vec<Found> {
    rows(&v["result"]).filter_map(|p| p["name"].as_str()).map(|n| found(format!("go:e-stats/j:lichess:{}", enc(n)), n, "", "Lichess".into(), "")).collect()
}

fn masters(v: &Value, title: &str, q: &str) -> Vec<Found> {
    let q = q.to_lowercase();
    rows(&v["players"]).filter_map(Value::as_str).filter(|n| n.starts_with(&q)).map(|n| found(format!("go:e-stats/j:chesscom:{}", enc(n)), n, "", format!("Chess.com · {title}"), "")).take(4).collect()
}

fn card_url(id: &str) -> String {
    if id.is_empty() { String::new() } else { format!("https://media.valorant-api.com/playercards/{}/smallart.png", id.to_lowercase()) }
}

fn valorant(v: &Value, rank: impl Fn(i64) -> String) -> Vec<Found> {
    let mut l: Vec<&Value> = rows(v).collect();
    l.sort_by_key(|p| std::cmp::Reverse(p["competitiveTier"].as_i64().filter(|t| *t > 2).unwrap_or(0)));
    l.into_iter()
        .filter_map(|p| Some((p["gameName"].as_str().filter(|n| !n.is_empty())?, p["tagLine"].as_str().filter(|n| !n.is_empty())?, p)))
        .map(|(name, tag, p)| {
            let tier = p["competitiveTier"].as_i64().filter(|t| *t > 2).map(&rank).unwrap_or_default();
            let level = p["level"].as_i64().filter(|l| *l > 0).map(|l| tf!("niveau {}", "level {}", fr(l))).unwrap_or_default();
            let sub: Vec<String> = [tier, level].into_iter().filter(|x| !x.is_empty()).collect();
            found(format!("go:v-profil/gg:{name}#{tag}"), name, tag, if sub.is_empty() { tr!("Compte Riot", "Riot account").into() } else { sub.join(" · ") }, &card_url(text(&p["playerCardId"])))
        })
        .collect()
}

fn riot(v: &Value, game: &str, region: &str, tag: &str) -> Vec<Found> {
    let mut l: Vec<&Value> = rows(&v["data"]).collect();
    if game == "lol" {
        l.sort_by_key(|p| std::cmp::Reverse(power(p)));
    }
    l.into_iter()
        .filter_map(|p| Some((p["game_name"].as_str().filter(|n| !n.is_empty())?, p["tagline"].as_str().filter(|n| !n.is_empty())?, p)))
        .filter(|x| fold(x.1).starts_with(&fold(tag)))
        .map(|(name, mark, p)| {
            if game == "valo" {
                return found(format!("go:v-profil/gg:{name}#{mark}"), name, mark, tr!("Compte Riot", "Riot account").into(), text(&p["profile_image_url"]));
            }
            let tier = text(&p["solo_tier_info"]["tier"]);
            let mut sub = vec![region.to_uppercase()];
            if game == "lol" && !tier.is_empty() {
                sub.push(crate::lol::title_tier(tier));
            } else if let Some(l) = p["level"].as_i64() {
                sub.push(tf!("niveau {}", "level {}", fr(l)));
            }
            found(format!("riot:{region}:{name}#{mark}"), name, mark, sub.join(" · "), text(&p["profile_image_url"]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranked_accounts_come_first() {
        let v = json!({"data": [{"game_name": "Canna", "tagline": "1", "level": 78}, {"game_name": "Canna", "tagline": "2", "solo_tier_info": {"tier": "PLATINUM", "division": 1, "lp": 76}}, {"game_name": "Canna", "tagline": "3", "solo_tier_info": {"tier": "MASTER", "division": 1, "lp": 187}}]});
        assert_eq!(riot(&v, "lol", "euw", "").iter().map(|f| f.opt.tag.to_string()).collect::<Vec<_>>(), ["3", "2", "1"]);
    }

    #[test]
    fn valorant_players_show_their_card() {
        let l = valorant(&serde_json::json!([{"gameName": "A", "tagLine": "1", "playerCardId": "AB-C", "competitiveTier": 11, "level": 96}, {"gameName": "B", "tagLine": "2", "playerCardId": null}]), |t| format!("R{t}"));
        assert_eq!((l[0].opt.icon.as_str(), l[0].opt.sub.as_str()), ("https://media.valorant-api.com/playercards/ab-c/smallart.png", "R11 · niveau 96"));
        assert_eq!((l[1].opt.icon.as_str(), l[1].opt.sub.as_str()), ("", "Compte Riot"));
    }

    #[test]
    fn results_are_in_groups() {
        let o = |l: &str, s: &str| SearchOpt { label: ss(l), sub: ss(s), ..Default::default() };
        let mut keys: Vec<String> = ["riot:euw:Ahri#1", "go:champion/103", "go:profil/x", "lookup:a#b"].map(String::from).into();
        let mut opts = vec![o("Ahri", "EUW"), o("Ahri", "Build"), o("Ahri2", "Joueur récent"), o("a#b", "Chercher ce joueur")];
        let heads = arrange("essai", "ahri", &mut keys, &mut opts);
        assert_eq!((heads, keys.iter().map(String::as_str).collect::<Vec<_>>()), (3, vec!["go:champion/103", "go:profil/x", "riot:euw:Ahri#1", "lookup:a#b"]));
        assert_eq!(opts.iter().map(|o| (o.head.as_str(), o.star)).collect::<Vec<_>>(), [("Champions", 0), ("Récents", 1), ("Joueurs", 1), ("", 0)]);
    }

    #[test]
    fn pages_speak_of_the_other_player() {
        assert_eq!((of_them("Tes héros"), of_them("Depuis tes débuts"), of_them("Le reste")), ("Ses héros".into(), "Depuis ses débuts".into(), "Le reste".into()));
    }

    #[test]
    fn each_game_has_its_page() {
        assert_eq!((page("pubg").as_deref(), page("cs2").as_deref(), page("echecs").as_deref(), page("rocket")), (Some("p-stats"), Some("c-stats"), Some("e-stats"), None));
        assert!(possible("tft") && possible("tetrio") && !possible("spire"));
    }

    #[test]
    fn typed_names_become_routes() {
        let keys = |g: &str, q: &str| direct(g, q).into_iter().map(|f| f.key).collect::<Vec<_>>();
        assert_eq!(keys("pubg", "a/b"), ["go:p-stats/j:steam:a%2Fb", "go:p-stats/j:psn:a%2Fb", "go:p-stats/j:xbox:a%2Fb"]);
        assert_eq!(keys("tetrio", "osk"), ["go:z-stats/j::osk"]);
        assert_eq!(keys("cs2", "76561197960265738"), ["go:c-stats/j:10"]);
        assert_eq!(keys("cs2", "https://steamcommunity.com/id/moi/"), ["steam:c-stats:moi"]);
        assert!(keys("cs2", "avec espace").is_empty() && keys("pubg", "").is_empty() && keys("rocket", "x").is_empty());
        assert_eq!(name_of("p-stats/j:steam:a%2Fb").as_deref(), Some("a/b"));
    }

    #[test]
    fn answers_are_read() {
        let v = json!({"data": [{"game_name": "Rekk", "tagline": "900", "level": 123, "solo_tier_info": {"tier": "PLATINUM"}}, {"game_name": "Rekk", "tagline": "EUW", "level": 5}, {"game_name": "", "tagline": "x"}]});
        let all = riot(&v, "lol", "euw", "");
        assert_eq!((all.len(), all[0].key.as_str(), all[0].opt.sub.as_str()), (2, "riot:euw:Rekk#900", "EUW · Platine"));
        assert_eq!(riot(&v, "valo", "euw", "eu")[0].key, "go:v-profil/gg:Rekk#EUW");
        assert_eq!(steam(&json!([{"account_id": 5, "personaname": "A"}, {"personaname": "B"}]), "d-stats").len(), 1);
        assert_eq!(masters(&json!({"players": ["hikaru", "magnuscarlsen"]}), "GM", "Hik")[0].key, "go:e-stats/j:chesscom:hikaru");
        assert_eq!(lichess(&json!({"result": [{"name": "Magnus5"}]}))[0].key, "go:e-stats/j:lichess:Magnus5");
        assert!(steam(&Value::Null, "d-stats").is_empty());
    }
}
