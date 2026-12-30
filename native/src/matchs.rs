use crate::text::{day_title, hour, now_ms};
use crate::{ms, on_ui, opt, spawn, ss, store, App, GsData, GsLine, GsList, Opt};
use serde_json::Value;
use std::cell::RefCell;

const URL: &str = "https://kairo.ethone.dev/api/esport";
const GLOBAL_URL: &str = "https://kairo.ethone.dev/api/esport-global";
const DISK: &str = "matchs:lol";
const PICK: &str = "rw-matchs-ligue";
const GAME: &str = "rw-matchs-jeu";
const LATE: i64 = 6 * 3_600_000;
const GAMES: [(&str, &str, &str); 5] = [("", "LoL", "lol"), ("csgo", "CS2", "cs2"), ("valorant", "VALORANT", "valo"), ("dota2", "Dota 2", "dota"), ("rl", "Rocket League", "rocket")];

#[derive(Clone, Debug, PartialEq)]
struct Match {
    at: i64,
    league: String,
    home: String,
    away: String,
    short: (String, String),
    icons: (String, String),
    score: (i64, i64),
    best_of: i64,
    live: bool,
    done: bool,
}

thread_local! {
    static LIST: RefCell<Vec<Match>> = const { RefCell::new(vec![]) };
}

fn one(x: &Value) -> Option<Match> {
    let team = |k: &str| {
        let t = &x[k];
        t["name"].as_str().or(t["acronym"].as_str()).filter(|s| !s.is_empty()).map(String::from)
    };
    let short = |k: &str| x[k]["acronym"].as_str().filter(|s| !s.is_empty()).map(String::from).or(team(k)).unwrap_or_default();
    let icon = |k: &str| x[k]["image_url"].as_str().filter(|u| u.starts_with("https://")).map(|u| format!("equipe:{u}")).unwrap_or_default();
    let status = x["status"].as_str().unwrap_or_default();
    if ["CANCELED", "CANCELLED", "POSTPONED"].contains(&status) {
        return None;
    }
    Some(Match {
        at: chrono::DateTime::parse_from_rfc3339(x["scheduledAt"].as_str()?).ok()?.timestamp_millis(),
        league: x["league"].as_str().unwrap_or_default().into(),
        home: team("homeTeam")?,
        away: team("awayTeam")?,
        short: (short("homeTeam"), short("awayTeam")),
        icons: (icon("homeTeam"), icon("awayTeam")),
        score: (x["homeScore"].as_i64().unwrap_or(0), x["awayScore"].as_i64().unwrap_or(0)),
        best_of: x["numberOfGames"].as_i64().unwrap_or(0),
        live: !["FINISHED", "NOT_STARTED", ""].contains(&status),
        done: status == "FINISHED",
    })
}

fn read(v: &Value) -> Vec<Match> {
    ["next", "past"].iter().flat_map(|k| v[*k].as_array().into_iter().flatten()).filter_map(one).collect()
}

fn one_global(x: &Value) -> Option<Match> {
    let teams = x["teams"].as_array()?;
    if teams.len() < 2 {
        return None;
    }
    let scores = x["results"].as_array();
    let status = x["status"].as_str().unwrap_or_default();
    if ["canceled", "postponed"].contains(&status) {
        return None;
    }
    let name = |i: usize| teams[i]["name"].as_str().or(teams[i]["acronym"].as_str()).filter(|s| !s.is_empty()).map(String::from);
    let short = |i: usize| teams[i]["acronym"].as_str().filter(|s| !s.is_empty()).map(String::from).or_else(|| name(i)).unwrap_or_default();
    let icon = |i: usize| teams[i]["image"].as_str().filter(|u| u.starts_with("https://")).map(|u| format!("equipe:{u}")).unwrap_or_default();
    Some(Match {
        at: chrono::DateTime::parse_from_rfc3339(x["at"].as_str()?).ok()?.timestamp_millis(),
        league: x["league"].as_str().unwrap_or_default().into(),
        home: name(0)?,
        away: name(1)?,
        short: (short(0), short(1)),
        icons: (icon(0), icon(1)),
        score: (scores.and_then(|s| s.first()).and_then(Value::as_i64).unwrap_or(0), scores.and_then(|s| s.get(1)).and_then(Value::as_i64).unwrap_or(0)),
        best_of: x["bo"].as_i64().unwrap_or(0),
        live: status == "running",
        done: status == "finished",
    })
}

