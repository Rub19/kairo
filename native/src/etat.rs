use crate::text::{ago, now_ms};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Seen {
    good: i64,
    bad: i64,
}

static SEEN: Mutex<BTreeMap<&'static str, Seen>> = Mutex::new(BTreeMap::new());

const NAMES: [(&str, &str); 16] = [
    ("op.gg", "OP.GG"),
    ("ddragon.leagueoflegends.com", "Riot Data Dragon"),
    ("communitydragon.org", "CommunityDragon"),
    ("valorant-api.com", "valorant-api.com"),
    ("kairo.ethone.dev", "kairo.ethone.dev"),
    ("api.github.com", "GitHub"),
    ("chess.com", "Chess.com"),
    ("lichess.org", "Lichess"),
    ("opendota.com", "OpenDota"),
    ("deadlock-api.com", "Deadlock API"),
    ("fortnite-api.com", "Fortnite-API"),
    ("mozambiquehe.re", "Apex Legends Status"),
    ("rivalstracker.com", "RivalsTracker"),
    ("steampowered.com", "Steam"),
    ("ch.tetr.io", "TETR.IO"),
    ("gamerpower.com", "GamerPower"),
];

fn name(url: &str) -> Option<&'static str> {
    let host = url.split_once("://")?.1.split(['/', '?', ':']).next()?;
    NAMES.iter().find(|n| host == n.0 || host.strip_suffix(n.0).is_some_and(|h| h.ends_with('.'))).map(|n| n.1)
}

fn put(s: &mut Seen, ok: bool, now: i64) {
    if ok {
        *s = Seen { good: now, bad: 0 };
    } else if s.bad == 0 {
        s.bad = now;
    }
}

pub fn note(url: &str, ok: bool) {
    if let (Some(n), Ok(mut l)) = (name(url), SEEN.lock()) {
        put(l.entry(n).or_default(), ok, now_ms());
    }
}

pub fn works(status: u16) -> bool {
    status < 500 && status != 429
}

fn say(l: &BTreeMap<&'static str, Seen>) -> String {
    let down: Vec<String> = l.iter().filter(|x| x.1.bad > 0).map(|(n, s)| tf!("{n} ne répond pas ({})", "{n} isn't answering ({})", ago(s.bad))).collect();
    if !down.is_empty() {
        return tf!("{}. Kairo garde les dernières données connues et réessaie tout seul.", "{}. Kairo keeps the latest known data and retries on its own.", down.join(", "));
    }
    match l.len() {
        0 => tr!("Aucun service contacté depuis l'ouverture.", "No service contacted since startup.").into(),
        1 => tr!("Le service contacté répond.", "The contacted service is answering.").into(),
        n => tf!("Les {n} services contactés répondent.", "All {n} contacted services are answering."),
    }
}

pub fn text() -> String {
    SEEN.lock().map(|l| say(&l)).unwrap_or_default()
}

pub async fn check() {
    let urls = ["https://ddragon.leagueoflegends.com/api/versions.json", "https://valorant-api.com/v1/version", "https://kairo.ethone.dev/", "https://mcp-api.op.gg/", "https://raw.communitydragon.org/latest/content-metadata.json"];
    let mut set = tokio::task::JoinSet::new();
    for u in urls {
        set.spawn(async move {
            let ok = crate::jeux_stats::client().get(u).timeout(std::time::Duration::from_secs(8)).send().await.is_ok_and(|r| works(r.status().as_u16()));
            note(u, ok);
        });
    }
    while set.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_have_a_clear_name() {
        assert_eq!(name("https://mcp-api.op.gg/mcp"), Some("OP.GG"));
        assert_eq!(name("https://api.chess.com/pub/player/x?a=1"), Some("Chess.com"));
        assert_eq!((name("https://fauxop.gg/"), name("https://exemple.fr"), name("op.gg")), (None, None, None));
    }

    #[test]
    fn an_outage_keeps_its_start_and_ends_with_an_answer() {
        let mut s = Seen::default();
        put(&mut s, false, 10);
        put(&mut s, false, 20);
        assert_eq!(s.bad, 10);
        let mut l = BTreeMap::from([("OP.GG", s), ("Steam", Seen { good: 5, bad: 0 })]);
        assert!(say(&l).starts_with("OP.GG ne répond pas") && !say(&l).contains("Steam"));
        put(&mut s, true, 30);
        l.insert("OP.GG", s);
        assert_eq!(say(&l), "Les 2 services contactés répondent.");
        assert!(works(404) && !works(429) && !works(503));
    }
}
