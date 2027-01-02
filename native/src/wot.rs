use crate::text::{d1, fr, pct1};
use crate::{good, ms, ss, stat, GsData, GsGame, GsLine, GsList};
use serde_json::Value;

pub fn valid(name: &str) -> bool {
    let n = name.chars().count();
    (3..=24).contains(&n) && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn kind(t: &str) -> &'static str {
    match t {
        "heavyTank" => tr!("Lourd", "Heavy"),
        "mediumTank" => tr!("Moyen", "Medium"),
        "lightTank" => tr!("Léger", "Light"),
        "AT-SPG" => tr!("Chasseur", "TD"),
        "SPG" => tr!("Artillerie", "SPG"),
        _ => "",
    }
}

pub fn stats(out: &mut GsData, v: &Value) {
    if !v["name"].is_string() {
        return;
    }
    out.name = ss(text(&v["name"]));
    out.note = ss(tr!("Données officielles Wargaming, lues par le relais Kairo.", "Official Wargaming data, read through the Kairo relay."));
    let battles = num(&v["battles"]);
    if battles < 1.0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune bataille trouvée", "No battles found")), ss(tr!("Joue une partie puis réessaie.", "Play a game then try again.")));
        return;
    }
    let (wins, frags, dmg, surv) = (num(&v["wins"]), num(&v["frags"]), num(&v["damage"]), num(&v["survived"]));
    let wr = wins / battles;
    let avg_dmg = dmg / battles;
    let kd = frags / (battles - surv).max(1.0);
    out.sub = ss(tf!("{} batailles", "{} battles", fr(battles as i64)));
    out.rank = ss(tf!("Note {}", "Rating {}", fr(num(&v["rating"]) as i64)));
    out.rank_sub = ss(text(&v["region"]).to_uppercase());
    out.big = stat(pct1(wr), tr!("de victoires", "win rate"), good(wr >= 0.5));
    out.score = crate::score::badge(&[wr * 100.0, crate::score::part(avg_dmg, 1200.0), crate::score::part(kd, 1.0), crate::score::part(surv / battles, 0.3)]);
    out.stats = ms(vec![
        stat(fr(avg_dmg.round() as i64), tr!("Dégâts moyens", "Average damage"), 0),
        stat(d1(kd), "K/D", good(kd >= 1.0)),
        stat(pct1(surv / battles), tr!("Survie", "Survival"), 0),
        stat(fr(num(&v["xp"]).round() as i64), tr!("XP moyenne", "Average XP"), 0),
    ]);
    let line = |title: &str, value: String| GsLine { title: ss(title), value: ss(value), ..Default::default() };
    out.right = ms(vec![GsList {
        title: ss(tr!("Tes records", "Your records")),
        note: ss(""),
        lines: ms(vec![
            line(tr!("Dégâts max", "Max damage"), fr(num(&v["maxDamage"]) as i64)),
            line(tr!("Détruits max", "Max kills"), fr(num(&v["maxFrags"]) as i64)),
            line(tr!("XP max", "Max XP"), fr(num(&v["maxXp"]) as i64)),
            line(tr!("Précision", "Hit rate"), pct1(num(&v["hits"]) / 100.0)),
        ]),
    }]);
    out.games_title = ss(tr!("Tes chars", "Your tanks"));
    out.games = ms(v["tanks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let b = num(&t["battles"]);
            let w = num(&t["wins"]);
            let twr = if b > 0.0 { w / b } else { 0.0 };
            let mark = num(&t["mark"]) as i64;
            let k = kind(text(&t["type"]));
            let sub = if k.is_empty() { tf!("Rang {}", "Tier {}", num(&t["tier"]) as i64) } else { tf!("Rang {}, {k}", "Tier {}, {k}", num(&t["tier"]) as i64) };
            GsGame {
                title: ss(text(&t["name"])),
                sub: ss(sub),
                kda: ss(tf!("{} batailles", "{} battles", fr(b as i64))),
                kd: ss(if mark >= 4 { tr!("Maître artilleur", "Ace Tanker").into() } else if mark > 0 { tf!("Classe {}", "Class {}", 4 - mark) } else { String::new() }),
                score: ss(pct1(twr)),
                result: if twr >= 0.52 { 1 } else if twr < 0.47 { 2 } else { 0 },
                result_text: ss(tr!("victoires", "wins")),
                ..Default::default()
            }
        })
        .collect());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    #[test]
    fn builds_player_and_tanks() {
        let mut out = GsData::default();
        let v = json!({"name": "Tanker", "region": "eu", "rating": 6420, "battles": 100, "wins": 54, "frags": 110, "damage": 150000, "survived": 38, "xp": 620, "maxXp": 1900, "maxFrags": 6, "maxDamage": 4200, "hits": 71, "tanks": [{"name": "IS-7", "tier": 10, "type": "heavyTank", "battles": 50, "wins": 29, "mark": 4}]});
        stats(&mut out, &v);
        assert_eq!((out.name.as_str(), out.big.value.as_str(), out.games.row_count()), ("Tanker", "54,0%", 1));
        assert!((1..=100).contains(&out.score.score.parse::<i64>().unwrap()));
        assert_eq!(out.games.row_data(0).unwrap().title.as_str(), "IS-7");
        assert!(valid("Rub_19") && !valid("ab") && !valid("a/b"));
    }
}
