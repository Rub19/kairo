use std::collections::HashMap;

#[allow(dead_code)]
pub struct TimelineSummary {
    pub peak_lead: (u32, i64),
    pub worst_deficit: (u32, i64),
    pub objectives: Vec<(u32, String)>,
}

pub fn gold_timeline_summary(gold_by_min: &[(u32, i64)], events: &[(u32, String)]) -> TimelineSummary {
    let peak_lead = gold_by_min.iter().copied().max_by_key(|x| x.1).unwrap_or((0, 0));
    let worst_deficit = gold_by_min.iter().copied().min_by_key(|x| x.1).unwrap_or((0, 0));
    TimelineSummary { peak_lead, worst_deficit, objectives: events.to_vec() }
}

pub fn tier_benchmark(tier: &str) -> (f64, f64, f64, f64) {
    match tier.to_lowercase().as_str() {
        t if t.contains("chall") || t.contains("grand") => (8.4, 1.45, 780.0, 4.1),
        t if t.contains("master") || t.contains("maîtr") || t.contains("diam") => (7.8, 1.30, 710.0, 4.7),
        t if t.contains("emer") || t.contains("émer") || t.contains("plat") => (7.1, 1.15, 650.0, 5.2),
        t if t.contains("gold") || t.contains("or") => (6.5, 0.98, 590.0, 5.7),
        t if t.contains("silv") || t.contains("argent") => (5.9, 0.85, 540.0, 6.2),
        _ => (5.2, 0.72, 480.0, 6.8),
    }
}

pub fn champ_vs_rank(tier: &str, cs_min: f64, vision_min: f64, dmg_min: f64, deaths: f64) -> Vec<(&'static str, f64, f64, bool)> {
    let (b_cs, b_vis, b_dmg, b_d) = tier_benchmark(tier);
    vec![
        ("CS/min", cs_min, cs_min - b_cs, cs_min >= b_cs),
        ("Vision/min", vision_min, vision_min - b_vis, vision_min >= b_vis),
        ("Dégâts/min", dmg_min, dmg_min - b_dmg, dmg_min >= b_dmg),
        ("Morts", deaths, deaths - b_d, deaths <= b_d),
    ]
}

pub fn detect_tilt_fatigue(games: &[(usize, bool)]) -> Option<String> {
    let (mut early_w, mut early_n, mut late_w, mut late_n) = (0usize, 0usize, 0usize, 0usize);
    for &(idx_in_session, won) in games {
        if idx_in_session <= 3 {
            early_n += 1;
            early_w += usize::from(won);
        } else {
            late_n += 1;
            late_w += usize::from(won);
        }
    }
    if early_n < 3 || late_n < 3 {
        return None;
    }
    let e_wr = early_w as f64 / early_n as f64;
    let l_wr = late_w as f64 / late_n as f64;
    let drop = ((e_wr - l_wr) * 100.0).round() as i64;
    if drop >= 10 {
        Some(tf!("Fatigue détectée : -{drop}% de winrate après la 3e partie ({:.0}% → {:.0}%).", "Fatigue detected: -{drop}% win rate after game 3 ({:.0}% → {:.0}%).", e_wr * 100.0, l_wr * 100.0))
    } else {
        None
    }
}

pub fn recommended_bans(matchups: &[(String, bool)]) -> Vec<(String, usize, f64)> {
    let mut map: HashMap<String, (usize, usize)> = HashMap::new();
    for (opp, won) in matchups {
        let e = map.entry(opp.clone()).or_default();
        e.0 += 1;
        e.1 += usize::from(*won);
    }
    let mut out: Vec<(String, usize, f64)> = map.into_iter().filter(|(_, (n, _))| *n >= 2).map(|(k, (n, w))| (k, n, w as f64 / n as f64)).collect();
    out.sort_by(|a, b| a.2.total_cmp(&b.2).then(b.1.cmp(&a.1)));
    out.truncate(3);
    out
}

#[allow(dead_code)]
const RUNE_BAK: &str = "lol-rune-backup";

#[allow(dead_code)]
pub fn backup_rune_page(json: &str) {
    crate::store::set(RUNE_BAK, json.to_string());
}

#[allow(dead_code)]
pub fn restore_rune_page() -> Option<String> {
    crate::store::get(RUNE_BAK).filter(|s| !s.is_empty())
}

#[allow(dead_code)]
pub struct MasteryTarget {
    pub champ: String,
    pub level: u32,
    pub points: u64,
    pub next_points: u64,
    pub chest_available: bool,
}

pub fn mastery_chest_targets(all: &[MasteryTarget]) -> Vec<(String, u64, bool)> {
    let mut v: Vec<(String, u64, bool)> = all
        .iter()
        .filter(|m| m.chest_available || m.points < m.next_points)
        .map(|m| (m.champ.clone(), m.next_points.saturating_sub(m.points), m.chest_available))
        .collect();
    v.sort_by_key(|x| (!x.2, x.1));
    v.truncate(6);
    v
}

