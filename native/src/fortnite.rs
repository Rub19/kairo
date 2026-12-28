use crate::page_jeux::{list, text, tint};
use crate::text::fold;
use crate::{ms, ss};
use crate::{FnData, FnGroup, FnSheet, FnTile};
use chrono::{DateTime, Utc};
use serde_json::Value;
use slint::Model;

const KINDS: [&str; 7] = ["brItems", "tracks", "instruments", "cars", "legoKits", "beans", "br"];
const ROW: i32 = 4;
const MORE: usize = 12;

pub struct Look<'a> {
    pub cat: &'a str,
    pub q: &'a str,
    pub open: &'a str,
    pub part: usize,
    pub style: usize,
    pub wishes: &'a [String],
}

fn color(hex: &str, or: u32) -> slint::Color {
    tint(hex.get(..6).and_then(|c| u32::from_str_radix(c, 16).ok()).unwrap_or(or))
}

fn name(x: &Value) -> &str {
    x["name"].as_str().or(x["title"].as_str()).unwrap_or_default()
}

fn picture(x: &Value) -> &str {
    let i = &x["images"];
    ["featured", "large", "icon", "smallIcon", "small", "wide"].iter().find_map(|k| i[*k].as_str()).or(x["albumArt"].as_str()).unwrap_or_default()
}

fn kind(x: &Value) -> String {
    x["type"]["displayValue"].as_str().or(x["artist"].as_str()).unwrap_or(tr!("Musique", "Music")).to_string()
}

fn calm(t: &str) -> String {
    if t.chars().any(char::is_lowercase) {
        return t.into();
    }
    t.split(' ').map(|w| if w.chars().count() < 3 { w.to_string() } else { w.chars().take(1).chain(w.to_lowercase().chars().skip(1)).collect() }).collect::<Vec<String>>().join(" ")
}

pub fn days(out: &str, now: DateTime<Utc>) -> Option<i64> {
    let end = DateTime::parse_from_rfc3339(out).ok()?.with_timezone(&Utc);
    Some((end - now).num_hours().max(0) / 24)
}

fn left(n: i64) -> String {
    match n {
        0 => tr!("Dernier jour", "Last day").into(),
        1 => tr!("Encore 1 jour", "1 day left").into(),
        n => tf!("Encore {n} jours", "{n} days left"),
    }
}

pub fn pack(widths: &[i32], units: i32) -> Vec<(i32, i32)> {
    let mut rows: Vec<i32> = vec![];
    widths
        .iter()
        .map(|w| {
            let w = (*w).clamp(1, units);
            let y = rows.iter().position(|used| used + w <= units).unwrap_or_else(|| {
                rows.push(0);
                rows.len() - 1
            });
            let x = rows[y];
            rows[y] += w;
            (x, y as i32)
        })
        .collect()
}

struct Offer<'a> {
    section: String,
    rank: i64,
    row: i64,
    prio: i64,
    music: bool,
    out: &'a str,
    parts: Vec<&'a Value>,
    tile: FnTile,
}

fn offers(v: &Value) -> Vec<Offer<'_>> {
    let mut all: Vec<Offer> = list(&v["data"]["entries"])
        .filter_map(|e| {
            let parts: Vec<&Value> = KINDS.iter().flat_map(|k| list(&e[*k])).collect();
            let first = parts.first()?;
            let lot = e["bundle"]["name"].as_str();
            let image = e["newDisplayAsset"]["renderImages"][0]["image"].as_str().or(e["bundle"]["image"].as_str()).unwrap_or_else(|| picture(first));
            let (price, full) = (e["finalPrice"].as_i64()?, e["regularPrice"].as_i64().unwrap_or(0));
            let c = &e["colors"];
            let layout = &e["layout"];
            let section = layout["name"].as_str().map(str::trim).filter(|x| !x.is_empty()).unwrap_or(tr!("Autres objets", "Other items"));
            Some(Offer {
                section: section.into(),
                rank: layout["rank"].as_i64().unwrap_or(i64::MIN),
                row: text(&e["layoutId"]).rsplit('.').next().and_then(|x| x.parse().ok()).unwrap_or(0),
                prio: e["sortPriority"].as_i64().unwrap_or(0),
                music: e["tracks"].is_array() && lot.is_none(),
                out: text(&e["outDate"]),
                tile: FnTile {
                    key: ss(text(&e["offerId"])),
                    title: ss(lot.unwrap_or_else(|| name(first))),
                    kind: ss(if lot.is_some() { tf!("Lot de {} objets", "Bundle of {} items", parts.len()) } else { kind(first) }),
                    image: ss(image),
                    price: ss(crate::text::fr(price)),
                    old: ss(if full > price { crate::text::fr(full) } else { String::new() }),
                    tag: ss(text(&e["banner"]["value"])),
                    top: color(text(&c["color1"]), 0x3a3346),
                    low: color(c["color3"].as_str().or(c["color2"].as_str()).unwrap_or_default(), 0x1c1824),
                    base: color(text(&c["textBackgroundColor"]), 0x14111a),
                    w: text(&e["tileSize"]).chars().find(char::is_ascii_digit).and_then(|x| x.to_digit(10)).unwrap_or(1) as i32,
                    ..Default::default()
                },
                parts,
            })
        })
        .collect();
    all.sort_by(|x, y| y.rank.cmp(&x.rank).then_with(|| x.section.cmp(&y.section)).then(y.row.cmp(&x.row)).then(y.prio.cmp(&x.prio)));
    all
}

