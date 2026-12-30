use crate::page_misc::tft_color;
use crate::tft_kit::{broken, copy, long, open as open_kit, paste, seal, short, unseal, Kit};
use crate::{ms, opt, ss, store, App, Tp, TpBoard, TpCell, TpTile, TpTrait};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

const KEY: &str = "rw-mes-compos";
const CODE: &str = "KTP";
const CELLS: usize = 28;
const MAX: usize = 30;
const KINDS: [&str; 4] = ["core", "radiant", "artifact", "emblem"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Piece {
    cell: usize,
    unit: String,
    stars: i64,
    items: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Comp {
    name: String,
    set: String,
    pieces: Vec<Piece>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    comps: Vec<Comp>,
    at: usize,
}

#[derive(Default)]
struct State {
    kit: Option<Arc<Kit>>,
    saved: Saved,
    sel: Option<usize>,
    kind: String,
    q: String,
    armed: bool,
    err: String,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

fn fresh_name(comps: &[Comp]) -> String {
    let name = |n: usize| tf!("Ma compo {n}", "My comp {n}");
    (1..).map(name).find(|n| comps.iter().all(|c| c.name != *n)).unwrap_or_default()
}

impl Saved {
    fn ready(&mut self, set: &str) {
        for c in &mut self.comps {
            let mut seen = HashSet::new();
            c.pieces.retain(|p| p.cell < CELLS && seen.insert(p.cell));
            for p in &mut c.pieces {
                p.stars = p.stars.clamp(1, 3);
                p.items.truncate(3);
            }
        }
        if self.comps.is_empty() {
            self.comps.push(Comp { name: fresh_name(&[]), set: set.into(), ..Default::default() });
        }
        self.at = self.at.min(self.comps.len() - 1);
    }

    fn comp(&mut self) -> &mut Comp {
        &mut self.comps[self.at]
    }
}

impl Comp {
    fn at(&mut self, cell: usize) -> Option<&mut Piece> {
        self.pieces.iter_mut().find(|p| p.cell == cell)
    }

    fn add(&mut self, unit: &str, wanted: Option<usize>) -> Option<usize> {
        let taken: HashSet<usize> = self.pieces.iter().map(|p| p.cell).collect();
        let cell = wanted.filter(|c| !taken.contains(c)).or_else(|| (0..CELLS).find(|c| !taken.contains(c)))?;
        self.pieces.push(Piece { cell, unit: unit.into(), stars: 2, items: vec![] });
        Some(cell)
    }

    fn shift(&mut self, from: usize, to: usize) {
        for p in &mut self.pieces {
            if p.cell == from {
                p.cell = to;
            } else if p.cell == to {
                p.cell = from;
            }
        }
    }
}

fn encode(c: &Comp, set: &str) -> String {
    let mut l = c.pieces.clone();
    l.sort_by_key(|p| p.cell);
    let one = |p: &Piece| [p.cell.to_string(), p.stars.to_string(), short(&p.unit, set)].into_iter().chain(p.items.iter().map(|i| short(i, set))).collect::<Vec<_>>().join(".");
    seal(CODE, set, &l.iter().map(one).collect::<Vec<_>>().join("/"))
}

fn decode(code: &str, k: &Kit) -> Result<Vec<Piece>, String> {
    let set = &k.d.set;
    let body = unseal(CODE, set, code)?;
    let small = |s: Option<&str>| s.filter(|x| x.len() <= 2).and_then(|x| x.parse::<usize>().ok()).ok_or_else(broken);
    let mut out: Vec<Piece> = vec![];
    for part in body.split('/') {
        let mut f = part.split('.');
        let cell = small(f.next())?;
        let stars = small(f.next())? as i64;
        let unit = f.next().and_then(|n| long(n, set, k.units.iter())).ok_or_else(broken)?;
        let items = f.map(|n| k.items.iter().filter(|i| KINDS.contains(&i.kind.as_str())).find(|i| short(&i.id, set) == n).map(|i| i.id.clone()).ok_or_else(broken)).collect::<Result<Vec<_>, _>>()?;
        if cell >= CELLS || !(1..=3).contains(&stars) || items.len() > 3 || out.iter().any(|p| p.cell == cell) {
            return Err(broken());
        }
        out.push(Piece { cell, unit, stars, items });
    }
    Ok(out)
}

pub fn open(a: &mut App) {
    S.with_borrow_mut(|s| *s = State { kind: "units".into(), saved: store::load(KEY).unwrap_or_default(), ..Default::default() });
    let g = a.ui.global::<Tp>();
    g.set_q(ss(""));
    g.set_board(TpBoard { loading: true, ..Default::default() });
    open_kit(a, |a, r| {
        S.with_borrow_mut(|s| match r {
            Ok(k) => {
                s.saved.ready(&k.d.set);
                s.kit = Some(k);
            }
            Err(e) => s.err = e,
        });
        render(a);
    });
}

fn traits(c: &Comp, k: &Kit) -> Vec<TpTrait> {
    let Some(syn) = k.syn.as_ref().filter(|_| c.set == k.d.set) else { return vec![] };
    syn.active(c.pieces.iter().map(|p| (p.unit.as_str(), p.stars, &p.items[..])))
        .into_iter()
        .map(|t| {
            let info = k.d.traits.get(&t.id).cloned().unwrap_or_default();
            let steps = if t.steps.len() > 1 || t.steps.first().is_some_and(|s| *s > 1) { t.steps.iter().map(i64::to_string).collect::<Vec<_>>().join("/") } else { String::new() };
            TpTrait { icon: ss(info.icon), name: ss(info.name), n: ss(t.count.to_string()), on: t.on(), steps: ss(steps) }
        })
        .collect()
}

fn view(s: &mut State) -> TpBoard {
    if !s.err.is_empty() {
        return TpBoard { error: ss(&s.err), ..Default::default() };
    }
    let Some(k) = s.kit.clone() else { return TpBoard { loading: true, ..Default::default() } };
    let c = s.saved.comp().clone();
    let pic = |i: &String| k.item(i).map(|x| ss(&x.icon)).unwrap_or_default();
    let cells = (0..CELLS)
        .map(|i| {
            let on = s.sel == Some(i);
            let Some(p) = c.pieces.iter().find(|p| p.cell == i) else { return TpCell { on, label: ss(tf!("Case {}", "Hex {}", i + 1)), ..Default::default() } };
            let (name, icon, cost) = k.unit(&p.unit);
            TpCell { label: ss(tf!("{name}, case {}", "{name}, hex {}", i + 1)), name: ss(name), icon: ss(icon), color: tft_color(cost), stars: p.stars as i32, items: ms(p.items.iter().map(pic).collect()), on, full: true }
        })
        .collect();
    let q = crate::text::fold(s.q.trim());
    let hit = |n: &str| crate::text::fold(n).contains(&q);
    let pool: Vec<TpTile> = if s.kind == "units" {
        k.units.iter().map(|id| (id, k.unit(id))).filter(|(_, u)| hit(&u.0)).map(|(id, (name, icon, cost))| TpTile { id: ss(format!("tb-champion:{id}")), name: ss(name), icon: ss(icon), color: tft_color(cost), ..Default::default() }).collect()
    } else {
        k.items.iter().filter(|i| i.kind == s.kind && hit(&i.name)).map(|i| TpTile { id: ss(format!("tb-objet:{}", i.id)), name: ss(&i.name), icon: ss(&i.icon), ..Default::default() }).collect()
    };
    let picked = s.sel.and_then(|i| c.pieces.iter().find(|p| p.cell == i));
    let traits = traits(&c, &k);
    let old = c.set != k.d.set;
    TpBoard {
        cells: ms(cells),
        count: ss(match c.pieces.len() {
            1 => tr!("1 champion", "1 champion").to_string(),
            n => tf!("{n} champions", "{n} champions"),
        }),
        note: ss(if old {
            tf!("Cette compo date du set {}.", "This comp is from set {}.", c.set)
        } else if k.syn.is_none() {
            tf!("Kairo ne connaît pas encore les traits du set {}. Une mise à jour les ajoutera.", "Kairo doesn't know the traits of set {} yet. An update will add them.", k.d.set)
        } else if traits.is_empty() {
            tr!("Pose des champions pour voir leurs traits.", "Place champions to see their traits.").into()
        } else {
            String::new()
        }),
        traits: ms(traits),
        comps: ms(s.saved.comps.iter().enumerate().map(|(i, x)| opt(format!("tb-ouvrir:{i}"), &x.name, i == s.saved.at)).collect()),
        name: ss(&c.name),
        picked: picked.is_some(),
        picked_name: ss(picked.map(|p| k.unit(&p.unit).0).unwrap_or_default()),
        picked_stars: ms((1..=3).map(|n| opt(format!("tb-etoiles:{n}"), "★".repeat(n), picked.is_some_and(|p| p.stars == n as i64))).collect()),
        picked_items: ms(picked.map(|p| p.items.iter().enumerate().map(|(i, id)| TpTile { id: ss(format!("tb-retirer:{i}")), name: ss(k.item(id).map(|x| x.name.as_str()).unwrap_or_default()), icon: pic(id), ..Default::default() }).collect()).unwrap_or_default()),
        kinds: ms([("units", "Champions"), ("core", tr!("Objets", "Items")), ("radiant", tr!("Radieux", "Radiant")), ("artifact", tr!("Artefacts", "Artifacts")), ("emblem", tr!("Emblèmes", "Emblems"))].map(|(x, l)| opt(format!("tb-type:{x}"), l, s.kind == x)).to_vec()),
        wide: s.kind != "units",
        none: ss(if !pool.is_empty() { "" } else if q.is_empty() { tr!("La liste des objets n'est pas disponible pour l'instant.", "The item list isn't available right now.") } else { tr!("Aucun résultat.", "No results.") }),
        pool: ms(pool),
        some: !c.pieces.is_empty(),
        armed: s.armed,
        ..Default::default()
    }
}

fn render(a: &App) {
    let g = a.ui.global::<Tp>();
    let v = S.with_borrow_mut(view);
    if g.get_name() != v.name {
        g.set_name(v.name.clone());
    }
    g.set_board(v);
}

fn act(s: &mut State, k: &Kit, key: &str) -> Result<Option<String>, String> {
    let armed = std::mem::take(&mut s.armed);
    let (verb, arg) = key.split_once(':').unwrap_or((key, ""));
    let n = arg.parse::<usize>().ok();
    let full = || tf!("{MAX} compos au plus : supprimes-en une d'abord", "{MAX} comps at most: delete one first");
    match verb {
        "tp-q" => s.q = arg.into(),
        "tb-type" => s.kind = arg.into(),
        "tb-case" => {
            let Some(i) = n.filter(|i| *i < CELLS) else { return Ok(None) };
            let from = s.sel.take();
            let c = s.saved.comp();
            let held = from.is_some_and(|f| c.at(f).is_some());
            match from {
                Some(f) if f == i => {}
                Some(f) if held => c.shift(f, i),
                _ => s.sel = Some(i),
            }
        }
        "tb-champion" if k.units.iter().any(|u| u == arg) => {
            let sel = s.sel;
            s.sel = Some(s.saved.comp().add(arg, sel).ok_or_else(|| tr!("Le plateau est plein", "The board is full").to_string())?);
        }
        "tb-objet" if k.item(arg).is_some() => {
            let sel = s.sel;
            let piece = sel.and_then(|i| s.saved.comp().at(i)).ok_or_else(|| tr!("Choisis d'abord un champion sur le plateau", "Pick a champion on the board first").to_string())?;
            if piece.items.len() >= 3 {
                return Err(tr!("Ce champion a déjà 3 objets", "This champion already has 3 items").into());
            }
            piece.items.push(arg.into());
        }
        "tb-retirer" | "tb-etoiles" => {
            let (Some(i), Some(sel)) = (n, s.sel) else { return Ok(None) };
            let Some(p) = s.saved.comp().at(sel) else { return Ok(None) };
            if verb == "tb-etoiles" {
                p.stars = i.clamp(1, 3) as i64;
            } else if i < p.items.len() {
                p.items.remove(i);
            }
        }
        "tb-enlever" => {
            if let Some(i) = s.sel.take() {
                s.saved.comp().pieces.retain(|p| p.cell != i);
            }
        }
        "tb-nom" => {
            let name: String = arg.trim().chars().take(40).collect();
            if !name.is_empty() {
                s.saved.comp().name = name;
            }
        }
        "tb-ouvrir" => {
            if let Some(i) = n.filter(|i| *i < s.saved.comps.len()) {
                s.saved.at = i;
                s.sel = None;
            }
        }
        "tb-nouvelle" => {
            if s.saved.comps.len() >= MAX {
                return Err(full());
            }
            let name = fresh_name(&s.saved.comps);
            s.saved.comps.push(Comp { name, set: k.d.set.clone(), ..Default::default() });
            s.saved.at = s.saved.comps.len() - 1;
            s.sel = None;
        }
        "tb-supprimer" => {
            if !armed {
                s.armed = true;
                return Ok(None);
            }
            let at = s.saved.at;
            s.saved.comps.remove(at);
            s.saved.ready(&k.d.set);
            s.sel = None;
        }
        "tb-coller" => {
            let pieces = decode(&paste(), k)?;
            let empty = s.saved.comp().pieces.is_empty();
            if !empty && s.saved.comps.len() >= MAX {
                return Err(full());
            }
            if !empty {
                s.saved.comps.push(Comp { name: fresh_name(&s.saved.comps), ..Default::default() });
                s.saved.at = s.saved.comps.len() - 1;
            }
            let c = s.saved.comp();
            c.set = k.d.set.clone();
            c.pieces = pieces;
            s.sel = None;
            return Ok(Some(tr!("Compo ajoutée", "Comp added").into()));
        }
        _ => {}
    }
    Ok(None)
}

pub fn riot_planner_code(pieces: &[String], all_units: &[String], set: &str) -> String {
    let mut sorted = all_units.to_vec();
    sorted.sort();
    let mut code = String::from("01");
    let mut slots = 0usize;
    for u in pieces.iter().take(10) {
        if let Some(idx) = sorted.iter().position(|x| x == u) {
            code.push_str(&format!("{:02x}", (idx + 1).min(255)));
            slots += 1;
        }
    }
    for _ in slots..10 {
        code.push_str("00");
    }
    code.push_str(&format!("TFTSet{set}"));
    code
}

pub fn action(a: &mut App, key: &str) -> bool {
    if a.page() != "t-plateau" || !(key.starts_with("tb-") || key.starts_with("tp-q:")) {
        return false;
    }
    let Some(k) = S.with_borrow(|s| s.kit.clone()) else { return true };
    if key == "tb-riot" {
        let code = S.with_borrow_mut(|s| {
            let c = s.saved.comp();
            let ids: Vec<String> = c.pieces.iter().map(|p| p.unit.clone()).collect();
            riot_planner_code(&ids, &k.units, &k.d.set)
        });
        copy(a, code);
        a.toast(tr!("Code Planificateur Riot copié", "Riot Team Planner code copied"));
        return true;
    }
    if key == "tb-copier" {
        let code = S.with_borrow_mut(|s| {
            let c = s.saved.comp();
            let set = c.set.clone();
            encode(c, &set)
        });
        copy(a, code);
        return true;
    }
    let r = S.with_borrow_mut(|s| {
        let r = act(s, &k, key);
        if !key.starts_with("tp-q:") && !key.starts_with("tb-type:") {
            store::save(KEY, &s.saved);
        }
        r
    });
    match r {
        Ok(Some(m)) | Err(m) => a.toast(m),
        Ok(None) => {}
    }
    render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tft_kit::sample;

    fn state(k: &Kit) -> State {
        let mut s = State { kind: "units".into(), ..Default::default() };
        s.saved.ready(&k.d.set);
        s
    }

    #[test]
    fn building_a_comp() {
        let k = sample();
        let mut s = state(&k);
        let mut go = |key: &str| act(&mut s, &k, key);
        assert!(go("tb-objet:DA_InfinityEdge").is_err());
        go("tb-case:22").unwrap();
        go("tb-champion:DA_Jinx19").unwrap();
        for _ in 0..3 {
            go("tb-objet:DA_InfinityEdge").unwrap();
        }
        assert!(go("tb-objet:DA_InfinityEdge").is_err());
        go("tb-retirer:0").unwrap();
        go("tb-etoiles:3").unwrap();
        go("tb-champion:DA_19_Ahri").unwrap();
        go("tb-champion:Inconnu").unwrap();
        go("tb-case:22").unwrap();
        go("tb-case:99").unwrap();
        let l = &s.saved.comp().pieces;
        assert_eq!((l.len(), l[0].cell, l[0].stars, l[0].items.len(), l[1].cell), (2, 0, 3, 2, 22));
        act(&mut s, &k, "tb-supprimer").unwrap();
        assert_eq!(s.saved.comp().pieces.len(), 2);
        act(&mut s, &k, "tb-supprimer").unwrap();
        assert!(s.saved.comp().pieces.is_empty());
    }

    #[test]
    fn codes_come_back_the_same() {
        let k = sample();
        let items: Vec<String> = k.items.iter().take(3).map(|i| i.id.clone()).collect();
        let pieces: Vec<Piece> = (0..CELLS).map(|cell| Piece { cell, unit: k.units[cell * 3].clone(), stars: 1 + cell as i64 % 3, items: items[..cell % 4].to_vec() }).collect();
        let code = encode(&Comp { pieces: pieces.clone(), ..Default::default() }, "19");
        assert_eq!(decode(&code, &k), Ok(pieces));
    }

    #[test]
    fn strange_codes_never_get_in() {
        let k = sample();
        for body in ["", "/", "0", "0.1", "0.1.Inconnu", "28.1.Jinx", "0.0.Jinx", "0.4.Jinx", "0.1.Jinx.Rien", "0.1.Jinx/0.1.Ahri", "999999999999.1.Jinx", "0.1.Jinx.", "0.1.Jinx.InfinityEdge.InfinityEdge.InfinityEdge.InfinityEdge"] {
            assert!(decode(&seal(CODE, "19", body), &k).is_err(), "{body}");
        }
        assert!(decode(&seal(CODE, "19", "0.1.Jinx.InfinityEdge"), &k).is_ok());
    }

    #[test]
    fn saved_comps_are_repaired() {
        let mut s: Saved = serde_json::from_str(r#"{"comps": [{"name": "x", "pieces": [{"cell": 90}, {"cell": 1, "stars": 9}, {"cell": 1}]}], "at": 7}"#).unwrap();
        s.ready("19");
        assert_eq!((s.at, s.comps[0].pieces.len(), s.comps[0].pieces[0].stars), (0, 1, 3));
    }

    #[test]
    fn planner_code_uses_official_hex_layout() {
        let all = vec!["TFT19_B".into(), "TFT19_A".into(), "TFT19_C".into()];
        let code = riot_planner_code(&["TFT19_A".into(), "TFT19_C".into()], &all, "19");
        assert_eq!(code, "0101030000000000000000TFTSet19");
    }
}
