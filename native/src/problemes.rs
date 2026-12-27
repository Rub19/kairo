use crate::echiquier::{cells, search, why, Move, Pos, START};
use crate::{ms, ss, App, ProblemData};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::time::Duration;

const KEY: &str = "rw-echecs-problemes";
const MOST: usize = 60;
const CLOSE: i32 = 50;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Problem {
    pub game: i64,
    pub ply: usize,
    pub line: String,
    pub foe: String,
    pub best: [i8; 3],
    pub value: i32,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Ask,
    Check,
    Wrong,
    Right,
    Shown,
}

#[derive(Default)]
struct Play {
    list: Vec<Problem>,
    at: usize,
    pos: Option<Pos>,
    last: Option<Move>,
    sel: Option<u8>,
    tried: Option<Move>,
    state: State,
    gen: u64,
}

thread_local!(static PLAY: RefCell<Play> = RefCell::new(Play::default()));

pub fn pack(m: Move) -> [i8; 3] {
    [m.from as i8, m.to as i8, m.promo]
}

fn replay(line: &str) -> Option<(Pos, Option<Move>)> {
    let (mut p, mut last) = (Pos::read(START)?, None);
    for w in line.split_whitespace() {
        let m = crate::revue::read(&p, w)?;
        p = p.play(m);
        last = Some(m);
    }
    Some((p, last))
}

fn merge(old: Vec<Problem>, new: Vec<Problem>) -> Vec<Problem> {
    let mut out = old;
    for p in new {
        if !out.iter().any(|x| x.game == p.game && x.ply == p.ply) {
            out.push(p);
        }
    }
    let extra = out.len().saturating_sub(MOST);
    for _ in 0..extra {
        let i = out.iter().position(|x| x.done).unwrap_or(0);
        out.remove(i);
    }
    out
}

pub fn learn(new: Vec<Problem>) {
    if new.is_empty() {
        return;
    }
    let old: Vec<Problem> = crate::store::load(KEY).unwrap_or_default();
    let all = merge(old.clone(), new);
    if all != old {
        crate::store::save(KEY, &all);
    }
}

impl Play {
    fn best(&self) -> Option<Move> {
        let [from, to, promo] = self.list.get(self.at)?.best;
        self.pos.as_ref()?.legal().into_iter().find(|m| pack(*m) == [from, to, promo])
    }

    fn set(&mut self, at: usize) {
        self.at = at;
        self.gen += 1;
        (self.sel, self.tried, self.state) = (None, None, State::Ask);
        (self.pos, self.last) = self.list.get(at).and_then(|p| replay(&p.line)).map_or((None, None), |x| (Some(x.0), x.1));
    }

    fn next(&mut self) {
        let n = self.list.len();
        let to = (1..=n).map(|k| (self.at + k) % n).find(|i| !self.list[*i].done).unwrap_or(if n > 0 { (self.at + 1) % n } else { 0 });
        self.set(to);
    }

    fn touch(&mut self, sq: u8) -> Option<Move> {
        if !matches!(self.state, State::Ask | State::Wrong) {
            return None;
        }
        let p = self.pos.as_ref()?;
        let same = p.legal().into_iter().filter(|m| Some(m.from) == self.sel && m.to == sq).max_by_key(|m| m.promo);
        if same.is_none() {
            let own = p.b[sq as usize] != 0 && (p.b[sq as usize] > 0) == p.white;
            self.sel = (own && self.sel != Some(sq)).then_some(sq);
            return None;
        }
        self.sel = None;
        self.tried = same;
        if same == self.best() {
            self.win();
            return None;
        }
        self.state = State::Check;
        same
    }

    fn win(&mut self) {
        self.state = State::Right;
        if let Some(p) = self.list.get_mut(self.at) {
            p.done = true;
        }
        crate::store::save(KEY, &self.list);
    }

