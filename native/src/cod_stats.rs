use crate::text::{ago, d2, fr, now_ms, pct0, pct1};
use crate::{good, ms, on_ui, opt, spawn, ss, stat, App, GsData, GsGame, GsLine, GsList, GsMode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

const ASK: &str = "https://support.activision.com/privacy";
const DAY: i64 = 86_400_000;
const SHOWN: usize = 20;
const SPANS: [(&str, i64); 4] = [("", 0), ("90", 90), ("30", 30), ("7", 7)];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Game {
    id: String,
    at: i64,
    title: String,
    mode: String,
    map: String,
    won: Option<bool>,
    kills: i64,
    deaths: i64,
    assists: i64,
    score: i64,
    shots: i64,
    hits: i64,
    heads: i64,
    dealt: i64,
    taken: i64,
    streak: i64,
    gun: String,
    gun_kills: i64,
}

#[derive(Default)]
struct State {
    all: Option<Vec<Game>>,
    title: String,
    span: String,
    busy: bool,
}

static STATE: Mutex<State> = Mutex::new(State { all: None, title: String::new(), span: String::new(), busy: false });

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(&mut STATE.lock().unwrap_or_else(|e| e.into_inner()))
}

fn file() -> PathBuf {
    crate::store::data_dir().join("cod-parties.json")
}

fn slug(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join("_")
}

fn clean(s: &str) -> String {
    let s = s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&amp;", "&");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn nice(raw: &str) -> String {
    let s = raw.trim();
    if ["", "no data", "not equipped", "none", "unknown"].contains(&s.to_lowercase().as_str()) {
        return String::new();
    }
    if !s.contains('_') {
        return s.into();
    }
    let s = s.strip_prefix("mp_").or_else(|| s.strip_prefix("wz_")).unwrap_or(s).replace('_', " ");
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn whole(s: &str) -> i64 {
    s.replace(',', "").trim().parse::<f64>().ok().filter(|x| x.is_finite()).map_or(0, |x| x.round() as i64)
}

fn when(s: &str) -> Option<i64> {
    let s = s.trim().trim_end_matches("UTC").trim_end_matches('Z').trim().replace('T', " ");
    let s = s.split('.').next()?;
    ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%m/%d/%Y %H:%M:%S", "%m/%d/%Y %H:%M"].iter().find_map(|f| chrono::NaiveDateTime::parse_from_str(s, f).ok()).map(|d| d.and_utc().timestamp_millis())
}

fn outcome(s: &str) -> Option<bool> {
    let s = s.to_lowercase();
    if s.contains("win") || s.contains("won") || s.contains("victory") {
        Some(true)
    } else if s.contains("los") || s.contains("defeat") {
        Some(false)
    } else {
        None
    }
}

fn game(title: &str, cols: &[String], row: &[String]) -> Option<Game> {
    let get = |names: &[&str]| names.iter().find_map(|n| cols.iter().position(|c| c == n)).and_then(|i| row.get(i)).map(String::as_str).unwrap_or_default();
    let n = |names: &[&str]| whole(get(names)).max(0);
    let at = when(get(&["utc_timestamp", "match_start_timestamp", "timestamp"]))?;
    let mut g = Game {
        id: nice(get(&["match_id"])),
        at,
        title: title.into(),
        mode: nice(get(&["game_type", "game_mode"])),
        map: nice(get(&["map", "map_name"])),
        won: outcome(get(&["match_outcome", "outcome"])),
        kills: n(&["kills"]),
        deaths: n(&["deaths"]),
        assists: n(&["assists"]),
        score: n(&["score"]),
        shots: n(&["shots"]),
        hits: n(&["hits"]),
        heads: n(&["headshots"]),
        dealt: n(&["damage_done"]),
        taken: n(&["damage_taken"]),
        streak: n(&["longest_streak"]),
        gun: nice(get(&["deadliest_weapon_name"])),
        gun_kills: n(&["deadliest_weapon_kills"]),
    };
    if g.id.is_empty() {
        g.id = format!("{at}:{}:{}:{}:{}", g.map, g.kills, g.deaths, g.score);
    }
    Some(g)
}

fn read(html: &str) -> Option<Vec<Game>> {
    if !html.to_lowercase().contains("activision") {
        return None;
    }
    let (mut title, mut section) = (String::new(), String::new());
    let (mut cols, mut row): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let (mut buf, mut out) = (String::new(), vec![]);
    let (mut keep, mut first) = (false, false);
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        buf += &rest[..i];
        let Some(end) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + end];
        rest = &rest[i + end + 1..];
        let (close, name) = tag.strip_prefix('/').map_or((false, tag), |t| (true, t));
        match (close, name.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default().to_lowercase().as_str()) {
            (false, "h1" | "h2" | "td" | "th" | "title") => buf.clear(),
            (true, "h1") => (title, section) = (clean(&buf), String::new()),
            (true, "h2") => section = clean(&buf).to_lowercase(),
            (false, "table") => (keep, first) = (section.is_empty() || section.contains("match"), true),
            (true, "table") => keep = false,
            (false, "tr") => row.clear(),
            (true, "td" | "th") if keep => row.push(clean(&buf)),
            (true, "tr") if keep && first => {
                cols = row.iter().map(|x| slug(x)).collect();
                first = false;
                keep = ["kills", "deaths"].iter().all(|k| cols.iter().any(|c| c == k));
            }
            (true, "tr") if keep => out.extend(game(&title, &cols, &row)),
            (false, "br") => buf.push(' '),
            _ => {}
        }
    }
    Some(out)
}

