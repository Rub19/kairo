use crate::lol::*;
use crate::{ms, on_ui, spawn, ss, App, WelcomeData, WelcomeFact};
use slint::Model;
use std::cell::RefCell;

const TFT: &str = "https://cmsassets.rgpub.io/sanity/images/dsfx7636/news/";
pub const FORTNITE: &str = "https://cdn2.unrealengine.com/fr-fn-og-42-10-c1sx-egs-launcher-blade-2560x1440-2560x1440-0d73208cdcb5.jpg";

thread_local! {
    static WAIT: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn tests() -> bool {
    std::env::var("KAIRO_ACCUEIL").is_err() && (std::env::var("KAIRO_E2E").is_ok() || std::env::var("KAIRO_SCRIPT").is_ok())
}

pub fn busy(a: &App) -> bool {
    a.data().get_onboard().show || a.phase.as_deref().is_some_and(|p| ["ChampSelect", "InProgress", "Reconnect", "GameStart"].contains(&p)) || matches!(a.vph.as_deref(), Some("PREGAME" | "INGAME"))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    splash: String,
    figure: String,
    icon: String,
    name: String,
    tag: String,
    ranked: bool,
    emblem: String,
    rank: String,
    lp: String,
    color: u32,
    facts: Vec<(String, String)>,
}

fn slot(game: &str) -> String {
    format!("rw-accueil-{game}")
}

fn facts(list: Vec<(String, String)>) -> slint::ModelRc<WelcomeFact> {
    ms(list.into_iter().filter(|f| !f.0.is_empty()).map(|(v, l)| WelcomeFact { value: ss(v), label: ss(l) }).collect())
}

fn keep(game: &str, w: &WelcomeData) {
    crate::store::save(&slot(game), &Kept {
        splash: w.splash.to_string(),
        figure: w.figure.to_string(),
        icon: w.icon.to_string(),
        name: w.name.to_string(),
        tag: w.tag.to_string(),
        ranked: w.ranked,
        emblem: w.emblem.to_string(),
        rank: w.rank.to_string(),
        lp: w.lp.to_string(),
        color: w.color.as_argb_encoded(),
        facts: w.facts.iter().map(|f| (f.value.to_string(), f.label.to_string())).collect(),
    });
}

fn kept(game: &str) -> Option<WelcomeData> {
    let k: Kept = crate::store::load(&slot(game))?;
    Some(WelcomeData {
        show: true,
        splash: ss(k.splash),
        figure: ss(k.figure),
        icon: ss(k.icon),
        name: ss(k.name),
        tag: ss(k.tag),
        ranked: k.ranked,
        emblem: ss(k.emblem),
        rank: ss(k.rank),
        lp: ss(k.lp),
        color: slint::Color::from_argb_encoded(k.color),
        facts: facts(k.facts),
        ..Default::default()
    })
}

pub fn enter(a: &App) {
    if tests() || busy(a) || !crate::store::settings().welcome_screen {
        return;
    }
    a.data().set_welcome_now(true);
    open(a);
}

pub fn skip(a: &App) {
    if a.data().get_welcome().show && !busy(a) {
        open(a);
    }
}

fn open(a: &App) {
    let own = ["lol", "valo", "tft"].contains(&a.game.as_str());
    WAIT.set(own.then(|| a.game.clone()));
    a.data().set_welcome_leaving(false);
    a.data().set_welcome(if own { kept(&a.game).unwrap_or_else(|| first(&a.game)) } else { scene(&a.game) });
    if a.game == "lol" {
        refresh(a);
    }
}

fn first(game: &str) -> WelcomeData {
    WelcomeData { show: true, splash: ss(back(game)), name: ss(crate::annee::label(game)), color: light(), ..Default::default() }
}

fn expected(a: &App, game: &str) -> bool {
    a.game == game && !busy(a) && a.data().get_welcome().show && WAIT.with_borrow(|w| w.as_deref() == Some(game))
}

fn show(a: &App, game: &str, w: WelcomeData) {
    keep(game, &w);
    a.data().set_welcome(w);
}

pub fn close(a: &App) {
    WAIT.set(None);
    let mut w = a.data().get_welcome();
    if w.show {
        w.show = false;
        a.data().set_welcome(w);
    }
    a.data().set_welcome_leaving(false);
    a.data().set_welcome_now(false);
}

fn light() -> slint::Color {
    slint::Color::from_rgb_u8(0xf3, 0xee, 0xe8)
}

pub fn valo(a: &App, agent: &str, games: i64, known: bool) {
    let p = a.data().get_vprofile();
    if !expected(a, "valo") || !p.me || p.ids_loading || !p.can_copy {
        return;
    }
    if !known {
        return;
    }
    let ranked = !p.rank_name.is_empty();
    let today: Vec<bool> = p.session_strip.iter().collect();
    let won = today.iter().filter(|w| **w).count();
    show(a, "valo", WelcomeData {
        show: true,
        splash: ss(back("valo")),
        figure: p.portrait.clone(),
        icon: ss(crate::page_misc::avatar_or("cover:valo")),
        logo: ss(""),
        name: p.name.clone(),
        tag: ss(format!("#{}", p.tag)),
        ranked: !p.rank_icon.is_empty(),
        emblem: p.rank_icon.clone(),
        rank: if ranked { p.rank_name.clone() } else { ss(tr!("Non classé", "Unranked")) },
        lp: p.rank_rr.clone(),
        color: if ranked { p.rank_color } else { light() },
        facts: facts(vec![
            (agent.to_string(), tr!("ton agent le plus joué", "your most played agent").into()),
            (if games > 0 { crate::text::pct0(p.wr as f64) } else { String::new() }, tf!("de victoires, {} parties", "wins, {} games", games)),
            (if today.is_empty() { String::new() } else { tf!("{}V {}D", "{}W {}L", won, today.len() - won) }, tr!("aujourd'hui", "today").into()),
        ]),
    });
}

pub fn tft(a: &App) {
    let p = a.data().get_tft_profile();
    if !expected(a, "tft") || p.loading || p.name.is_empty() {
        return;
    }
    let top = p.top_units.row_data(0);
    show(a, "tft", WelcomeData {
        show: true,
        splash: ss(format!("hd:0:0:0:{}", tft_splash())),
        figure: ss(format!("{TFT}12210015038f15148d157c5a4facdd8bd5cb5e78-1232x978.png")),
        icon: p.avatar.clone(),
        name: p.name.clone(),
        tag: ss(format!("#{}", p.tag)),
        ranked: !p.rank.emblem.is_empty(),
        emblem: p.rank.emblem.clone(),
        rank: p.rank.value.clone(),
        color: p.rank.color,
        facts: facts(vec![(top.map(|t| t.title.to_string()).unwrap_or_default(), tr!("ton unité la plus jouée", "your most played unit").into())]),
        ..Default::default()
    });
}

pub fn tft_splash() -> String {
    format!("{TFT}3b0ebb24308884cb9a4c05ab433ec804ee401081-3840x1458.png")
}

pub fn back(game: &str) -> String {
    match game {
        "lol" => format!("hd:0:0:0:{}", crate::lol::img_splash("Jinx")),
        "valo" => "hd:0:0:0:https://media.valorant-api.com/maps/7eaecc1b-4337-bbf6-6ab9-04b8f06b3319/splash.png".into(),
        "tft" => format!("hd:0:0:0:{}", tft_splash()),
        _ => scene(game).splash.to_string(),
    }
}

fn scene(game: &str) -> WelcomeData {
    let steam = |app: u32, x: u32| format!("hd:178:{x}:0:{}", crate::jeux_plus::banner(app));
    let logo = |app: u32| format!("logo:https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/logo_2x.png");
    let (name, splash, icon, logo) = match game {
        "cs2" => ("Counter-Strike 2", steam(730, 100), String::new(), String::new()),
        "deadlock" => ("Deadlock", steam(1_422_450, 39), logo(1_422_450), String::new()),
        "apex" => ("Apex Legends", steam(1_172_470, 100), String::new(), logo(1_172_470)),
        "dota" => ("Dota 2", steam(570, 50), String::new(), logo(570)),
        "tetrio" => ("TETR.IO", "hd:178:72:0:cover:tetrio-fond".into(), String::new(), String::new()),
        "echecs" => (tr!("Échecs", "Chess"), "hd:178:72:0:cover:echecs-fond".into(), String::new(), String::new()),
        "pubg" => ("PUBG", "hd:178:72:0:cover:pubg-fond".into(), String::new(), String::new()),
        "wot" => ("World of Tanks", "hd:178:72:0:cover:wot-fond".into(), String::new(), String::new()),
        "osu" => ("osu!", "hd:178:72:0:cover:osu-fond".into(), String::new(), String::new()),
        "wow" => ("World of Warcraft", "hd:178:72:0:cover:wow-fond".into(), String::new(), String::new()),
        "minecraft" => ("Minecraft", "hd:178:72:0:cover:minecraft-fond".into(), String::new(), String::new()),
        "cod" => ("Call of Duty", steam(1_938_090, 85), String::new(), logo(1_938_090)),
        "spire" => ("Slay the Spire 2", steam(2_868_840, 50), String::new(), logo(2_868_840)),
        "rocket" => ("Rocket League", steam(252_950, 60), String::new(), logo(252_950)),
        "rivals" => ("Marvel Rivals", steam(2_767_030, 62), String::new(), logo(2_767_030)),
        _ => ("Fortnite", format!("hd:0:0:0:{FORTNITE}"), String::new(), String::new()),
    };
    WelcomeData { show: true, splash: ss(splash), icon: ss(icon), logo: ss(logo), name: ss(name), color: light(), ..Default::default() }
}

pub fn points(p: i64) -> String {
    if p >= 1_000_000 {
        crate::lang::dec(format!("{:.1}M points", p as f64 / 1e6))
    } else if p >= 1000 {
        format!("{}k points", p / 1000)
    } else {
        format!("{p} points")
    }
}

pub fn refresh(a: &App) {
    if !expected(a, "lol") {
        return;
    }
    let Some(s) = a.self_.clone() else { return };
    spawn(async move {
        let (dd, ranks, mastery) = tokio::join!(ddragon(), ranked(&s.puuid), crate::net::get("/lol-champion-mastery/v1/local-player/champion-mastery"));
        let Ok(dd) = dd else { return };
        let top = mastery.ok().and_then(|v| v.as_array().and_then(|l| l.iter().max_by_key(|m| m["championPoints"].as_i64().unwrap_or(0)).map(|m| (m["championId"].as_i64().unwrap_or(0), m["championPoints"].as_i64().unwrap_or(0)))));
        let top = match top {
            Some(t) => Some(t),
            None => {
                let games = history(&s.puuid, 20).await.unwrap_or_default();
                let mut count: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
                for g in &games {
                    *count.entry(g.me().champion_id).or_default() += 1;
                }
                count.into_iter().max_by_key(|x| x.1).map(|(id, _)| (id, 0))
            }
        };
        let champ = top.and_then(|(id, p)| dd.champs.get(&id).map(|c| (c.clone(), p)));
        let ranks = ranks.unwrap_or_default();
        let q = ranks.get("RANKED_SOLO_5x5").filter(|q| has_rank(Some(q)));
        let data = WelcomeData {
            show: true,
            splash: ss(champ.as_ref().map(|(c, _)| img_splash(&c.id)).unwrap_or_default()),
            icon: ss(img_icon(&dd, s.profile_icon_id)),
            logo: ss(""),
            name: ss(&s.game_name),
            tag: ss(format!("#{}", s.tag_line)),
            ranked: true,
            emblem: ss(img_emblem(q.map_or("unranked", |q| q.tier.as_str()))),
            rank: ss(q.map(|q| format!("{} {}", title_tier(&q.tier), if tier_index(&q.tier) >= 7 { "" } else { q.division.as_str() }).trim().to_string()).unwrap_or_else(|| tr!("Non classé", "Unranked").into())),
            lp: ss(q.map(|q| format!("{} LP", q.league_points)).unwrap_or_default()),
            color: q.map(|q| tier_color(&q.tier)).unwrap_or(light()),
            ..Default::default()
        };
        let mut told = vec![];
        if let Some((c, p)) = &champ {
            told.push((c.name.clone(), if *p > 0 { points(*p) } else { tr!("le plus joué", "most played").into() }));
        }
        if let Some(q) = q.filter(|q| q.wins + q.losses > 0) {
            told.push((crate::text::pct0(q.wins as f64 / (q.wins + q.losses) as f64), tf!("de victoires, {} parties", "wins, {} games", q.wins + q.losses)));
        }
        on_ui(move |a| {
            if expected(a, "lol") {
                show(a, "lol", WelcomeData { facts: facts(told), ..data });
            }
        });
    });
}

fn festive(month: u32, day: u32) -> bool {
    month == 12 || (month == 1 && day < 7)
}

pub fn xmas_on() -> bool {
    use chrono::Datelike;
    let now = chrono::Local::now();
    festive(now.month(), now.day()) && crate::store::get("rw-xmas").as_deref() != Some("off")
}

pub fn action(a: &mut App, key: &str) -> bool {
    match key {
        "xmas-toggle" => {
            let on = !xmas_on();
            crate::store::set("rw-xmas", if on { "on".into() } else { "off".into() });
            a.data().set_xmas(xmas_on());
            a.toast(if xmas_on() { tr!("Thème de Noël activé", "Christmas theme on") } else if on { tr!("Le thème de Noël s'affiche du 1er décembre au 6 janvier", "The Christmas theme shows from December 1 to January 6") } else { tr!("Thème de Noël désactivé", "Christmas theme off") });
        }
        "welcome" => {
            open(a);
            a.reload();
        }
        "welcome-close" => close(a),
        "welcome-never" => {
            let mut s = crate::store::settings();
            s.welcome_screen = false;
            crate::store::save_settings(&s);
            close(a);
            a.toast(tr!("Écran de bienvenue désactivé. Tu peux le remettre dans les réglages.", "Welcome screen off. You can turn it back on in settings."));
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_screen_needs_no_network() {
        for g in ["lol", "valo", "tft"] {
            let w = first(g);
            assert!(w.show && !w.splash.is_empty() && !w.name.is_empty() && !w.ranked);
        }
    }

    #[test]
    fn kept_screen_comes_back() {
        let k = Kept { splash: "a".into(), figure: String::new(), icon: "i".into(), name: "Testeur".into(), tag: "#EUW".into(), ranked: true, emblem: "e".into(), rank: "Or 2".into(), lp: "40 RR".into(), color: 0xff112233, facts: vec![("53%".into(), "x".into())] };
        let back: Kept = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        assert_eq!((back.name, back.rank, back.color, back.facts.len()), ("Testeur".into(), "Or 2".into(), 0xff112233, 1));
    }

    #[test]
    fn christmas_ends_on_january_7() {
        assert_eq!([(11, 30), (12, 1), (1, 6), (1, 7), (2, 1)].map(|(m, d)| festive(m, d)), [false, true, true, false, false]);
    }

    #[test]
    fn mastery_points() {
        assert_eq!(points(147_320), "147k points");
        assert_eq!(points(950), "950 points");
        assert_eq!(points(1_250_000), "1,2M points");
    }

    #[test]
    fn scenes_are_large() {
        for g in ["cs2", "deadlock", "apex", "rivals", "fortnite", "dota", "rocket", "echecs", "tetrio", "spire", "pubg", "cod"] {
            let w = scene(g);
            assert!(w.splash.starts_with("hd:") && !w.icon.starts_with("cover:") && !w.name.is_empty());
        }
        assert!(scene("deadlock").logo.is_empty() && !scene("apex").logo.is_empty());
    }
}
