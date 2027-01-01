use crate::valo_api::VD;
use crate::{ms, opt, ss, store, App, JeuxCard, JeuxData};

const KEY: &str = "rw-lineups";
const SITES: [(&str, &str); 3] = [("blitz", "Blitz"), ("lineups", "LineupsValorant"), ("strats", "Strats.gg")];

pub fn is(view: &str) -> bool {
    view == "v-lineups"
}

fn chosen() -> (String, String) {
    store::load(KEY).unwrap_or_default()
}

fn slug(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn link(site: &str, agent: &str, map: &str) -> String {
    let word = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '/').collect::<String>().replace('/', "%2F");
    match site {
        "lineups" => format!("https://lineupsvalorant.com/?agent={}&map={}", word(agent), word(map)),
        "strats" => format!("https://strats.gg/valorant/lineups?agent={}&map={}", slug(agent), slug(map)),
        _ => format!("https://blitz.gg/valorant/lineups/{}/{}", slug(agent), slug(map)),
    }
}

fn maps(d: &VD) -> Vec<String> {
    let mut l: Vec<String> = d.places.values().filter(|m| !m.sites.is_empty()).map(|m| m.name.clone()).collect();
    l.sort();
    l.dedup();
    l
}

pub fn page(a: &App, q: &str) -> JeuxData {
    let mut out = JeuxData { title: ss(tr!("Lineups", "Lineups")), ..Default::default() };
    let Some(d) = a.valo.d.as_ref() else {
        out.loading = a.valo.err.is_empty();
        out.error = ss(&a.valo.err);
        return out;
    };
    let all = maps(d);
    let (map, site) = chosen();
    let map = all.iter().find(|m| **m == map).or(all.first()).cloned().unwrap_or_default();
    let site = SITES.iter().find(|s| s.0 == site).unwrap_or(&SITES[0]);
    out.text = ss(tf!("Choisis une carte, puis clique un agent : ses lineups s'ouvrent sur {}, dans ton navigateur.", "Pick a map, then click an agent: their lineups open on {}, in your browser.", site.1));
    out.search = true;
    out.cats = ms(SITES.iter().map(|(k, l)| opt(format!("lineup-site:{k}"), l, *k == site.0)).collect());
    out.pick = ms(all.iter().map(|m| opt(format!("lineup-map:{m}"), m, *m == map)).collect());
    out.pick_label = ss(&map);
    out.actions = ms(vec![opt("go:v-fiches", tr!("Mes propres lineups", "My own lineups"), false)]);
    out.tall = true;
    let q = crate::text::fold(q.trim());
    let mut agents: Vec<_> = d.agents.values().filter(|x| crate::text::fold(&format!("{} {}", x.name, x.role)).contains(&q)).collect();
    agents.sort_by(|x, y| x.name.cmp(&y.name));
    agents.dedup_by(|x, y| x.name == y.name);
    out.cards = ms(agents
        .into_iter()
        .map(|x| JeuxCard { image: ss(if x.portrait.is_empty() { &x.icon } else { &x.portrait }), title: ss(&x.name), sub: ss(&x.role), color: slint::Color::from_argb_encoded(0xff262d44), route: ss(format!("#lineup/{}", x.name)), ..Default::default() })
        .collect());
    out.foot = ss(tr!("Kairo ne copie pas ces lineups : elles restent sur le site de leurs auteurs.", "Kairo doesn't copy these lineups: they stay on their authors' site."));
    out
}

pub fn action(a: &mut App, key: &str) -> bool {
    let (mut map, mut site) = chosen();
    if let Some(m) = key.strip_prefix("lineup-map:") {
        map = m.into();
    } else if let Some(s) = key.strip_prefix("lineup-site:") {
        site = s.into();
    } else if let Some(agent) = key.strip_prefix("lineup/") {
        let Some(d) = a.valo.d.as_ref() else { return true };
        let all = maps(d);
        let map = if all.contains(&map) { map } else { all.first().cloned().unwrap_or_default() };
        if crate::net::open_web(&link(&site, agent, &map)).is_err() {
            a.toast(tr!("Impossible d'ouvrir le lien", "Can't open the link"));
        }
        return true;
    } else {
        return false;
    }
    store::save(KEY, &(map, site));
    crate::page_jeux::render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_open_the_right_page() {
        assert_eq!(link("", "KAY/O", "Ascent"), "https://blitz.gg/valorant/lineups/kayo/ascent");
        assert_eq!(link("lineups", "KAY/O", "Ascent"), "https://lineupsvalorant.com/?agent=KAY%2FO&map=Ascent");
        assert_eq!(link("strats", "Sova", "Bind"), "https://strats.gg/valorant/lineups?agent=sova&map=bind");
        assert!(!link("lineups", "a\" & calc", "b c").contains([' ', '"']));
    }
}