fn merge(old: Vec<Game>, new: Vec<Game>) -> (Vec<Game>, usize) {
    let before = old.len();
    let mut all: HashMap<(String, String), Game> = old.into_iter().map(|g| ((g.title.clone(), g.id.clone()), g)).collect();
    all.extend(new.into_iter().map(|g| ((g.title.clone(), g.id.clone()), g)));
    let mut l: Vec<Game> = all.into_values().collect();
    l.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    let added = l.len() - before;
    (l, added)
}

#[derive(Clone, Copy, Default)]
struct Sum {
    n: i64,
    won: i64,
    lost: i64,
    kills: i64,
    deaths: i64,
    shots: i64,
    hits: i64,
    heads: i64,
    dealt: i64,
}

fn ratio(a: i64, b: i64) -> f64 {
    a as f64 / b.max(1) as f64
}

impl Sum {
    fn of<'a>(l: impl IntoIterator<Item = &'a Game>) -> Self {
        let mut s = Self::default();
        for g in l {
            s.n += 1;
            s.won += i64::from(g.won == Some(true));
            s.lost += i64::from(g.won == Some(false));
            s.kills += g.kills;
            s.deaths += g.deaths;
            s.shots += g.shots;
            s.hits += g.hits;
            s.heads += g.heads;
            s.dealt += g.dealt;
        }
        s
    }
    fn kd(&self) -> f64 {
        ratio(self.kills, self.deaths)
    }
    fn rate(&self) -> Option<f64> {
        (self.won + self.lost > 0).then(|| ratio(self.won, self.won + self.lost))
    }
}

fn count(n: i64) -> String {
    if n > 1 { tf!("{} parties", "{} games", fr(n)) } else { tf!("{} partie", "{} game", fr(n)) }
}

fn groups<'a>(l: &[&'a Game], key: fn(&Game) -> &str) -> Vec<(String, Vec<&'a Game>)> {
    let mut m: HashMap<&str, Vec<&Game>> = HashMap::new();
    for g in l.iter().filter(|g| !key(g).is_empty()) {
        m.entry(key(g)).or_default().push(g);
    }
    let mut v: Vec<(String, Vec<&Game>)> = m.into_iter().map(|(k, g)| (k.to_string(), g)).collect();
    v.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    v
}

fn maps(l: &[&Game]) -> Vec<GsLine> {
    groups(l, |g| &g.map)
        .into_iter()
        .take(8)
        .map(|(k, g)| {
            let s = Sum::of(g);
            let sub = match s.rate() {
                Some(r) => tf!("{}, {} de victoires", "{}, {} win rate", count(s.n), pct0(r)),
                None => count(s.n),
            };
            GsLine { title: ss(k), sub: ss(sub), value: ss(d2(s.kd())), note: ss("K/D"), tone: good(s.kd() >= 1.0), bar: (s.kd() / 2.0).min(1.0) as f32, ..Default::default() }
        })
        .collect()
}

