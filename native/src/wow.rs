use crate::text::fr;
use crate::{ms, ss, stat, GsData, GsLine, GsList};
use serde_json::Value;

pub fn split_target(input: &str) -> Option<(String, String)> {
    let clean = input.trim();
    let (realm, name) = clean.split_once('-').or_else(|| clean.split_once('/'))?;
    let (r, n) = (realm.trim().to_lowercase(), name.trim().to_lowercase());
    if r.len() < 2 || n.len() < 2 || !r.chars().all(|c| c.is_alphanumeric() || c == '\'' || c == '-') || !n.chars().all(|c| c.is_alphanumeric() || c == '\'') {
        return None;
    }
    Some((r, n))
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

pub fn stats(out: &mut GsData, v: &Value) {
    if !v["name"].is_string() {
        return;
    }
    out.name = ss(text(&v["name"]));
    out.note = ss(tr!("Données officielles Battle.net (World of Warcraft), lues par le relais Kairo.", "Official Battle.net data (World of Warcraft), read through the Kairo relay."));
    out.sub = ss(format!("{} · {}", text(&v["realm"]), text(&v["region"]).to_uppercase()));
    out.rank = ss(tf!("Niv. {}", "Lv. {}", num(&v["level"]) as i64));
    out.rank_sub = ss(text(&v["guild"]));
    out.big = stat(fr(num(&v["itemLevel"]) as i64), tr!("Niveau d'objet", "Item level"), 0);
    out.stats = ms(vec![
        stat(text(&v["class"]), tr!("Classe", "Class"), 0),
        stat(text(&v["spec"]), tr!("Spécialisation", "Spec"), 0),
        stat(text(&v["race"]), tr!("Race", "Race"), 0),
        stat(text(&v["faction"]), "Faction", 0),
    ]);
    let line = |title: &str, value: String| GsLine { title: ss(title), value: ss(value), ..Default::default() };
    out.right = ms(vec![GsList {
        title: ss(tr!("Fiche personnage", "Character sheet")),
        note: ss(""),
        lines: ms(vec![
            line(tr!("Points de hauts faits", "Achievement points"), fr(num(&v["achievementPoints"]) as i64)),
            line(tr!("Royaume", "Realm"), text(&v["realm"]).into()),
            line(tr!("Guilde", "Guild"), if text(&v["guild"]).is_empty() { "–".into() } else { text(&v["guild"]).into() }),
        ]),
    }]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_realm_and_character() {
        assert_eq!(split_target("Hyjal-Thrall"), Some(("hyjal".into(), "thrall".into())));
        assert_eq!(split_target("ysondre/Sylv"), Some(("ysondre".into(), "sylv".into())));
        assert!(split_target("seul").is_none());
        let mut out = GsData::default();
        stats(&mut out, &json!({"name": "Thrall", "realm": "Hyjal", "region": "eu", "level": 80, "itemLevel": 635, "faction": "Horde", "race": "Orc", "class": "Chaman", "spec": "Amélioration", "guild": "Horde", "achievementPoints": 12000}));
        assert_eq!((out.name.as_str(), out.big.value.as_str(), out.rank.as_str()), ("Thrall", "635", "Niv. 80"));
    }
}
