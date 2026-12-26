use crate::lol::{img_champ, DD};
use crate::meta_tabs::before;
use crate::net::{cached, json_url};
use crate::opgg::call;
use crate::tft_kit::of_set;
use crate::{ms, on_ui, spawn, ss, store, App, Pg, PgEntry, PgGroup, PgLine, PgView};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::collections::{BTreeMap, HashMap, HashSet};

const KEY: &str = "rw-tft-patch";
const CDRAGON: &str = "https://raw.communitydragon.org";

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub label: String,
    pub old: String,
    pub new: String,
    pub sense: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Entry {
    name: String,
    icon: String,
    route: String,
    changes: Vec<Change>,
    fresh: i32,
}

#[derive(Default)]
struct Report {
    from: String,
    to: String,
    text: String,
    blind: String,
    list: Vec<Entry>,
}

pub fn sense(old: &str, new: &str, lower: bool) -> i32 {
    let nums = |s: &str| s.split('/').map(|x| x.trim().replace(',', ".").trim_matches(['+', '%', ' ', '\u{a0}']).parse::<f64>().ok()).collect::<Option<Vec<f64>>>();
    let (Some(a), Some(b)) = (nums(old), nums(new)) else { return 0 };
    let n = a.len().max(b.len());
    if (a.len() != n && a.len() != 1) || (b.len() != n && b.len() != 1) {
        return 0;
    }
    let at = |l: &[f64], i: usize| if l.len() == 1 { l[0] } else { l[i] };
    let (mut up, mut down) = (false, false);
    for i in 0..n {
        up |= at(&b, i) > at(&a, i);
        down |= at(&b, i) < at(&a, i);
    }
    let way = up as i32 - down as i32;
    if lower { -way } else { way }
}

fn verdict(l: &[Change]) -> i32 {
    if l.iter().all(|c| c.sense == 1) {
        1
    } else if l.iter().all(|c| c.sense == -1) {
        -1
    } else {
        0
    }
}

fn champs(a: &Value, b: &Value, d: &DD) -> Vec<Entry> {
    let mut out = vec![];
    for (slug, y) in b["data"].as_object().into_iter().flatten() {
        let id: i64 = y["key"].as_str().and_then(|k| k.parse().ok()).unwrap_or(0);
        let Some(x) = a["data"].get(slug) else {
            out.push(Entry { name: y["name"].as_str().unwrap_or_default().into(), icon: img_champ(d, id), route: format!("champion/{id}"), fresh: 1, ..Default::default() });
            continue;
        };
        let changes = crate::neuf::changes(x, y);
        if !changes.is_empty() {
            out.push(Entry { name: y["name"].as_str().unwrap_or_default().into(), icon: img_champ(d, id), route: format!("champion/{id}"), changes, fresh: 0 });
        }
    }
    out
}

fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(if c == '\u{a0}' { ' ' } else { c }),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn item_stats(desc: &str) -> (Vec<(String, String)>, String) {
    let (stats, rest) = desc.split_once("</stats>").unwrap_or(("", desc));
    let stats = stats.split("<br>").filter_map(|l| {
        let l = plain(l);
        let cut = l.find(|c: char| !(c.is_ascii_digit() || "+-.,%".contains(c)))?;
        let label = l[cut..].trim();
        (cut > 0 && !label.is_empty()).then(|| (label.to_string(), l[..cut].trim_start_matches('+').to_string()))
    });
    (stats.collect(), plain(rest))
}