pub fn tft_placement_curve(games: &[(u8, String)]) -> (f64, f64, f64, Vec<(String, f64, usize)>) {
    if games.is_empty() {
        return (0.0, 0.0, 0.0, vec![]);
    }
    let take: Vec<&(u8, String)> = games.iter().take(20).collect();
    let n = take.len() as f64;
    let avg = take.iter().map(|g| g.0 as f64).sum::<f64>() / n;
    let top4 = take.iter().filter(|g| g.0 <= 4).count() as f64 / n;
    let top1 = take.iter().filter(|g| g.0 == 1).count() as f64 / n;
    let mut by_comp: HashMap<String, (f64, usize)> = HashMap::new();
    for (p, comp) in take {
        let e = by_comp.entry(comp.clone()).or_default();
        e.0 += *p as f64;
        e.1 += 1;
    }
    let mut comps: Vec<(String, f64, usize)> = by_comp.into_iter().map(|(k, (s, c))| (k, s / c as f64, c)).collect();
    comps.sort_by(|a, b| a.1.total_cmp(&b.1).then(b.2.cmp(&a.2)));
    (avg, top4, top1, comps)
}

pub fn tft_contested_count(my_traits: &[String], opponent_boards: &[Vec<String>]) -> Vec<(String, usize)> {
    my_traits
        .iter()
        .map(|t| {
            let n = opponent_boards.iter().filter(|b| b.iter().any(|x| x.eq_ignore_ascii_case(t))).count();
            (t.clone(), n)
        })
        .collect()
}

pub fn tft_craftable_items(components: &[&str]) -> Vec<&'static str> {
    let recipes: &[(&str, &str, &str)] = &[
        ("bf", "bf", "Lame d'infini / Lame mortelle"),
        ("bf", "rod", "Pistolame Hextech"),
        ("bf", "bow", "Tueur de géants"),
        ("bf", "tear", "Lance de Shojin"),
        ("bf", "vest", "Ange gardien / Manteau de la nuit"),
        ("bf", "cloak", "Soif-de-sang"),
        ("bf", "belt", "Gage de Sterak"),
        ("bf", "glove", "Lame d'infini"),
        ("rod", "rod", "Coiffe de Rabadon"),
        ("rod", "bow", "Lame enragée de Guinsoo"),
        ("rod", "tear", "Bâton de l'Archange"),
        ("rod", "vest", "Couronne de la garde"),
        ("rod", "cloak", "Étincelle ionique"),
        ("rod", "belt", "Morellonomicon"),
        ("rod", "glove", "Gantelet précieux"),
        ("bow", "bow", "Buff rouge"),
        ("bow", "tear", "Poignard de Statikk"),
        ("bow", "vest", "Détermination du titan"),
        ("bow", "cloak", "Ouragan de Runaan"),
        ("bow", "belt", "Dent de Nashor"),
        ("bow", "glove", "Dernier souffle"),
        ("tear", "tear", "Buff bleu"),
        ("tear", "vest", "Vœu du protecteur"),
        ("tear", "cloak", "Casque adaptatif"),
        ("tear", "belt", "Rédemption"),
        ("tear", "glove", "Main de la justice"),
        ("vest", "vest", "Armure roncière"),
        ("vest", "cloak", "Lithoplastron de gargouille"),
        ("vest", "belt", "Cape solaire"),
        ("vest", "glove", "Cœur de l'acier"),
        ("cloak", "cloak", "Griffe du dragon"),
        ("cloak", "belt", "Vif-argent / Serment"),
        ("cloak", "glove", "Mercure"),
        ("belt", "belt", "Armure de Warmog"),
        ("belt", "glove", "Brise-garde"),
        ("glove", "glove", "Gants du voleur"),
    ];
    let mut out = vec![];
    for i in 0..components.len() {
        for j in (i + 1)..components.len() {
            let (a, b) = (components[i].to_lowercase(), components[j].to_lowercase());
            for &(x, y, item) in recipes {
                if ((a == x && b == y) || (a == y && b == x)) && !out.contains(&item) {
                    out.push(item);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmarks_tilt_and_bans() {
        let cmp = champ_vs_rank("Or 2", 7.2, 1.1, 610.0, 4.0);
        assert!(cmp.iter().all(|x| x.3));
        assert!(detect_tilt_fatigue(&[(1, true), (2, true), (3, true), (4, false), (5, false), (6, false)]).is_some());
        let bans = recommended_bans(&[("Zed".into(), false), ("Zed".into(), false), ("Lux".into(), true), ("Lux".into(), true)]);
        assert_eq!(bans[0].0, "Zed");
    }

    #[test]
    fn tft_tools_work() {
        let (avg, t4, t1, comps) = tft_placement_curve(&[(1, "Mage".into()), (3, "Mage".into()), (6, "Bruiser".into())]);
        assert!((avg - 3.333).abs() < 0.01 && t4 > 0.6 && t1 > 0.3 && comps[0].0 == "Mage");
        let cont = tft_contested_count(&["Mage".into(), "Sniper".into()], &[vec!["mage".into()], vec!["Mage".into()]]);
        assert_eq!(cont[0].1, 2);
        assert_eq!(cont[1].1, 0);
        assert!(tft_craftable_items(&["bf", "glove", "rod"]).contains(&"Lame d'infini"));
        assert!(tft_craftable_items(&["rod", "bow"]).contains(&"Lame enragée de Guinsoo"));
    }

    #[test]
    fn timeline_and_mastery() {
        let s = gold_timeline_summary(&[(5, -400), (18, 2200), (24, 1500)], &[(14, "Dragon".into())]);
        assert_eq!(s.peak_lead, (18, 2200));
        assert_eq!(s.worst_deficit, (5, -400));
        let targets = mastery_chest_targets(&[
            MasteryTarget { champ: "Ahri".into(), level: 6, points: 31000, next_points: 32000, chest_available: false },
            MasteryTarget { champ: "Jinx".into(), level: 5, points: 10000, next_points: 20000, chest_available: true },
        ]);
        assert_eq!(targets[0].0, "Jinx");
    }
}