    fn view(&self) -> ProblemData {
        let done = self.list.iter().filter(|p| p.done).count();
        let mut out = ProblemData { count: ss(tf!("{done} sur {} trouvés", "{done} of {} solved", self.list.len())), ..Default::default() };
        let (Some(p), Some(pos)) = (self.list.get(self.at), &self.pos) else {
            out.empty = true;
            return out;
        };
        let goals: Vec<u8> = self.sel.map(|s| pos.legal().into_iter().filter(|m| m.from == s).map(|m| m.to).collect()).unwrap_or_default();
        let best = self.best();
        let open = matches!(self.state, State::Right | State::Shown);
        let shown = self.tried.filter(|_| self.state == State::Right).or(best);
        out.cells = ms(cells(pos, !pos.white, self.sel, &goals, self.last.as_ref(), shown.filter(|_| open).as_ref()));
        out.title = ss(if pos.white { tr!("Aux blancs de jouer", "White to move") } else { tr!("Aux noirs de jouer", "Black to move") });
        out.sub = ss(tf!("Ta partie contre {}, coup {}", "Your game against {}, move {}", if p.foe.is_empty() { tr!("un anonyme", "an anonymous player") } else { &p.foe }, p.ply / 2 + 1));
        (out.text, out.tone) = match self.state {
            State::Ask => (ss(tr!("Tu t'étais trompé ici. Trouve un meilleur coup.", "You made a mistake here. Find a better move.")), 0),
            State::Check => (ss(tr!("Kairo vérifie ton coup.", "Kairo is checking your move.")), 0),
            State::Wrong => (ss(tr!("Pas encore. Essaie un autre coup.", "Not yet. Try another move.")), 2),
            State::Right => (ss(tr!("Trouvé, bravo.", "Solved, well done.")), 1),
            State::Shown => (ss(tr!("Voici un bon coup.", "Here is a good move.")), 0),
        };
        if let Some(m) = best.filter(|_| open) {
            out.best = ss(crate::revue::write(pos, m));
            out.why = ss(why(pos, m, p.value));
        }
        out.open = open;
        out
    }
}

pub fn open(a: &mut App) {
    PLAY.with_borrow_mut(|p| {
        let kept = p.list.get(p.at).map(|x| (x.game, x.ply));
        p.list = crate::store::load(KEY).unwrap_or_default();
        let at = p.list.iter().position(|x| kept == Some((x.game, x.ply)) && !x.done).or_else(|| p.list.iter().position(|x| !x.done)).unwrap_or(0);
        p.set(at);
    });
    render(a);
}

fn render(a: &App) {
    a.data().set_problem(PLAY.with_borrow(Play::view));
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(k) = key.strip_prefix("pb-") else { return false };
    let check = PLAY.with_borrow_mut(|p| {
        match k {
            "suivant" => p.next(),
            "voir" if p.state != State::Right => p.state = State::Shown,
            _ => {
                let sq = k.strip_prefix("case:").and_then(|x| x.parse::<u8>().ok()).filter(|x| *x < 64)?;
                let m = p.touch(sq)?;
                return Some((p.pos.as_ref()?.play(m), p.list.get(p.at)?.value, p.gen));
            }
        }
        None
    });
    render(a);
    if let Some((pos, value, gen)) = check {
        std::thread::spawn(move || {
            let reply = search(&pos, &[], 12, Duration::from_millis(500)).first().map_or(if pos.check() { crate::echiquier::MATE } else { 0 }, |x| -x.1);
            crate::on_ui(move |a| {
                PLAY.with_borrow_mut(|p| {
                    if p.gen == gen && p.state == State::Check {
                        if value - reply <= CLOSE { p.win() } else { p.state = State::Wrong }
                    }
                });
                if a.page() == "e-problemes" {
                    render(a);
                }
            });
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mate() -> Problem {
        let (p, _) = replay("f3 e5 g4").unwrap();
        let m = crate::revue::read(&p, "Qh4#").unwrap();
        Problem { game: 1, ply: 3, line: "f3 e5 g4".into(), best: pack(m), value: 9000, ..Default::default() }
    }

    #[test]
    fn the_right_move_solves_and_others_are_checked() {
        let mut p = Play { list: vec![mate()], ..Default::default() };
        p.set(0);
        assert!(!p.pos.as_ref().unwrap().white && p.best().is_some());
        assert_eq!(p.touch(3), None);
        assert_eq!(p.sel, Some(3));
        let other = p.touch(12);
        assert_eq!((other, p.sel), (None, Some(12).filter(|_| p.pos.as_ref().unwrap().b[12] < 0)));
        p.sel = Some(3);
        let near = p.touch(21).unwrap();
        assert_eq!((near.from, near.to, p.state), (3, 21, State::Check));
        assert!(p.touch(3).is_none() && p.sel.is_none());
        let v = p.view();
        assert!(!v.open && !v.empty && v.best.is_empty());
        assert!(Play::default().view().empty);
    }

    #[test]
    fn problems_are_kept_once_and_old_solved_ones_leave_first() {
        let p = |game, done| Problem { game, done, ..Default::default() };
        assert_eq!(merge(vec![p(1, true)], vec![p(1, false), p(2, false)]), vec![p(1, true), p(2, false)]);
        let many: Vec<Problem> = (0..MOST as i64).map(|i| p(i, i == 5)).collect();
        let l = merge(many, vec![p(100, false)]);
        assert!(l.len() == MOST && !l.iter().any(|x| x.game == 5) && l.iter().any(|x| x.game == 0));
        assert!(replay("e4 zz").is_none());
    }
}