fn numbers(text: &str) -> (Vec<String>, String) {
    let (mut nums, mut shape, mut cur) = (vec![], String::new(), String::new());
    for c in text.chars().chain([' ']) {
        if c.is_ascii_digit() || (!cur.is_empty() && (c == ',' || c == '.')) {
            cur.push(c);
            continue;
        }
        if !cur.is_empty() {
            let end = cur.trim_end_matches([',', '.']);
            shape.push('#');
            shape.push_str(&cur[end.len()..]);
            nums.push(end.to_string());
            cur.clear();
        }
        shape.push(c);
    }
    (nums, shape)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn item_diff(x: &Value, y: &Value) -> Vec<Change> {
    let mut out = vec![];
    let gold = |v: &Value| v["gold"]["total"].as_i64().unwrap_or(0).to_string();
    let (p, q) = (gold(x), gold(y));
    if p != q {
        out.push(Change { label: tr!("Prix", "Price").into(), sense: sense(&p, &q, true), old: p, new: q });
    }
    let read = |v: &Value| item_stats(v["description"].as_str().unwrap_or_default());
    let ((sa, ta), (sb, tb)) = (read(x), read(y));
    let find = |l: &[(String, String)], k: &(String, String)| l.iter().find(|s| s.0 == k.0 && s.1.ends_with('%') == k.1.ends_with('%')).map(|s| s.1.clone());
    let zero = |v: &str| if v.ends_with('%') { "0%".to_string() } else { "0".to_string() };
    for stat in &sb {
        let (label, new) = stat;
        let old = find(&sa, stat).unwrap_or_else(|| zero(new));
        if old != *new {
            out.push(Change { label: capital(label), sense: sense(&old, new, false), old, new: new.clone() });
        }
    }
    for (label, old) in sa.iter().filter(|s| find(&sb, s).is_none()) {
        out.push(Change { label: capital(label), sense: sense(old, &zero(old), false), old: old.clone(), new: zero(old) });
    }
    let ((na, fa), (nb, fb)) = (numbers(&ta), numbers(&tb));
    if fa == fb {
        for (old, new) in na.into_iter().zip(nb).filter(|(o, n)| o != n) {
            out.push(Change { label: tr!("Effet", "Effect").into(), old, new, sense: 0 });
        }
    } else if na != nb {
        out.push(Change { label: tr!("Effet réécrit", "Effect rewritten").into(), old: String::new(), new: String::new(), sense: 0 });
    }
    out
}

fn items(a: &Value, b: &Value, v: &str) -> Vec<Entry> {
    let sold = |x: &Value| x["maps"]["11"] == true && x["gold"]["purchasable"] == true && x["requiredAlly"].is_null() && x["requiredChampion"].is_null();
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (id, y) in b["data"].as_object().into_iter().flatten().filter(|(_, y)| sold(y)) {
        let name = y["name"].as_str().unwrap_or_default();
        let e = Entry { name: name.into(), icon: format!("{}/{v}/img/item/{id}.png", crate::lol::CDN), ..Default::default() };
        let old = a["data"].get(id).filter(|x| sold(x));
        let e = match old {
            None => Entry { fresh: 1, ..e },
            Some(x) => Entry { changes: item_diff(x, y), ..e },
        };
        if (e.fresh == 1 || !e.changes.is_empty()) && seen.insert(name.to_string()) {
            out.push(e);
        }
    }
    for (_, x) in a["data"].as_object().into_iter().flatten().filter(|(id, x)| sold(x) && !b["data"].get(*id).is_some_and(sold)) {
        let name = x["name"].as_str().unwrap_or_default();
        if seen.insert(name.to_string()) {
            out.push(Entry { name: name.into(), fresh: -1, ..Default::default() });
        }
    }
    out
}

fn versions(all: &Value, now: &str) -> Option<String> {
    let old = format!("{}.", before(all, now)?);
    all.as_array()?.iter().filter_map(Value::as_str).find(|v| v.starts_with(&old)).map(String::from)
}

fn patch_name(v: &str) -> String {
    v.split('.').take(2).collect::<Vec<_>>().join(".")
}

const VERSIONS: &str = "https://ddragon.leagueoflegends.com/api/versions.json";

async fn league() -> Result<Report, String> {
    let (d, all) = tokio::join!(crate::lol::ddragon(), json_url(VERSIONS));
    let d = d?;
    let old = versions(&all?, &d.v).ok_or(tr!("version précédente introuvable", "previous version not found"))?;
    let url = |v: &str, f: &str| format!("{}/{v}/data/{}/{f}.json", crate::lol::CDN, crate::lang::riot());
    let (ca, cb, ia, ib) = (url(&old, "championFull"), url(&d.v, "championFull"), url(&old, "item"), url(&d.v, "item"));
    let (ca, cb, ia, ib) = tokio::try_join!(json_url(&ca), json_url(&cb), json_url(&ia), json_url(&ib))?;
    let mut list = champs(&ca, &cb, &d);
    list.extend(items(&ia, &ib, &d.v));
    Ok(Report {
        from: patch_name(&old),
        to: patch_name(&d.v),
        text: tr!("Champions et objets, d'après les chiffres publiés par Riot.", "Champions and items, from the numbers Riot publishes.").into(),
        blind: tr!("Riot ne publie pas ici les dégâts des compétences ni les passifs. Un champion peut donc manquer, ou avoir reçu d'autres changements que ceux affichés.", "Riot doesn't publish ability damage or passives here. A champion may be missing, or may have received other changes than the ones shown.").into(),
        list,
    })
}

#[derive(Default, Deserialize)]
struct Dragon {
    #[serde(default)]
    sets: HashMap<String, DragonSet>,
}

#[derive(Default, Deserialize)]
struct DragonSet {
    #[serde(default)]
    champions: Vec<Unit>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Unit {
    api_name: String,
    stats: BTreeMap<String, Option<f64>>,
    ability: Spell,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Spell {
    variables: Vec<Var>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Var {
    name: String,
    value: Option<Vec<f64>>,
}

fn stat_of(key: &str) -> Option<(&'static str, bool)> {
    let key = ["Base", "Emblem", "Default", "Bonus", "_"].iter().fold(key.to_string(), |k, w| k.replace(w, ""));
    Some(match key.as_str() {
        "hp" | "HP" | "Health" => (tr!("PV", "Health"), false),
        "armor" | "Armor" => (tr!("Armure", "Armor"), false),
        "magicResist" | "MR" | "MagicResist" => (tr!("Résistance magique", "Magic resist"), false),
        "damage" | "AD" | "AttackDamage" => (tr!("Dégâts d'attaque", "Attack damage"), false),
        "AP" | "AbilityPower" => (tr!("Puissance", "Ability power"), false),
        "attackSpeed" | "AS" | "AttackSpeed" => (tr!("Vitesse d'attaque", "Attack speed"), false),
        "critChance" | "CritChance" | "CriticalStrikeChance" => (tr!("Chances de coup critique", "Crit chance"), false),
        "range" => (tr!("Portée", "Range"), false),
        "initialMana" | "StartingMana" => (tr!("Mana de départ", "Starting mana"), false),
        "mana" => (tr!("Mana à remplir", "Mana to fill"), true),
        "ManaRegen" | "ManaPerSecond" => (tr!("Mana par seconde", "Mana per second"), false),
        "Omnivamp" => (tr!("Omnivampirisme", "Omnivamp"), false),
        "DamageAmp" | "DA" => (tr!("Amplification des dégâts", "Damage amp"), false),
        _ => return None,
    })
}

fn number(x: f64) -> String {
    let x = (x * 1000.0).round() / 1000.0;
    crate::lang::dec(x.to_string())
}

fn value(x: f64, share: bool) -> String {
    if share { format!("{}%", number(x * 100.0)) } else { number(x) }
}

fn effects(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>) -> Vec<Change> {
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter_map(|k| {
            let (x, y) = (a.get(k).copied().unwrap_or(0.0), b.get(k).copied().unwrap_or(0.0));
            if (x - y).abs() < 1e-4 {
                return None;
            }
            let share = [x, y].iter().any(|v| v.fract().abs() > 1e-6) && x.abs() <= 1.5 && y.abs() <= 1.5;
            let (old, new) = (value(x, share), value(y, share));
            let way = |lower: bool| if (y > x) != lower { 1 } else { -1 };
            Some(match stat_of(k) {
                Some((label, lower)) => Change { label: label.into(), old, new, sense: way(lower) },
                None => Change { label: tr!("Valeur de l'effet", "Effect value").into(), old, new, sense: 0 },
            })
        })
        .collect()
}

fn unit_diff(x: &Unit, y: &Unit) -> Vec<Change> {
    let mut out = vec![];
    for (k, new) in &y.stats {
        let (Some(Some(old)), Some(new)) = (x.stats.get(k), new) else { continue };
        if (old - new).abs() < 1e-4 {
            continue;
        }
        if let Some((label, lower)) = stat_of(k) {
            let (old, new) = (number(*old), number(*new));
            out.push(Change { label: label.into(), sense: sense(&old, &new, lower), old, new });
        }
    }
    let stars = |v: &Var| v.value.as_ref().filter(|l| l.len() >= 4).map(|l| if l[1..4].iter().all(|n| *n == l[1]) { number(l[1]) } else { l[1..4].iter().map(|n| number(*n)).collect::<Vec<_>>().join("/") });
    for v in &y.ability.variables {
        let Some((old, new)) = x.ability.variables.iter().find(|o| o.name == v.name).and_then(|o| Some((stars(o)?, stars(v)?))) else { continue };
        if old == new {
            continue;
        }
        let strong = ["Damage", "Heal", "Shield"].iter().any(|w| v.name.contains(w)) && !["Reduc", "Falloff", "Duration", "Threshold", "Cost"].iter().any(|w| v.name.contains(w));
        let label = if v.name.contains("Heal") && strong { tr!("Compétence, soin", "Ability, healing") } else if v.name.contains("Shield") && strong { tr!("Compétence, bouclier", "Ability, shield") } else if strong { tr!("Compétence, dégâts", "Ability, damage") } else { tr!("Compétence", "Ability") };
        out.push(Change { label: label.into(), sense: if strong { sense(&old, &new, false) } else { 0 }, old, new });
    }
    out
}

async fn units(v: &str, set: &str) -> Vec<Unit> {
    let sets = json_url(&format!("{CDRAGON}/{v}/plugins/rcp-be-lol-game-data/global/default/v1/tftsets.json")).await.unwrap_or_default();
    if !sets.to_string().contains(&format!("\"TFTSet{set}\"")) {
        return vec![];
    }
    let (v, set) = (v.to_string(), set.to_string());
    let key = format!("json:tft-unites:{v}:{set}");
    let read = async move {
        let res = crate::net::net().http.get(format!("{CDRAGON}/{v}/cdragon/tft/en_us.json")).send().await.map_err(|e| e.to_string())?;
        if !res.status().is_success() {
            return Err(res.status().to_string());
        }
        let b = res.bytes().await.map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || {
            let mut d: Dragon = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
            serde_json::to_value(d.sets.remove(&set).unwrap_or_default().champions).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    };
    cached(&key, read).await.ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

type Effects = BTreeMap<String, BTreeMap<String, f64>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Snapshot {
    set: i64,
    version: String,
    items: Effects,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Memo {
    now: Snapshot,
    old: Option<Snapshot>,
}

fn snapshot(v: &Value) -> Option<Snapshot> {
    let items: Effects = v["data"].as_array()?.iter().filter_map(|x| Some((x["apiName"].as_str()?.to_string(), x["effects"].as_object()?.iter().filter_map(|(k, n)| Some((k.clone(), n.as_f64()?))).collect()))).collect();
    let version = v["version"].as_str().filter(|x| !x.is_empty())?.to_string();
    (!items.is_empty()).then_some(Snapshot { set: v["set"].as_i64()?, version, items })
}

fn learn(memo: Option<Memo>, new: Snapshot) -> Memo {
    match memo {
        Some(m) if m.now.version == new.version => Memo { now: new, old: m.old },
        Some(m) if m.now.set == new.set => Memo { now: new, old: Some(m.now) },
        _ => Memo { now: new, old: None },
    }
}

pub async fn remember() -> Option<(Value, bool)> {
    let v = call("tft_list_item_combinations", json!({"lang": crate::lang::riot()})).await.ok()?;
    let had = store::load::<Memo>(KEY);
    let memo = learn(had.clone(), snapshot(&v)?);
    let ready = memo.old.is_some();
    if had.as_ref() != Some(&memo) {
        store::save(KEY, &memo);
    }
    Some((v, ready))
}

struct Tft<'a> {
    set: String,
    data: &'a crate::tft_api::TftData,
}

impl Tft<'_> {
    fn costs(&self, a: &Value, b: &Value, units: &(Vec<Unit>, Vec<Unit>)) -> Vec<Entry> {
        let mut out = vec![];
        for (id, y) in b["data"].as_object().into_iter().flatten().filter(|(id, _)| of_set(id, &self.set)) {
            let Some(x) = a["data"].get(id) else { continue };
            let mut changes = vec![];
            let cost = |v: &Value| v["cost"].as_i64().unwrap_or(0);
            if cost(x) != cost(y) {
                changes.push(Change { label: tr!("Coût en or", "Gold cost").into(), old: cost(x).to_string(), new: cost(y).to_string(), sense: 0 });
            }
            let find = |l: &[Unit]| l.iter().find(|u| u.api_name == *id).cloned();
            if let (Some(p), Some(q)) = (find(&units.0), find(&units.1)) {
                changes.extend(unit_diff(&p, &q));
            }
            if !changes.is_empty() {
                let u = self.data.units.get(id).cloned().unwrap_or_default();
                out.push(Entry { name: u.name, icon: u.icon, route: format!("t-trios/{id}"), changes, fresh: 0 });
            }
        }
        out
    }

    fn arrivals(&self, a: &Value, b: &Value, kind: &str, v: &str) -> Vec<Entry> {
        let all = |x: &Value| x["data"].as_object().cloned().unwrap_or_default();
        let (a, b) = (all(a), all(b));
        let same = b.keys().filter(|k| a.contains_key(*k)).count();
        if same * 2 < b.len() {
            return vec![];
        }
        let entry = |x: &Value, fresh: i32| Entry { name: x["name"].as_str().unwrap_or_default().into(), icon: x["image"]["full"].as_str().filter(|_| fresh > 0).map(|f| format!("{}/{v}/img/{kind}/{f}", crate::lol::CDN)).unwrap_or_default(), fresh, ..Default::default() };
        let new = b.iter().filter(|(k, _)| !a.contains_key(*k)).map(|(_, x)| entry(x, 1));
        let names: HashSet<&str> = b.values().filter_map(|x| x["name"].as_str()).collect();
        let gone = a.iter().filter(|(k, x)| !b.contains_key(*k) && !x["name"].as_str().is_some_and(|n| names.contains(n))).map(|(_, x)| entry(x, -1));
        new.chain(gone).filter(|e| !e.name.is_empty()).collect()
    }
}

async fn tactics() -> Result<Report, String> {
    let (d, all, data, memo) = tokio::join!(crate::lol::ddragon(), json_url(VERSIONS), crate::tft_api::tft_data(), remember());
    let (d, data) = (d?, data?);
    let old = versions(&all?, &d.v).ok_or(tr!("version précédente introuvable", "previous version not found"))?;
    let url = |v: &str, f: &str| format!("{}/{v}/data/{}/{f}.json", crate::lol::CDN, crate::lang::riot());
    let pair = |f: &str| {
        let (x, y) = (url(&old, f), url(&d.v, f));
        async move { tokio::try_join!(json_url(&x), json_url(&y)) }
    };
    let (champs, items, augs) = tokio::try_join!(pair("tft-champion"), pair("tft-item"), pair("tft-augments"))?;
    let t = Tft { set: data.set.clone(), data: &data };
    let now = units(&patch_name(&d.v), &t.set).await;
    let was = if now.is_empty() { vec![] } else { units(&patch_name(&old), &t.set).await };
    let stats = !now.is_empty() && !was.is_empty();
    let mut list = t.costs(&champs.0, &champs.1, &(was, now));
    let known = store::load::<Memo>(KEY).unwrap_or_default();
    if let (Some((v, _)), Some(o)) = (&memo, &known.old) {
        for x in v["data"].as_array().into_iter().flatten() {
            let Some(id) = x["apiName"].as_str() else { continue };
            let (Some(p), Some(q)) = (o.items.get(id), known.now.items.get(id)) else { continue };
            let changes = effects(p, q);
            if !changes.is_empty() {
                list.push(Entry { name: x["name"].as_str().unwrap_or_default().into(), icon: data.items.get(id).map(|i| i.icon.clone()).unwrap_or_default(), route: "t-objets".into(), changes, fresh: 0 });
            }
        }
    }
    for (p, kind) in [(&champs, "tft-champion"), (&items, "tft-item"), (&augs, "tft-augment")] {
        list.extend(t.arrivals(&p.0, &p.1, kind, &d.v));
    }
    let mut blind = vec![];
    if !stats {
        blind.push(tf!("Les stats et les compétences des champions du set {} ne sont pas dans les données ouvertes que Kairo lit. Leurs changements sont dans les notes officielles.", "Champion stats and abilities for set {} aren't in the open data Kairo reads. Their changes are in the official notes.", t.set));
    }
    if known.old.is_none() {
        blind.push(tr!("Pour les objets, Kairo retient leurs chiffres et montrera les changements au prochain patch.", "For items, Kairo remembers their numbers and will show changes with the next patch.").into());
    }
    let (from, to) = match (&known.old, known.now.version.is_empty()) {
        (Some(o), _) => (o.version.clone(), known.now.version.clone()),
        (None, false) => (String::new(), known.now.version.clone()),
        _ => (patch_name(&old), patch_name(&d.v)),
    };
    Ok(Report { from, to, text: tf!("Champions, objets et augments du set {}.", "Champions, items and augments of set {}.", t.set), blind: blind.join(" "), list })
}

fn groups(list: &[Entry]) -> Vec<PgGroup> {
    let spec: [(&str, i32, fn(&Entry) -> bool); 5] = [
        (tr!("Améliorés", "Buffed"), 1, |e| e.fresh == 0 && verdict(&e.changes) == 1),
        (tr!("Affaiblis", "Nerfed"), 2, |e| e.fresh == 0 && verdict(&e.changes) == -1),
        (tr!("Ajustés", "Adjusted"), 3, |e| e.fresh == 0 && verdict(&e.changes) == 0),
        (tr!("Nouveaux", "New"), 0, |e| e.fresh > 0),
        (tr!("Retirés", "Removed"), 4, |e| e.fresh < 0),
    ];
    spec.into_iter()
        .filter_map(|(title, tone, keep)| {
            let mut l: Vec<&Entry> = list.iter().filter(|e| keep(e)).collect();
            l.sort_by_cached_key(|e| crate::text::fold(&e.name));
            let tone_of = |s: i32| match s {
                1 => 1,
                -1 => 2,
                _ => 0,
            };
            let entries: Vec<PgEntry> = l
                .iter()
                .map(|e| PgEntry {
                    name: ss(&e.name),
                    icon: ss(&e.icon),
                    route: ss(if e.route.is_empty() { String::new() } else { format!("go:{}", e.route) }),
                    lines: ms(e.changes.iter().map(|c| PgLine { label: ss(&c.label), old: ss(&c.old), new: ss(&c.new), tone: tone_of(c.sense) }).collect()),
                })
                .collect();
            (!entries.is_empty()).then(|| PgGroup { title: ss(title), count: ss(entries.len().to_string()), tone, slim: l.iter().all(|e| e.changes.is_empty()), entries: ms(entries) })
        })
        .collect()
}

pub fn open(a: &mut App) {
    let tft = a.page() == "t-patch";
    let title = ss(tr!("Changements du patch", "Patch changes"));
    a.ui.global::<Pg>().set_view(PgView { title: title.clone(), loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let r = if tft { tactics().await } else { league().await };
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            let link = match (tft, crate::lang::en()) {
                (false, false) => "https://www.leagueoflegends.com/fr-fr/news/tags/patch-notes/",
                (false, true) => "https://www.leagueoflegends.com/en-us/news/tags/patch-notes/",
                (true, false) => "https://teamfighttactics.leagueoflegends.com/fr-fr/news/game-updates/",
                (true, true) => "https://teamfighttactics.leagueoflegends.com/en-us/news/game-updates/",
            };
            let view = match r {
                Err(e) => PgView { title, error: ss(crate::text::friendly_error(&e)), ..Default::default() },
                Ok(r) => PgView {
                    title,
                    sub: ss(if r.from.is_empty() { tf!("Patch {}", "Patch {}", r.to) } else { tf!("Du patch {} au {}", "From patch {} to {}", r.from, r.to) }),
                    text: ss(&r.text),
                    blind: ss(&r.blind),
                    link: ss(format!("open:{link}")),
                    empty: r.list.is_empty(),
                    groups: ms(groups(&r.list)),
                    ..Default::default()
                },
            };
            a.ui.global::<Pg>().set_view(view);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(sense: i32) -> Change {
        Change { label: "x".into(), old: "1".into(), new: "2".into(), sense }
    }

    #[test]
    fn sorted_only_when_clear() {
        assert_eq!((verdict(&[c(1), c(1)]), verdict(&[c(-1)]), verdict(&[c(1), c(-1)]), verdict(&[c(1), c(0)])), (1, -1, 0, 0));
        assert_eq!((sense("9/8/7", "9/7/6", true), sense("130/110/90", "130/120/110", true), sense("9/8/7", "8/8/8", true)), (1, -1, 0));
        assert_eq!((sense("10", "10/12/14", false), sense("5/6", "5/6/7", false), sense("?", "3", false), sense("4,2", "4,6", false), sense("25%", "20%", false)), (1, 0, 0, 1, -1));
    }

    #[test]
    fn league_champions() {
        let full = |mp: f64, per: f64, armor: f64, cd: &str| json!({"data": {"Leona": {"key": "89", "name": "Leona", "partype": "Mana", "stats": {"armor": armor}, "spells": []}, "Ziggs": {"key": "115", "name": "Ziggs", "partype": "Mana", "stats": {"mp": mp, "mpperlevel": per}, "spells": []}, "Teemo": {"key": "17", "name": "Teemo", "partype": "Mana", "stats": {}, "spells": [{"name": "Tir", "cooldownBurn": cd}]}}});
        let mut b = full(420.0, 40.0, 38.0, "7/6");
        b["data"]["Neuf"] = json!({"key": "999", "name": "Neuf"});
        let l = champs(&full(480.0, 23.5, 43.0, "8/6"), &b, &DD::default());
        let of = |n: &str| l.iter().find(|e| e.name == n).unwrap();
        assert_eq!((verdict(&of("Leona").changes), verdict(&of("Ziggs").changes), verdict(&of("Teemo").changes), of("Neuf").fresh), (-1, 0, 1, 1));
        assert_eq!((of("Leona").changes[0].old.as_str(), of("Leona").changes[0].new.as_str()), ("43", "38"));
    }

    #[test]
    fn league_items() {
        let item = |gold: i64, haste: &str, effect: &str| json!({"name": "Gantelet", "gold": {"total": gold, "purchasable": true}, "maps": {"11": true}, "description": format!("<mainText><stats><attention>+300</attention> PV<br><attention>{haste}</attention> accélération de compétence</stats><br><br><passive>Lame</passive><br>{effect}</mainText>")});
        let d = |x: Value| json!({"data": {"6662": x}});
        let of = |x: Value, y: Value| items(&d(x), &d(y), "1").pop().map(|e| e.changes).unwrap_or_default();
        let base = item(2900, "+15", "inflige 40 dégâts.");
        assert!(of(base.clone(), item(2900, "+15", "inflige 40 dégats !")).is_empty());
        let l = of(base.clone(), item(2800, "+20", "inflige 40 dégâts."));
        assert_eq!((l.len(), verdict(&l), l[1].label.as_str(), l[1].old.as_str(), l[1].new.as_str()), (2, 1, "Accélération de compétence", "15", "20"));
        let l = of(base.clone(), item(2900, "+15", "inflige 45,5 dégâts."));
        assert_eq!((l[0].old.as_str(), l[0].new.as_str(), verdict(&l)), ("40", "45,5", 0));
        let twice = |pct: &str| item(1, &format!("20</attention> pénétration magique<br><attention>{pct}</attention> pénétration magique<br><attention>1"), "");
        assert!(of(twice("8%"), twice("8%")).is_empty());
        let l = of(twice("8%"), twice("7%"));
        assert_eq!((l.len(), l[0].old.as_str(), l[0].new.as_str(), l[0].sense), (1, "8%", "7%", -1));
        let l = of(base, item(2900, "+15", "soigne de 10 PV."));
        assert_eq!((l.len(), l[0].old.as_str()), (1, ""));
    }

    #[test]
    fn tft_champions() {
        let unit = |hp: f64, mana: f64, dmg: [f64; 4]| -> Unit { serde_json::from_value(json!({"apiName": "DA_19_Ahri", "name": "Ahri", "stats": {"hp": hp, "mana": mana, "range": null}, "ability": {"variables": [{"name": "BaseDamage", "value": dmg}, {"name": "Vide", "value": null}]}})).unwrap() };
        let l = unit_diff(&unit(850.0, 100.0, [0.0, 100.0, 150.0, 200.0]), &unit(900.0, 90.0, [0.0, 110.0, 165.0, 220.0]));
        assert_eq!((l.len(), verdict(&l)), (3, 1));
        assert_eq!((l[2].old.as_str(), l[2].new.as_str()), ("100/150/200", "110/165/220"));
        let l = unit_diff(&unit(850.0, 100.0, [0.0; 4]), &unit(900.0, 110.0, [0.0; 4]));
        assert_eq!(verdict(&l), 0);
    }

    #[test]
    fn tft_items_are_remembered() {
        let v = |version: &str, set: i64, ap: f64| json!({"set": set, "version": version, "data": [{"apiName": "DA_X", "effects": {"Base_AP": ap, "Period": 5, "Texte": "a"}}, {"apiName": "DA_Y", "effects": null}]});
        let snap = |a, b, c| snapshot(&v(a, b, c)).unwrap();
        let m = learn(None, snap("19.2b", 19, 0.3));
        assert!(m.old.is_none());
        let m = learn(Some(m), snap("19.2b", 19, 0.3));
        assert!(m.old.is_none());
        let m = learn(Some(m), snap("19.3", 19, 0.25));
        let l = effects(&m.old.as_ref().unwrap().items["DA_X"], &m.now.items["DA_X"]);
        assert_eq!((l.len(), l[0].old.as_str(), l[0].new.as_str(), l[0].sense), (1, "30%", "25%", -1));
        assert!(learn(Some(m), snap("20.1", 20, 0.3)).old.is_none());
        assert!(snapshot(&json!({"set": 19, "data": []})).is_none());
    }

    #[test]
    fn a_new_set_is_not_a_patch() {
        let data = Default::default();
        let t = Tft { set: "19".into(), data: &data };
        let all = |ids: &[&str]| json!({"data": ids.iter().map(|i| (i.to_string(), json!({"name": i, "cost": 1}))).collect::<serde_json::Map<_, _>>()});
        let l = t.arrivals(&all(&["A", "B", "C"]), &all(&["A", "B", "D"]), "tft-item", "1");
        assert_eq!(l.iter().map(|e| (e.name.as_str(), e.fresh)).collect::<Vec<_>>(), [("D", 1), ("C", -1)]);
        assert!(t.arrivals(&all(&["A", "B", "C"]), &all(&["X", "Y", "A"]), "tft-item", "1").is_empty());
    }
}
