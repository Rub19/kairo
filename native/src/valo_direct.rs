use crate::valo_api::{half_of, VMatch};

pub const GAMES: usize = 3;
pub const MINE: usize = 5;
const SHOWN: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recent {
    pub games: usize,
    pub rounds: f64,
    pub kills: i64,
    pub deaths: i64,
    pub hits: [i64; 3],
    pub fk: i64,
    pub fd: i64,
    pub kast: f64,
}

impl Recent {
    pub fn hs(&self) -> Option<f64> {
        let all: i64 = self.hits.iter().sum();
        (all > 0).then(|| self.hits[0] as f64 / all as f64)
    }

    pub fn kd(&self) -> Option<f64> {
        (self.games > 0).then(|| self.kills as f64 / self.deaths.max(1) as f64)
    }
}

pub fn recent<'a>(list: impl Iterator<Item = &'a VMatch>, who: &str) -> Recent {
    let mut out = Recent::default();
    for m in list.filter(|m| half_of(&m.match_info.queue_id).is_some()) {
        let (Some(p), Some(s)) = (m.players.iter().find(|p| p.subject == who).and_then(|p| p.stats.as_ref()), m.stats().get(who)) else { continue };
        out.games += 1;
        out.rounds += p.rounds_played as f64;
        out.kills += p.kills;
        out.deaths += p.deaths;
        out.hits.iter_mut().zip(s.hits).for_each(|(a, b)| *a += b);
        out.fk += s.fk;
        out.fd += s.fd;
        out.kast += s.kast * p.rounds_played as f64;
    }
    out
}

pub struct Now<'a> {
    pub log: &'a [i32],
    pub score: (i64, i64),
    pub queue: &'a str,
    pub attack: Option<bool>,
}

pub fn round_tips(now: &Now) -> Vec<(String, String)> {
    let Some(half) = half_of(now.queue).filter(|h| *h == 12) else { return vec![] };
    let (at, (us, them)) = (now.log.len(), now.score);
    let first = at == 0 || at == half;
    let mut out = vec![];
    let mut tip = |a: &str, b: String| out.push((a.to_string(), b));
    if at >= half * 2 {
        tip(tr!("Prolongations", "Overtime"), tr!("Tout le monde reçoit les mêmes crédits : achète le meilleur équipement possible.", "Everyone gets the same credits: buy the best loadout you can.").into());
    } else if them == half as i64 {
        tip(tr!("Dernière chance", "Last chance"), tr!("Les adversaires sont à une manche de gagner. Dépense tout, il n'y a rien à garder.", "The enemies are one round from winning. Spend everything, there is nothing to save for.").into());
    } else if us == half as i64 {
        tip(tr!("Une manche pour gagner", "One round to win"), tr!("Restez groupés et ne prenez pas de duel inutile.", "Stay together and don't take needless duels.").into());
    } else if first {
        tip(tr!("Manche pistolet", "Pistol round"), tr!("Joue près d'un coéquipier et vise la tête : personne n'a de casque ni de gros bouclier.", "Play close to a teammate and aim for the head: nobody has heavy shields.").into());
    } else if at + 1 == half {
        tip(tr!("Dernière manche avant le changement de camp", "Last round before switching sides"), tr!("Tes crédits repartent à zéro après : dépense tout.", "Your credits reset afterwards: spend everything.").into());
    }
    let since = if at > half { half } else { 0 };
    let streak = now.log[since.min(at)..].iter().rev().take_while(|x| **x < 0).count();
    if streak > 0 && !first && at < half * 2 && them < half as i64 && at + 1 != half {
        let bonus = [1900, 2400, 2900][streak.min(3) - 1];
        let text = if streak == 1 { tf!("Vous avez reçu au moins {bonus} crédits. Achetez tous ensemble, ou économisez tous ensemble.", "You got at least {bonus} credits. Buy together or save together.") } else { tf!("{streak} manches perdues de suite : vous recevez au moins {bonus} crédits chacun.", "{streak} rounds lost in a row: you each get at least {bonus} credits.") };
        tip(tr!("Argent", "Economy"), text);
    }
    if streak >= 3 && !first && at < half * 2 && them < half as i64 {
        let side = now.attack.map(|a| if at >= half { !a } else { a });
        tip(
            tr!("Changez de plan", "Change the plan"),
            match side {
                Some(true) => tr!("Essayez l'autre site, ou attendez plus longtemps avant d'entrer.", "Try the other site, or wait longer before going in."),
                Some(false) => tr!("Changez vos positions : les adversaires connaissent les anciennes.", "Change your positions: the enemies know the old ones."),
                None => tr!("Changez de rythme, le plan actuel ne marche pas.", "Change the pace, the current plan isn't working."),
            }
            .into(),
        );
    }
    out
}

