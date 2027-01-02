use crate::text::fr;
use crate::{ms, ss, stat, GsData, GsGame, GsLine, GsList};
use serde_json::Value;

pub enum Target {
    Wow(String, String),
    Sc2(String, String),
    D3(String),
    Hs(String),
}

pub fn parse_target(input: &str) -> Option<Target> {
    let clean = input.trim();
    if let Some(rest) = clean.strip_prefix("hs:").or_else(|| clean.strip_prefix("HS:")) {
        let q = rest.trim();
        if q.len() >= 2 && q.len() <= 32 {
            return Some(Target::Hs(q.into()));
        }
        return None;
    }
    if let Some(rest) = clean.strip_prefix("sc2:").or_else(|| clean.strip_prefix("SC2:")) {
        let (realm, id) = rest.split_once(':').or_else(|| rest.split_once('-'))?;
        let (r, i) = (realm.trim(), id.trim());
        if r.chars().all(|c| c.is_ascii_digit()) && !r.is_empty() && i.chars().all(|c| c.is_ascii_digit()) && !i.is_empty() {
            return Some(Target::Sc2(r.into(), i.into()));
        }
        return None;
    }
    if let Some(rest) = clean.strip_prefix("d3:").or_else(|| clean.strip_prefix("D3:")) {
        let tag = rest.trim().replace('#', "-");
        if tag.contains('-') && tag.len() >= 4 && tag.chars().all(|c| c.is_alphanumeric() || c == '-') {
            return Some(Target::D3(tag));
        }
        return None;
    }
    let (realm, name) = clean.rsplit_once('/').or_else(|| clean.rsplit_once('-'))?;
    let r = realm.trim().to_lowercase().replace(['\'', '’'], "").split_whitespace().collect::<Vec<_>>().join("-");
    let n = name.trim().to_lowercase();
    if r.len() < 2 || n.len() < 2 || !r.chars().all(|c| c.is_alphanumeric() || c == '-') || !n.chars().all(|c| c.is_alphanumeric() || c == '\'') {
        return None;
    }
    Some(Target::Wow(r, n))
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
    let line = |title: &str, value: String| GsLine { title: ss(title), value: ss(value), ..Default::default() };
    match text(&v["game"]) {
        "sc2" => {
            out.note = ss(tr!("Données officielles Battle.net (StarCraft II), lues par le relais Kairo.", "Official Battle.net data (StarCraft II), read through the Kairo relay."));
            out.sub = ss(tf!("StarCraft II, {}", "StarCraft II, {}", text(&v["region"]).to_uppercase()));
            out.rank = ss(if text(&v["bestSolo"]).is_empty() { tr!("Non classé", "Unranked").into() } else { text(&v["bestSolo"]).to_string() });
            out.rank_sub = ss(text(&v["bestTeam"]));
            out.big = stat(fr(num(&v["careerGames"]) as i64), tr!("Parties jouées", "Career games"), 0);
            out.stats = ms(vec![
                stat(fr(num(&v["terranWins"]) as i64), "Terran", 0),
                stat(fr(num(&v["zergWins"]) as i64), "Zerg", 0),
                stat(fr(num(&v["protossWins"]) as i64), "Protoss", 0),
                stat(fr(num(&v["seasonGames"]) as i64), tr!("Saison", "Season"), 0),
            ]);
            out.right = ms(vec![GsList { title: ss("StarCraft II"), note: ss(""), lines: ms(vec![line(tr!("Meilleur 1v1", "Best 1v1"), if text(&v["bestSolo"]).is_empty() { "–".into() } else { text(&v["bestSolo"]).into() }), line(tr!("Niveau Swarm", "Swarm level"), fr(num(&v["achievementPoints"]) as i64))]) }]);
        }
        "hs" => {
            out.note = ss(tr!("Données officielles Battle.net (Hearthstone), lues par le relais Kairo.", "Official Battle.net data (Hearthstone), read through the Kairo relay."));
            out.sub = ss(tf!("Hearthstone, {}", "Hearthstone, {}", text(&v["region"]).to_uppercase()));
            out.rank = ss(crate::jeux_stats::count(num(&v["count"]), tr!("résultat", "result")));
            out.games_title = ss(tr!("Cartes trouvées", "Cards found"));
            out.games = ms(v["cards"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let atk = c["attack"].as_i64().map(|a| format!("{a}/")).unwrap_or_default();
                    let hp = c["health"].as_i64().map(|h| h.to_string()).unwrap_or_default();
                    GsGame {
                        title: ss(text(&c["name"])),
                        sub: ss(text(&c["text"])),
                        kda: ss(tf!("{} mana", "{} mana", num(&c["cost"]) as i64)),
                        kd: ss(if !atk.is_empty() || !hp.is_empty() { format!("{atk}{hp}") } else { String::new() }),
                        ..Default::default()
                    }
                })
                .collect());
        }
        "d3" => {
            out.note = ss(tr!("Données officielles Battle.net (Diablo III), lues par le relais Kairo.", "Official Battle.net data (Diablo III), read through the Kairo relay."));
            out.sub = ss(format!("Diablo III, {}", text(&v["region"]).to_uppercase()));
            out.rank = ss(tf!("Parangon {}", "Paragon {}", fr(num(&v["paragon"]) as i64)));
            out.rank_sub = ss(text(&v["guild"]));
            out.big = stat(fr(num(&v["monstersKilled"]) as i64), tr!("Monstres éliminés", "Monsters killed"), 0);
            out.stats = ms(vec![
                stat(fr(num(&v["paragon"]) as i64), tr!("Parangon", "Paragon"), 0),
                stat(fr(num(&v["paragonSeason"]) as i64), tr!("Saison", "Season"), 0),
                stat(fr(num(&v["paragonHardcore"]) as i64), "Hardcore", 0),
                stat(fr(num(&v["elitesKilled"]) as i64), tr!("Élites", "Elites"), 0),
            ]);
            out.games_title = ss(tr!("Tes héros", "Your heroes"));
            out.games = ms(v["heroes"].as_array().into_iter().flatten().map(|h| GsGame { title: ss(text(&h["name"])), sub: ss(text(&h["class"])), kda: ss(tf!("Niv. {}", "Lv. {}", num(&h["level"]) as i64)), kd: ss(tf!("Par. {}", "Par. {}", fr(num(&h["paragon"]) as i64))), result_text: ss(if h["hardcore"] == true { "HC" } else if h["seasonal"] == true { tr!("Saison", "Season") } else { "" }), ..Default::default() }).collect());
        }
        _ => {
            out.note = ss(tr!("Données officielles Battle.net (World of Warcraft), lues par le relais Kairo.", "Official Battle.net data (World of Warcraft), read through the Kairo relay."));
            out.sub = ss(format!("{}, {}", text(&v["realm"]), text(&v["region"]).to_uppercase()));
            out.rank = ss(tf!("Niv. {}", "Lv. {}", num(&v["level"]) as i64));
            out.rank_sub = ss(text(&v["guild"]));
            out.big = stat(fr(num(&v["itemLevel"]) as i64), tr!("Niveau d'objet", "Item level"), 0);
            out.stats = ms(vec![
                stat(text(&v["class"]), tr!("Classe", "Class"), 0),
                stat(text(&v["spec"]), tr!("Spécialisation", "Spec"), 0),
                stat(text(&v["race"]), tr!("Race", "Race"), 0),
                stat(text(&v["faction"]), "Faction", 0),
            ]);
            let mut left = vec![];
            let runs: Vec<GsLine> = v["runs"].as_array().into_iter().flatten().map(|r| {
                let s = num(&r["seconds"]) as i64;
                GsLine { title: ss(text(&r["name"])), sub: ss(format!("{}:{:02}", s / 60, s % 60)), value: ss(format!("+{}", num(&r["level"]) as i64)), note: ss(if r["timed"] == true { tr!("Dans les temps", "In time") } else { tr!("Hors délai", "Over time") }), ..Default::default() }
            }).collect();
            if !runs.is_empty() {
                left.push(GsList { title: ss(tr!("Tes clés de la semaine", "Your keys this week")), note: ss(""), lines: ms(runs) });
            }
            let raid: Vec<GsLine> = v["raid"]["modes"].as_array().into_iter().flatten().filter(|m| num(&m["total"]) > 0.0).map(|m| {
                let (d, t) = (num(&m["done"]), num(&m["total"]));
                GsLine { title: ss(text(&m["name"])), value: ss(format!("{}/{}", d as i64, t as i64)), bar: (d / t) as f32, ..Default::default() }
            }).collect();
            if !raid.is_empty() {
                left.push(GsList { title: ss(text(&v["raid"]["name"])), note: ss(tr!("Boss vaincus dans ton dernier raid.", "Bosses defeated in your latest raid.")), lines: ms(raid) });
            }
            out.left = ms(left);
            out.games_title = ss(tr!("Ton équipement", "Your gear"));
            out.games = ms(v["gear"].as_array().into_iter().flatten().map(|i| GsGame { title: ss(text(&i["name"])), sub: ss(text(&i["slot"])), kda: ss(tf!("Niv. {}", "Lv. {}", num(&i["level"]) as i64)), ..Default::default() }).collect());
            out.right = ms(vec![GsList {
                title: ss(tr!("Fiche personnage", "Character sheet")),
                note: ss(""),
                lines: ms((num(&v["mythic"]) > 0.0).then(|| line(tr!("Cote Mythique+", "Mythic+ rating"), fr(num(&v["mythic"]) as i64))).into_iter().chain([
                    line(tr!("Points de hauts faits", "Achievement points"), fr(num(&v["achievementPoints"]) as i64)),
                    line(tr!("Royaume", "Realm"), text(&v["realm"]).into()),
                ]).chain((!text(&v["guild"]).is_empty()).then(|| line(tr!("Guilde", "Guild"), text(&v["guild"]).into()))).collect()),
            }]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_wow_sc2_and_d3() {
        assert!(matches!(parse_target("Hyjal-Thrall"), Some(Target::Wow(r, n)) if r == "hyjal" && n == "thrall"));
        assert!(matches!(parse_target("sc2:1:12345"), Some(Target::Sc2(r, i)) if r == "1" && i == "12345"));
        assert!(matches!(parse_target("d3:Hero#1234"), Some(Target::D3(t)) if t == "Hero-1234"));
        assert!(matches!(parse_target("hs:Fireball"), Some(Target::Hs(q)) if q == "Fireball"));
        assert!(matches!(parse_target("Tarren Mill-Asmon"), Some(Target::Wow(r, n)) if r == "tarren-mill" && n == "asmon"));
        assert!(matches!(parse_target("Kael'thas - Jaina"), Some(Target::Wow(r, n)) if r == "kaelthas" && n == "jaina"));
        assert!(parse_target("seul").is_none());
        let mut out = GsData::default();
        stats(&mut out, &json!({"game": "wow", "name": "Thrall", "realm": "Hyjal", "region": "eu", "level": 80, "itemLevel": 635, "faction": "Horde", "race": "Orc", "class": "Chaman", "spec": "Amélioration", "guild": "Horde", "achievementPoints": 12000}));
        assert_eq!((out.name.as_str(), out.big.value.as_str(), out.rank.as_str()), ("Thrall", "635", "Niv. 80"));
        let mut sc = GsData::default();
        stats(&mut sc, &json!({"game": "sc2", "name": "Serral", "region": "eu", "careerGames": 4000, "bestSolo": "GRANDMASTER"}));
        assert_eq!((sc.name.as_str(), sc.rank.as_str()), ("Serral", "GRANDMASTER"));
        let mut d3 = GsData::default();
        stats(&mut d3, &json!({"game": "d3", "name": "Hero#1234", "region": "eu", "paragon": 850, "monstersKilled": 50000}));
        assert_eq!((d3.name.as_str(), d3.rank.as_str()), ("Hero#1234", "Parangon 850"));
    }

    #[test]
    fn shows_keys_raid_and_gear() {
        use slint::Model;
        let mut out = GsData::default();
        stats(&mut out, &json!({"game": "wow", "name": "a", "mythic": 2500, "runs": [{"name": "Donjon", "level": 12, "seconds": 1805, "timed": true}], "raid": {"name": "Raid", "modes": [{"name": "Héroïque", "done": 4, "total": 8}]}, "gear": [{"slot": "Tête", "name": "Casque", "level": 640}]}));
        let keys = out.left.row_data(0).unwrap().lines.row_data(0).unwrap();
        assert_eq!((out.left.row_count(), out.games.row_count(), keys.sub.as_str(), keys.value.as_str()), (2, 1, "30:05", "+12"));
    }
}
