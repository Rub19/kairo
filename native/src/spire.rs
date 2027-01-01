use crate::annee::Past;
use crate::jeux_plus::title_case;
use crate::text::{ago, fr, pct0};
use crate::{good, ms, ss, stat, App, GsData, GsGame, GsLine, GsList, GsMode};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

pub const WHO: &str = "local";
const HEAVY: u64 = 8 * 1024 * 1024;
const SHOWN: usize = 20;
const MIN_RUNS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub at: i64,
    pub secs: i64,
    pub win: bool,
    pub left: bool,
    pub hero: String,
    pub ascension: i64,
    pub floor: usize,
    pub killer: String,
    pub cards: Vec<String>,
    pub relics: Vec<String>,
    pub coop: bool,
}

fn name(id: &str) -> String {
    let id = id.rsplit('.').next().unwrap_or_default();
    if id.is_empty() || id == "NONE" { String::new() } else { title_case(&id.replace('_', " ")) }
}

fn foe(id: &str) -> String {
    let id = id.trim_end_matches("_BOSS").trim_end_matches("_ELITE").trim_end_matches("_NORMAL").trim_end_matches("_WEAK");
    name(id)
}

fn same(id: &Value, who: &str) -> bool {
    id.as_str() == Some(who) || id.as_u64().is_some_and(|n| n.to_string() == who)
}

pub fn parse(v: &Value, who: &str) -> Option<Run> {
    let players = v["players"].as_array()?;
    let me = players.iter().find(|p| same(&p["id"], who)).or(players.first())?;
    let ids = |k: &str| -> Vec<String> { me[k].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str()).map(name).filter(|n| !n.is_empty()).collect() };
    let killer = [&v["killed_by_encounter"], &v["killed_by_event"]].into_iter().filter_map(Value::as_str).map(foe).find(|n| !n.is_empty()).unwrap_or_default();
    Some(Run {
        at: v["start_time"].as_i64()? * 1000,
        secs: v["run_time"].as_i64().unwrap_or(0),
        win: v["win"] == true,
        left: v["was_abandoned"] == true && v["win"] != true,
        hero: name(me["character"].as_str()?),
        ascension: v["ascension"].as_i64().unwrap_or(0),
        floor: v["map_point_history"].as_array().into_iter().flatten().filter_map(Value::as_array).map(Vec::len).sum(),
        killer,
        cards: ids("deck"),
        relics: ids("relics"),
        coop: players.len() > 1,
    })
}

fn root() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("KAIRO_SPIRE_DIR") {
        return Some(d.into());
    }
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("SlayTheSpire2").join("steam"))
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

fn files(root: &Path, me: Option<&str>) -> Vec<(String, PathBuf)> {
    let users = folders(root);
    let id = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mine: Vec<&PathBuf> = users.iter().filter(|p| me == Some(id(p).as_str())).collect();
    let kept = if mine.is_empty() { users.iter().collect() } else { mine };
    kept.into_iter()
        .flat_map(|u| folders(u).into_iter().map(move |p| (id(u), p.join("saves").join("history"))))
        .flat_map(|(who, dir)| std::fs::read_dir(dir).into_iter().flatten().flatten().map(move |e| (who.clone(), e.path())))
        .filter(|(_, p)| p.extension().is_some_and(|x| x == "run"))
        .collect()
}

static SEEN: Mutex<Option<HashMap<PathBuf, (SystemTime, Option<Run>)>>> = Mutex::new(None);

fn read() {
    let me = crate::page_jeux::steam_id().map(|i| (i + 76_561_197_960_265_728).to_string());
    let list = root().map(|r| files(&r, me.as_deref())).unwrap_or_default();
    let mut old = SEEN.lock().unwrap().clone().unwrap_or_default();
    let mut all = HashMap::new();
    for (who, path) in list {
        let Some((size, time)) = std::fs::metadata(&path).ok().and_then(|m| Some((m.len(), m.modified().ok()?))) else { continue };
        if let Some(x) = old.remove(&path).filter(|x| x.0 == time) {
            all.insert(path, x);
        } else if size <= HEAVY {
            let run = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| parse(&v, &who));
            all.insert(path, (time, run));
        }
    }
    *SEEN.lock().unwrap() = Some(all);
}