fn read_global(v: &Value) -> Vec<Match> {
    ["next", "past"].iter().flat_map(|k| v[*k].as_array().into_iter().flatten()).filter_map(one_global).collect()
}

fn line(m: &Match) -> GsLine {
    let kind = if m.best_of > 1 { tf!("{}, en {} manches", "{}, best of {}", m.league, m.best_of) } else { m.league.clone() };
    let score = format!("{} - {}", m.score.0, m.score.1);
    GsLine {
        duel: true,
        title: ss(&m.home),
        short: ss(&m.short.0),
        icon: ss(&m.icons.0),
        away: ss(&m.away),
        away_short: ss(&m.short.1),
        away_icon: ss(&m.icons.1),
        win: if m.done { (m.score.0 < m.score.1) as i32 * 2 + (m.score.0 > m.score.1) as i32 } else { 0 },
        sub: ss(kind),
        value: ss(if m.live || m.done { score } else { hour(m.at) }),
        note: ss(if m.live { tr!("En direct", "Live") } else { "" }),
        tone: i32::from(m.live),
        ..Default::default()
    }
}

fn head() -> GsData {
    let g = store::get(GAME).unwrap_or_default();
    let title = GAMES.iter().find(|x| x.0 == g).map(|x| x.1).unwrap_or("League of Legends");
    let tabs = GAMES.iter().map(|(k, label, icon)| Opt { key: ss(format!("matchs-jeu:{k}")), label: ss(*label), icon: ss(*icon), on: *k == g, ..Default::default() }).collect();
    GsData { title: ss(if g.is_empty() { "League of Legends" } else { title }), name: ss(tr!("Matchs pro", "Pro matches")), sub: ss(tr!("À l'heure de ton PC", "In your PC's time")), tabs: ms(tabs), ..Default::default() }
}

fn show(l: &[Match], pick: &str, now: i64) -> GsData {
    let mut out = head();
    let mut leagues: Vec<&str> = l.iter().map(|m| m.league.as_str()).filter(|x| !x.is_empty()).collect();
    leagues.sort_unstable();
    leagues.dedup();
    let pick = if leagues.contains(&pick) { pick } else { "" };
    if leagues.len() > 1 {
        let opts: Vec<Opt> = std::iter::once(opt("matchs:", tr!("Toutes", "All"), pick.is_empty())).chain(leagues.iter().map(|k| opt(format!("matchs:{k}"), k, *k == pick))).collect();
        if leagues.len() <= 6 {
            out.periods = ms(opts);
        } else {
            out.ranks = ms(opts);
            out.rank_label = ss(if pick.is_empty() { tr!("Toutes les ligues", "All leagues") } else { pick });
        }
    }
    let kept = || l.iter().filter(|m| pick.is_empty() || m.league == pick);
    let mut next: Vec<&Match> = kept().filter(|m| m.live || !m.done && m.at > now - LATE).collect();
    next.sort_by_key(|m| (!m.live, m.at));
    let mut past: Vec<&Match> = kept().filter(|m| m.done).collect();
    past.sort_by_key(|m| std::cmp::Reverse(m.at));
    let list = |title: &str, l: Vec<&Match>| {
        let mut last = String::new();
        let lines = l.into_iter().take(20).map(|m| {
            let day = day_title(m.at);
            let first = day != last;
            last.clone_from(&day);
            GsLine { day: ss(if first { day } else { String::new() }), ..line(m) }
        });
        GsList { title: ss(title), lines: ms(lines.collect()), ..Default::default() }
    };
    if next.is_empty() {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucun match prévu", "No match scheduled")), ss(tr!("Les prochains matchs s'affichent ici dès qu'ils sont annoncés.", "Upcoming matches show up here as soon as they're announced.")));
    } else {
        out.left = ms(vec![list(tr!("À venir", "Upcoming"), next)]);
    }
    if !past.is_empty() {
        let l = ms(vec![list(tr!("Derniers résultats", "Latest results"), past)]);
        if out.tip_title.is_empty() { out.right = l } else { out.left = l }
    }
    let g = store::get(GAME).unwrap_or_default();
    out.note = ss(if g.is_empty() { tr!("Données d'OP.GG Esports.", "Data from OP.GG Esports.") } else { tr!("Données de PandaScore via le relais Kairo.", "Data from PandaScore through the Kairo relay.") });
    out
}

