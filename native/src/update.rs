use crate::net::{net, open_url};
use crate::{ms, on_ui, spawn, ss, App, UpdateData};
use base64::Engine;
use serde_json::Value;
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;
use std::sync::atomic::Ordering;
use std::time::Duration;

const TRIED: &str = "rw-auto-update";
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI4RjNGOEI2QTNERUU0QjgKUldTNDVONmp0dmp6dUtlMVlXWENNWG9ta0pCZ09FZWFkWUF1YUEyYTR1WW5VTWVhbHQyM08zYTkK";
const ENDPOINT: &str = "https://github.com/Rub19/kairo/releases/latest/download/latest.json";
pub const REPO: &str = "https://github.com/Rub19/kairo";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Default)]
pub struct Signed {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub signature: String,
}

#[derive(Default)]
pub struct UpdateState {
    pub signed: Option<Signed>,
    pub fallback: Option<(String, String)>,
    pub later: String,
    pub checked: bool,
    pub state: String,
    pub progress: f32,
    pub news: (String, String),
    pub news_cat: String,
    pub news_q: String,
    pub news_all: bool,
    pub news_limit: usize,
}

fn parts(v: &str) -> Vec<i64> {
    v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

pub fn newer(a: &str, b: &str) -> bool {
    let (x, y) = (parts(a), parts(b));
    for i in 0..3 {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

fn current() -> String {
    std::env::var("KAIRO_FAKE_VERSION").unwrap_or_else(|_| VERSION.to_string())
}

pub fn parse_latest(v: &Value) -> Option<Signed> {
    let p = &v["platforms"]["windows-x86_64"];
    Some(Signed { version: v["version"].as_str()?.trim_start_matches('v').to_string(), notes: v["notes"].as_str().unwrap_or_default().to_string(), url: p["url"].as_str()?.to_string(), signature: p["signature"].as_str()?.to_string() })
}

pub fn verify(bytes: &[u8], signature_b64: &str) -> Result<(), String> {
    let e = base64::engine::general_purpose::STANDARD;
    let key = String::from_utf8(e.decode(PUBKEY).map_err(|x| x.to_string())?).map_err(|x| x.to_string())?;
    let pk = minisign_verify::PublicKey::decode(&key).map_err(|x| x.to_string())?;
    let sig = String::from_utf8(e.decode(signature_b64.trim()).map_err(|x| x.to_string())?).map_err(|x| x.to_string())?;
    let s = minisign_verify::Signature::decode(&sig).map_err(|x| x.to_string())?;
    pk.verify(bytes, &s, false).map_err(|x| x.to_string())
}

pub fn clean_notes(body: &str) -> String {
    for l in body.split('\n').filter(|l| !l.trim_start().starts_with("<!--")) {
        let t: String = l.trim_start_matches(|c: char| c == '#' || c == '-' || c.is_whitespace()).chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
        let t = t.trim();
        if !t.is_empty() && !t.to_lowercase().starts_with("nouveaut") {
            return t.to_string();
        }
    }
    String::new()
}

async fn check() {
    let signed = match net().web.get(ENDPOINT).send().await {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok().as_ref().and_then(parse_latest),
        _ => None,
    };
    let fallback = if signed.is_some() {
        None
    } else {
        match net().web.get("https://api.github.com/repos/Rub19/kairo/releases/latest").send().await {
            Ok(r) if r.status().is_success() => r.json::<Value>().await.ok().and_then(|j| Some((j["tag_name"].as_str()?.trim_start_matches('v').to_string(), j["html_url"].as_str()?.to_string()))),
            _ => None,
        }
    };
    on_ui(move |a| {
        let cur = current();
        a.update.signed = signed.filter(|s| newer(&s.version, &cur));
        a.update.fallback = fallback.filter(|f| newer(&f.0, &cur));
        a.settings.checked = true;
        render(a);
        crate::page_misc::render_settings(a);
        auto(a);
    });
}

fn quiet(phase: Option<&str>, valo: Option<&str>) -> bool {
    matches!(phase, None | Some("None" | "Lobby")) && matches!(valo, None | Some("MENUS"))
}

fn may_install(first: bool, focused: bool, playing: bool, phase: Option<&str>, valo: Option<&str>) -> bool {
    (first || !focused) && !playing && quiet(phase, valo)
}

fn auto(a: &mut App) {
    let first = !std::mem::replace(&mut a.update.checked, true);
    let Some(v) = a.update.signed.as_ref().map(|s| s.version.clone()) else { return };
    let tried = crate::store::get(TRIED).is_some_and(|t| t == v);
    let busy = ["downloading", "installing"].contains(&a.update.state.as_str());
    let focused = a.ui.window().with_winit_window(|w: &winit::window::Window| w.has_focus()).unwrap_or(false);
    let playing = crate::jeu_lance::PLAYING.load(Ordering::SeqCst);
    if tried || busy || crate::offscreen() || std::env::var("KAIRO_READONLY").is_ok() || !may_install(first, focused, playing, a.phase.as_deref(), a.vph.as_deref()) {
        return;
    }
    a.update.state.clear();
    install(a);
}

const CHANGES: &str = include_str!("../CHANGELOG.md");
const CHANGES_EN: &str = include_str!("../CHANGELOG.en.md");

pub type News = (String, String, Vec<crate::NewsBlock>);

pub fn parse_news(text: &str) -> Vec<News> {
    let block = |kind: i32, title: &str, text: String| crate::NewsBlock { kind, title: ss(title), text: ss(text), ..Default::default() };
    let mut out: Vec<News> = vec![];
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(h) = l.strip_prefix("## ") {
            let (v, d) = h.split_once(", ").unwrap_or((h, ""));
            out.push((v.into(), d.into(), vec![]));
        } else if let Some((_, _, blocks)) = out.last_mut() {
            if let Some(t) = l.strip_prefix("### ") {
                blocks.push(block(0, t, String::new()));
            } else if let Some(t) = l.strip_prefix("#### ") {
                blocks.push(block(1, t, String::new()));
            } else if let Some(t) = l.strip_prefix("- ") {
                blocks.push(block(2, "", format!("•  {t}")));
            } else if let Some(b) = blocks.last_mut() {
                if let Some(r) = l.strip_prefix("<!-- ").and_then(|l| l.strip_suffix(" -->")) {
                    b.route = ss(r);
                } else {
                    b.text = ss(if b.text.is_empty() { l.to_string() } else { format!("{} {l}", b.text) });
                }
            }
        }
    }
    out
}

const NAMED: [(&str, &[&str]); 19] = [
    ("lol", &["League", "ARAM", "Faille"]),
    ("valo", &["VALORANT"]),
    ("tft", &["TFT"]),
    ("deadlock", &["Deadlock"]),
    ("rivals", &["Marvel Rivals"]),
    ("apex", &["Apex"]),
    ("cs2", &["CS2", "Counter-Strike"]),
    ("fortnite", &["Fortnite"]),
    ("dota", &["Dota"]),
    ("rocket", &["Rocket League"]),
    ("pubg", &["PUBG"]),
    ("spire", &["Slay the Spire"]),
    ("cod", &["Call of Duty"]),
    ("tetrio", &["TETR.IO"]),
    ("echecs", &["checs", "Lichess", "Chess.com"]),
    ("wot", &["World of Tanks", "WoT"]),
    ("osu", &["osu!"]),
    ("wow", &["World of Warcraft", "WoW"]),
    ("minecraft", &["Minecraft"]),
];

fn named(text: &str) -> Vec<&'static str> {
    let text = text.replace("Rocket League", "Rocket_");
    NAMED.iter().filter(|(g, words)| if *g == "rocket" { text.contains("Rocket_") } else { words.iter().any(|w| text.contains(w)) }).map(|x| x.0).collect()
}

fn game_of_news(title: &str, text: &str, route: &str) -> &'static str {
    let (head, body) = (named(title), named(text));
    if let [one] = head[..] {
        return one;
    }
    if route.starts_with("reglages/") {
        return "";
    }
    match body[..] {
        [one] if head.is_empty() => one,
        [] if head.is_empty() && !text.contains("jeux") && !["", "accueil", "semaine", "nouveautes", "reglages"].contains(&route.split('/').next().unwrap_or_default()) => {
            let owner = crate::owner_of(route.split('/').next().unwrap_or_default()).unwrap_or_default();
            NAMED.iter().find(|x| x.0 == owner).map_or("", |x| x.0)
        }
        _ => "",
    }
}

