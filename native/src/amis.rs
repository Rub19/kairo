use crate::lol::{img_icon, img_splash, title_tier};
use crate::text::fold;
use crate::{joueurs, ms, on_ui, opt, spawn, ss, store, App, PalData, PalGroup, SearchOpt, VcItem};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::time::Duration;

const STEAM: [&str; 3] = ["cs2", "dota", "deadlock"];

#[derive(Clone, Debug, Default, PartialEq)]
struct Pal {
    key: String,
    name: String,
    tag: String,
    icon: String,
    state: String,
    rank: String,
    champ: i64,
    summoner: i64,
    on: bool,
    free: bool,
    steam: i64,
}

#[derive(Default)]
struct State {
    game: String,
    q: String,
    list: Vec<Pal>,
    closed: bool,
    cached: bool,
    loading: bool,
}

thread_local! {
    static ST: RefCell<State> = RefCell::default();
}

fn t(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn int(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0)
}

pub fn is(page: &str) -> bool {
    page == "amis" || page.ends_with("-amis")
}

fn riot(game: &str) -> bool {
    game == "lol" || game == "tft"
}

fn league(v: &Value, game: &str) -> Vec<Pal> {
    let page = if game == "tft" { "t-profil" } else { "profil" };
    let mut out: Vec<Pal> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| !t(&f["puuid"]).is_empty() && !t(&f["gameName"]).is_empty())
        .map(|f| {
            let l = &f["lol"];
            let away = ["offline", "mobile", ""].contains(&f["availability"].as_str().unwrap_or_default());
            let here = !away && f["product"] == "league_of_legends";
            let status = l["gameStatus"].as_str().unwrap_or_default();
            let playing = here && status == "inGame";
            let tier = t(&l["rankedLeagueTier"]);
            let state = if f["availability"] == "mobile" {
                tr!("Sur mobile", "On mobile").to_string()
            } else if away {
                tr!("Hors ligne", "Offline").into()
            } else if !here {
                tf!("Dans {}", "In {}", if f["product"] == "valorant" { "VALORANT".to_string() } else { t(&f["productName"]) })
            } else if playing {
                tr!("En partie", "In game").into()
            } else if status == "championSelect" {
                tr!("Sélection des champions", "Champion select").into()
            } else if status == "inQueue" {
                tr!("Cherche une partie", "Looking for a game").into()
            } else if f["availability"] == "away" {
                tr!("Absent", "Away").into()
            } else {
                tr!("Dans le client", "In the client").into()
            };
            Pal {
                key: format!("go:{page}/{}", t(&f["puuid"])),
                name: t(&f["gameName"]),
                tag: t(&f["gameTag"]),
                icon: int(&f["icon"]).to_string(),
                state,
                rank: if here && !["", "NONE", "NA"].contains(&tier.as_str()) { format!("{} {}", title_tier(&tier), t(&l["rankedLeagueDivision"]).replace("NA", "")).trim().into() } else { String::new() },
                champ: if playing { int(&l["championId"]).max(0) } else { 0 },
                summoner: int(&f["summonerId"]),
                on: here,
                free: here && !playing && status != "championSelect",
                steam: 0,
            }
        })
        .collect();
    out.sort_by_key(|p| (!p.on, !p.free, p.state.clone(), fold(&p.name)));
    out
}