pub fn habit_tips(r: &Recent) -> Vec<(String, String)> {
    if r.games < 2 || r.rounds < 20.0 {
        return vec![];
    }
    let mut out = vec![];
    let n = r.games;
    if r.fd > r.fk && r.fd as f64 / r.rounds >= 0.12 {
        out.push((tr!("Tu meurs souvent en premier", "You often die first").to_string(), tf!("Premier mort dans {} manches sur tes {n} dernières parties. Laisse un coéquipier avancer avec toi.", "First death in {} rounds over your last {n} games. Let a teammate move up with you.", r.fd)));
    }
    if r.deaths as f64 / r.rounds >= 0.8 && r.kd().is_some_and(|k| k < 1.0) {
        out.push((tr!("Joue plus prudent", "Play safer").to_string(), tr!("Tu meurs dans plus de 8 manches sur 10. Reste à couvert après une élimination.", "You die in more than 8 rounds out of 10. Get back to cover after a kill.").into()));
    }
    if r.hs().is_some_and(|h| h < 0.15) {
        out.push((tr!("Vise plus haut", "Aim higher").to_string(), tf!("{} de tirs à la tête sur tes {n} dernières parties. Garde ton viseur à hauteur de tête.", "{} headshots over your last {n} games. Keep your crosshair at head height.", crate::text::pct0(r.hs().unwrap_or(0.0)))));
    }
    if r.kast / r.rounds < 0.65 {
        out.push((tr!("Reste avec l'équipe", "Stay with your team").to_string(), tr!("Tu es souvent loin de l'action. Joue assez près pour venger un coéquipier.", "You are often far from the action. Play close enough to trade for a teammate.").into()));
    }
    out
}

pub fn tips(now: Option<Now>, mine: Option<&Recent>) -> Vec<(String, String)> {
    let mut out = now.map(|n| round_tips(&n)).unwrap_or_default();
    out.extend(mine.map(habit_tips).unwrap_or_default());
    out.truncate(SHOWN);
    out
}