fn joined(blocks: Vec<crate::NewsBlock>) -> Vec<crate::NewsBlock> {
    let mut out: Vec<crate::NewsBlock> = vec![];
    for b in blocks {
        match out.last_mut().filter(|_| b.kind == 2) {
            Some(last) => last.text = ss(if last.text.is_empty() { b.text.to_string() } else { format!("{}\n{}", last.text, b.text) }),
            None => out.push(b),
        }
    }
    out
}

#[cfg(test)]
fn columns(list: Vec<crate::NewsBlock>) -> [Vec<crate::NewsBlock>; 2] {
    let mut out = [vec![], vec![]];
    let mut tall = [0usize; 2];
    for b in list {
        let i = usize::from(tall[1] < tall[0]);
        tall[i] += 76 + 20 * b.text.chars().count().div_ceil(62) + if b.route.is_empty() { 0 } else { 26 };
        out[i].push(b);
    }
    out
}

fn classify_news(title: &str, text: &str) -> (&'static str, i32) {
    let classify = |s: &str| -> Option<(&'static str, i32)> {
        if ["correctif", "corrig", "ne reste plus", "n'apparaît plus", "ne sont plus", "ne changent plus", "fix", "fixed", "bug"].iter().any(|w| s.contains(w)) {
            Some((tr!("Correctif", "Fix"), 3))
        } else if ["nouveau", "nouvelle", "ajout", "rejoignent", "désormais", "passe au relais", "new", "added", "joins", "upgrades to", "now displays", "now shows"].iter().any(|w| s.contains(w)) {
            Some((tr!("Nouveau", "New"), 1))
        } else {
            None
        }
    };
    classify(&title.to_lowercase()).or_else(|| classify(&text.to_lowercase())).unwrap_or((tr!("Amélioration", "Improvement"), 2))
}

