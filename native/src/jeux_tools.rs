use std::collections::HashMap;

pub fn cs2_vac_alert(banned_recent: usize, names: &[String]) -> Option<String> {
    if banned_recent == 0 {
        return None;
    }
    let sample = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    Some(if sample.is_empty() {
        tf!("{banned_recent} joueur(s) croisé(s) récemment banni(s) VAC/jeu.", "{banned_recent} recently met player(s) VAC/game banned.")
    } else {
        tf!("Alerte ban : {banned_recent} joueur(s) ({sample}).", "Ban alert: {banned_recent} player(s) ({sample}).")
    })
}

pub fn cs2_heatmap_and_eco(points: &[(f32, f32)], eco_results: &[bool]) -> ([[u32; 8]; 8], f64) {
    let mut grid = [[0u32; 8]; 8];
    for &(x, y) in points {
        let cx = ((x.clamp(0.0, 0.999)) * 8.0) as usize;
        let cy = ((y.clamp(0.0, 0.999)) * 8.0) as usize;
        grid[cy][cx] += 1;
    }
    let eco_wr = if eco_results.is_empty() { 0.0 } else { eco_results.iter().filter(|w| **w).count() as f64 / eco_results.len() as f64 };
    (grid, eco_wr)
}

pub fn fortnite_wishlist_hits(shop_items: &[String], wish_items: &[String]) -> Vec<String> {
    shop_items.iter().filter(|s| wish_items.iter().any(|w| w.eq_ignore_ascii_case(s))).cloned().collect()
}

pub fn fortnite_season_delta(prev: (f64, f64, u32), now: (f64, f64, u32)) -> (f64, f64, i64) {
    (now.0 - prev.0, now.1 - prev.1, now.2 as i64 - prev.2 as i64)
}

pub fn apex_rotation_banner(map: &str, mins_left: u32, next_map: &str, craft_item: &str) -> String {
    if craft_item.is_empty() {
        tf!("{map} ({mins_left} min) → {next_map}", "{map} ({mins_left}m) → {next_map}")
    } else {
        tf!("{map} ({mins_left} min) → {next_map} · Craft : {craft_item}", "{map} ({mins_left}m) → {next_map} · Craft: {craft_item}")
    }
}

pub fn pubg_survival_by_map(games: &[(String, f64, f64, bool)]) -> Vec<(String, f64, f64, f64)> {
    let mut map: HashMap<String, (f64, f64, usize, usize)> = HashMap::new();
    for (m, dist, dmg, top10) in games {
        let e = map.entry(m.clone()).or_default();
        e.0 += dist;
        e.1 += dmg;
        e.2 += usize::from(*top10);
        e.3 += 1;
    }
    let mut out: Vec<(String, f64, f64, f64)> = map.into_iter().map(|(k, (d, dm, t, n))| (k, d / n as f64, dm / n as f64, t as f64 / n as f64)).collect();
    out.sort_by(|a, b| b.3.total_cmp(&a.3));
    out
}

pub fn dota_item_timing_diff(item: &str, your_min: f64) -> Option<f64> {
    let avg = match item.to_lowercase().as_str() {
        "blink" | "blink dagger" => 12.5,
        "bkb" | "black king bar" => 19.5,
        "radiance" => 17.5,
        "manta" | "manta style" => 19.0,
        "aghanim" | "aghs" => 22.0,
        "battlefury" | "battle fury" => 14.5,
        _ => return None,
    };
    Some(your_min - avg)
}

pub fn rl_mmr_to_next(mmr: i64, next_threshold: i64, avg_gain: i64) -> (i64, usize) {
    let gap = (next_threshold - mmr).max(0);
    let wins = if gap == 0 || avg_gain <= 0 { 0 } else { (gap as usize).div_ceil(avg_gain as usize) };
    (gap, wins)
}

pub fn cod_random_class(seed: u64) -> (&'static str, &'static str, &'static str, &'static str) {
    let primary = ["XM4", "AK-74", "Krig C", "Jackal PDW", "C9", "Saug", "LW3A1 Frostline", "ASG-89"];
    let secondary = ["9mm PM", "Grekhova", "GS45", "Stryder .22"];
    let tactical = ["Flash", "Fumigène", "Stim", "Paralysante"];
    let lethal = ["Semtex", "Frag", "Couteau de lancer", "C4"];
    let p = primary[(seed as usize) % primary.len()];
    let s = secondary[((seed >> 4) as usize) % secondary.len()];
    let t = tactical[((seed >> 8) as usize) % tactical.len()];
    let l = lethal[((seed >> 12) as usize) % lethal.len()];
    (p, s, t, l)
}