pub fn badges(m: &VMatch, who: &str) -> Vec<String> {
    if half_of(&m.match_info.queue_id).is_none() || m.lite.is_some() || m.players.len() < 4 {
        return vec![];
    }
    let st = m.stats();
    let raw = |id: &str| m.players.iter().find(|p| p.subject == id).and_then(|p| p.stats.clone()).unwrap_or_default();
    let of = |f: &dyn Fn(&crate::valo_api::VRound) -> &Option<String>, id: &str| m.round_results.iter().flatten().filter(|r| f(r).as_deref() == Some(id)).count() as f64;
    let top = |f: &dyn Fn(&str) -> f64, least: f64| {
        let v = f(who);
        v >= least && m.players.iter().all(|p| p.subject == who || f(&p.subject) < v)
    };
    let s = |id: &str| st.get(id).cloned().unwrap_or_default();
    let list: [(&str, bool); 9] = [
        (tr!("Le plus de dégâts", "Most damage"), top(&|x| s(x).dmg as f64, 1.0)),
        (tr!("Le plus d'éliminations", "Most kills"), top(&|x| raw(x).kills as f64, 1.0)),
        (tr!("Meilleure visée", "Best aim"), top(&|x| if s(x).hits.iter().sum::<i64>() >= 20 { s(x).hs } else { 0.0 }, 0.01)),
        (tr!("Le plus utile à l'équipe", "Most helpful to the team"), top(&|x| s(x).kast, 0.5)),
        (tr!("Le plus d'assistances", "Most assists"), top(&|x| raw(x).assists as f64, 3.0)),
        (tr!("Ouvre les manches", "Opens rounds"), top(&|x| s(x).fk as f64, 2.0)),
        (tr!("Pose le spike", "Plants the spike"), top(&|x| of(&|r| &r.bomb_planter, x), 2.0)),
        (tr!("Désamorce le spike", "Defuses the spike"), top(&|x| of(&|r| &r.bomb_defuser, x), 1.0)),
        (tr!("Meurt le moins", "Fewest deaths"), top(&|x| 1000.0 - raw(x).deaths as f64, 0.0)),
    ];
    list.into_iter().filter(|x| x.1).take(5).map(|x| x.0.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn heads(log: &[i32], queue: &str) -> Vec<String> {
        let score = (log.iter().filter(|x| **x > 0).count() as i64, log.iter().filter(|x| **x < 0).count() as i64);
        round_tips(&Now { log, score, queue, attack: Some(true) }).into_iter().map(|x| x.0).collect()
    }

    #[test]
    fn tips_follow_the_score() {
        assert_eq!(heads(&[], "competitive"), ["Manche pistolet"]);
        assert_eq!(heads(&[1], "competitive"), Vec::<String>::new());
        assert_eq!(heads(&[1, -1], "competitive"), ["Argent"]);
        assert_eq!(heads(&[-1, -1, -1], "competitive"), ["Argent", "Changez de plan"]);
        assert_eq!(heads(&[1; 11], "competitive"), ["Dernière manche avant le changement de camp"]);
        assert_eq!(heads(&[-1; 12], "competitive"), ["Dernière chance"]);
        assert_eq!(heads(&[1; 12], "competitive"), ["Une manche pour gagner"]);
        assert_eq!(heads(&[-1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, -1], "competitive"), ["Manche pistolet"]);
        assert!(heads(&[-1, -1], "swiftplay").is_empty());
    }

    #[test]
    fn habits_need_enough_games() {
        let bad = Recent { games: 3, rounds: 60.0, kills: 30, deaths: 54, hits: [5, 90, 5], fk: 3, fd: 12, kast: 33.0 };
        assert_eq!(habit_tips(&bad).len(), 4);
        assert!(habit_tips(&Recent { games: 1, ..bad.clone() }).is_empty());
        assert!(habit_tips(&Recent { deaths: 30, hits: [30, 60, 10], fd: 2, kast: 45.0, ..bad.clone() }).is_empty());
        assert_eq!(tips(None, Some(&bad)).len(), SHOWN);
        assert_eq!((Recent::default().hs(), Recent::default().kd()), (None, None));
    }

    #[test]
    fn badges_go_to_the_best_only() {
        let p = |id: &str, team: &str, k: i64, d: i64| json!({"subject": id, "teamId": team, "stats": {"score": 1, "roundsPlayed": 2, "kills": k, "deaths": d, "assists": 0}});
        let m: VMatch = serde_json::from_value(json!({"matchInfo": {"queueID": "competitive"}, "players": [p("a", "Blue", 9, 1), p("b", "Blue", 3, 4), p("c", "Red", 3, 4), p("d", "Red", 2, 5)],
            "roundResults": [{"roundNum": 0, "bombPlanter": "a", "playerStats": [{"subject": "a", "damage": [{"receiver": "c", "damage": 300, "headshots": 1}]}]}, {"roundNum": 1, "bombPlanter": "a", "playerStats": []}]})).unwrap();
        let l = badges(&m, "a");
        assert!(["Le plus de dégâts", "Le plus d'éliminations", "Pose le spike", "Meurt le moins"].iter().all(|x| l.iter().any(|y| y == x)), "{l:?}");
        assert!(badges(&m, "b").is_empty());
    }
}