fn game_label(g: &str) -> &'static str {
    if g.is_empty() {
        return "Kairo";
    }
    crate::annee::GAMES.iter().find(|x| x.0 == g).map(|x| x.1).unwrap_or("Kairo")
}

fn short_date(d: &str) -> String {
    let parts: Vec<&str> = d.split_whitespace().collect();
    if parts.len() >= 3 {
        let month = parts[1].to_lowercase();
        let m = match month.as_str() {
            "janvier" => "janv.",
            "février" => "févr.",
            "mars" => "mars",
            "avril" => "avr.",
            "mai" => "mai",
            "juin" => "juin",
            "juillet" => "juil.",
            "août" => "août",
            "septembre" => "sept.",
            "octobre" => "oct.",
            "novembre" => "nov.",
            "décembre" => "déc.",
            other if other.chars().count() > 4 => return format!("{} {} {}", parts[0], other.chars().take(3).collect::<String>() + ".", parts[2]),
            other => other,
        };
        format!("{} {m} {}", parts[0], parts[2])
    } else {
        d.to_string()
    }
}

fn news_count(n: usize) -> String {
    if n > 1 { tf!("{n} nouveautés", "{n} updates") } else if n == 1 { tr!("1 nouveauté", "1 update").to_string() } else { tr!("Aucune note", "No notes").to_string() }
}

pub fn open_news(a: &mut App) {
    a.update.news = (VERSION.into(), String::new());
    a.update.news_cat.clear();
    a.update.news_q.clear();
    a.update.news_all = true;
    a.update.news_limit = 6;
    render_news(a);
}

