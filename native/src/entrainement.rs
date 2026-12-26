use crate::bilan::Fact;
use crate::lang::Tr;
use crate::page_profile::spark;
use crate::{good, ms, opt, ss, store, AnData, AnLine};

const KEY: &str = "rw-train";
const TIMES: [usize; 3] = [5, 10, 15];
const LEVELS: [(Tr, [f64; 3]); 4] = [
    (Tr("Débuter", "Starter"), [20.0, 48.0, 78.0]),
    (Tr("Régulier", "Steady"), [27.0, 62.0, 98.0]),
    (Tr("Solide", "Solid"), [33.0, 75.0, 118.0]),
    (Tr("Expert", "Expert"), [38.0, 86.0, 135.0]),
];
const JUNGLE: f64 = 0.8;
const LAST: usize = 20;
const MIN: usize = 3;

fn target(level: usize, slot: usize, role: &str) -> f64 {
    let v = LEVELS[level.min(3)].1[slot];
    if role == "jungle" { (v * JUNGLE).round() } else { v }
}

fn reached(f: &[&Fact], level: usize, slot: usize) -> (usize, usize) {
    let seen: Vec<(f64, &str)> = f.iter().filter_map(|x| Some((*x.farm.get(TIMES[slot])?, x.role.as_str()))).collect();
    (seen.iter().filter(|(v, r)| *v >= target(level, slot, r)).count(), seen.len())
}

fn advised(f: &[&Fact]) -> usize {
    (0..3).find(|l| {
        let (held, seen) = reached(f, *l, 1);
        held * 2 < seen
    }).unwrap_or(3)
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn weakest(f: &[&Fact], level: usize) -> Option<usize> {
    let mut gaps = [0.0f64; 3];
    let full: Vec<&&Fact> = f.iter().filter(|x| x.farm.len() > TIMES[2]).collect();
    if full.len() < MIN {
        return None;
    }
    for x in &full {
        for (i, gap) in gaps.iter_mut().enumerate() {
            let from = if i == 0 { (0.0, 0.0) } else { (x.farm[TIMES[i - 1]], target(level, i - 1, &x.role)) };
            *gap += (target(level, i, &x.role) - from.1) - (x.farm[TIMES[i]] - from.0);
        }
    }
    let i = (0..3).max_by(|a, b| gaps[*a].total_cmp(&gaps[*b]))?;
    (gaps[i] / full.len() as f64 >= 1.0).then_some(i)
}

pub fn fill(facts: &[Fact], out: &mut AnData) {
    let f: Vec<&Fact> = facts.iter().filter(|x| x.role != "utility" && x.farm.len() > TIMES[0]).take(LAST).collect();
    if f.len() < MIN {
        return;
    }
    let level = store::get(KEY).and_then(|k| k.parse::<usize>().ok()).filter(|l| *l < LEVELS.len()).unwrap_or_else(|| advised(&f));
    out.train_opts = ms(LEVELS.iter().enumerate().map(|(i, (l, _))| opt(format!("an-train:{i}"), l, i == level)).collect());
    let role = crate::bilan::main_role(&f.iter().map(|x| Fact { role: x.role.clone(), ..Default::default() }).collect::<Vec<_>>());
    let lines = TIMES
        .iter()
        .enumerate()
        .filter_map(|(i, minute)| {
            let mut v: Vec<f64> = f.iter().filter_map(|x| x.farm.get(*minute).copied()).collect();
            if v.len() < MIN {
                return None;
            }
            v.reverse();
            let (held, seen) = reached(&f, level, i);
            Some(AnLine {
                title: ss(tf!("CS à {minute} minutes", "CS at {minute} minutes")),
                value: ss(format!("{:.0}", mean(&v))),
                delta: ss(tf!("objectif {:.0}", "goal {:.0}", target(level, i, &role))),
                sub: ss(tf!("Tenu dans {held} parties sur {seen}", "Met in {held} of {seen} games")),
                path: ss(spark(&v, 300.0, 60.0)),
                tone: good(held * 2 >= seen),
            })
        })
        .collect();
    out.train = ms(lines);
    out.train_text = ss(match weakest(&f, level) {
        Some(0) => tr!("Tu en perds le plus avant 5 minutes : concentre-toi sur le dernier coup des premières vagues.", "You lose the most before 5 minutes: focus on last-hitting the first waves."),
        Some(1) => tr!("Tu en perds le plus entre 5 et 10 minutes : finis ta vague avant de rentrer à la base ou de bouger.", "You lose the most between 5 and 10 minutes: clear your wave before recalling or roaming."),
        Some(_) => tr!("Tu en perds le plus entre 10 et 15 minutes : passe prendre les vagues libres entre deux combats.", "You lose the most between 10 and 15 minutes: pick up free waves between fights."),
        None => tr!("Bon rythme sur toute la phase de voie. Tu peux viser le palier suivant.", "Good pace through the whole laning phase. You can aim for the next level."),
    });
}

pub fn action(key: &str) -> bool {
    let Some(k) = key.strip_prefix("an-train:") else { return false };
    if k.parse::<usize>().is_ok_and(|l| l < LEVELS.len()) {
        store::set(KEY, k.to_string());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(five: f64, ten: f64, fifteen: f64, role: &str) -> Fact {
        let mut farm = vec![0.0; 16];
        (farm[5], farm[10], farm[15]) = (five, ten, fifteen);
        Fact { role: role.into(), farm, ..Default::default() }
    }

    #[test]
    fn counts_games_that_met_the_goal() {
        let l = [game(30.0, 70.0, 100.0, "middle"), game(20.0, 50.0, 80.0, "middle"), game(22.0, 50.0, 80.0, "jungle")];
        let f: Vec<&Fact> = l.iter().collect();
        assert_eq!(reached(&f, 1, 0), (2, 3));
        assert_eq!(reached(&f, 1, 1), (2, 3));
        assert_eq!(advised(&f), 2);
    }

    #[test]
    fn names_the_weakest_moment() {
        let late = [game(33.0, 75.0, 90.0, "top"), game(33.0, 75.0, 95.0, "top"), game(33.0, 75.0, 90.0, "top")];
        assert_eq!(weakest(&late.iter().collect::<Vec<_>>(), 2), Some(2));
        let fine = [game(40.0, 90.0, 140.0, "top"), game(40.0, 90.0, 140.0, "top"), game(40.0, 90.0, 140.0, "top")];
        assert_eq!(weakest(&fine.iter().collect::<Vec<_>>(), 2), None);
        assert_eq!(weakest(&late.iter().take(2).collect::<Vec<_>>(), 2), None);
    }

    #[test]
    fn supports_have_no_farm_goal() {
        let l: Vec<Fact> = (0..5).map(|_| game(5.0, 10.0, 15.0, "utility")).collect();
        let mut out = AnData::default();
        fill(&l, &mut out);
        assert_eq!(slint::Model::row_count(&out.train), 0);
    }
}
