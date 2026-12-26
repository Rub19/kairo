use crate::page_misc::tft_color;
use crate::tft_api::tft_decks;
use crate::tft_kit::{broken, copy, long, open as open_kit, paste, seal, short, unseal, Kit};
use crate::{ms, on_ui, opt, spawn, ss, store, App, Tp, TpList, TpRank, TpTile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use slint::{Color, ComponentHandle};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

const KEY: &str = "rw-mes-tiers";
const CODE: &str = "KTL";
const RANKS: [(&str, u32); 5] = [("S", 0xffff5c7a), ("A", 0xffff9f43), ("B", 0xfff2c94c), ("C", 0xff55b36a), ("D", 0xff5fa8e0)];
const DECK: usize = 8;

type Rows = [Vec<String>; 5];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    set: String,
    units: Rows,
    traits: Rows,
    decks: Rows,
    names: BTreeMap<String, (String, String)>,
}

impl Saved {
    fn rows(&mut self, kind: &str) -> &mut Rows {
        match kind {
            "traits" => &mut self.traits,
            "decks" => &mut self.decks,
            _ => &mut self.units,
        }
    }
}

#[derive(Default)]
struct State {
    kit: Option<Arc<Kit>>,
    decks: Vec<(String, String, String)>,
    kind: String,
    rank: usize,
    q: String,
    armed: bool,
    err: String,
    saved: Saved,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

fn put(rows: &mut Rows, id: &str, rank: usize) {
    let was = rows.iter().position(|r| r.iter().any(|x| x == id));
    for r in rows.iter_mut() {
        r.retain(|x| x != id);
    }
    if was != Some(rank) {
        rows[rank].push(id.into());
    }
}

fn encode(rows: &Rows, kind: &str, set: &str) -> String {
    let name = |id: &String| if kind == "decks" { id.chars().take(DECK).collect() } else { short(id, set) };
    let body: Vec<String> = rows.iter().zip(RANKS).filter(|(r, _)| !r.is_empty()).map(|(r, (l, _))| format!("{l}:{}", r.iter().map(name).collect::<Vec<_>>().join(","))).collect();
    seal(CODE, set, &format!("{kind}/{}", body.join("/")))
}

fn decode(code: &str, set: &str, known: impl Fn(&str, &str) -> Option<String>) -> Result<(String, Rows, usize), String> {
    let body = unseal(CODE, set, code)?;
    let mut parts = body.split('/');
    let kind = parts.next().filter(|k| ["units", "traits", "decks"].contains(k)).ok_or_else(broken)?.to_string();
    let mut rows = Rows::default();
    let (mut seen, mut lost) = (HashSet::new(), 0);
    for part in parts.filter(|p| !p.is_empty()) {
        let (letter, names) = part.split_once(':').ok_or_else(broken)?;
        let i = RANKS.iter().position(|r| r.0 == letter).ok_or_else(broken)?;
        if !rows[i].is_empty() {
            return Err(broken());
        }
        for name in names.split(',') {
            match known(&kind, name) {
                Some(id) if seen.insert(id.clone()) => rows[i].push(id),
                None if kind == "decks" => lost += 1,
                _ => return Err(broken()),
            }
        }
    }
    if seen.is_empty() {
        return Err(if lost > 0 { tr!("Ces decks ne sont plus dans la méta du moment", "These comps are no longer in the current meta").into() } else { broken() });
    }
    Ok((kind, rows, lost))
}

fn decks(list: &[Value], k: &Kit) -> Vec<(String, String, String)> {
    list.iter()
        .filter_map(|x| {
            let id = x["id"].as_str().filter(|i| i.len() >= DECK && i.bytes().all(|b| b.is_ascii_alphanumeric()))?;
            let icon = crate::tft_api::carry(x, &k.d).unwrap_or_default();
            Some((id.into(), crate::tft_api::deck_name(x), icon))
        })
        .collect()
}

pub fn open(a: &mut App) {
    S.with_borrow_mut(|s| *s = State { kind: if s.kind.is_empty() { "units".into() } else { s.kind.clone() }, saved: store::load(KEY).unwrap_or_default(), ..Default::default() });
    let g = a.ui.global::<Tp>();
    g.set_q(ss(""));
    g.set_list(TpList { loading: true, ..Default::default() });
    open_kit(a, |a, r| {
        S.with_borrow_mut(|s| match r {
            Ok(k) => {
                if s.saved.set != k.d.set {
                    s.saved = Saved { set: k.d.set.clone(), ..Default::default() };
                }
                s.kit = Some(k);
            }
            Err(e) => s.err = e,
        });
        render(a);
        let gen = a.gen;
        spawn(async move {
            let Ok(r) = tft_decks().await else { return };
            on_ui(move |a| {
                if a.gen == gen {
                    S.with_borrow_mut(|s| s.decks = s.kit.as_ref().map(|k| decks(&r.decks, k)).unwrap_or_default());
                    render(a);
                }
            });
        });
    });
}

fn tile(s: &State, k: &Kit, id: &str) -> TpTile {
    let (name, icon, color) = match s.kind.as_str() {
        "units" => {
            let (n, i, c) = k.unit(id);
            (n, i, tft_color(c))
        }
        "traits" => k.d.traits.get(id).map(|x| (x.name.clone(), x.icon.clone(), Color::default())).unwrap_or_default(),
        _ => s.decks.iter().find(|d| d.0 == id).map(|d| (d.1.clone(), d.2.clone())).or_else(|| s.saved.names.get(id).cloned()).map(|(n, i)| (n, i, Color::default())).unwrap_or_default(),
    };
    TpTile { id: ss(format!("tl-mettre:{id}")), name: ss(name), icon: ss(icon), color, ..Default::default() }
}

fn view(s: &mut State) -> TpList {
    if !s.err.is_empty() {
        return TpList { error: ss(&s.err), ..Default::default() };
    }
    let Some(k) = s.kit.clone() else { return TpList { loading: true, ..Default::default() } };
    let kind = s.kind.clone();
    let rows = s.saved.rows(&kind).clone();
    let done: HashSet<&String> = rows.iter().flatten().collect();
    let all: Vec<String> = match kind.as_str() {
        "units" => k.units.clone(),
        "traits" => k.traits.clone(),
        _ => s.decks.iter().map(|d| d.0.clone()).collect(),
    };
    let q = crate::text::fold(s.q.trim());
    let left: Vec<TpTile> = all.iter().filter(|id| !done.contains(id)).map(|id| tile(s, &k, id)).filter(|t| crate::text::fold(&t.name).contains(&q)).collect();
    TpList {
        kinds: ms([("units", "Champions"), ("traits", tr!("Traits", "Traits")), ("decks", tr!("Decks méta", "Meta comps"))].map(|(x, l)| opt(format!("tl-type:{x}"), l, x == kind)).to_vec()),
        wide: kind != "units",
        ranks: ms(RANKS.iter().enumerate().map(|(i, (l, c))| TpRank { letter: ss(l), key: ss(format!("tl-niveau:{i}")), on: i == s.rank, color: Color::from_argb_encoded(*c), tiles: ms(rows[i].iter().map(|id| tile(s, &k, id)).collect()) }).collect()),
        hint: ss(tf!("Clique sur une lettre, puis sur ce que tu veux mettre en {}.", "Click a letter, then what you want to put in {}.", RANKS[s.rank].0)),
        none: ss(if !left.is_empty() { "" } else if !q.is_empty() { tr!("Aucun résultat.", "No results.") } else if all.is_empty() { tr!("La liste des decks n'est pas disponible pour l'instant.", "The comp list isn't available right now.") } else { tr!("Tout est rangé.", "Everything is ranked.") }),
        left: ms(left),
        some: !done.is_empty(),
        armed: s.armed,
        ..Default::default()
    }
}

fn render(a: &App) {
    a.ui.global::<Tp>().set_list(S.with_borrow_mut(view));
}

fn keep(s: &mut State) {
    let used: HashSet<String> = s.saved.decks.iter().flatten().cloned().collect();
    for d in s.decks.iter().filter(|d| used.contains(&d.0)) {
        s.saved.names.insert(d.0.clone(), (d.1.clone(), d.2.clone()));
    }
    s.saved.names.retain(|id, _| used.contains(id));
    store::save(KEY, &s.saved);
}

pub fn action(a: &mut App, key: &str) -> bool {
    if a.page() != "t-liste" || !(key.starts_with("tl-") || key.starts_with("tp-q:")) {
        return false;
    }
    let mut say = String::new();
    let mut code = None;
    let done = S.with_borrow_mut(|s| {
        let Some(k) = s.kit.clone() else { return false };
        let kind = s.kind.clone();
        let armed = std::mem::take(&mut s.armed);
        if let Some(q) = key.strip_prefix("tp-q:") {
            s.q = q.into();
        } else if let Some(x) = key.strip_prefix("tl-type:").filter(|x| ["units", "traits", "decks"].contains(x)) {
            s.kind = x.into();
        } else if let Some(i) = key.strip_prefix("tl-niveau:").and_then(|x| x.parse::<usize>().ok()).filter(|i| *i < 5) {
            s.rank = i;
        } else if let Some(id) = key.strip_prefix("tl-mettre:") {
            let rank = s.rank;
            put(s.saved.rows(&kind), id, rank);
            keep(s);
        } else if key == "tl-vider" {
            if armed {
                *s.saved.rows(&kind) = Rows::default();
                keep(s);
            } else {
                s.armed = true;
            }
        } else if key == "tl-copier" {
            code = Some(encode(s.saved.rows(&kind), &kind, &k.d.set));
        } else if key == "tl-coller" {
            let set = k.d.set.clone();
            let known = |kind: &str, name: &str| match kind {
                "units" => long(name, &set, k.units.iter()),
                "traits" => long(name, &set, k.traits.iter()),
                _ => s.decks.iter().find(|d| name.len() == DECK && d.0.starts_with(name)).map(|d| d.0.clone()),
            };
            match decode(&paste(), &set, known) {
                Ok((kind, rows, lost)) => {
                    *s.saved.rows(&kind) = rows;
                    s.kind = kind;
                    keep(s);
                    say = if lost > 0 { tf!("Tier list ajoutée. Decks sortis de la méta, donc ignorés : {lost}", "Tier list added. Comps no longer in the meta, so skipped: {lost}") } else { tr!("Tier list ajoutée", "Tier list added").into() };
                }
                Err(e) => say = e,
            }
        }
        true
    });
    if let Some(c) = code {
        copy(a, c);
    }
    if !say.is_empty() {
        a.toast(say);
    }
    if done {
        render(a);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tft_kit::sample;

    fn known(k: &Kit) -> impl Fn(&str, &str) -> Option<String> + '_ {
        |kind, name| match kind {
            "units" => long(name, "19", k.units.iter()),
            "traits" => long(name, "19", k.traits.iter()),
            _ => (name == "abcdef01").then(|| "abcdef0123456789".to_string()),
        }
    }

    #[test]
    fn ranking_moves_and_removes() {
        let mut r = Rows::default();
        put(&mut r, "x", 0);
        put(&mut r, "y", 0);
        put(&mut r, "x", 3);
        assert_eq!((r[0].clone(), r[3].clone()), (vec!["y".to_string()], vec!["x".to_string()]));
        put(&mut r, "x", 3);
        assert!(r[3].is_empty());
    }

    #[test]
    fn codes_come_back_the_same() {
        let k = sample();
        let mut rows = Rows::default();
        for (i, id) in k.units.iter().enumerate() {
            rows[i % 5].push(id.clone());
        }
        let code = encode(&rows, "units", "19");
        assert!(code.len() < 2000);
        assert_eq!(decode(&code, "19", known(&k)), Ok(("units".into(), rows, 0)));
        let mut rows = Rows::default();
        rows[4] = vec![k.traits[0].clone()];
        assert_eq!(decode(&encode(&rows, "traits", "19"), "19", known(&k)).unwrap().1, rows);
    }

    #[test]
    fn strange_codes_never_get_in() {
        let k = sample();
        for body in ["", "units", "units/", "autre/S:Jinx", "units/S", "units/Z:Jinx", "units/S:Inconnu", "units/S:Jinx,Jinx", "units/S:Jinx/A:Jinx", "units/S:Jinx/S:Ahri", "units/S:", "units/S:,", "units//:", "decks/S:zzzzzzzz"] {
            assert!(decode(&seal(CODE, "19", body), "19", known(&k)).is_err(), "{body}");
        }
        assert_eq!(decode(&seal(CODE, "19", "decks/S:abcdef01,zzzzzzzz"), "19", known(&k)).unwrap().2, 1);
    }
}