fn render(a: &mut App) {
    let pick = store::get(PICK).unwrap_or_default();
    a.data().set_gs(LIST.with_borrow(|l| show(l, &pick, now_ms())));
}

async fn load() -> Option<(String, Value)> {
    let g = store::get(GAME).unwrap_or_default();
    let (url, disk) = if g.is_empty() { (URL.to_string(), DISK.to_string()) } else { (format!("{GLOBAL_URL}?game={g}"), format!("matchs:{g}")) };
    let get = async {
        let r = crate::jeux_stats::client().get(&url).send().await.ok()?.error_for_status().ok()?;
        serde_json::from_str::<Value>(&r.text().await.ok()?).ok().filter(|v| v["next"].is_array())
    };
    let got = get.await;
    tokio::task::spawn_blocking(move || match got {
        Some(v) => {
            crate::net::write_json(&crate::images::disk(&disk), &v);
            Some((g, v))
        }
        None => crate::net::disk_json(&disk).map(|v| (g, v)),
    })
    .await
    .ok()?
}

pub fn open(a: &mut App) {
    if LIST.with_borrow(Vec::is_empty) {
        a.data().set_gs(GsData { loading: true, ..head() });
    } else {
        render(a);
    }
    let gen = a.gen;
    spawn(async move {
        let v = load().await;
        on_ui(move |a| {
            if let Some((g, v)) = &v {
                LIST.set(if g.is_empty() { read(v) } else { read_global(v) });
            }
            if a.gen != gen {
                return;
            }
            if LIST.with_borrow(Vec::is_empty) {
                a.data().set_gs(GsData { error: ss(tr!("Les matchs ne se chargent pas. Réessaie plus tard.", "Matches aren't loading. Try again later.")), ..head() });
            } else {
                render(a);
            }
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(g) = key.strip_prefix("matchs-jeu:") {
        store::set(GAME, g.to_string());
        store::remove(&[PICK.to_string()]);
        LIST.set(vec![]);
        open(a);
        return true;
    }
    let Some(k) = key.strip_prefix("matchs:") else { return false };
    store::set(PICK, k.to_string());
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    #[test]
    fn matches_are_sorted_and_filtered() {
        let m = |home: &str, at: &str, status: &str, league: &str| json!({"status": status, "homeScore": 2, "awayScore": 1, "scheduledAt": at, "numberOfGames": 3, "league": league, "homeTeam": {"name": home, "image_url": "http://x"}, "awayTeam": {"acronym": "B"}});
        let v = json!({"next": [m("Tard", "2027-01-16T16:00:00.000Z", "NOT_STARTED", "LEC"), m("Tôt", "2027-01-15T16:00:00.000Z", "NOT_STARTED", "LCK"), m("Direct", "2027-01-17T16:00:00.000Z", "RUNNING", "LEC"), m("Annulé", "2027-01-15T16:00:00.000Z", "CANCELED", "LEC"), m("Vieux", "2026-01-01T16:00:00.000Z", "NOT_STARTED", "LEC"), {"homeTeam": null}], "past": [m("Fini", "2026-11-14T19:40:00.000Z", "FINISHED", "Worlds")]});
        let l = read(&v);
        let now = chrono::DateTime::parse_from_rfc3339("2027-01-15T10:00:00Z").unwrap().timestamp_millis();
        let titles = |d: &GsData| d.left.row_data(0).unwrap().lines.iter().map(|x| format!("{} contre {}", x.title, x.away)).collect::<Vec<_>>();
        let all = show(&l, "", now);
        assert_eq!(titles(&all), ["Direct contre B", "Tôt contre B", "Tard contre B"]);
        assert_eq!((all.periods.row_count(), all.right.row_count(), all.modes.row_count(), all.tabs.row_count(), l[0].icons.0.as_str()), (4, 1, 0, 5, ""));
        assert_eq!(titles(&show(&l, "LEC", now)), ["Direct contre B", "Tard contre B"]);
        let old = show(&l, "Worlds", now);
        assert!(!old.tip_title.is_empty() && old.right.row_count() == 0 && titles(&old) == ["Fini contre B"]);
        assert_eq!(show(&l, "Inconnue", now).left.row_data(0).unwrap().lines.row_count(), 3);
    }
}
