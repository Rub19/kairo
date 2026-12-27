use crate::annee::{self, Past};
use crate::text::{ago, now_ms, pct0};
use crate::{good, ms, ss, App, GsLine, GsList};
use chrono::{Datelike, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const KEY: &str = "rw-seances";
const SHORT: i64 = 10 * 60_000;
const LATE: i64 = 3 * 60_000;
const MOST: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub game: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Default)]
pub struct Watch {
    open: BTreeMap<&'static str, i64>,
}

impl Watch {
    pub fn see(&mut self, now: &[&'static str], t: i64) -> Vec<Session> {
        let closed: Vec<&'static str> = self.open.keys().filter(|g| !now.contains(g)).copied().collect();
        let out = closed.iter().filter_map(|g| Some(Session { game: g.to_string(), start: self.open.remove(g)?, end: t })).filter(|s| s.end - s.start >= SHORT).collect();
        now.iter().for_each(|g| {
            self.open.entry(g).or_insert(t);
        });
        out
    }
}

fn result(s: &Session, games: &[Past]) -> (usize, usize, usize) {
    let mine: Vec<&Past> = games.iter().filter(|p| p.at >= s.start - LATE && p.at <= s.end).collect();
    (mine.len(), mine.iter().filter(|p| p.win == 1).count(), mine.iter().filter(|p| matches!(p.win, 1 | 2)).count())
}

fn games_of(a: &App, s: &Session) -> Vec<Past> {
    let year = |t: i64| chrono::Local.timestamp_millis_opt(t).single().map_or(0, |d| d.year());
    (year(s.start)..=year(s.end)).flat_map(|y| annee::of(a, y, &s.game).games).collect()
}

fn text(s: &Session, (n, won, counted): (usize, usize, usize)) -> String {
    let time = crate::temps::span((s.end - s.start) / 1000);
    let name = annee::label(&s.game);
    match (n, counted) {
        (0, _) => tf!("Session {name} terminée : {time}.", "{name} session over: {time}."),
        (_, 0) => tf!("Session {name} terminée : {time}, {n} parties.", "{name} session over: {time}, {n} games."),
        _ => tf!("Session {name} terminée : {time}, victoires : {won} sur {counted}.", "{name} session over: {time}, wins: {won} of {counted}."),
    }
}

pub fn keep(new: Vec<Session>) {
    if new.is_empty() {
        return;
    }
    let mut all: Vec<Session> = crate::store::load(KEY).unwrap_or_default();
    all.splice(0..0, new.iter().rev().cloned());
    all.truncate(MOST);
    crate::store::save(KEY, &all);
    crate::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        annee::sweep();
        crate::on_ui(move |a| {
            if let Some(s) = new.last() {
                let games = games_of(a, s);
                a.toast(text(s, result(s, &games)));
            }
        });
    });
}

pub fn list(a: &App, game: &str) -> Option<GsList> {
    let all: Vec<Session> = crate::store::load(KEY).unwrap_or_default();
    let lines: Vec<GsLine> = all.iter().filter(|s| (game.is_empty() || s.game == game) && s.end <= now_ms()).take(5).map(|s| line(s, result(s, &games_of(a, s)))).collect();
    (!lines.is_empty()).then(|| GsList { title: ss(tr!("Tes dernières sessions", "Your latest sessions")), note: ss(tr!("Du lancement du jeu à sa fermeture.", "From opening the game to closing it.")), lines: ms(lines) })
}

fn line(s: &Session, (n, won, counted): (usize, usize, usize)) -> GsLine {
    let time = crate::temps::span((s.end - s.start) / 1000);
    GsLine {
        title: ss(annee::label(&s.game)),
        sub: ss(format!("{}, {time}", ago(s.end))),
        value: ss(if counted > 0 { pct0(won as f64 / counted as f64) } else { "–".into() }),
        note: ss(if n > 1 { tf!("{n} parties", "{n} games") } else if n == 1 { tr!("1 partie", "1 game").into() } else { String::new() }),
        tone: if counted > 0 { good(won * 2 >= counted) } else { 0 },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_runs_from_open_to_close() {
        let mut w = Watch::default();
        assert!(w.see(&["cs2"], 0).is_empty());
        assert!(w.see(&["cs2", "lol"], 5_000).is_empty());
        let l = w.see(&["lol"], SHORT + 1);
        assert_eq!(l, vec![Session { game: "cs2".into(), start: 0, end: SHORT + 1 }]);
        assert!(w.see(&[], 20_000).is_empty());
        assert!(w.see(&["cs2"], 30_000).is_empty() && w.see(&[], 40_000).is_empty());
    }

    #[test]
    fn a_session_counts_its_own_games() {
        let s = Session { game: "cs2".into(), start: 10_000_000, end: 17_200_000 };
        let p = |at: i64, win: i64| Past { at, win, ..Default::default() };
        let r = result(&s, &[p(9_000_000, 1), p(9_900_000, 1), p(12_000_000, 2), p(13_000_000, 0), p(18_000_000, 1)]);
        assert_eq!(r, (3, 1, 2));
        assert_eq!(text(&s, r), "Session Counter-Strike 2 terminée : 2 h 00, victoires : 1 sur 2.");
        assert!(text(&s, (0, 0, 0)).ends_with("2 h 00."));
    }
}
