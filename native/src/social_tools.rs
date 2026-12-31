use std::collections::HashMap;

#[allow(dead_code)]
pub struct FriendRank {
    pub name: String,
    pub game: String,
    pub rank_score: i64,
    pub rank_label: String,
    pub wr: f64,
    pub streak: i32,
}

pub fn streak_badge(streak: i32) -> String {
    if streak >= 3 {
        format!("🔥 {streak}V")
    } else if streak <= -3 {
        format!("❄ {}D", -streak)
    } else {
        String::new()
    }
}

pub fn friends_leaderboard(mut list: Vec<FriendRank>, game: &str) -> Vec<FriendRank> {
    if !game.is_empty() {
        list.retain(|f| f.game.eq_ignore_ascii_case(game));
    }
    list.sort_by(|a, b| b.rank_score.cmp(&a.rank_score).then(b.wr.total_cmp(&a.wr)));
    list
}

pub fn encode_share_link(kind: &str, title: &str, payload: &str) -> String {
    use base64::Engine;
    let raw = format!("{kind}|{title}|{payload}");
    let compressed = miniz_oxide::deflate::compress_to_vec(raw.as_bytes(), 6);
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&compressed);
    format!("https://kairo.ethone.dev/s/{b64}")
}

pub fn decode_share_link(url: &str) -> Option<(String, String, String)> {
    use base64::Engine;
    let b64 = url.trim().strip_prefix("https://kairo.ethone.dev/s/")?;
    let compressed = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(b64).ok()?;
    let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(&compressed, 64 * 1024).ok()?;
    let raw = String::from_utf8(bytes).ok()?;
    let mut parts = raw.splitn(3, '|');
    Some((parts.next()?.into(), parts.next()?.into(), parts.next()?.into()))
}

pub fn cross_game_duos(records: &[(&str, &str, bool)]) -> Vec<(String, usize, usize, f64, Vec<String>)> {
    let mut map: HashMap<String, (usize, usize, Vec<String>)> = HashMap::new();
    for &(mate, game, won) in records {
        let e = map.entry(mate.to_string()).or_default();
        e.0 += 1;
        e.1 += usize::from(won);
        if !e.2.iter().any(|g| g == game) {
            e.2.push(game.to_string());
        }
    }
    let mut out: Vec<(String, usize, usize, f64, Vec<String>)> = map
        .into_iter()
        .filter(|(_, (n, _, _))| *n >= 2)
        .map(|(k, (n, w, gs))| (k, n, w, w as f64 / n as f64, gs))
        .collect();
    out.sort_by(|a, b| b.4.len().cmp(&a.4.len()).then(b.1.cmp(&a.1)).then(b.3.total_cmp(&a.3)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streak_leaderboard_share_and_duos() {
        assert_eq!(streak_badge(4), "🔥 4V");
        assert_eq!(streak_badge(-3), "❄ 3D");
        assert_eq!(streak_badge(2), "");
        let lb = friends_leaderboard(
            vec![
                FriendRank { name: "A".into(), game: "valo".into(), rank_score: 1200, rank_label: "Or 1".into(), wr: 0.5, streak: 3 },
                FriendRank { name: "B".into(), game: "valo".into(), rank_score: 1500, rank_label: "Plat 1".into(), wr: 0.6, streak: -4 },
                FriendRank { name: "C".into(), game: "lol".into(), rank_score: 2000, rank_label: "Diam".into(), wr: 0.55, streak: 0 },
            ],
            "valo",
        );
        assert_eq!(lb.len(), 2);
        assert_eq!(lb[0].name, "B");
        let link = encode_share_link("lineup", "Sova Ascent A", "pos=12,44;pow=2");
        assert!(link.starts_with("https://kairo.ethone.dev/s/"));
        assert_eq!(decode_share_link(&link), Some(("lineup".into(), "Sova Ascent A".into(), "pos=12,44;pow=2".into())));
        let duos = cross_game_duos(&[("Max", "lol", true), ("Max", "valo", true), ("Lea", "lol", false), ("Lea", "lol", true)]);
        assert_eq!(duos[0].0, "Max");
        assert_eq!(duos[0].4.len(), 2);
    }
}
