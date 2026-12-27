use crate::page_profile::{grade, score_arc};
use crate::{ms, ss, HomeData, HomeMetric};

pub fn part(value: f64, reference: f64) -> f64 {
    (value / reference).clamp(0.0, 1.5) / 1.5 * 100.0
}

pub fn total(parts: &[f64]) -> i64 {
    if parts.is_empty() {
        return 0;
    }
    (parts.iter().sum::<f64>() / parts.len() as f64 * 10.0).round() as i64
}

pub fn arc(score: i64) -> String {
    score_arc(score / 10)
}

pub fn word(score: i64) -> &'static str {
    grade(score / 10)
}

pub fn card(title: String, games: f64, lines: Vec<(&str, String, f64)>) -> HomeData {
    let score = total(&lines.iter().map(|l| l.2).collect::<Vec<_>>());
    HomeData {
        ready: true,
        score: ss(score.to_string()),
        score_arc: ss(arc(score)),
        score_title: ss(title),
        score_sub: ss(match crate::text::fr(games as i64) {
            _ if games < 1.0 => word(score).to_string(),
            n if games < 2.0 => tf!("{}, sur {n} partie", "{}, over {n} game", word(score)),
            n => tf!("{}, sur {n} parties", "{}, over {n} games", word(score)),
        }),
        metrics: ms(lines.into_iter().map(|(label, value, part)| HomeMetric { label: ss(label), value: ss(value), part: part as f32 / 100.0, ..Default::default() }).collect()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn the_score_goes_from_zero_to_a_thousand() {
        assert_eq!((total(&[]), total(&[0.0, 0.0]), total(&[100.0, 100.0])), (0, 0, 1000));
        assert_eq!((part(0.0, 2.0), part(3.0, 2.0), part(90.0, 2.0)), (0.0, 100.0, 100.0));
        let c = card("3V 1D".into(), 4.0, vec![("KDA", "3,00".into(), part(3.0, 3.0)), ("Victoires", "75 %".into(), 75.0)]);
        assert_eq!((c.score.as_str(), c.score_sub.as_str(), c.metrics.row_count()), ("708", "Bon, sur 4 parties", 2));
        assert_eq!(card(String::new(), 0.0, vec![("K/D", "1".into(), 20.0)]).score_sub, "À travailler");
    }
}