fn render_news(a: &mut App) {
    let version = a.update.news.0.clone();
    let game = a.update.news.1.clone();
    let cat = a.update.news_cat.clone();
    let query = a.update.news_q.trim().to_lowercase();
    let all_mode = a.update.news_all || !query.is_empty();
    let limit = if a.update.news_limit == 0 { 6 } else { a.update.news_limit };
    let pages = parse_news(crate::lang::pick(CHANGES, CHANGES_EN));
    let french = parse_news(CHANGES);
    let latest_ver = pages.first().map(|p| p.0.clone()).unwrap_or_default();
    let total_versions = pages.len();
    let versions: Vec<crate::Opt> = pages
        .iter()
        .map(|p| crate::Opt {
            key: ss(format!("news:{}", p.0)),
            label: ss(&p.0),
            sub: ss(short_date(&p.1)),
            icon: ss(joined(p.2.clone()).len().to_string()),
            on: !all_mode && p.0 == version,
        })
        .collect();
    let mut enriched: Vec<(String, String, Vec<crate::NewsBlock>)> = Vec::with_capacity(pages.len());
    for (v, date, blocks) in pages {
        let fr_blocks = french.iter().find(|p| p.0 == v).map(|p| &p.2);
        let mut blocks = blocks;
        for (i, b) in blocks.iter_mut().enumerate() {
            let (ft, fx, fr) = fr_blocks.and_then(|fb| fb.get(i)).map(|x| (x.title.as_str(), x.text.as_str(), x.route.as_str())).unwrap_or((b.title.as_str(), b.text.as_str(), b.route.as_str()));
            let g = game_of_news(ft, fx, fr);
            let (tag, tone) = classify_news(ft, fx);
            b.game = ss(g);
            b.game_name = ss(game_label(g));
            b.version = ss(&v);
            b.tag = ss(tag);
            b.tag_tone = tone;
        }
        enriched.push((v, date, joined(blocks)));
    }
    let scope_idx: Vec<usize> = if all_mode { (0..enriched.len()).collect() } else { enriched.iter().position(|p| p.0 == version).into_iter().collect() };
    let mut n_all = 0usize;
    let mut n_new = 0usize;
    let mut n_imp = 0usize;
    let mut n_fix = 0usize;
    let mut games_seen: Vec<String> = vec![];
    for &i in &scope_idx {
        for b in &enriched[i].2 {
            let g_str = b.game.to_string();
            if !games_seen.contains(&g_str) {
                games_seen.push(g_str);
            }
            if !query.is_empty() && !b.title.to_lowercase().contains(&query) && !b.text.to_lowercase().contains(&query) && !b.game_name.to_lowercase().contains(&query) && !enriched[i].0.to_lowercase().contains(&query) {
                continue;
            }
            if !game.is_empty() && b.game != game {
                continue;
            }
            n_all += 1;
            match b.tag_tone {
                1 => n_new += 1,
                3 => n_fix += 1,
                _ => n_imp += 1,
            }
        }
    }
    let cat_chip = |k: &str, label: &str, n: usize| crate::Opt { key: ss(format!("newscat:{k}")), label: ss(label), sub: ss(n.to_string()), on: cat == k, ..Default::default() };
    let cats = vec![
        cat_chip("", tr!("Tout", "All"), n_all),
        cat_chip("1", tr!("Nouveau", "New"), n_new),
        cat_chip("2", tr!("Amélioration", "Improvement"), n_imp),
        cat_chip("3", tr!("Correctif", "Fix"), n_fix),
    ];
    let chip = |g: &str, name: &str| crate::Opt { key: ss(format!("newsgame:{g}")), label: ss(name), icon: ss(g), on: game == g, ..Default::default() };
    let mut games = vec![chip("", tr!("Tous les jeux", "All games"))];
    games.extend(crate::annee::GAMES.iter().filter(|g| games_seen.iter().any(|x| x == g.0)).map(|g| chip(g.0, g.1)));
    let match_item = |v: &str, b: &crate::NewsBlock| {
        if !game.is_empty() && b.game != game {
            return false;
        }
        if !cat.is_empty() && b.tag_tone.to_string() != cat {
            return false;
        }
        if !query.is_empty() {
            let hit = b.title.to_lowercase().contains(&query) || b.text.to_lowercase().contains(&query) || b.game_name.to_lowercase().contains(&query) || v.to_lowercase().contains(&query);
            if !hit {
                return false;
            }
        }
        true
    };
    let mut releases: Vec<crate::NewsRelease> = vec![];
    let mut matching_items = 0usize;
    for &i in &scope_idx {
        let (ref v, ref date, ref blocks) = enriched[i];
        let items: Vec<crate::NewsBlock> = blocks.iter().filter(|b| match_item(v, b)).cloned().collect();
        if items.is_empty() {
            continue;
        }
        matching_items += items.len();
        let single = items.len() <= 2;
        releases.push(crate::NewsRelease {
            version: ss(v),
            date: ss(date),
            count: ss(news_count(items.len())),
            installed: v == VERSION,
            latest: v == &latest_ver,
            single,
            items: ms(items),
        });
    }
    let has_filter = !game.is_empty() || !cat.is_empty() || !query.is_empty();
    let total_releases_found = releases.len();
    let can_more = all_mode && query.is_empty() && total_releases_found > limit;
    if can_more {
        releases.truncate(limit);
    }
    let left_more = total_releases_found.saturating_sub(limit);
    let pos = enriched.iter().position(|p| p.0 == version);
    let (prev_key, prev_label) = pos.and_then(|i| enriched.get(i + 1)).map(|p| (format!("news:{}", p.0), tf!("← v{}", "← v{}", p.0))).unwrap_or_default();
    let (next_key, next_label) = pos.and_then(|i| i.checked_sub(1).and_then(|j| enriched.get(j))).map(|p| (format!("news:{}", p.0), tf!("v{} →", "v{} →", p.0))).unwrap_or_default();
    let active_rel = enriched.iter().find(|p| p.0 == version);
    let total_text = if !query.is_empty() {
        tf!("{matching_items} résultat(s) sur {total_versions} versions", "{matching_items} result(s) across {total_versions} versions")
    } else if all_mode {
        tf!("{total_versions} versions publiées · dernière v{latest_ver}", "{total_versions} releases · latest v{latest_ver}")
    } else {
        tf!("Version v{version} · {total_versions} versions au total", "Version v{version} · {total_versions} releases total")
    };
    a.data().set_news(crate::NewsPage {
        version: ss(if all_mode { "all".to_string() } else { version.clone() }),
        installed_ver: ss(VERSION),
        date: ss(active_rel.map(|p| p.1.as_str()).unwrap_or_default()),
        count: ss(news_count(matching_items)),
        total: ss(total_text),
        installed: version == VERSION,
        latest: version == latest_ver,
        all_mode,
        query: ss(&a.update.news_q),
        has_filter,
        empty: releases.is_empty(),
        prev_key: ss(prev_key),
        prev_label: ss(prev_label),
        next_key: ss(next_key),
        next_label: ss(next_label),
        can_more,
        more_label: ss(tf!("Afficher {left_more} versions plus anciennes", "Show {left_more} older releases")),
        versions: crate::ms(versions),
        cats: crate::ms(cats),
        games: crate::ms(games),
        releases: crate::ms(releases),
    });
}

