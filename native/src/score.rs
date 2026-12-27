use crate::page_profile::score_arc;
use crate::{ss, HomeData};

pub fn part(value: f64, reference: f64) -> f64 {
    (value / reference).clamp(0.0, 1.5) / 1.5 * 100.0
}

pub fn total(parts: &[f64]) -> i64 {
    if parts.is_empty() {
        return 0;
    }
    (parts.iter().sum::<f64>() / parts.len() as f64).round() as i64
}

pub fn badge(parts: &[f64]) -> HomeData {
    let score = total(parts);
    HomeData { ready: true, score: ss(score.to_string()), score_arc: ss(score_arc(score)), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_goes_from_zero_to_a_hundred() {
        assert_eq!((total(&[]), total(&[0.0, 0.0]), total(&[100.0, 100.0])), (0, 0, 100));
        assert_eq!((part(0.0, 2.0), part(3.0, 2.0), part(90.0, 2.0)), (0.0, 100.0, 100.0));
        let b = badge(&[part(3.0, 3.0), 75.0]);
        assert_eq!((b.score.as_str(), b.score_arc.is_empty()), ("71", false));
    }
}
