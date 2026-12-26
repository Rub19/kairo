use crate::opgg::call;
use crate::page_misc::tft_color;
use crate::text::{d2, fr, pct1};
use crate::tft_kit::{open as open_kit, Kit};
use crate::{ms, on_ui, opt, spawn, ss, stat, App, Tp, TpTile, TpTrio, TpTrios};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::sync::Arc;

const SHOWN: usize = 12;

#[derive(Clone, Debug, PartialEq)]
struct Trio {
    items: Vec<String>,
    games: i64,
    place: f64,
    top4: f64,
    win: f64,
}

#[derive(Default)]
struct State {
    kit: Option<Arc<Kit>>,
    champ: String,
    q: String,
    best: bool,
    all: bool,
    list: Option<(Vec<Trio>, i64)>,
    err: String,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

fn parse(v: &Value) -> (Vec<Trio>, i64) {
    let rows = || v["data"].as_array().into_iter().flatten();
    let total = rows().filter_map(|x| x["totalChampionCount"].as_i64()).max().unwrap_or(0);
    let list = rows()
        .filter_map(|x| {
            let items: Vec<String> = x["itemNames"].as_array()?.iter().filter_map(|i| i.as_str().map(String::from)).collect();
            let n = |k: &str| x[k].as_f64();
            (items.len() == 3).then_some(Trio { items, games: x["itemCount"].as_i64()?, place: n("avgPlacement")?, top4: n("top4Rate")?, win: n("winRate")? })
        })
        .collect();
    (list, total)
}

fn pick<'a>(list: &'a [Trio], total: i64, best: bool, normal: impl Fn(&str) -> bool, all: bool) -> Vec<&'a Trio> {
    let floor = (total as f64 * 0.003).max(100.0) as i64;
    let mut out: Vec<&Trio> = list.iter().filter(|t| (!best || t.games >= floor) && (all || t.items.iter().all(|i| normal(i)))).collect();
    if best {
        out.sort_by(|a, b| a.place.total_cmp(&b.place).then(b.games.cmp(&a.games)));
    } else {
        out.sort_by_key(|t| -t.games);
    }
    out.truncate(SHOWN);
    out
}

pub fn open(a: &mut App, champ: Option<String>) {
    let champ = champ.unwrap_or_default();
    S.with_borrow_mut(|s| *s = State { champ: champ.clone(), best: s.best, all: s.all, ..Default::default() });
    let g = a.ui.global::<Tp>();
    g.set_q(ss(""));
    g.set_trios(TpTrios { loading: true, ..Default::default() });
    open_kit(a, |a, r| {
        S.with_borrow_mut(|s| match r {
            Ok(k) => s.kit = Some(k),
            Err(e) => s.err = e,
        });
        render(a);
        fetch(a);
    });
}

fn fetch(a: &App) {
    let Some(champ) = S.with_borrow(|s| s.kit.as_ref().filter(|k| k.units.contains(&s.champ)).map(|_| s.champ.clone())) else { return };
    let gen = a.gen;
    spawn(async move {
        let r = call("tft_get_champion_item_build", json!({ "champion_id": champ })).await.map(|v| parse(&v));
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            S.with_borrow_mut(|s| match r {
                Ok(l) => s.list = Some(l),
                Err(e) => s.err = crate::text::friendly_error(&e),
            });
            render(a);
        });
    });
}

fn view(s: &State) -> TpTrios {
    if !s.err.is_empty() {
        return TpTrios { error: ss(&s.err), ..Default::default() };
    }
    let Some(k) = &s.kit else { return TpTrios { loading: true, ..Default::default() } };
    if !k.units.contains(&s.champ) {
        let q = crate::text::fold(s.q.trim());
        let tiles = k.units.iter().map(|id| (id, k.unit(id))).filter(|(_, u)| crate::text::fold(&u.0).contains(&q)).map(|(id, (name, icon, cost))| TpTile { id: ss(format!("go:t-trios/{id}")), name: ss(name), icon: ss(icon), color: tft_color(cost), ..Default::default() }).collect();
        return TpTrios { pick: true, tiles: ms(tiles), ..Default::default() };
    }
    let (name, icon, cost) = k.unit(&s.champ);
    let mut out = TpTrios { name: ss(name), icon: ss(icon), color: tft_color(cost), loading: s.list.is_none(), ..Default::default() };
    out.sorts = ms(vec![opt("tp-tri:jeu", tr!("Les plus joués", "Most played"), !s.best), opt("tp-tri:place", tr!("Meilleure place", "Best placement"), s.best)]);
    out.kinds = ms(vec![opt("tp-objets:normal", tr!("Objets normaux", "Normal items"), !s.all), opt("tp-objets:tout", tr!("Tous les objets", "All items"), s.all)]);
    if let Some((list, total)) = &s.list {
        let normal = |i: &str| k.item(i).is_some_and(|x| x.kind == "core");
        out.rows = ms(pick(list, *total, s.best, normal, s.all || k.items.is_empty())
            .into_iter()
            .map(|t| {
                let items: Vec<(String, String)> = t.items.iter().map(|i| k.item(i).map(|x| (x.name.clone(), x.icon.clone())).unwrap_or_else(|| (crate::tft_kit::short(i, &k.d.set), String::new()))).collect();
                TpTrio {
                    names: ss(items.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" + ")),
                    icons: ms(items.iter().map(|x| ss(&x.1)).collect()),
                    stats: ms(vec![stat(d2(t.place), tr!("Place moyenne", "Average place"), 0), stat(pct1(t.top4), "Top 4", crate::good(t.top4 >= 0.5)), stat(pct1(t.win), tr!("1re place", "1st place"), 0), stat(fr(t.games), tr!("Parties", "Games"), 0)]),
                }
            })
            .collect());
    }
    out
}

fn render(a: &App) {
    a.ui.global::<Tp>().set_trios(S.with_borrow(view));
}

pub fn action(a: &mut App, key: &str) -> bool {
    if a.page() != "t-trios" {
        return false;
    }
    S.with_borrow_mut(|s| match key {
        "tp-tri:jeu" | "tp-tri:place" => s.best = key.ends_with("place"),
        "tp-objets:normal" | "tp-objets:tout" => s.all = key.ends_with("tout"),
        _ => {
            if let Some(q) = key.strip_prefix("tp-q:") {
                s.q = q.into();
            }
        }
    });
    if !key.starts_with("tp-") {
        return false;
    }
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trios_are_read_and_sorted() {
        let row = |items: Value, n: i64, place: f64| json!({"characterId": "DA_Jinx19", "itemNames": items, "totalChampionCount": 100_000, "itemCount": n, "winRate": 0.1, "top4Rate": 0.5, "avgPlacement": place});
        let v = json!({"data": [row(json!(["A", "B", "C"]), 5000, 4.2), row(json!(["A", "B", "D"]), 900, 3.8), row(json!(["A", "B", "Artefact"]), 7000, 3.5), row(json!(["A", "C", "D"]), 20, 1.2), row(json!(["A"]), 9000, 4.0), {"itemNames": null}]});
        let (list, total) = parse(&v);
        assert_eq!((list.len(), total), (4, 100_000));
        let normal = |i: &str| i != "Artefact";
        let games = |best, all| pick(&list, total, best, normal, all).iter().map(|t| t.games).collect::<Vec<_>>();
        assert_eq!(games(false, false), [5000, 900, 20]);
        assert_eq!(games(true, false), [900, 5000]);
        assert_eq!(games(true, true), [7000, 900, 5000]);
        assert_eq!(parse(&Value::Null), (vec![], 0));
    }
}