fn guns(l: &[&Game]) -> Vec<GsLine> {
    let mut v: Vec<(String, i64, i64)> = groups(l, |g| &g.gun).into_iter().map(|(k, g)| (k, g.iter().map(|x| x.gun_kills).sum(), g.len() as i64)).filter(|x| x.1 > 0).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let top = v.first().map_or(1, |x| x.1);
    v.into_iter().take(8).map(|(k, n, games)| GsLine { title: ss(k), sub: ss(count(games)), value: ss(fr(n)), note: ss(tr!("éliminations", "kills")), bar: ratio(n, top) as f32, ..Default::default() }).collect()
}

fn records(l: &[&Game]) -> Vec<GsLine> {
    let all: [(&str, fn(&Game) -> i64); 4] = [(tr!("Éliminations", "Kills"), |g| g.kills), (tr!("Série sans mourir", "Kill streak"), |g| g.streak), (tr!("Dégâts", "Damage"), |g| g.dealt), (tr!("Score", "Score"), |g| g.score)];
    all.into_iter()
        .filter_map(|(name, f)| {
            let g = l.iter().max_by_key(|g| f(g)).filter(|g| f(g) > 0)?;
            let place = if g.map.is_empty() { ago(g.at) } else { format!("{} · {}", g.map, ago(g.at)) };
            Some(GsLine { title: ss(name), sub: ss(place), value: ss(fr(f(g))), ..Default::default() })
        })
        .collect()
}