fn runs() -> Option<Vec<Run>> {
    let seen = SEEN.lock().unwrap();
    let mut l: Vec<Run> = seen.as_ref()?.values().filter_map(|x| x.1.clone()).collect();
    l.sort_by_key(|r| std::cmp::Reverse(r.at));
    l.dedup_by_key(|r| r.at);
    Some(l)
}

pub fn refresh() {
    crate::spawn(async {
        let _ = tokio::task::spawn_blocking(|| {
            read();
            crate::annee::learn("spire", WHO, past(&runs().unwrap_or_default()));
        })
        .await;
        crate::on_ui(|a: &mut App| {
            if a.page() == "s-stats" {
                crate::jeux_stats::render(a);
            }
        });
    });
}

fn past(l: &[Run]) -> Vec<(Past, String)> {
    l.iter().filter(|r| !r.left).map(|r| (Past { at: r.at, win: if r.win { 1 } else { 2 }, name: r.hero.clone(), secs: r.secs, ..Default::default() }, String::new())).collect()
}

fn share(l: &[&Run]) -> f64 {
    l.iter().filter(|r| r.win).count() as f64 / l.len().max(1) as f64
}

fn grouped<'a>(l: &[&'a Run], of: &dyn Fn(&'a Run) -> Vec<&'a str>) -> Vec<(&'a str, Vec<&'a Run>)> {
    let mut by: HashMap<&str, Vec<&Run>> = HashMap::new();
    for r in l {
        let once: HashSet<&str> = of(r).into_iter().filter(|k| !k.is_empty()).collect();
        once.into_iter().for_each(|k| by.entry(k).or_default().push(r));
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by(|x, y| y.1.len().cmp(&x.1.len()).then(x.0.cmp(y.0)));
    v
}

fn starter(l: &[&Run], pick: fn(&Run) -> &[String]) -> HashSet<String> {
    grouped(l, &|r| vec![r.hero.as_str()])
        .iter()
        .filter(|(_, g)| g.len() >= MIN_RUNS)
        .flat_map(|(_, g)| pick(g[0]).iter().filter(|k| g.iter().all(|r| pick(r).contains(k))).cloned().collect::<Vec<_>>())
        .collect()
}

fn best(l: &[&Run], pick: fn(&Run) -> &[String]) -> Vec<GsLine> {
    let base = starter(l, pick);
    let mut v: Vec<(&str, usize, f64)> = grouped(l, &|r| pick(r).iter().map(String::as_str).collect()).into_iter().filter(|(k, g)| g.len() >= MIN_RUNS && !base.contains(*k)).map(|(k, g)| (k, g.len(), share(&g))).collect();
    v.sort_by(|x, y| y.2.total_cmp(&x.2).then(y.1.cmp(&x.1)).then(x.0.cmp(y.0)));
    v.into_iter().take(6).map(|(k, n, w)| GsLine { title: ss(k), sub: ss(count(n)), value: ss(pct0(w)), note: ss(tr!("victoires", "wins")), tone: good(w >= 0.5), bar: w as f32, ..Default::default() }).collect()
}

fn count(n: usize) -> String {
    if n > 1 { tf!("{} parties", "{} runs", fr(n as i64)) } else { tr!("1 partie", "1 run").into() }
}

pub fn stats(out: &mut GsData) {
    match runs() {
        None => out.loading = true,
        Some(l) => show(out, &l),
    }
}

fn show(out: &mut GsData, all: &[Run]) {
    let l: Vec<&Run> = all.iter().filter(|r| !r.left).collect();
    if l.is_empty() {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie trouvée", "No runs found")), ss(tr!("Finis une partie de Slay the Spire 2 sur Steam : elle s'ajoute ici toute seule.", "Finish a Slay the Spire 2 run on Steam: it's added here on its own.")));
        return;
    }
    let wins: Vec<&&Run> = l.iter().filter(|r| r.win).collect();
    out.sub = ss(count(l.len()));
    out.big = stat(pct0(share(&l)), tr!("de victoires", "win rate"), good(share(&l) >= 0.5));
    let top = wins.iter().map(|r| r.ascension).max();
    let floors = l.iter().map(|r| r.floor).sum::<usize>() as f64 / l.len() as f64;
    out.score = crate::score::badge(&[share(&l) * 100.0, crate::score::part(floors, 33.0), crate::score::part(top.unwrap_or(0) as f64, 6.0)]);
    let quick = wins.iter().map(|r| r.secs).filter(|s| *s > 0).min();
    out.stats = ms(vec![
        stat(fr(wins.len() as i64), tr!("Victoires", "Wins"), 0),
        stat(top.map_or("–".into(), |a| a.to_string()), tr!("Meilleure ascension gagnée", "Best ascension won"), 0),
        stat(format!("{floors:.0}"), tr!("Étage moyen", "Average floor"), 0),
        stat(quick.map_or("–".into(), crate::history::minutes_text), tr!("Victoire la plus rapide", "Fastest win"), 0),
    ]);
    out.strip = ms(l.iter().take(SHOWN).map(|r| r.win).collect());
    out.modes = ms(grouped(&l, &|r| vec![r.hero.as_str()])
        .into_iter()
        .take(5)
        .map(|(k, g)| {
            let w = share(&g);
            let high = g.iter().filter(|r| r.win).map(|r| r.ascension).max();
            GsMode { art: Default::default(), game: Default::default(), title: ss(k), sub: ss(count(g.len())), value: ss(pct0(w)), label: ss(tr!("de victoires", "win rate")), tone: good(w >= 0.5), bar: w as f32, stats: ms(vec![stat(high.map_or("–".into(), |a| a.to_string()), tr!("Ascension gagnée", "Ascension won"), 0)]) }
        })
        .collect());
    out.games = ms(all
        .iter()
        .take(SHOWN)
        .map(|r| {
            let how = if r.win || r.killer.is_empty() { String::new() } else { tf!(", battu par {}", ", beaten by {}", r.killer) };
            GsGame {
                title: ss(tf!("{}, ascension {}", "{}, ascension {}", r.hero, r.ascension)),
                sub: ss(format!("{}{}{how}", ago(r.at), if r.coop { tr!(", à plusieurs", ", co-op") } else { "" })),
                kda: ss(tf!("{} cartes", "{} cards", r.cards.len())),
                kd: ss(tf!("{} reliques", "{} relics", r.relics.len())),
                score: ss(tf!("Étage {}", "Floor {}", r.floor)),
                result: if r.left { 0 } else { good(r.win) },
                result_text: ss(if r.left { tr!("Abandon", "Abandoned") } else if r.win { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }),
                ..Default::default()
            }
        })
        .collect());
    let lost: Vec<&Run> = l.iter().filter(|r| !r.win).copied().collect();
    let foes = grouped(&lost, &|r| vec![r.killer.as_str()]).into_iter().take(5).map(|(k, g)| GsLine { title: ss(k), value: ss(g.len().to_string()), note: ss(if g.len() > 1 { tr!("défaites", "defeats") } else { tr!("défaite", "defeat") }), bar: g.len() as f32 / lost.len() as f32, tone: 2, ..Default::default() }).collect::<Vec<_>>();
    let often = tr!("Dans au moins 3 parties, sans l'équipement de départ.", "In at least 3 runs, without the starting kit.");
    let heroes: Vec<(String, Vec<GsLine>)> = grouped(&l, &|r| vec![r.hero.as_str()])
        .into_iter()
        .take(4)
        .map(|(k, g)| (k.to_string(), best(&g, |r| &r.cards).into_iter().filter(|x| f64::from(x.bar) > share(&g)).map(|x| GsLine { tone: 1, ..x }).collect::<Vec<_>>()))
        .filter(|x| !x.1.is_empty())
        .collect();
    let per_hero = heroes.into_iter().map(|(k, lines)| GsList { title: ss(tf!("{k} : cartes à prendre", "{k}: cards to pick")), note: ss(tr!("Tu gagnes plus souvent avec elles, dans au moins 3 parties.", "You win more often with them, in at least 3 runs.")), lines: ms(lines) });
    let lists = [(tr!("Ce qui te bat", "What beats you"), tr!("Sur tes défaites.", "Across your defeats."), foes), (tr!("Tes meilleures reliques", "Your best relics"), often, best(&l, |r| &r.relics)), (tr!("Tes meilleures cartes", "Your best cards"), often, best(&l, |r| &r.cards))];
    out.right = ms(lists.into_iter().filter(|x| !x.2.is_empty()).map(|(t, n, lines)| GsList { title: ss(t), note: ss(n), lines: ms(lines) }).collect());
    out.left = ms(per_hero.collect());
    out.note = ss(tr!("Lu dans les parties que le jeu garde sur ce PC. Les abandons ne comptent pas dans les victoires. Les noms sont en anglais.", "Read from the runs the game keeps on this PC. Abandoned runs don't count in the win rate."));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    fn raw(at: i64, win: bool, relics: &[&str]) -> Value {
        json!({"start_time": at, "run_time": 3600, "win": win, "was_abandoned": false, "ascension": 4, "killed_by_encounter": if win { "NONE.NONE" } else { "ENCOUNTER.VANTOM_BOSS" }, "killed_by_event": "NONE.NONE",
            "map_point_history": [[{}, {}, {}], [{}, {}]],
            "players": [{"id": 5, "character": "CHARACTER.SILENT", "deck": []}, {"id": 76561198000000001u64, "character": "CHARACTER.IRONCLAD", "deck": [{"id": "CARD.STRIKE_IRONCLAD"}, {"id": "CARD.BASH"}], "relics": relics.iter().map(|r| json!({"id": format!("RELIC.{r}")})).collect::<Vec<_>>()}]})
    }

    #[test]
    fn reads_my_side_of_a_run() {
        let r = parse(&raw(1_795_000_000, false, &["BURNING_BLOOD"]), "76561198000000001").unwrap();
        assert_eq!((r.hero.as_str(), r.floor, r.killer.as_str(), r.coop, r.at), ("Ironclad", 5, "Vantom", true, 1_795_000_000_000));
        assert_eq!((r.cards.as_slice(), r.relics.as_slice()), (["Strike Ironclad".to_string(), "Bash".into()].as_slice(), ["Burning Blood".to_string()].as_slice()));
        assert!(parse(&raw(1, true, &[]), "x").unwrap().killer.is_empty());
        assert!(parse(&json!({"players": []}), "x").is_none() && parse(&json!({}), "x").is_none());
    }

    #[test]
    fn best_relics_skip_the_starting_one() {
        let l: Vec<Run> = [(1, true, vec!["START", "ANCHOR"]), (2, true, vec!["START", "ANCHOR"]), (3, false, vec!["START", "ANCHOR"]), (4, false, vec!["START"])].iter().map(|(a, w, r)| parse(&raw(*a, *w, r), "76561198000000001").unwrap()).collect();
        let v = best(&l.iter().collect::<Vec<_>>(), |r| &r.relics);
        assert_eq!((v.len(), v[0].title.as_str(), v[0].value.as_str()), (1, "Anchor", "67%"));
        let mut out = GsData::default();
        show(&mut out, &l);
        assert_eq!((out.big.value.as_str(), out.games.row_count(), out.modes.row_count()), ("50%", 4, 1));
        assert!((1..=100).contains(&out.score.score.parse::<i64>().unwrap()));
    }

    #[test]
    fn abandoned_runs_stay_out_of_the_rate() {
        let mut v = raw(9, false, &[]);
        v["was_abandoned"] = json!(true);
        let l = [parse(&v, "x").unwrap(), parse(&raw(8, true, &[]), "x").unwrap()];
        let mut out = GsData::default();
        show(&mut out, &l);
        assert_eq!((out.big.value.as_str(), out.games.row_count()), ("100%", 2));
        assert_eq!(past(&l).len(), 1);
    }

    #[test]
    fn finds_only_finished_runs_of_my_account() {
        let dir = std::env::temp_dir().join(format!("kairo-spire-{}", std::process::id()));
        let h = |u: &str| dir.join(u).join("profile1").join("saves").join("history");
        for u in ["1", "2"] {
            std::fs::create_dir_all(h(u)).unwrap();
            std::fs::write(h(u).join("10.run"), "{}").unwrap();
            std::fs::write(h(u).join("10.run.backup"), "{}").unwrap();
        }
        assert_eq!((files(&dir, Some("2")).len(), files(&dir, None).len(), files(&dir, Some("9")).len()), (1, 2, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