fn group(title: &str, note: String, units: i32, mut tiles: Vec<FnTile>, whole: bool, square: bool) -> FnGroup {
    let all = tiles.len();
    let cut = square && !whole && all > MORE;
    if cut {
        tiles.truncate(MORE);
    }
    let spots = pack(&tiles.iter().map(|t| t.w).collect::<Vec<_>>(), units);
    tiles.iter_mut().zip(&spots).for_each(|(t, s)| (t.x, t.y) = *s);
    FnGroup {
        title: ss(title),
        note: ss(note),
        more: ss(if cut { tf!("Voir les {all}", "See all {all}") } else { String::new() }),
        more_key: ss(if cut { format!("jcat:{title}") } else { String::new() }),
        units,
        rows: spots.iter().map(|s| s.1 + 1).max().unwrap_or(0),
        square,
        tiles: ms(tiles),
    }
}

fn mark(t: &mut FnTile, wishes: &[String]) {
    t.watched = wishes.iter().any(|w| t.title == w.as_str());
}

pub fn same(old: &FnData, new: &FnData) -> bool {
    old.groups.row_count() == new.groups.row_count() && old.groups.iter().zip(new.groups.iter()).all(|(x, y)| x.title == y.title && x.more == y.more && x.tiles.row_count() == y.tiles.row_count() && x.tiles.iter().eq(y.tiles.iter()))
}

pub fn sections(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for o in offers(v) {
        if !out.contains(&o.section) {
            out.push(o.section);
        }
    }
    out
}

pub fn shop(v: &Value, l: &Look, now: DateTime<Utc>) -> FnData {
    let all = offers(v);
    let q = fold(l.q.trim());
    let mut groups = vec![];
    for name in sections(v).iter().filter(|n| l.cat.is_empty() || *n == l.cat) {
        let mine: Vec<&Offer> = all.iter().filter(|o| o.section == *name && (q.is_empty() || fold(&o.tile.title).contains(&q) || o.parts.iter().any(|p| fold(self::name(p)).contains(&q)))).collect();
        if mine.is_empty() {
            continue;
        }
        let music = mine.iter().all(|o| o.music);
        let ends: Vec<i64> = mine.iter().filter_map(|o| days(o.out, now)).collect();
        let same = ends.iter().min() == ends.iter().max();
        let note = ends.first().filter(|_| same).map(|n| left(*n)).unwrap_or_default();
        let tiles = mine
            .iter()
            .map(|o| {
                let mut t = o.tile.clone();
                mark(&mut t, l.wishes);
                if music {
                    t.w = 1;
                }
                t
            })
            .collect();
        groups.push(group(name, note, if music { 6 } else { ROW }, tiles, !l.cat.is_empty() || !q.is_empty(), music));
    }
    let sheet = all.iter().find(|o| o.tile.key == l.open && !l.open.is_empty()).map(|o| sheet(&o.tile, &o.parts, l, days(o.out, now).map(left))).unwrap_or_default();
    FnData { groups: ms(groups), sheet, shop: true }
}

fn rarity(x: &Value) -> (slint::Color, slint::Color) {
    let c = &x["series"]["colors"];
    if let (Some(a), Some(b)) = (c[0].as_str(), c[3].as_str()) {
        return (color(a, 0x8f97a8), color(b, 0x1c1824));
    }
    let (a, b) = match text(&x["rarity"]["value"]) {
        "uncommon" => (0x4f9a2e, 0x17330e),
        "rare" => (0x2f7fd0, 0x0d2748),
        "epic" => (0x8a45c4, 0x2a1244),
        "legendary" => (0xd07a2c, 0x45210a),
        _ => (0x7b8496, 0x232833),
    };
    (tint(a), tint(b))
}