fn steam(vdf: &str, me: i64) -> Vec<(i64, String, String)> {
    let mut out: Vec<(i64, String, String)> = vec![];
    let (mut inside, mut depth, mut id, mut name, mut face, mut clan) = (false, 0, 0i64, String::new(), String::new(), false);
    for l in vdf.lines().map(str::trim) {
        if !inside {
            inside = l.eq_ignore_ascii_case("\"friends\"");
            continue;
        }
        let w: Vec<&str> = l.splitn(4, '"').collect();
        match l {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 1 {
                    if id > 0 && id != me && !name.is_empty() && !clan {
                        out.push((id, std::mem::take(&mut name), std::mem::take(&mut face)));
                    }
                    id = 0;
                }
                if depth <= 0 {
                    break;
                }
            }
            _ if depth == 1 && w.len() == 3 => {
                id = w[1].parse().ok().filter(|n| *n <= i64::from(u32::MAX)).unwrap_or(0);
                (name, face, clan) = (String::new(), String::new(), false);
            }
            _ if depth == 2 && w.len() == 4 => {
                let v = w[3].strip_suffix('"').unwrap_or(w[3]).replace("\\\"", "\"");
                match w[1] {
                    "name" => name = v,
                    "avatar" => face = v,
                    "tag" => clan = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|x| fold(&x.1));
    out
}

fn steam_file() -> Option<Vec<(i64, String, String)>> {
    if let Some(v) = std::env::var_os("KAIRO_STEAM_FRIENDS") {
        return Some(steam(&std::fs::read_to_string(v).ok()?, 1));
    }
    if crate::net::faked() {
        return None;
    }
    let (dir, me) = (crate::page_jeux::steam_dir()?, crate::page_jeux::steam_id()?);
    let raw = std::fs::read(format!("{dir}/userdata/{me}/config/localconfig.vdf")).ok()?;
    Some(steam(&String::from_utf8_lossy(&raw), me))
}

fn known(game: &str) -> Vec<Pal> {
    if riot(game) {
        let page = if game == "tft" { "t-profil" } else { "profil" };
        let mut all: Vec<Value> = store::load("rw-pinned").unwrap_or_default();
        all.extend(store::load::<Vec<Value>>("rw-recent").unwrap_or_default());
        let mut out: Vec<Pal> = vec![];
        for p in all {
            let (name, tag) = p["name"].as_str().and_then(|n| n.split_once('#')).unwrap_or((p["name"].as_str().unwrap_or_default(), ""));
            let key = format!("go:{page}/{}", t(&p["puuid"]));
            if !name.is_empty() && out.iter().all(|x| x.key != key) {
                out.push(Pal { key, name: name.into(), tag: tag.into(), ..Default::default() });
            }
        }
        return out;
    }
    joueurs::recent(game, "").into_iter().map(|f| Pal { steam: f.key.rsplit("/j:").next().and_then(|x| x.parse().ok()).filter(|_| STEAM.contains(&game)).unwrap_or(0), key: f.key, name: f.opt.label.to_string(), tag: String::new(), icon: f.opt.icon.to_string(), state: f.opt.sub.to_string(), ..Default::default() }).collect()
}

fn liked(game: &str) -> Vec<Pal> {
    joueurs::starred(game, "").into_iter().map(|f| Pal { key: f.key, name: f.opt.label.to_string(), tag: f.opt.tag.to_string(), icon: f.opt.icon.to_string(), ..Default::default() }).filter(|p| p.key.starts_with("go:")).collect()
}

fn full(p: &Pal) -> String {
    if p.tag.is_empty() { p.name.clone() } else { format!("{}#{}", p.name, p.tag) }
}

fn profile(steam: i64) -> i64 {
    steam + 76_561_197_960_265_728
}

fn menu(p: &Pal, game: &str, champ: &str, liked: bool) -> Vec<crate::Opt> {
    let steam = p.steam > 0;
    [
        (p.key.clone(), tr!("Voir sa page Kairo", "View Kairo page").to_string(), true),
        (format!("open:https://steamcommunity.com/profiles/{}/inventory/#730", profile(p.steam)), tr!("Voir ses skins", "View skins").into(), steam && game == "cs2"),
        (format!("go:champion/{}", p.champ), tf!("Voir le build de {champ}", "View {champ} build"), p.champ > 0 && game == "lol"),
        (format!("am-inv:{}", p.summoner), tr!("Inviter dans le salon", "Invite to lobby").into(), p.free && p.summoner > 0),
        (format!("open:https://steamcommunity.com/profiles/{}", profile(p.steam)), tr!("Ouvrir son profil Steam", "Open Steam profile").into(), steam),
        (format!("am-fav:{}", p.key), if liked { tr!("Retirer des favoris", "Remove from favorites") } else { tr!("Ajouter aux favoris", "Add to favorites") }.into(), true),
        (format!("am-copy:{}", full(p)), tr!("Copier le pseudo", "Copy the name").into(), true),
    ]
    .into_iter()
    .filter(|x| x.2)
    .map(|x| opt(x.0, x.1, false))
    .collect()
}

fn league_cached(v: &Value, game: &str) -> Vec<Pal> {
    let mut out = league(v, game);
    for p in &mut out {
        p.on = false;
        p.free = false;
        p.champ = 0;
        p.state = tr!("Dernière liste connue", "Last known list").into();
    }
    out.sort_by_key(|p| (p.rank.is_empty(), fold(&p.name)));
    out
}

fn save_friends(v: &Value) {
    if v.as_array().is_some_and(|a| !a.is_empty()) {
        crate::net::write_json(&crate::images::disk("amis:riot"), v);
    }
}

fn load_friends() -> Option<Value> {
    crate::net::disk_json("amis:riot").or_else(|| crate::net::disk_json("lcu:/lol-chat/v1/friends"))
}

pub fn open(a: &mut App, page: &str) {
    let game = if page == "amis" { "lol" } else if page == "t-amis" { "tft" } else { crate::page_jeux::game_of(page).unwrap_or_default() }.to_string();
    ST.with_borrow_mut(|s| {
        if s.game != game {
            *s = State { game: game.clone(), loading: true, ..Default::default() };
        }
    });
    render(a);
    let gen = a.gen;
    spawn(async move {
        if riot(&game) {
            if let Ok(d) = crate::lol::ddragon().await {
                on_ui(move |a| a.d = Some(d));
            }
        }
        loop {
            let (list, closed, cached) = if riot(&game) {
                let r = crate::net::lcu("GET", "/lol-chat/v1/friends", None).await;
                match r {
                    Ok(v) => {
                        let copy = v.clone();
                        let _ = tokio::task::spawn_blocking(move || save_friends(&copy)).await;
                        (league(&v, &game), false, false)
                    }
                    Err(_) => {
                        let old = tokio::task::spawn_blocking(load_friends).await.ok().flatten();
                        let pals = old.as_ref().map(|v| league_cached(v, &game)).unwrap_or_default();
                        let has = !pals.is_empty();
                        (pals, true, has)
                    }
                }
            } else if STEAM.contains(&game.as_str()) {
                let page = joueurs::page(&game).unwrap_or_default();
                let all = tokio::task::spawn_blocking(steam_file).await.ok().flatten();
                let closed = all.is_none();
                let pals = all.unwrap_or_default().into_iter().map(|(id, name, face)| Pal { key: format!("go:{page}/j:{id}"), name, icon: if face.is_empty() || face.bytes().all(|b| b == b'0') { String::new() } else { format!("https://avatars.steamstatic.com/{face}_medium.jpg") }, steam: id, ..Default::default() });
                (pals.collect(), closed, false)
            } else {
                (vec![], false, false)
            };
            let g = game.clone();
            let (tx, rx) = tokio::sync::oneshot::channel();
            on_ui(move |a| {
                let alive = a.gen == gen;
                if alive {
                    let new = ST.with_borrow_mut(|s| {
                        let new = s.loading || s.closed != closed || s.cached != cached || s.list != list;
                        (s.game, s.list, s.closed, s.cached, s.loading) = (g, list, closed, cached, false);
                        new
                    });
                    if new {
                        render(a);
                    }
                }
                let _ = tx.send(alive);
            });
            if !rx.await.unwrap_or(false) || !riot(&game) {
                return;
            }
            tokio::time::sleep(Duration::from_secs(12)).await;
        }
    });
}

pub fn render(a: &App) {
    ST.with_borrow(|s| {
        let game = s.game.as_str();
        let q = fold(s.q.trim());
        let likes = liked(game);
        let face = |p: &Pal| match (riot(game), &a.d) {
            (true, Some(d)) if p.icon.parse::<i64>().is_ok_and(|i| i > 0) => img_icon(d, p.icon.parse().unwrap_or(0)),
            (true, _) if !p.icon.starts_with("http") => String::new(),
            _ => p.icon.clone(),
        };
        let item = |p: &Pal| {
            let champ = a.d.as_ref().filter(|_| p.champ > 0).and_then(|d| d.champs.get(&p.champ)).map(|c| c.name.clone()).unwrap_or_default();
            let art = a.d.as_ref().and_then(|d| d.champs.get(&p.champ)).map(|c| img_splash(&c.id)).unwrap_or_default();
            VcItem {
                menu: ms(menu(p, game, &champ, likes.iter().any(|x| x.key == p.key))),
                act: ss(if p.free && p.summoner > 0 { format!("am-inv:{}", p.summoner) } else { String::new() }),
                star: ss(if game == "cs2" && p.steam > 0 { format!("open:https://steamcommunity.com/profiles/{}/inventory/#730", profile(p.steam)) } else { String::new() }),
                name: ss(full(p)),
                sub: ss(if champ.is_empty() { p.state.clone() } else { format!("{}, {champ}", p.state) }),
                price: ss(&p.rank),
                pic: ss(art),
                badge: ss(face(p)),
                on: p.free,
                ..Default::default()
            }
        };
        let fits = |p: &&Pal| q.is_empty() || fold(&full(p)).contains(&q);
        let mut groups = vec![];
        let mut push = |title: &str, big: bool, l: Vec<&Pal>| {
            let items: Vec<VcItem> = l.into_iter().filter(fits).map(&item).collect();
            if !items.is_empty() {
                groups.push(PalGroup { title: ss(title), sub: ss(items.len().to_string()), big, items: ms(items) });
            }
        };
        let (on, off): (Vec<&Pal>, Vec<&Pal>) = s.list.iter().partition(|p| p.on);
        let recent = known(game);
        push(tr!("En ligne", "Online"), true, on);
        push(tr!("Favoris", "Favorites"), false, likes.iter().collect());
        push(if riot(game) && s.closed { tr!("Derniers amis connus", "Last known friends") } else if riot(game) { tr!("Pas dans League", "Not in League") } else { tr!("Amis Steam", "Steam friends") }, false, off);
        push(tr!("Joueurs récents", "Recent players"), false, recent.iter().filter(|r| s.list.iter().chain(&likes).all(|p| p.key != r.key)).collect());
        let note = match (riot(game), STEAM.contains(&game)) {
            (true, _) if s.closed && s.cached => tr!("Client fermé : voici ta dernière liste enregistrée. Les statuts en direct reviendront à l'ouverture de League.", "Client closed: here is your last saved list. Live statuses return when League opens."),
            (true, _) if s.closed => tr!("Ouvre League une première fois pour enregistrer tes amis : Kairo les garde ensuite, même client fermé.", "Open League once to save your friends: Kairo keeps them afterwards, even with the client closed."),
            (_, true) if s.closed => tr!("Kairo n'a pas trouvé Steam sur ce PC.", "Kairo couldn't find Steam on this PC."),
            (_, true) => tr!("D'après Steam sur ce PC. Un ami qui ne joue pas à ce jeu n'a pas de stats.", "From Steam on this PC. A friend who doesn't play this game has no stats."),
            (true, _) => "",
            _ => tr!("Ce jeu ne donne pas ta liste d'amis. Cherche un joueur en haut, puis ajoute-le aux favoris avec un clic droit.", "This game doesn't share your friends list. Search a player at the top, then add them to favorites with a right-click."),
        };
        a.data().set_pals(PalData { loading: s.loading && groups.is_empty(), note: ss(note), empty: groups.is_empty() && !s.loading, groups: ms(groups) });
    });
}

fn context(a: &App, route: &str, name: &str) {
    let key = format!("go:{route}");
    let list = [(key.clone(), tr!("Voir sa page Kairo", "View Kairo page")), (format!("vlive-gear:{}", route.strip_prefix("v-profil/").unwrap_or_default()), tr!("Voir ses skins", "View skins")), (format!("am-copy:{name}"), tr!("Copier le pseudo", "Copy the name"))];
    a.data().set_ctx(ms(list.into_iter().filter(|x| x.0 != "vlive-gear:").map(|x| opt(x.0, x.1, false)).collect()));
    a.ui.invoke_open_ctx();
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(q) = key.strip_prefix("am-q:") {
        ST.with_borrow_mut(|s| s.q = q.into());
        render(a);
    } else if let Some(k) = key.strip_prefix("am-fav:") {
        let found = ST.with_borrow(|s| {
            let all: Vec<Pal> = s.list.iter().cloned().chain(known(&s.game)).chain(liked(&s.game)).collect();
            all.into_iter().find(|p| p.key == k).map(|p| (s.game.clone(), p))
        });
        if let Some((game, p)) = found {
            let icon = if riot(&game) { a.d.as_ref().and_then(|d| Some(img_icon(d, p.icon.parse().ok()?))).unwrap_or_default() } else { p.icon.clone() };
            joueurs::star(&game, k, &SearchOpt { label: ss(&p.name), tag: ss(&p.tag), icon: ss(icon), ..Default::default() });
            render(a);
        }
    } else if let Some(n) = key.strip_prefix("am-copy:") {
        crate::page_profile::copy_text(a, n, tr!("Pseudo", "Name"));
    } else if let Some(id) = key.strip_prefix("am-inv:").and_then(|x| x.parse::<i64>().ok()) {
        spawn(async move {
            let r = crate::net::lcu("POST", "/lol-lobby/v2/lobby/invitations", Some(json!([{ "toSummonerId": id }]))).await;
            on_ui(move |a| {
                a.toast(match r {
                    Ok(_) => tr!("Invitation envoyée", "Invite sent").to_string(),
                    Err(e) if e.starts_with('4') => tr!("Crée d'abord un salon dans League, puis réessaie.", "Create a lobby in League first, then try again.").into(),
                    Err(e) => crate::text::friendly_error(&e),
                })
            });
        });
    } else if key == "am-ctx-menu" {
        a.ui.invoke_open_ctx();
    } else if let Some((route, name)) = key.strip_prefix("am-ctx:").and_then(|x| x.split_once('|')) {
        context(a, route, name);
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn league_friends_are_sorted_and_named() {
        let v = json!([
            {"puuid": "a", "gameName": "Loin", "gameTag": "1", "availability": "offline", "product": ""},
            {"puuid": "b", "gameName": "Joue", "gameTag": "2", "availability": "dnd", "product": "league_of_legends", "summonerId": 5, "lol": {"gameStatus": "inGame", "championId": "103", "rankedLeagueTier": "GOLD", "rankedLeagueDivision": "II"}},
            {"puuid": "c", "gameName": "Libre", "gameTag": "3", "availability": "chat", "product": "league_of_legends", "summonerId": 6, "lol": {"gameStatus": "outOfGame"}},
            {"puuid": "d", "gameName": "Valo", "gameTag": "4", "availability": "dnd", "product": "valorant"},
            {"puuid": "", "gameName": "Vide"}
        ]);
        let l = league(&v, "lol");
        assert_eq!(l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()[..2], ["Libre", "Joue"]);
        assert_eq!((l.len(), l[1].champ, l[1].free, l[0].free), (4, 103, false, true));
        let keys = |p: &Pal| menu(p, "lol", "Ahri", false).iter().map(|o| o.key.to_string()).collect::<Vec<_>>();
        assert_eq!(keys(&l[0]), ["go:profil/c", "am-inv:6", "am-fav:go:profil/c", "am-copy:Libre#3"]);
        assert_eq!(keys(&l[1])[1], "go:champion/103");
        assert!(league(&v, "tft")[0].key.starts_with("go:t-profil/"));
    }

    #[test]
    fn steam_friends_come_from_the_local_file() {
        let v = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"PersonaName\"\t\t\"Moi\"\n\t\t\"7\"\n\t\t{\n\t\t\t\"NameHistory\"\n\t\t\t{\n\t\t\t\t\"0\"\t\t\"Vieux\"\n\t\t\t}\n\t\t\t\"avatar\"\t\t\"abc\"\n\t\t\t\"name\"\t\t\"Zed\"\n\t\t}\n\t\t\"8\"\n\t\t{\n\t\t\t\"name\"\t\t\"Clan\"\n\t\t\t\"tag\"\t\t\"X\"\n\t\t}\n\t\t\"1\"\n\t\t{\n\t\t\t\"name\"\t\t\"Moi\"\n\t\t}\n\t\t\"9\"\n\t\t{\n\t\t\t\"name\"\t\t\"Ana\"\n\t\t}\n\t}\n\t\"autre\"\n\t{\n\t\t\"5\"\n\t\t{\n\t\t\t\"name\"\t\t\"Non\"\n\t\t}\n\t}\n}\n";
        assert_eq!(steam(v, 1), [(9, "Ana".into(), "".into()), (7, "Zed".into(), "abc".into())]);
    }
}