pub fn encode_cod_loadout(primary: &str, secondary: &str, tactical: &str, lethal: &str) -> String {
    use base64::Engine;
    let raw = format!("{primary}|{secondary}|{tactical}|{lethal}");
    format!("KAIRO-COD-{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw.as_bytes()))
}

pub fn decode_cod_loadout(code: &str) -> Option<(String, String, String, String)> {
    use base64::Engine;
    let body = code.trim().strip_prefix("KAIRO-COD-")?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).ok()?;
    let txt = String::from_utf8(bytes).ok()?;
    let parts: Vec<&str> = txt.split('|').collect();
    if parts.len() != 4 {
        return None;
    }
    Some((parts[0].into(), parts[1].into(), parts[2].into(), parts[3].into()))
}

pub fn chess_opening_stats(games: &[(String, bool, bool)]) -> Vec<(String, f64, f64, usize)> {
    let mut map: HashMap<String, (usize, usize, usize, usize)> = HashMap::new();
    for (op, is_white, won) in games {
        let e = map.entry(op.clone()).or_default();
        if *is_white {
            e.0 += 1;
            e.1 += usize::from(*won);
        } else {
            e.2 += 1;
            e.3 += usize::from(*won);
        }
    }
    let mut out: Vec<(String, f64, f64, usize)> = map
        .into_iter()
        .map(|(k, (wn, ww, bn, bw))| (k, if wn > 0 { ww as f64 / wn as f64 } else { 0.0 }, if bn > 0 { bw as f64 / bn as f64 } else { 0.0 }, wn + bn))
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.3));
    out
}

pub fn weekly_progress_points(samples: &[(String, f64)]) -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    let mut prev: Option<f64> = None;
    for (label, v) in samples {
        let delta = prev.map(|p| v - p).unwrap_or(0.0);
        out.push((label.clone(), *v, delta));
        prev = Some(*v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs2_fn_apex_pubg_work() {
        assert!(cs2_vac_alert(2, &["X".into()]).unwrap().contains("2"));
        let (grid, eco) = cs2_heatmap_and_eco(&[(0.1, 0.2), (0.9, 0.9)], &[true, false, true]);
        assert_eq!(grid[1][0], 1);
        assert_eq!(grid[7][7], 1);
        assert!((eco - 0.666).abs() < 0.01);
        assert_eq!(fortnite_wishlist_hits(&["Aura".into(), "Peely".into()], &["aura".into()]), vec!["Aura"]);
        let (dkd, dwr, dbp) = fortnite_season_delta((2.0, 0.10, 50), (2.5, 0.15, 72));
        assert!((dkd - 0.5).abs() < 1e-6 && (dwr - 0.05).abs() < 1e-6 && dbp == 22);
        assert!(apex_rotation_banner("Olympus", 24, "Storm Point", "Flatline").contains("Flatline"));
        let s = pubg_survival_by_map(&[("Erangel".into(), 3200.0, 400.0, true), ("Erangel".into(), 2800.0, 200.0, false)]);
        assert_eq!(s[0].3, 0.5);
    }

    #[test]
    fn dota_rl_cod_chess_weekly_work() {
        assert_eq!(dota_item_timing_diff("BKB", 17.5), Some(-2.0));
        assert_eq!(rl_mmr_to_next(1180, 1215, 9), (35, 4));
        let (p, s, t, l) = cod_random_class(42);
        let code = encode_cod_loadout(p, s, t, l);
        assert_eq!(decode_cod_loadout(&code), Some((p.into(), s.into(), t.into(), l.into())));
        let ops = chess_opening_stats(&[("Sicilienne".into(), true, true), ("Sicilienne".into(), false, false)]);
        assert_eq!((ops[0].1, ops[0].2, ops[0].3), (1.0, 0.0, 2));
        let wp = weekly_progress_points(&[("Lun".into(), 100.0), ("Mar".into(), 125.0)]);
        assert_eq!(wp[1].2, 25.0);
    }
}