pub fn after_update(a: &mut App) {
    let old = crate::store::get("rw-version");
    if old.as_deref() == Some(VERSION) {
        return;
    }
    crate::store::set("rw-version", VERSION.to_string());
    if old.is_some() || crate::store::get("rw-settings").is_some() {
        a.go("nouveautes");
    }
}

pub fn start() {
    spawn(async {
        loop {
            check().await;
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

pub fn latest_info(a: &App) -> Option<(String, String)> {
    if let Some(s) = &a.update.signed {
        return Some((s.version.clone(), format!("{REPO}/releases/latest")));
    }
    a.update.fallback.clone()
}

pub fn render(a: &mut App) {
    let st = &a.update;
    let Some((version, _)) = latest_info(a) else {
        a.data().set_update(UpdateData::default());
        return;
    };
    if st.later == version {
        a.data().set_update(UpdateData::default());
        return;
    }
    let err = st.state == "error";
    let busy = st.state == "downloading" || st.state == "installing";
    let notes = st.signed.as_ref().map(|s| clean_notes(&s.notes)).unwrap_or_default();
    a.data().set_update(UpdateData {
        show: true,
        error: err,
        title: ss(if err { tr!("La mise à jour a échoué", "The update failed") } else { tr!("Mise à jour disponible", "Update available") }),
        text: ss(if err {
            tr!("Télécharge la nouvelle version depuis la page de Kairo.", "Download the new version from the Kairo page.").to_string()
        } else if st.state == "installing" {
            tr!("Installation, Kairo va redémarrer…", "Installing, Kairo will restart…").to_string()
        } else {
            tf!("Kairo {version} est prête. Tes réglages sont conservés.", "Kairo {version} is ready. Your settings are kept.")
        }),
        notes: ss(if st.state.is_empty() { notes } else { String::new() }),
        progress: st.progress,
        busy,
        progress_text: ss(if st.state == "installing" { tr!("Installation…", "Installing…").to_string() } else { tf!("Téléchargement {} %", "Downloading {}%", (st.progress * 100.0).round()) }),
        primary: ss(if err {
            tr!("Ouvrir la page", "Open the page")
        } else if st.signed.is_some() {
            tr!("Redémarrer et mettre à jour", "Restart and update")
        } else {
            tr!("Télécharger", "Download")
        }),
    });
}

fn install(a: &mut App) {
    let Some(s) = a.update.signed.clone() else {
        let url = a.update.fallback.as_ref().map(|f| f.1.clone()).unwrap_or_else(|| format!("{REPO}/releases/latest"));
        let _ = open_url(&url);
        return;
    };
    if a.update.state == "error" {
        let _ = open_url(&format!("{REPO}/releases/latest"));
        return;
    }
    a.update.state = "downloading".into();
    a.update.progress = 0.0;
    render(a);
    spawn(async move {
        let r: Result<std::path::PathBuf, String> = async {
            let mut res = net().http.get(&s.url).send().await.map_err(|e| e.to_string())?;
            if !res.status().is_success() {
                return Err(res.status().to_string());
            }
            let total = res.content_length().unwrap_or(0);
            let mut buf = Vec::with_capacity(total as usize);
            while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
                buf.extend_from_slice(&chunk);
                if total > 0 {
                    let p = buf.len() as f32 / total as f32;
                    on_ui(move |a| {
                        a.update.progress = p;
                        render(a);
                    });
                }
            }
            verify(&buf, &s.signature)?;
            let path = std::env::temp_dir().join(format!("Kairo_{}_setup.exe", s.version));
            std::fs::write(&path, &buf).map_err(|e| e.to_string())?;
            Ok(path)
        }
        .await;
        on_ui(move |a| match r {
            Ok(path) => {
                a.update.state = "installing".into();
                render(a);
                crate::store::set(TRIED, s.version);
                if std::process::Command::new(&path).args(["/P", "/UPDATE", "/R"]).spawn().is_ok() {
                    let _ = slint::quit_event_loop();
                } else {
                    a.update.state = "error".into();
                    render(a);
                }
            }
            Err(_) => {
                a.update.state = "error".into();
                render(a);
            }
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(v) = key.strip_prefix("news:") {
        a.update.news = (v.into(), String::new());
        a.update.news_all = false;
        a.update.news_cat.clear();
        render_news(a);
        return true;
    }
    if let Some(g) = key.strip_prefix("newsgame:") {
        a.update.news.1 = g.into();
        render_news(a);
        return true;
    }
    if let Some(c) = key.strip_prefix("newscat:") {
        a.update.news_cat = c.into();
        render_news(a);
        return true;
    }
    if let Some(q) = key.strip_prefix("news-q:") {
        a.update.news_q = q.into();
        render_news(a);
        return true;
    }
    match key {
        "news-all" => {
            a.update.news_all = true;
            a.update.news_limit = 6;
            render_news(a);
        }
        "news-more" => {
            a.update.news_limit = a.update.news_limit.max(6) + 6;
            render_news(a);
        }
        "news-reset" => {
            a.update.news.1.clear();
            a.update.news_cat.clear();
            a.update.news_q.clear();
            render_news(a);
        }
        "update-go" => install(a),
        "update-later" => {
            a.update.later = latest_info(a).map(|x| x.0).unwrap_or_default();
            render(a);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions() {
        assert!(newer("v0.3.5", "0.3.4"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("0.3.4", "0.3.4"));
        assert!(!newer("0.3.3", "0.3.4"));
    }

    #[test]
    fn latest() {
        let v = json!({"version": "0.4.0", "notes": "n", "platforms": {"windows-x86_64": {"url": "u", "signature": "s"}}});
        assert_eq!(parse_latest(&v).unwrap().version, "0.4.0");
        assert!(parse_latest(&json!({})).is_none());
    }

    #[test]
    fn changelog_and_auto_update() {
        let n = parse_news(CHANGES);
        assert!(n.iter().any(|p| p.0 == VERSION));
        assert!(n.iter().all(|p| !p.1.is_empty() && !p.2.is_empty()));
        assert!(may_install(true, true, false, None, None) && may_install(false, false, false, Some("Lobby"), Some("MENUS")));
        assert!(!may_install(false, true, false, None, None) && !may_install(true, false, true, None, None) && !may_install(true, false, false, Some("InProgress"), None));
        assert!(quiet(None, None) && quiet(Some("Lobby"), Some("MENUS")));
        assert!(!quiet(Some("InProgress"), None) && !quiet(Some("ChampSelect"), None) && !quiet(None, Some("INGAME")));
    }

    #[test]
    fn news_find_their_game() {
        assert_eq!(game_of_news("CS2 : ton argent", "", "c-stats"), "cs2");
        assert_eq!(game_of_news("Rocket League en direct", "", "g-direct"), "rocket");
        assert_eq!(game_of_news("Tes défis League", "", "defis"), "lol");
        assert_eq!(game_of_news("Un joueur", "Pour League, TFT et VALORANT.", "o-stats"), "");
        assert_eq!(game_of_news("Le bon moment", "Dans plusieurs jeux.", "s-stats"), "");
        let list = joined(parse_news("## 1, x\n#### Mieux\n- un\n- deux").remove(0).2);
        assert_eq!((list.len(), list[0].text.lines().count()), (1, 2));
        let [l, r] = columns(parse_news(CHANGES).into_iter().find(|p| p.0 == "0.7.5").unwrap().2);
        assert!(l.len().abs_diff(r.len()) < 12 && !r.is_empty());
    }

    #[test]
    fn changelogs_match() {
        let shape = |t| parse_news(t).into_iter().map(|(v, _, b)| (v, b.len())).collect::<Vec<_>>();
        assert_eq!(shape(CHANGES), shape(CHANGES_EN));
        let routes = |t| parse_news(t).into_iter().flat_map(|p| p.2).map(|b| b.route.to_string()).filter(|r| !r.is_empty()).collect::<Vec<_>>();
        let all = routes(CHANGES);
        assert_eq!(all, routes(CHANGES_EN));
        let games = ["lol", "tft", "valo", "deadlock", "fortnite", "cs2", "apex", "rivals", "dota", "rocket", "pubg", "spire", "echecs", "tetrio", "cod", "wot", "osu", "wow", "minecraft"];
        let known = |r: &str| ["semaine", "offerts", "v-passe", "v-achats"].contains(&r) || r.starts_with("reglages/") || games.iter().any(|g| crate::nav(g).iter().any(|n| n.0 == r.split('/').next().unwrap_or_default()));
        assert!(all.len() > 20 && all.iter().all(|r| known(r)), "{all:?}");
    }

    #[test]
    fn notes() {
        assert_eq!(clean_notes("## Nouveautés\n- **Mieux** ici"), "Mieux ici");
        assert_eq!(clean_notes("<!-- t-trios -->\nIci"), "Ici");
        assert_eq!(clean_notes(""), "");
        assert_eq!(classify_news("Correctif comptes", "bug").1, 3);
        assert_eq!(classify_news("Quatre nouveaux jeux", "ajout").1, 1);
        assert_eq!(classify_news("Nouvelle page Nouveautés", "Filtres (Nouveau, Amélioration, Correctif)").1, 1);
        assert_eq!(classify_news("Des armes plus belles", "plus de contraste").1, 2);
        assert_eq!(game_of_news("Mémoire et cache disque allégés", "caches League et OP.GG", "reglages/apparence"), "");
        assert_eq!(short_date("30 décembre 2026"), "30 déc. 2026");
    }

    #[test]
    fn rejects_bad_signature() {
        assert!(verify(b"abc", "bm90IGEgc2lnbmF0dXJl").is_err());
    }

    #[test]
    #[ignore]
    fn real_release_signature() {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let c = reqwest::Client::builder().user_agent("Kairo").build().unwrap();
            let v: Value = c.get(ENDPOINT).send().await.unwrap().json().await.unwrap();
            let s = parse_latest(&v).unwrap();
            let bytes = c.get(&s.url).send().await.unwrap().bytes().await.unwrap();
            verify(&bytes, &s.signature).unwrap();
            let mut bad = bytes.to_vec();
            bad[100] ^= 1;
            assert!(verify(&bad, &s.signature).is_err());
        });
    }
}
