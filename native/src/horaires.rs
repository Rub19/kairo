use crate::annee::Past;
use crate::text::pct0;
use crate::{good, ms, ss, GsLine, GsList};
use chrono::{Datelike, TimeZone, Timelike};

const ENOUGH: usize = 20;
const GROUP: usize = 5;

fn day(i: usize) -> &'static str {
    match i {
        0 => tr!("Le lundi", "Mondays"),
        1 => tr!("Le mardi", "Tuesdays"),
        2 => tr!("Le mercredi", "Wednesdays"),
        3 => tr!("Le jeudi", "Thursdays"),
        4 => tr!("Le vendredi", "Fridays"),
        5 => tr!("Le samedi", "Saturdays"),
        _ => tr!("Le dimanche", "Sundays"),
    }
}

fn part(hour: u32) -> usize {
    match hour {
        5..=11 => 0,
        12..=17 => 1,
        18..=22 => 2,
        _ => 3,
    }
}

fn lines(slots: &[(usize, u32, bool)]) -> Vec<GsLine> {
    if slots.len() < ENOUGH {
        return vec![];
    }
    let names = [tr!("Le matin", "Mornings"), tr!("L'après-midi", "Afternoons"), tr!("Le soir", "Evenings"), tr!("La nuit", "Nights")];
    let count = |keep: &dyn Fn(&(usize, u32, bool)) -> bool| {
        let (mut n, mut w) = (0, 0);
        for s in slots.iter().filter(|s| keep(s)) {
            n += 1;
            w += usize::from(s.2);
        }
        (n, w)
    };
    let line = |title: &str, (n, w): (usize, usize)| {
        let r = w as f64 / n as f64;
        GsLine { title: ss(title), sub: ss(tf!("{n} parties", "{n} games")), value: ss(pct0(r)), note: ss(tr!("victoires", "wins")), tone: good(r >= 0.5), bar: r as f32, ..Default::default() }
    };
    let hours: Vec<GsLine> = names.iter().enumerate().map(|(i, t)| (t, count(&|s| part(s.1) == i))).filter(|x| x.1 .0 >= GROUP).map(|(t, c)| line(t, c)).collect();
    let mut days: Vec<(usize, (usize, usize))> = (0..7).map(|i| (i, count(&|s| s.0 == i))).filter(|x| x.1 .0 >= GROUP).collect();
    let rate = |x: &(usize, (usize, usize))| x.1 .1 as f64 / x.1 .0 as f64;
    days.sort_by(|a, b| rate(b).total_cmp(&rate(a)).then(b.1 .0.cmp(&a.1 .0)));
    let mut out = if hours.len() > 1 { hours } else { vec![] };
    if days.len() > 1 {
        out.push(line(day(days[0].0), days[0].1));
        let last = days[days.len() - 1];
        out.push(line(day(last.0), last.1));
    }
    out
}

pub fn list(games: &[Past]) -> Option<GsList> {
    let slots: Vec<(usize, u32, bool)> = games
        .iter()
        .filter(|g| matches!(g.win, 1 | 2))
        .filter_map(|g| chrono::Local.timestamp_millis_opt(g.at).single().map(|d| (d.weekday().num_days_from_monday() as usize, d.hour(), g.win == 1)))
        .collect();
    let l = lines(&slots);
    (!l.is_empty()).then(|| GsList { title: ss(tr!("Quand tu joues le mieux", "When you play best")), note: ss(tr!("Moments de la journée, puis ton meilleur et ton moins bon jour.", "Times of day, then your best and worst day.")), lines: ms(l) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_samples_say_nothing() {
        assert!(lines(&vec![(0, 9, true); 19]).is_empty());
        assert!(lines(&vec![(0, 9, true); 30]).is_empty());
    }

    #[test]
    fn hours_then_best_and_worst_day() {
        let mut l = vec![(0, 9, true); 8];
        l.extend(vec![(0, 9, false); 2]);
        l.extend(vec![(5, 23, false); 6]);
        l.extend(vec![(5, 2, true); 3]);
        l.extend(vec![(6, 20, true); 4]);
        let v = lines(&l);
        assert_eq!(v.iter().map(|x| (x.title.as_str(), x.value.as_str())).collect::<Vec<_>>(), vec![("Le matin", "80%"), ("La nuit", "33%"), ("Le lundi", "80%"), ("Le samedi", "33%")]);
    }
}