fn show(s: &State, now: i64) -> GsData {
    let mut out = GsData {
        title: ss(tr!("Mes stats", "My stats")),
        name: ss("Call of Duty"),
        banner: ss(format!("hd:500:50:30:{}", crate::jeux_plus::banner(crate::cod::app_of("hq")))),
        ..Default::default()
    };
    let Some(all) = &s.all else {
        out.loading = true;
        return out;
    };
    if s.busy {
        out.loading = true;
        return out;
    }
    if all.is_empty() {
        out.tip_title = ss(tr!("Vois tes vraies parties Call of Duty", "See your real Call of Duty games"));
        out.tip_text = ss(tr!(
            "Activision ne donne pas les stats aux applications, mais t'envoie tes parties si tu les demandes. 1. Clique sur « Demander mes données » et connecte-toi sur le site d'Activision. 2. Choisis l'accès à tes informations personnelles. 3. Quand le fichier arrive, clique sur « Choisir le fichier ». Kairo lit seulement tes parties, et rien ne quitte ce PC.",
            "Activision doesn't share stats with apps, but sends you your games if you ask. 1. Click “Request my data” and sign in on Activision's site. 2. Choose access to your personal information. 3. When the file arrives, click “Choose the file”. Kairo only reads your games, and nothing leaves this PC."
        ));
        (out.tip_button, out.tip_key) = (ss(tr!("Choisir le fichier", "Choose the file")), ss("cod-sar"));
        (out.button, out.button_key) = (ss(tr!("Demander mes données", "Request my data")), ss(format!("open:{ASK}")));
        return out;
    }
    let titles = groups(&all.iter().collect::<Vec<_>>(), |g| &g.title);
    if titles.len() > 1 {
        let any = tr!("Tous les Call of Duty", "Every Call of Duty");
        let mut l = vec![opt("cod-titre:", any, s.title.is_empty())];
        l.extend(titles.iter().map(|(k, _)| opt(format!("cod-titre:{k}"), k, *k == s.title)));
        out.rank_label = ss(if s.title.is_empty() { any } else { &s.title });
        out.ranks = ms(l);
    }
    out.periods = ms(SPANS.iter().map(|(k, d)| opt(format!("cod-temps:{k}"), if *d == 0 { tr!("Tout", "All time").to_string() } else { tf!("{d} jours", "{d} days") }, *k == s.span)).collect());
    (out.button, out.button_key) = (ss(tr!("Ajouter un fichier", "Add a file")), ss("cod-sar"));
    let days = SPANS.iter().find(|x| x.0 == s.span).map_or(0, |x| x.1);
    let l: Vec<&Game> = all.iter().filter(|g| (s.title.is_empty() || g.title == s.title) && (days == 0 || g.at >= now - days * DAY)).collect();
    out.note = ss(tr!("Parties lues dans le fichier envoyé par Activision. Pour voir les nouvelles, redemande un fichier. Kairo n'est pas lié à Activision.", "Games read from the file sent by Activision. To see newer ones, request a new file. Kairo is not affiliated with Activision."));
    if l.is_empty() {
        out.sub = ss(tr!("Aucune partie sur cette période", "No games in this period"));
        return out;
    }
    let t = Sum::of(l.iter().copied());
    out.sub = ss(tf!("{}, la dernière {}", "{}, last one {}", count(t.n), ago(l[0].at)));
    out.big = stat(d2(t.kd()), "K/D", good(t.kd() >= 1.0));
    let mut parts = vec![crate::score::part(t.kd(), 1.0)];
    parts.extend(t.rate().map(|r| r * 100.0));
    if t.shots > 0 {
        parts.push(crate::score::part(ratio(t.hits, t.shots), 0.2));
    }
    if t.heads > 0 {
        parts.push(crate::score::part(ratio(t.heads, t.kills), 0.18));
    }
    out.score = crate::score::badge(&parts);
    let mut st = vec![];
    if let Some(r) = t.rate() {
        st.push(stat(pct0(r), tr!("de victoires", "win rate"), good(r >= 0.5)));
    }
    st.push(stat(fr(t.kills), tr!("Éliminations", "Kills"), 0));
    if t.shots > 0 {
        st.push(stat(pct1(ratio(t.hits, t.shots)), tr!("Précision", "Accuracy"), 0));
    }
    if t.heads > 0 {
        st.push(stat(pct1(ratio(t.heads, t.kills)), tr!("Tirs à la tête", "Headshots"), 0));
    }
    if t.dealt > 0 {
        st.push(stat(fr(t.dealt / t.n), tr!("Dégâts par partie", "Damage per game"), 0));
    }
    out.stats = ms(st);
    out.strip = ms(l.iter().filter_map(|g| g.won).take(SHOWN).collect());
    out.modes = ms(groups(&l, |g| &g.mode)
        .into_iter()
        .take(5)
        .map(|(k, g)| {
            let s = Sum::of(g);
            let w = s.rate();
            GsMode { title: ss(k), sub: ss(count(s.n)), value: ss(d2(s.kd())), label: ss("K/D"), tone: good(s.kd() >= 1.0), bar: w.unwrap_or(0.0) as f32, stats: ms(w.map(|w| stat(pct0(w), tr!("de victoires", "win rate"), good(w >= 0.5))).into_iter().collect()), ..Default::default() }
        })
        .collect());
    out.games = ms(l
        .iter()
        .take(SHOWN)
        .map(|g| {
            let kd = ratio(g.kills, g.deaths);
            GsGame {
                title: ss([g.mode.as_str(), g.map.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
                sub: ss(if g.gun.is_empty() { ago(g.at) } else { format!("{} · {}", ago(g.at), g.gun) }),
                kda: ss(format!("{} / {} / {}", g.kills, g.deaths, g.assists)),
                kd: ss(tf!("{} K/D", "{} K/D", d2(kd))),
                kd_tone: good(kd >= 1.0),
                score: ss(fr(g.score)),
                result: g.won.map_or(0, good),
                result_text: ss(g.won.map_or("–", |w| if w { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") })),
                ..Default::default()
            }
        })
        .collect());
    let lists = [(tr!("Tes cartes", "Your maps"), maps(&l)), (tr!("Tes meilleures armes", "Your deadliest weapons"), guns(&l)), (tr!("Tes records", "Your records"), records(&l))];
    out.right = ms(lists.into_iter().filter(|x| !x.1.is_empty()).map(|(t, lines)| GsList { title: ss(t), note: ss(""), lines: ms(lines) }).collect());
    out
}

fn render(a: &App) {
    if a.page() == "w-stats" {
        a.data().set_gs(with(|s| show(s, now_ms())));
    }
}

pub fn open(a: &mut App) {
    a.data().set_gs(with(|s| show(s, now_ms())));
    if with(|s| s.all.is_some()) {
        return;
    }
    spawn(async {
        let l = tokio::task::spawn_blocking(|| std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<Vec<Game>>(&b).ok()).unwrap_or_default()).await.unwrap_or_default();
        on_ui(move |a| {
            with(|s| {
                s.all.get_or_insert(l);
            });
            render(a);
        });
    });
}

fn choose() -> Option<PathBuf> {
    #[cfg(feature = "e2e")]
    if let Some(d) = std::env::var_os("KAIRO_COD_DIR") {
        return Some(PathBuf::from(d).join("activision.html"));
    }
    rfd::FileDialog::new().add_filter("Activision", &["html", "htm"]).pick_file()
}

fn bring(path: &std::path::Path, old: Vec<Game>) -> Result<(Vec<Game>, usize), String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let new = read(&String::from_utf8_lossy(&raw)).ok_or_else(|| tr!("Ce fichier ne vient pas d'Activision.", "This file isn't from Activision.").to_string())?;
    if new.is_empty() {
        return Err(tr!("Aucune partie multijoueur dans ce fichier.", "No multiplayer games in this file.").into());
    }
    let (all, added) = merge(old, new);
    let text = serde_json::to_vec(&all).map_err(|e| e.to_string())?;
    std::fs::write(file(), text).map_err(|e| e.to_string())?;
    Ok((all, added))
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("cod-titre:") {
        with(|s| s.title = k.into());
    } else if let Some(k) = key.strip_prefix("cod-temps:") {
        with(|s| s.span = k.into());
    } else if key == "cod-sar" {
        let Some(old) = with(|s| s.all.clone()) else { return true };
        let Some(path) = choose() else { return true };
        with(|s| s.busy = true);
        spawn(async move {
            let r = tokio::task::spawn_blocking(move || bring(&path, old)).await.unwrap_or_else(|e| Err(e.to_string()));
            on_ui(move |a| {
                match r {
                    Ok((all, added)) => {
                        with(|s| (s.all, s.busy, s.title, s.span) = (Some(all), false, String::new(), String::new()));
                        a.toast(tf!("Parties ajoutées : {}", "Games added: {}", fr(added as i64)));
                    }
                    Err(e) => {
                        with(|s| s.busy = false);
                        a.toast(e);
                    }
                }
                render(a);
            });
        });
    } else {
        return false;
    }
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn sample() -> Vec<Game> {
        read(include_str!("../e2e/cod-pc/activision.html")).unwrap()
    }

    #[test]
    fn reads_only_the_games() {
        let l = sample();
        assert_eq!(l.len(), 6);
        assert_eq!((l[0].title.as_str(), l[0].mode.as_str(), l[0].map.as_str(), l[0].won), ("Call of Duty: Black Ops 6", "Team Deathmatch", "Nuketown", Some(true)));
        assert_eq!((l[0].kills, l[0].deaths, l[0].dealt, l[0].gun.as_str(), l[0].gun_kills), (31, 18, 4210, "AK-74", 22));
        assert!(!serde_json::to_string(&l).unwrap().contains("exemple@"));
        assert!(read("<html>autre</html>").is_none());
        assert_eq!(read("Activision <table><tr><th>Kills</th></tr><tr><td>3</td></tr></table>").unwrap().len(), 0);
    }

    #[test]
    fn a_second_file_adds_only_new_games() {
        let (l, added) = merge(vec![], sample());
        assert_eq!((l.len(), added), (6, 6));
        assert!(l.windows(2).all(|w| w[0].at >= w[1].at));
        assert_eq!(merge(l.clone(), sample()), (l, 0));
    }

    #[test]
    fn page_shows_totals_and_filters() {
        let mut s = State { all: Some(merge(vec![], sample()).0), ..Default::default() };
        let now = when("2026-12-31 12:00:00").unwrap();
        let out = show(&s, now);
        assert_eq!((out.ranks.row_count(), out.games.row_count(), out.right.row_count()), (3, 6, 3));
        s.title = "Call of Duty: Black Ops 6".into();
        assert_eq!(show(&s, now).games.row_count(), 4);
        s.span = "7".into();
        assert_eq!(show(&s, now).games.row_count(), 2);
        s.all = Some(vec![]);
        assert!(!show(&s, now).tip_button.is_empty());
    }

    #[test]
    fn words_and_dates() {
        assert_eq!((nice("mp_nuketown_6").as_str(), nice("NO DATA").as_str(), nice("XM4").as_str()), ("Nuketown 6", "", "XM4"));
        assert_eq!(when("2024-10-25 20:00:00 UTC"), when("2024-10-25T20:00:00Z"));
        assert!(when("rien").is_none());
        assert_eq!((outcome("win"), outcome("Loss"), outcome("draw")), (Some(true), Some(false), None));
        assert_eq!((whole("1,204"), whole("NO DATA"), whole("12.6")), (1204, 0, 13));
    }
}
