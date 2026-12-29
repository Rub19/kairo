use crate::net::{net, open_url};
use crate::{on_ui, spawn, ss, App, UpdateData};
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

pub fn open_news(a: &mut App) {
    a.update.news = (VERSION.into(), String::new());
    render_news(a);
}

fn render_news(a: &mut App) {
    let (version, game) = a.update.news.clone();
    let pages = parse_news(crate::lang::pick(CHANGES, CHANGES_EN));
    let versions = pages.iter().map(|p| crate::Opt { key: ss(format!("news:{}", p.0)), label: ss(&p.0), sub: ss(&p.1), on: p.0 == version, ..Default::default() }).collect();
    let Some((_, date, blocks)) = pages.into_iter().find(|p| p.0 == version) else { return };
    let french = parse_news(CHANGES).into_iter().find(|p| p.0 == version).map(|p| p.2).unwrap_or_default();
    let mut blocks = blocks;
    for (b, f) in blocks.iter_mut().zip(&french) {
        b.game = ss(game_of_news(&f.title, &f.text, &f.route));
    }
    let blocks = joined(blocks);
    let count = blocks.len();
    let chip = |g: &str, name: &str| crate::Opt { key: ss(format!("newsgame:{g}")), label: ss(name), icon: ss(g), on: game == g, ..Default::default() };
    let mut games = vec![chip("", tr!("Tous les jeux", "All games"))];
    games.extend(crate::annee::GAMES.iter().filter(|g| blocks.iter().any(|b| b.game == g.0)).map(|g| chip(g.0, g.1)));
    let [left, right] = columns(blocks.into_iter().filter(|b| game.is_empty() || b.game == game).collect());
    a.data().set_news(crate::NewsPage {
        installed: version == VERSION,
        count: ss(if count > 1 { tf!("{count} nouveautés", "{count} new things") } else { tr!("1 nouveauté", "1 new thing").to_string() }),
        version: ss(version),
        date: ss(date),
        versions: crate::ms(versions),
        games: crate::ms(games),
        left: crate::ms(left),
        right: crate::ms(right),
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
        render_news(a);
        return true;
    }
    if let Some(g) = key.strip_prefix("newsgame:") {
        a.update.news.1 = g.into();
        render_news(a);
        return true;
    }
    match key {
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
        let known = |r: &str| ["semaine", "offerts", "v-passe"].contains(&r) || r.starts_with("reglages/") || games.iter().any(|g| crate::nav(g).iter().any(|n| n.0 == r.split('/').next().unwrap_or_default()));
        assert!(all.len() > 20 && all.iter().all(|r| known(r)), "{all:?}");
    }

    #[test]
    fn notes() {
        assert_eq!(clean_notes("## Nouveautés\n- **Mieux** ici"), "Mieux ici");
        assert_eq!(clean_notes("<!-- t-trios -->\nIci"), "Ici");
        assert_eq!(clean_notes(""), "");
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