fn cosmetic(x: &Value) -> FnTile {
    let (top, low) = rarity(x);
    FnTile { key: ss(text(&x["id"])), title: ss(name(x)), kind: ss(kind(x)), image: ss(picture(x)), rarity: ss(calm(text(&x["rarity"]["displayValue"]))), top, low, base: low, w: 1, ..Default::default() }
}

fn order(x: &Value) -> usize {
    ["outfit", "backpack", "pickaxe", "glider", "pet", "sidekick", "shoe", "emote", "wrap"].iter().position(|k| x["type"]["value"] == *k).unwrap_or(99)
}

pub fn fresh(v: &Value, l: &Look) -> FnData {
    let mut all: Vec<&Value> = list(&v["data"]["items"]["br"]).collect();
    all.sort_by_key(|x| order(x));
    let q = fold(l.q.trim());
    let mut sets: Vec<(&str, Vec<&Value>)> = vec![];
    for x in &all {
        let set = text(&x["set"]["value"]);
        let set = if set.starts_with("Set_") { "" } else { set };
        match sets.iter_mut().find(|s| s.0 == set) {
            Some(s) => s.1.push(x),
            None => sets.push((set, vec![x])),
        }
    }
    let (mut big, small): (Vec<_>, Vec<_>) = sets.into_iter().partition(|s| !s.0.is_empty() && s.1.len() > 2);
    big.sort_by_key(|s| std::cmp::Reverse(s.1.len()));
    let mut rest: Vec<&Value> = small.into_iter().flat_map(|s| s.1).collect();
    rest.sort_by_key(|x| order(x));
    big.push((tr!("Le reste de la mise à jour", "The rest of the update"), rest));
    let groups = big
        .into_iter()
        .filter_map(|(title, items)| {
            let tiles: Vec<FnTile> = items
                .into_iter()
                .filter(|x| (l.cat.is_empty() || x["type"]["displayValue"] == l.cat) && (q.is_empty() || fold(name(x)).contains(&q) || fold(title).contains(&q)))
                .map(|x| {
                    let mut t = cosmetic(x);
                    mark(&mut t, l.wishes);
                    t
                })
                .collect();
            let n = tiles.len();
            (n > 0).then(|| group(title, tf!("{n} objet{}", "{n} item{}", crate::lang::s(n)), 6, tiles, true, false))
        })
        .collect();
    let sheet = all.iter().find(|x| x["id"] == l.open && !l.open.is_empty()).map(|x| sheet(&cosmetic(x), &[*x], l, None)).unwrap_or_default();
    FnData { groups: ms(groups), sheet, shop: false }
}

