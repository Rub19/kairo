use serde_json::{json, Value};

const SITE: &str = "https://api.rivalstracker.com/api";
const RANKS: [&str; 7] = ["Bronze", "Argent", "Or", "Platine", "Diamant", "Grand maître", "Céleste"];

fn rank(n: i64) -> String {
    match n {
        1..=21 => format!("{} {}", RANKS[(n as usize - 1) / 3], ["III", "II", "I"][(n as usize - 1) % 3]),
        22 => "Éternité".into(),
        23.. => "One Above All".into(),
        _ => String::new(),
    }
}

fn heroes(v: &Value) -> Vec<Value> {
    v.as_object().into_iter().flatten().filter_map(|(id, h)| Some(json!({"hero_id": id.parse::<i64>().ok()?, "matches": h["matches"], "wins": h["win"], "kills": h["kills"], "deaths": h["deaths"], "assists": h["assists"], "mvp": h["mvp"]}))).collect()
}

fn view(v: &Value) -> Option<Value> {
    let info = v["player"]["info"].as_object()?;
    let open = |k: &str| v["visibility"][k] != false;
    let season = info.keys().filter(|k| k.strip_prefix("rank_game_").is_some_and(|n| n.len() == 7 && n[1..].starts_with("001") && number(n))).max_by_key(|k| k[14..].to_string());
    let now = season.map(|k| info[k].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_else(|| info[k].clone())).unwrap_or_default();
    let level = now["rank_game"]["level"].as_i64().unwrap_or(0);
    let list = |k: &str| if open("career_stats") { heroes(&v[k]) } else { vec![] };
    let (ranked, quick) = (list("heroes_ranked"), list("heroes_unranked"));
    let side = |k: &str, l: &[Value]| {
        let s = if open("overview") { &v["stats"] } else { &Value::Null };
        let mut out = s[k].as_object().cloned().unwrap_or_default();
        let n = |x: &Value| x.as_i64().unwrap_or(0);
        out.insert("total_matches".into(), n(&s[format!("{k}_matches")]).into());
        out.insert("total_wins".into(), n(&s[format!("{k}_matches_wins")]).into());
        out.insert("total_mvp".into(), if s[k].is_object() { l.iter().map(|h| n(&h["mvp"])).sum::<i64>() } else { 0 }.into());
        Value::Object(out)
    };
    let games: Vec<Value> = v["match_history"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|_| open("match_history"))
        .map(|m| {
            let p = &m["match_player"];
            json!({"match_time_stamp": m["match_time_stamp"], "game_mode_id": m["game_mode_id"], "match_duration": m["match_play_duration"], "player_performance": {"hero_id": p["player_hero"]["hero_id"], "kills": p["k"], "deaths": p["d"], "assists": p["a"], "is_win": p["is_win"] == 1}})
        })
        .collect();
    let level_of = info.get("level").map(|l| l.as_i64().or_else(|| l.as_str()?.parse().ok()).unwrap_or(0));
    Some(json!({
        "isPrivate": !open("overview"),
        "player": {"name": info.get("name"), "level": level_of, "rank": {"rank": if open("overview") { rank(level) } else { String::new() }}},
        "overall_stats": {"ranked": side("ranked", &ranked), "unranked": side("unranked", &quick)},
        "heroes_ranked": ranked,
        "heroes_unranked": quick,
        "match_history": games,
    }))
}

fn pick(found: &Value, name: &str) -> Option<String> {
    let all = || found.as_array().into_iter().flatten();
    let same = |p: &&Value| p["name"].as_str().is_some_and(|n| n.to_lowercase() == name.to_lowercase());
    let hit = all().find(|p| p["name"] == name).or_else(|| all().find(same))?;
    hit["aid"].as_str().map(String::from).or_else(|| hit["aid"].as_i64().map(|n| n.to_string())).filter(|n| number(n))
}

fn number(s: &str) -> bool {
    (6..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

async fn answer(req: reqwest::RequestBuilder) -> Result<Value, String> {
    let r = req.send().await.map_err(|_| "réseau".to_string())?;
    if !r.status().is_success() {
        return Err(if r.status() == 400 { "502".into() } else { r.status().as_u16().to_string() });
    }
    r.json().await.map_err(|_| "format".into())
}

pub async fn load(name: &str) -> Result<Value, String> {
    let web = crate::jeux_stats::client();
    let id = if number(name) {
        name.to_string()
    } else {
        let found = answer(web.post(format!("{SITE}/find-player")).json(&json!({"name": name}))).await?;
        pick(&found, name).ok_or("404")?
    };
    view(&answer(web.get(format!("{SITE}/player/{id}"))).await?).ok_or_else(|| "404".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_looks_like_the_relay_one() {
        let v = json!({"player": {"info": {"name": "J", "level": "65", "rank_game_2001022": "{\"rank_game\":{\"level\":2}}", "rank_game_2001023": "{\"rank_game\":{\"level\":8}}", "rank_game_season": "{}"}},
            "visibility": {"overview": true}, "stats": {"ranked_matches": 4, "ranked_matches_wins": 3, "ranked": {"total_kills": 9}},
            "heroes_ranked": {"1018": {"matches": 4, "win": 3, "kills": 9, "deaths": 1, "assists": 2, "mvp": 2}},
            "match_history": [{"match_time_stamp": 5, "game_mode_id": 2, "match_play_duration": 60.5, "match_player": {"k": 1, "d": 2, "a": 3, "is_win": 1, "player_hero": {"hero_id": 1018}}}]});
        let o = view(&v).unwrap();
        assert_eq!((o["player"]["rank"]["rank"].as_str(), o["player"]["level"].as_i64()), (Some("Or II"), Some(65)));
        assert_eq!((o["overall_stats"]["ranked"]["total_matches"].as_i64(), o["overall_stats"]["ranked"]["total_mvp"].as_i64(), o["overall_stats"]["ranked"]["total_kills"].as_i64()), (Some(4), Some(2), Some(9)));
        assert_eq!((o["heroes_ranked"][0]["hero_id"].as_i64(), o["match_history"][0]["player_performance"]["is_win"].as_bool()), (Some(1018), Some(true)));
        let mut hidden = v.clone();
        hidden["visibility"] = json!({"overview": false, "career_stats": false, "match_history": false});
        let h = view(&hidden).unwrap();
        assert!(h["isPrivate"] == true && h["heroes_ranked"].as_array().unwrap().is_empty() && h["match_history"].as_array().unwrap().is_empty());
        assert!(view(&json!({})).is_none());
    }

    #[test]
    #[ignore]
    fn the_real_site_answers() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let v = rt.block_on(load("Shroud")).unwrap();
        assert_eq!(v["player"]["name"], "Shroud");
        assert!(v["player"]["level"].as_i64().unwrap() > 1);
        assert_eq!(rt.block_on(load("zzqqxx12zz")).unwrap_err(), "404");
    }

    #[test]
    fn the_exact_name_wins() {
        let l = json!([{"aid": "111111", "name": "shroud"}, {"aid": "222222", "name": "Shroud"}, {"aid": "333333", "name": "Shroud_2"}]);
        assert_eq!((pick(&l, "Shroud").as_deref(), pick(&l, "SHROUD").as_deref(), pick(&l, "Shrou")), (Some("222222"), Some("111111"), None));
        assert_eq!((rank(1).as_str(), rank(21).as_str(), rank(22).as_str(), rank(0).as_str()), ("Bronze III", "Céleste I", "Éternité", ""));
    }
}
