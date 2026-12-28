use crate::annee::{self, Past, GAMES};
use crate::text::{date_short, pct0};
use crate::{good, ms, opt, ss, stat, App, BandeData, BandePlayer, GsData, GsLine, GsList, GsMode};
use chrono::{Datelike, Duration, Local, NaiveDate, TimeZone};
use std::collections::BTreeMap;
use std::cell::RefCell;

const GOALS: &str = "rw-objectifs-semaine";
const STEPS: [i64; 5] = [0, 3, 5, 10, 15];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Span {
    Day,
    #[default]
    Week,
    Before,
    Month,
    Year,
}

thread_local! {
    static VIEW: RefCell<(Span, String)> = const { RefCell::new((Span::Week, String::new())) };
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Week {
    games: Vec<(&'static str, usize, usize, usize)>,
    days: BTreeMap<NaiveDate, (usize, usize, usize)>,
    results: Vec<bool>,
    count: usize,
    before: usize,
}

fn monday(now: NaiveDate, back: i64) -> NaiveDate {
    now - Duration::days(now.weekday().num_days_from_monday() as i64 + 7 * back)
}

fn at(d: NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0).and_then(|t| Local.from_local_datetime(&t).earliest()).map_or(0, |t| t.timestamp_millis())
}

fn bounds(now: NaiveDate, span: Span) -> [NaiveDate; 3] {
    let first = |d: NaiveDate| d.with_day(1).unwrap_or(d);
    match span {
        Span::Day => [now - Duration::days(1), now, now + Duration::days(1)],
        Span::Month => [first(first(now) - Duration::days(1)), first(now), first(first(now) + Duration::days(32))],
        Span::Year => {
            let y = |k: i32| NaiveDate::from_ymd_opt(now.year() + k, 1, 1).unwrap_or(now);
            [y(-1), y(0), y(1)]
        }
        _ => {
            let from = monday(now, i64::from(span == Span::Before));
            [from - Duration::days(7), from, from + Duration::days(7)]
        }
    }
}

fn build(all: &[(&'static str, Vec<Past>)], [prior, from, to]: [NaiveDate; 3]) -> Week {
    let (prior, start, end) = (at(prior), at(from), at(to));
    let days = (to - from).num_days();
    let bucket = |d: NaiveDate| match days {
        0..=7 => d,
        8..=40 => monday(d, 0).max(from),
        _ => d.with_day(1).unwrap_or(d),
    };
    let mut w = Week::default();
    let mut order: Vec<(i64, bool)> = vec![];
    for (game, list) in all {
        let (mut n, mut won, mut counted) = (0, 0, 0);
        for p in list {
            if (prior..start).contains(&p.at) {
                w.before += 1;
            }
            if !(start..end).contains(&p.at) {
                continue;
            }
            n += 1;
            let date = Local.timestamp_millis_opt(p.at).single().map_or(from, |d| d.date_naive());
            let day = w.days.entry(bucket(date)).or_default();
            day.0 += 1;
            if matches!(p.win, 1 | 2) {
                counted += 1;
                won += usize::from(p.win == 1);
                day.1 += usize::from(p.win == 1);
                day.2 += 1;
                order.push((p.at, p.win == 1));
            }
        }
        if n > 0 {
            w.games.push((game, n, won, counted));
        }
        w.count += n;
    }
    w.games.sort_by_key(|g| std::cmp::Reverse(g.1));
    order.sort_by_key(|x| std::cmp::Reverse(x.0));
    w.results = order.into_iter().map(|x| x.1).collect();
    w
}

fn streak(l: &[bool]) -> usize {
    l.split(|x| !x).map(<[bool]>::len).max().unwrap_or(0)
}

fn month_name(i: usize) -> String {
    let t = crate::text::MONTHS[i].get();
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn rate(won: usize, n: usize) -> f64 {
    won as f64 / n.max(1) as f64
}

fn games_text(n: usize) -> String {
    if n > 1 { tf!("{n} parties", "{n} games") } else { tf!("{n} partie", "{n} game") }
}

struct Shown {
    w: Week,
    span: Span,
    game: String,
    dates: [NaiveDate; 3],
    time: i64,
    known: Vec<&'static str>,
    goals: Vec<(&'static str, i64, usize)>,
}

fn read(a: &App) -> Shown {
    let (span, game) = VIEW.with_borrow(Clone::clone);
    let now = Local::now().date_naive();
    let dates = bounds(now, span);
    let mut all: Vec<(&'static str, Vec<Past>)> = GAMES
        .iter()
        .map(|g| g.0)
        .filter(|g| (dates[0].year()..=now.year()).any(|y| annee::known(y, g)))
        .map(|g| (g, (dates[0].year()..=now.year()).flat_map(|y| annee::of(a, y, g).games).collect()))
        .collect();
    let known = all.iter().filter(|x| !x.1.is_empty()).map(|x| x.0).collect();
    let goals = if span == Span::Week { targets(&build(&all, dates), &crate::store::load(GOALS).unwrap_or_default()) } else { vec![] };
    if !game.is_empty() {
        all.retain(|x| x.0 == game);
    }
    let time = crate::temps::between(dates[1], dates[2] - Duration::days(1)).iter().filter(|x| game.is_empty() || *x.0 == game).map(|x| x.1).sum();
    let time = if span == Span::Year { crate::temps::year(now.year()).iter().filter(|x| game.is_empty() || *x.0 == game).map(|x| x.1).sum() } else { time };
    Shown { w: build(&all, dates), span, game, dates, time, known, goals }
}

fn targets(w: &Week, set: &BTreeMap<String, i64>) -> Vec<(&'static str, i64, usize)> {
    GAMES
        .iter()
        .map(|g| g.0)
        .filter_map(|g| {
            let played = w.games.iter().find(|x| x.0 == g);
            let goal = set.get(g).copied().unwrap_or(0);
            (played.is_some_and(|x| x.3 > 0) || goal > 0).then(|| (g, goal, played.map_or(0, |x| x.2)))
        })
        .collect()
}

fn range(s: &Shown) -> String {
    match s.span {
        Span::Day => date_short(at(s.dates[1])),
        _ => tf!("Du {} au {}", "{} to {}", date_short(at(s.dates[1])), date_short(at(s.dates[2] - Duration::days(1)))),
    }
}

pub fn open(a: &mut App) {
    let s = read(a);
    let mut out = show(&s);
    if let Some(l) = crate::seances::list(a, &s.game) {
        out.right = ms(slint::Model::iter(&out.right).chain([l]).collect());
    }
    a.data().set_gs(out);
}

fn show(s: &Shown) -> GsData {
    let w = &s.w;
    let (won, counted) = (w.games.iter().map(|g| g.2).sum::<usize>(), w.games.iter().map(|g| g.3).sum::<usize>());
    let period = |k: Span, id: &str, t: &str| opt(format!("semaine:{id}"), t, s.span == k);
    let mut out = GsData {
        title: ss(match s.span {
            Span::Day => tr!("Ta journée", "Your day"),
            Span::Month => tr!("Ton mois", "Your month"),
            Span::Year => tr!("Ton année", "Your year"),
            _ => tr!("Ta semaine", "Your week"),
        }),
        name: ss(if s.game.is_empty() { tr!("Tous tes jeux", "All your games") } else { annee::label(&s.game) }),
        sub: ss(range(s)),
        banner: ss(front(s)),
        periods: ms(vec![
            period(Span::Day, "jour", tr!("Aujourd'hui", "Today")),
            period(Span::Week, "0", tr!("Cette semaine", "This week")),
            period(Span::Before, "1", tr!("La semaine d'avant", "Last week")),
            period(Span::Month, "mois", tr!("Ce mois-ci", "This month")),
            period(Span::Year, "annee", tr!("Cette année", "This year")),
        ]),
        note: ss(tr!("Compté avec les parties que Kairo connaît sur ce PC. Le temps compte seulement quand Kairo est ouvert.", "Counted from the games Kairo knows on this PC. Time only counts while Kairo is open.")),
        ..Default::default()
    };
    if s.known.len() > 1 {
        out.rank_label = ss(if s.game.is_empty() { tr!("Tous les jeux", "All games") } else { annee::label(&s.game) });
        out.ranks = ms(std::iter::once(opt("semaine-jeu:", tr!("Tous les jeux", "All games"), s.game.is_empty())).chain(s.known.iter().map(|g| opt(format!("semaine-jeu:{g}"), annee::label(g), s.game == *g))).collect());
    }
    if !s.goals.is_empty() {
        let lines = s
            .goals
            .iter()
            .map(|(g, goal, won)| GsLine {
                icon: ss(format!("cover:{g}")),
                title: ss(annee::label(g)),
                sub: ss(if *goal == 0 {
                    tr!("Clique pour choisir un objectif", "Click to choose a goal").into()
                } else if *won as i64 >= *goal {
                    tr!("Objectif atteint, bravo", "Goal reached, well done").to_string()
                } else {
                    tf!("Encore {} à gagner", "{} more to win", goal - *won as i64)
                }),
                value: ss(if *goal == 0 { "–".into() } else { format!("{won} / {goal}") }),
                note: ss(if *goal == 0 { "" } else { tr!("victoires", "wins") }),
                tone: i32::from(*goal > 0 && *won as i64 >= *goal),
                bar: if *goal == 0 { 0.0 } else { (*won as f32 / *goal as f32).min(1.0) },
                key: ss(format!("semaine-but:{g}")),
                ..Default::default()
            })
            .collect();
        out.right = ms(vec![GsList { title: ss(tr!("Ton objectif de la semaine", "Your goal for the week")), note: ss(tr!("Des victoires, jeu par jeu. Clique sur un jeu pour changer : 3, 5, 10, 15 ou aucun.", "Wins, game by game. Click a game to change it: 3, 5, 10, 15 or none.")), lines: ms(lines) }]);
    }
    if w.count == 0 {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucune partie sur cette période", "No games in this period")), ss(tr!("Ouvre Mes stats dans un jeu pour que Kairo lise tes dernières parties.", "Open My stats in a game so Kairo reads your latest games.")));
        return out;
    }
    (out.button, out.button_key) = (ss(tr!("Copier l'image", "Copy the image")), ss("semaine-img"));
    out.big = stat(w.count.to_string(), if w.count > 1 { tr!("parties", "games") } else { tr!("partie", "game") }, 0);
    let mut stats = vec![];
    if counted > 0 {
        stats.push(stat(pct0(rate(won, counted)), tr!("Victoires", "Wins"), good(won * 2 >= counted)));
    }
    if s.time > 0 {
        stats.push(stat(crate::temps::span(s.time), tr!("Temps de jeu", "Play time"), 0));
    }
    stats.push(stat(w.before.to_string(), tr!("Parties sur la période d'avant", "Games in the previous period"), 0));
    if streak(&w.results) > 1 {
        stats.push(stat(streak(&w.results).to_string(), tr!("Victoires d'affilée", "Wins in a row"), 1));
    }
    out.stats = ms(stats);
    out.strip = ms(w.results.iter().take(20).copied().collect());
    out.modes = ms(w
        .games
        .iter()
        .take(5)
        .map(|(g, n, won, counted)| {
            let r = rate(*won, *counted);
            let known = *counted > 0;
            GsMode { art: ss(crate::welcome::back(g)), game: ss(g), title: ss(annee::label(g)), sub: ss(games_text(*n)), value: ss(if known { pct0(r) } else { "–".into() }), label: ss(tr!("de victoires", "win rate")), tone: if known { good(r >= 0.5) } else { 0 }, bar: r as f32, ..Default::default() }
        })
        .collect());
    if s.span != Span::Day {
        let names = [tr!("Lundi", "Monday"), tr!("Mardi", "Tuesday"), tr!("Mercredi", "Wednesday"), tr!("Jeudi", "Thursday"), tr!("Vendredi", "Friday"), tr!("Samedi", "Saturday"), tr!("Dimanche", "Sunday")];
        let month = s.span == Span::Month;
        let most = w.days.values().map(|d| d.0).max().unwrap_or(1).max(1);
        let lines = w
            .days
            .iter()
            .map(|(day, (n, won, counted))| GsLine {
                title: ss(if s.span == Span::Year { month_name(day.month0() as usize) } else if month { tf!("Semaine du {}", "Week of {}", date_short(at(*day))) } else { names[day.weekday().num_days_from_monday() as usize].into() }),
                sub: ss(games_text(*n)),
                value: ss(if *counted > 0 { pct0(rate(*won, *counted)) } else { "–".into() }),
                note: ss(tr!("victoires", "wins")),
                tone: if *counted > 0 { good(won * 2 >= *counted) } else { 0 },
                bar: *n as f32 / most as f32,
                ..Default::default()
            })
            .collect();
        out.left = ms(vec![GsList { title: ss(if s.span == Span::Year { tr!("Mois par mois", "Month by month") } else if month { tr!("Semaine par semaine", "Week by week") } else { tr!("Jour par jour", "Day by day") }), note: ss(tr!("La barre montre le nombre de parties.", "The bar shows the number of games.")), lines: ms(lines) }]);
    }
    out
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key == "semaine-img" {
        let s = read(a);
        if s.w.count > 0 {
            crate::bande::share_card(a, card(&s), at(s.dates[1]), crate::offscreen());
        }
        return true;
    }
    if let Some(g) = key.strip_prefix("semaine-but:") {
        let mut set: BTreeMap<String, i64> = crate::store::load(GOALS).unwrap_or_default();
        let next = after(set.get(g).copied().unwrap_or(0));
        set.insert(g.into(), next);
        crate::store::save(GOALS, &set);
    } else if let Some(g) = key.strip_prefix("semaine-jeu:") {
        VIEW.with_borrow_mut(|v| v.1 = g.into());
    } else if let Some(k) = key.strip_prefix("semaine:") {
        VIEW.with_borrow_mut(|v| {
            v.0 = match k {
                "jour" => Span::Day,
                "1" => Span::Before,
                "mois" => Span::Month,
                "annee" => Span::Year,
                _ => Span::Week,
            }
        });
    } else {
        return false;
    }
    open(a);
    true
}

fn after(goal: i64) -> i64 {
    STEPS[(STEPS.iter().position(|x| *x == goal).unwrap_or(0) + 1) % STEPS.len()]
}

fn front(s: &Shown) -> String {
    s.w.games.first().map(|g| crate::welcome::back(g.0)).unwrap_or_default()
}

fn card(s: &Shown) -> BandeData {
    BandeData {
        title: ss(match s.span {
            Span::Day => tr!("Ma journée de jeu", "My day in games"),
            Span::Month => tr!("Mon mois de jeu", "My month in games"),
            Span::Year => tr!("Ma carte de joueur", "My player card"),
            _ => tr!("Ma semaine de jeu", "My week in games"),
        }),
        result: ss(games_text(s.w.count)),
        sub: ss(if s.time > 0 { format!("{}, {}", range(s), crate::temps::span(s.time)) } else { range(s) }),
        foot: ss("kairo.ethone.dev"),
        splash: ss(front(s)),
        players: ms(s
            .w
            .games
            .iter()
            .take(5)
            .map(|(g, n, won, counted)| BandePlayer { game: ss(g), icon: ss(""), name: ss(annee::label(g)), title: ss(if *counted > 0 { pct0(rate(*won, *counted)) } else { "–".into() }), text: ss(games_text(*n)) })
            .collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn weeks_start_on_monday_even_across_years() {
        assert_eq!(monday(day(2027, 1, 3), 0), day(2026, 12, 28));
        assert_eq!(monday(day(2027, 1, 4), 0), day(2027, 1, 4));
        assert_eq!(monday(day(2027, 1, 4), 1), day(2026, 12, 28));
    }

    #[test]
    fn periods_have_clean_edges() {
        let now = day(2027, 1, 14);
        assert_eq!(bounds(now, Span::Day), [day(2027, 1, 13), now, day(2027, 1, 15)]);
        assert_eq!(bounds(now, Span::Week), [day(2027, 1, 4), day(2027, 1, 11), day(2027, 1, 18)]);
        assert_eq!(bounds(now, Span::Before), [day(2026, 12, 28), day(2027, 1, 4), day(2027, 1, 11)]);
        assert_eq!(bounds(now, Span::Month), [day(2026, 12, 1), day(2027, 1, 1), day(2027, 2, 1)]);
        assert_eq!(bounds(day(2027, 1, 31), Span::Month)[2], day(2027, 2, 1));
        assert_eq!(bounds(now, Span::Year), [day(2026, 1, 1), day(2027, 1, 1), day(2028, 1, 1)]);
        assert_eq!([after(0), after(5), after(15)], [3, 10, 0]);
    }

    #[test]
    fn a_week_counts_only_its_games() {
        let from = day(2026, 12, 21);
        let dates = bounds(from, Span::Week);
        let p = |d: i64, h: i64, win: i64| Past { at: at(from + Duration::days(d)) + h * 3_600_000, win, ..Default::default() };
        let all = vec![("lol", vec![p(0, 10, 1), p(0, 12, 1), p(6, 23, 2), p(7, 0, 1), p(-1, 20, 1)]), ("spire", vec![p(3, 9, 1)]), ("tft", vec![p(9, 1, 1)])];
        let w = build(&all, dates);
        assert_eq!((w.count, w.before, w.games.clone()), (4, 1, vec![("lol", 3, 2, 3), ("spire", 1, 1, 1)]));
        assert_eq!((w.days[&from], w.days[&day(2026, 12, 27)], streak(&w.results)), ((2, 2, 2), (1, 0, 1), 3));
        let goals = targets(&w, &BTreeMap::from([("lol".to_string(), 3), ("cs2".to_string(), 5)]));
        assert!(goals.contains(&("lol", 3, 2)) && goals.contains(&("cs2", 5, 0)) && goals.contains(&("spire", 0, 1)));
        let mut s = Shown { w, span: Span::Week, game: String::new(), dates, time: 7200, known: vec!["lol", "spire"], goals };
        let out = show(&s);
        assert_eq!((out.big.value.as_str(), out.modes.row_count(), out.left.row_data(0).unwrap().lines.row_count(), out.ranks.row_count()), ("4", 2, 3, 3));
        s.w = Week::default();
        assert_eq!(show(&s).tip_title.as_str(), "Aucune partie sur cette période");
        assert_eq!(build(&all, bounds(from, Span::Month)).days.len(), 3);
        assert_eq!(build(&all, bounds(from, Span::Year)).days.len(), 1);
        assert_eq!(month_name(7), "Août");
    }
}