fn sheet(base: &FnTile, parts: &[&Value], l: &Look, ends: Option<String>) -> FnSheet {
    let lot = parts.len() > 1;
    let one = if lot { l.part.checked_sub(1).and_then(|i| parts.get(i)) } else { parts.first() };
    let mut out = FnSheet { open: true, title: base.title.clone(), kind: base.kind.clone(), image: base.image.clone(), price: base.price.clone(), old: base.old.clone(), tag: base.tag.clone(), top: base.top, low: base.low, watch: ss(format!("fn-envie:{}", base.title)), watched: l.wishes.iter().any(|w| base.title == w.as_str()), ..Default::default() };
    let mut facts: Vec<String> = ends.into_iter().collect();
    if let Some(x) = one {
        if lot {
            out.title = ss(name(x));
            out.kind = ss(kind(x));
            out.image = ss(picture(x));
            (out.price, out.old, out.tag) = Default::default();
        }
        out.text = ss(text(&x["description"]));
        facts.extend([calm(text(&x["rarity"]["displayValue"])), text(&x["set"]["text"]).to_string(), text(&x["introduction"]["text"]).to_string()]);
        let styles: Vec<(&str, &str)> = list(&x["variants"]).flat_map(|v| list(&v["options"])).filter_map(|o| Some((text(&o["name"]), o["image"].as_str()?))).take(12).collect();
        if let Some(s) = l.style.checked_sub(1).and_then(|i| styles.get(i)) {
            out.image = ss(s.1);
        }
        if styles.len() > 1 {
            out.styles = ms(styles.iter().enumerate().map(|(i, s)| FnTile { key: ss(format!("fn-style:{}", i + 1)), title: ss(s.0), image: ss(s.1), top: base.top, low: base.low, watched: l.style == i + 1, ..Default::default() }).collect());
        }
    }
    if lot {
        let whole = FnTile { key: ss("fn-part:0"), title: ss(tr!("Le lot entier", "The whole bundle")), image: base.image.clone(), top: base.top, low: base.low, watched: l.part == 0, ..Default::default() };
        out.parts = ms(std::iter::once(whole).chain(parts.iter().enumerate().map(|(i, x)| FnTile { key: ss(format!("fn-part:{}", i + 1)), title: ss(name(x)), kind: ss(kind(x)), image: ss(picture(x)), top: base.top, low: base.low, watched: l.part == i + 1, ..Default::default() })).collect());
    }
    out.facts = ms(facts.into_iter().filter(|x| !x.is_empty()).map(ss).collect());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn look<'a>(open: &'a str, part: usize) -> Look<'a> {
        Look { cat: "", q: "", open, part, style: 0, wishes: &[] }
    }

    fn entry(id: &str, row: &str, prio: i64, size: &str, names: &[&str]) -> Value {
        let items: Vec<Value> = names.iter().map(|n| json!({"name": n, "type": {"displayValue": "Tenue"}, "images": {"icon": format!("https://x/{n}.png")}, "description": format!("Texte {n}")})).collect();
        let mut e = json!({"offerId": id, "layoutId": row, "sortPriority": prio, "tileSize": size, "finalPrice": 1500, "regularPrice": 2000, "outDate": "2026-12-31T23:59:59.999Z", "layout": {"name": "Rayon", "rank": 5}, "colors": {"color1": "663b17ff", "color3": "140801ff"}, "brItems": items});
        if names.len() > 1 {
            e["bundle"] = json!({"name": "Pack", "image": "https://x/pack.png"});
        }
        e
    }

    #[test]
    fn rows_are_the_ones_of_the_game() {
        let v = json!({"data": {"entries": [entry("c", "R.98", -1, "Size_1_x_1", &["C"]), entry("b", "R.99", -2, "Size_1_x_1", &["B"]), entry("a", "R.99", -1, "Size_3_x_1", &["A", "B"])]}});
        let now = "2026-12-28T12:00:00Z".parse().unwrap();
        let d = shop(&v, &look("a", 2), now);
        let g = d.groups.row_data(0).unwrap();
        let spots: Vec<_> = g.tiles.iter().map(|t| (t.key.to_string(), t.x, t.y, t.w)).collect();
        assert_eq!(spots, [("a".into(), 0, 0, 3), ("b".into(), 3, 0, 1), ("c".into(), 0, 1, 1)]);
        assert_eq!((g.rows, g.units), (2, 4));
        assert!(d.sheet.open && d.sheet.title == "B" && d.sheet.text == "Texte B" && d.sheet.parts.row_count() == 3);
        assert!(!shop(&v, &look("", 0), now).sheet.open);
        assert_eq!(days("2026-12-31T23:59:59.999Z", now), Some(3));
    }

    #[test]
    fn tiles_fill_the_first_free_row() {
        assert_eq!(pack(&[2, 3, 1, 1, 9], 4), [(0, 0), (0, 1), (2, 0), (3, 0), (0, 2)]);
        assert!(pack(&[], 4).is_empty());
    }

    #[test]
    fn loud_names_calm_down() {
        assert_eq!((calm("SÉRIE DC"), calm("Série Icônes"), calm("SÉRIE MARVEL")), ("Série DC".into(), "Série Icônes".into(), "Série Marvel".into()));
    }

    #[test]
    fn new_items_go_by_set() {
        let one = |id: &str, set: &str, kind: &str| json!({"id": id, "name": id, "set": {"value": set}, "type": {"value": kind, "displayValue": kind}, "rarity": {"value": "rare"}});
        let v = json!({"data": {"items": {"br": [one("sac", "Tfue", "backpack"), one("tenue", "Tfue", "outfit"), one("danse", "Tfue", "emote"), one("seul", "Set_05", "wrap")]}}});
        let d = fresh(&v, &look("tenue", 0));
        let names: Vec<_> = d.groups.iter().map(|g| (g.title.to_string(), g.tiles.row_data(0).unwrap().title.to_string())).collect();
        assert_eq!((names[0].clone(), names.len()), (("Tfue".into(), "tenue".into()), 2));
        assert!(d.sheet.open && d.sheet.price.is_empty());
    }
}
