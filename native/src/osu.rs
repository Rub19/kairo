use crate::text::{d1, fr, pct1};
use crate::{ms, ss, stat, GsData, GsGame, GsLine, GsList};
use serde_json::Value;

pub fn valid(name: &str) -> bool {
    let n = name.chars().count();
    (2..=32).contains(&n) && name.chars().all(|c| c.is_alphanumeric() || "_[] -".contains(c))
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn mode_name(m: &str) -> &'static str {
    match m {
        "taiko" => "taiko",
        "fruits" => "catch",
        "mania" => "mania",
        _ => "osu!",
    }
}

fn grade(s: &str) -> String {
    let word = match s {
        "XH" | "X" => "SS",
        "SH" => "S",
        "F" => tr!("raté", "failed"),
        x => x,
    };
    tf!("Note {word}", "Grade {word}")
}

pub fn stats(out: &mut GsData, v: &Value) {
    if !v["name"].is_string() {
        return;
    }
    out.name = ss(text(&v["name"]));
    out.avatar = ss(text(&v["avatar"]));
    out.note = ss(tr!("Données officielles osu!, lues par le relais Kairo.", "Official osu! data, read through the Kairo relay."));
    let pp = num(&v["pp"]);
    let rank = num(&v["rank"]) as i64;
    let crank = num(&v["countryRank"]) as i64;
    let hours = (num(&v["playTime"]) / 3600.0).round() as i64;
    out.sub = ss(tf!("{} · {} h de jeu · Niv. {}", "{} · {} h played · Lv. {}", mode_name(text(&v["mode"])), fr(hours), num(&v["level"]) as i64));
    if rank > 0 {
        out.rank = ss(format!("#{}", fr(rank)));
    }
    if crank > 0 {
        out.rank_sub = ss(format!("{} #{}", text(&v["country"]), fr(crank)));
    }
    out.big = stat(fr(pp.round() as i64), "PP", 0);
    if pp > 0.0 {
        out.score = crate::score::badge(&[((num(&v["accuracy"]) - 80.0) * 5.0).clamp(0.0, 100.0), crate::score::part(pp, 2500.0)]);
    }
    out.stats = ms(vec![
        stat(pct1(num(&v["accuracy"]) / 100.0), tr!("Précision", "Accuracy"), 0),
        stat(fr(num(&v["playCount"]) as i64), tr!("Parties", "Play count"), 0),
        stat(format!("{} h", fr(hours)), tr!("Temps de jeu", "Play time"), 0),
        stat(fr(num(&v["level"]) as i64), tr!("Niveau", "Level"), 0),
    ]);
    let map_row = |s: &Value| {
        let mods = s["mods"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("");
        let sub = if mods.is_empty() {
            format!("{} · {}★", text(&s["artist"]), d1(num(&s["stars"])))
        } else {
            format!("{} · {}★ · +{mods}", text(&s["artist"]), d1(num(&s["stars"])))
        };
        GsGame {
            title: ss(format!("{} [{}]", text(&s["title"]), text(&s["version"]))),
            sub: ss(sub),
            kda: ss(format!("{} pp", fr(num(&s["pp"]).round() as i64))),
            kd: ss(pct1(num(&s["acc"]) / 100.0)),
            result: if ["XH", "X", "SH", "S"].contains(&text(&s["rank"])) { 1 } else if text(&s["rank"]) == "F" { 2 } else { 0 },
            result_text: ss(grade(text(&s["rank"]))),
            ..Default::default()
        }
    };
    out.games = ms(v["best"].as_array().into_iter().flatten().map(map_row).collect());
    let recent: Vec<GsLine> = v["recent"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| GsLine {
            title: ss(text(&s["title"])),
            sub: ss(format!("{} · {}", text(&s["version"]), pct1(num(&s["acc"]) / 100.0))),
            value: ss(format!("{} pp", fr(num(&s["pp"]).round() as i64))),
            note: ss(grade(text(&s["rank"]))),
            ..Default::default()
        })
        .collect();
    if !recent.is_empty() {
        out.right = ms(vec![GsList { title: ss(tr!("Scores récents", "Recent plays")), note: ss(""), lines: ms(recent) }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    #[test]
    fn builds_player_and_best_plays() {
        let mut out = GsData::default();
        let v = json!({"name": "peppy", "country": "AU", "mode": "osu", "pp": 12000, "rank": 5, "countryRank": 1, "accuracy": 99.1, "playCount": 50000, "playTime": 360000, "level": 102, "best": [{"title": "Freedom Dive", "artist": "xi", "version": "Four Dimensions", "stars": 7.5, "pp": 800, "acc": 99.83, "rank": "SH", "mods": ["HD"]}], "recent": [{"title": "Harumachi", "version": "Insane", "pp": 300, "acc": 98.2, "rank": "S"}]});
        stats(&mut out, &v);
        assert!((1..=100).contains(&out.score.score.parse::<i64>().unwrap()));
        assert_eq!((out.name.as_str(), out.rank.as_str(), out.games.row_count(), out.right.row_count()), ("peppy", "#5", 1, 1));
        assert!(valid("Rub 19") && !valid("a") && !valid("a/b"));
    }
}
