use crate::net::readonly;
use crate::opgg::call;
use crate::tft_api::{tft_data, TftData};
use crate::{on_ui, spawn, App};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

const CODE_MAX: usize = 6000;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Synergies {
    set: i64,
    stars: HashSet<String>,
    pub traits: HashMap<String, Vec<i64>>,
    pub units: HashMap<String, Vec<String>>,
    pub emblems: HashMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Active {
    pub id: String,
    pub count: i64,
    pub steps: Vec<i64>,
}

impl Active {
    pub fn on(&self) -> bool {
        self.steps.first().is_some_and(|s| self.count >= *s)
    }
}

pub fn synergies(set: &str) -> Option<Synergies> {
    let s: Synergies = serde_json::from_str(include_str!("../assets/tft19.json")).ok()?;
    (s.set.to_string() == set).then_some(s)
}

impl Synergies {
    pub fn active<'a>(&self, team: impl Iterator<Item = (&'a str, i64, &'a [String])>) -> Vec<Active> {
        let mut seen: HashMap<&str, HashMap<&str, i64>> = HashMap::new();
        for (unit, stars, items) in team {
            let own = self.units.get(unit).into_iter().flatten();
            let given = items.iter().filter_map(|i| self.emblems.get(i));
            for t in own.chain(given).collect::<BTreeSet<_>>() {
                let best = seen.entry(t).or_default().entry(unit).or_default();
                *best = (*best).max(stars);
            }
        }
        let mut out: Vec<Active> = seen.into_iter().map(|(t, units)| Active { id: t.into(), count: if self.stars.contains(t) { units.values().sum() } else { units.len() as i64 }, steps: self.traits.get(t).cloned().unwrap_or_default() }).collect();
        out.sort_by(|a, b| b.on().cmp(&a.on()).then((a.steps == [1]).cmp(&(b.steps == [1]))).then(b.count.cmp(&a.count)).then(a.id.cmp(&b.id)));
        out
    }
}

#[derive(Clone, Debug, Default)]
pub struct Thing {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub kind: String,
}

#[derive(Default)]
pub struct Kit {
    pub d: Arc<TftData>,
    pub units: Vec<String>,
    pub traits: Vec<String>,
    pub items: Vec<Thing>,
    pub syn: Option<Synergies>,
}

pub fn of_set(id: &str, set: &str) -> bool {
    id.chars().filter(char::is_ascii_digit).eq(set.chars())
}

fn build(d: Arc<TftData>, list: &serde_json::Value) -> Kit {
    let syn = synergies(&d.set);
    let fold = |x: &str| crate::text::fold(x);
    let mut units: Vec<String> = d.units.keys().filter(|k| of_set(k, &d.set)).cloned().collect();
    units.sort_by_cached_key(|k| (d.units[k].cost, fold(&d.units[k].name), k.clone()));
    let known = |k: &String| syn.as_ref().is_none_or(|s| s.traits.contains_key(k));
    let mut traits: Vec<String> = d.traits.keys().filter(|k| of_set(k, &d.set) && known(k)).cloned().collect();
    traits.sort_by_cached_key(|k| (k.contains("_UniqueTrait") || k.contains("_IndieTrait"), fold(&d.traits[k].name), k.clone()));
    let text = |x: &serde_json::Value| x.as_str().unwrap_or_default().to_string();
    let mut items: Vec<Thing> = list["data"].as_array().into_iter().flatten().map(|x| Thing { id: text(&x["apiName"]), name: text(&x["name"]), icon: String::new(), kind: text(&x["category"]) }).filter(|i| !i.id.is_empty() && !i.name.is_empty()).collect();
    for i in &mut items {
        i.icon = d.items.get(&i.id).map(|x| x.icon.clone()).filter(|x| !x.is_empty()).or_else(|| d.traits.get(syn.as_ref()?.emblems.get(&i.id)?).map(|t| t.icon.clone())).unwrap_or_default();
    }
    items.sort_by_cached_key(|i| (fold(&i.name), i.id.clone()));
    Kit { d, units, traits, items, syn }
}

pub async fn load() -> Result<Arc<Kit>, String> {
    let (d, list) = tokio::join!(tft_data(), call("tft_list_item_combinations", json!({"lang": crate::lang::riot()})));
    Ok(Arc::new(build(d?, &list.unwrap_or_default())))
}

pub fn open(a: &App, then: fn(&mut App, Result<Arc<Kit>, String>)) {
    let gen = a.gen;
    spawn(async move {
        let r = load().await.map_err(|e| crate::text::friendly_error(&e));
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            if let Ok(k) = &r {
                a.tft.data = Some(k.d.clone());
                a.render_tabs();
            }
            then(a, r);
        });
    });
}

impl Kit {
    pub fn unit(&self, id: &str) -> (String, String, i64) {
        self.d.units.get(id).map(|x| (self.name(id, &x.name), x.icon.clone(), x.cost)).unwrap_or_else(|| (short(id, &self.d.set), String::new(), 0))
    }

    fn name(&self, id: &str, name: &str) -> String {
        let twin = self.units.iter().any(|u| u != id && self.d.units[u].name == name);
        let form = || self.syn.as_ref()?.units.get(id)?.iter().find(|t| !t.contains("_UniqueTrait")).and_then(|t| self.d.traits.get(t));
        match form().filter(|_| twin) {
            Some(t) => format!("{name} ({})", t.name),
            None => name.into(),
        }
    }

    pub fn item(&self, id: &str) -> Option<&Thing> {
        self.items.iter().find(|i| i.id == id)
    }
}

pub fn short(id: &str, set: &str) -> String {
    let id = id.strip_prefix("DA_").unwrap_or(id).replacen(set, "", 1);
    id.trim_matches('_').to_string()
}

pub fn long<'a>(name: &str, set: &str, mut all: impl Iterator<Item = &'a String>) -> Option<String> {
    all.find(|id| short(id, set) == name).cloned()
}

fn sum(text: &str) -> String {
    format!("{:08x}", text.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193)))
}

pub fn seal(kind: &str, set: &str, body: &str) -> String {
    let text = format!("{kind}-{set}-{body}");
    format!("{text}-{}", sum(&text))
}

pub fn unseal(kind: &str, set: &str, code: &str) -> Result<String, String> {
    let wrong = || tr!("Ce code n'est pas complet ou ne vient pas de Kairo", "This code is incomplete or isn't from Kairo").to_string();
    if code.len() > CODE_MAX {
        return Err(wrong());
    }
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let (text, check) = code.rsplit_once('-').ok_or_else(wrong)?;
    let mut parts = text.splitn(3, '-');
    if parts.next() != Some(kind) || sum(text) != check {
        return Err(wrong());
    }
    let (Some(theirs), Some(body)) = (parts.next(), parts.next()) else { return Err(wrong()) };
    if theirs.len() > 3 || !theirs.bytes().all(|b| b.is_ascii_digit()) || !body.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./:,".contains(&b)) {
        return Err(wrong());
    }
    if theirs != set {
        return Err(tf!("Ce code est pour le set {theirs}, et le jeu en est au set {set}", "This code is for set {theirs}, and the game is on set {set}"));
    }
    Ok(body.into())
}

pub fn broken() -> String {
    tr!("Ce code contient quelque chose que Kairo ne connaît pas", "This code contains something Kairo doesn't know").into()
}

static HELD: Mutex<String> = Mutex::new(String::new());

pub fn copy(a: &mut App, code: String) {
    if readonly() {
        *HELD.lock().unwrap() = code;
        a.toast(tr!("Code copié", "Code copied"));
    } else {
        crate::page_profile::copy_text(a, &code, "Code");
    }
}

pub fn paste() -> String {
    if readonly() {
        return HELD.lock().unwrap().clone();
    }
    arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default()
}

pub const SHOP_ODDS: [[u8; 5]; 10] = [
    [100, 0, 0, 0, 0],
    [100, 0, 0, 0, 0],
    [75, 25, 0, 0, 0],
    [55, 30, 15, 0, 0],
    [45, 33, 20, 2, 0],
    [30, 40, 25, 5, 0],
    [19, 30, 40, 10, 1],
    [18, 25, 32, 22, 3],
    [15, 20, 25, 30, 10],
    [5, 10, 20, 40, 25],
];

pub fn shop_odds(level: usize) -> [u8; 5] {
    SHOP_ODDS[level.clamp(1, 10) - 1]
}

pub fn expected_hits(level: usize, cost: usize, rolls: usize) -> f64 {
    if !(1..=5).contains(&cost) {
        return 0.0;
    }
    rolls as f64 * 5.0 * (shop_odds(level)[cost - 1] as f64 / 100.0)
}

pub fn odds_list(level: usize) -> crate::GsList {
    let lv = level.clamp(1, 10);
    let odds = shop_odds(lv);
    crate::GsList {
        title: crate::ss(tf!("Chances en boutique (niv. {lv})", "Shop odds (lv. {lv})")),
        note: crate::ss(tr!("Par emplacement sur les 5 cartes de chaque boutique.", "Per slot across the 5 cards in each shop.")),
        lines: crate::ms((1..=5).map(|cost| crate::GsLine { title: crate::ss(tf!("Coût {cost} PO", "{cost}-cost")), value: crate::ss(format!("{}%", odds[cost - 1])), bar: odds[cost - 1] as f32 / 100.0, ..Default::default() }).collect()),
    }
}

pub fn overlay_facts() -> Vec<crate::OvStat> {
    let lv: usize = crate::store::get("rw-tft-odds-lv").and_then(|s| s.parse().ok()).unwrap_or(8).clamp(3, 10);
    let odds = shop_odds(lv);
    let best = odds.iter().copied().max().unwrap_or(0);
    let mut out = vec![crate::OvStat { label: crate::ss(tr!("Niv.", "Lv.")), value: crate::ss(lv.to_string()), goal: crate::ss(String::new()), tone: 0 }];
    for (i, p) in odds.iter().enumerate() {
        out.push(crate::OvStat { label: crate::ss(format!("{} PO", i + 1)), value: crate::ss(format!("{p}%")), goal: crate::ss(String::new()), tone: i32::from(*p > 0 && *p == best) });
    }
    if let Some(name) = crate::store::load::<serde_json::Value>("rw-mes-compos").and_then(|v| {
        let at = v["at"].as_u64().unwrap_or(0) as usize;
        v["comps"][at]["name"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.chars().count() <= 18).map(String::from)
    }) {
        out.push(crate::OvStat { label: crate::ss(tr!("Compo", "Comp")), value: crate::ss(name), goal: crate::ss(String::new()), tone: 0 });
    }
    out
}

pub fn open_odds(a: &App) {
    let lv: usize = crate::store::get("rw-tft-odds-lv").and_then(|s| s.parse().ok()).unwrap_or(8).clamp(3, 10);
    let ov_on = crate::store::settings().ov_tft;
    let rolls = |r: usize| crate::GsList {
        title: crate::ss(tf!("Espérance sur {r} relances ({} PO)", "Expected hits in {r} rolls ({} gold)", r * 2)),
        note: crate::ss(tr!("Nombre moyen de cartes de chaque coût vues en boutique.", "Average number of cards of each cost seen in the shop.")),
        lines: crate::ms((1..=5).map(|c| crate::GsLine { title: crate::ss(tf!("Coût {c} PO", "{c}-cost")), value: crate::ss(crate::lang::dec(format!("{:.1}", expected_hits(lv, c, r)))), ..Default::default() }).collect()),
    };
    let out = crate::GsData {
        title: crate::ss("Teamfight Tactics"),
        name: crate::ss(tr!("Chances en boutique", "Shop odds")),
        sub: crate::ss(tr!("Choisis ton niveau pour voir les probabilités officielles.", "Pick your level to see official shop odds.")),
        periods: crate::ms((3..=10).map(|n| crate::opt(format!("tft-odds:{n}"), tf!("Niv. {n}", "Lv. {n}"), n == lv)).collect()),
        left: crate::ms(vec![odds_list(lv)]),
        right: crate::ms(vec![rolls(10), rolls(25)]),
        tip_title: crate::ss(tr!("Petit overlay TFT en partie", "Small in-game TFT overlay")),
        tip_text: crate::ss(tr!("Affiche les chances de boutique du niveau choisi et ta compo active pendant tes parties TFT (déplaçable avec Alt+M).", "Shows shop odds for the chosen level and your active comp during TFT games (movable with Alt+M).")),
        tip_button: crate::ss(if ov_on { tr!("Masquer l'overlay", "Hide overlay") } else { tr!("Afficher l'overlay", "Show overlay") }),
        tip_key: crate::ss("tft-ov"),
        note: crate::ss(tr!("Calcul purement local à partir des probabilités officielles de boutique TFT.", "Purely local calculation from official TFT shop odds.")),
        ..Default::default()
    };
    a.data().set_gs(out);
}

pub fn odds_action(a: &mut App, key: &str) -> bool {
    if key == "tft-ov" {
        let mut s = crate::store::settings();
        s.ov_tft = !s.ov_tft;
        s.ov_enabled |= s.ov_tft;
        crate::store::save_settings(&s);
        if !s.ov_tft {
            crate::overlay::show_tft(vec![]);
        }
        open_odds(a);
        return true;
    }
    let Some(lv) = key.strip_prefix("tft-odds:") else { return false };
    crate::store::set("rw-tft-odds-lv", lv.to_string());
    if crate::overlay::in_tft() {
        crate::overlay::show_tft(overlay_facts());
    }
    open_odds(a);
    true
}

#[cfg(test)]
pub fn sample() -> Kit {
    use crate::tft_api::Asset;
    let s: Synergies = serde_json::from_str(include_str!("../assets/tft19.json")).unwrap();
    let asset = |k: &String| (k.clone(), Asset { name: short(k, "19"), icon: String::new(), cost: 1 });
    let d = TftData { set: "19".into(), units: s.units.keys().map(asset).collect(), traits: s.traits.keys().map(asset).collect(), items: HashMap::new() };
    let mut list: Vec<_> = s.emblems.keys().map(|k| json!({"apiName": k, "name": k, "category": "emblem"})).collect();
    list.extend(["DA_InfinityEdge", "DA_LastWhisper", "DA_Deathblade"].map(|k| json!({"apiName": k, "name": k, "category": "core"})));
    build(Arc::new(d), &json!({ "data": list }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_together() {
        let k = sample();
        let s = k.syn.as_ref().unwrap();
        assert_eq!((k.units.len(), s.units.len()), (94, 94));
        assert!(s.units.values().all(|l| !l.is_empty() && l.iter().all(|t| s.traits.contains_key(t))));
        assert!(s.emblems.values().chain(&s.stars).all(|t| s.traits.contains_key(t)));
        assert!(s.traits.values().all(|l| !l.is_empty() && l.windows(2).all(|w| w[0] < w[1])));
        for all in [&k.units, &k.traits, &k.items.iter().map(|i| i.id.clone()).collect()] {
            let names: HashSet<String> = all.iter().map(|id| short(id, "19")).collect();
            assert_eq!(names.len(), all.len());
            assert!(all.iter().all(|id| long(&short(id, "19"), "19", all.iter()).as_ref() == Some(id)));
        }
        assert!(synergies("20").is_none());
    }

    #[test]
    fn synergies_of_a_known_comp() {
        let s = synergies("19").unwrap();
        let none: &[String] = &[];
        let team = ["DA_Mordekaiser19", "DA_Yorick19", "DA_Mel19", "DA_Garen19", "DA_Nidalee19", "DA_Rell19", "DA_Viego19", "DA_Karthus19", "DA_Olaf19"];
        let on = |l: Vec<Active>| l.into_iter().filter(Active::on).map(|x| (x.id, x.count)).collect::<HashMap<_, _>>();
        let l = on(s.active(team.iter().map(|u| (*u, 2, none))));
        let want = [("DA_Arcanist19", 2), ("DA_Choreographer19", 3), ("DA_Garen19_UniqueTrait", 1), ("DA_Juggernaut19", 2), ("DA_Nidalee19_UniqueTrait", 1), ("DA_Pentakill19", 5), ("DA_Rell19_UniqueTrait", 1), ("DA_RnB19", 2)];
        assert_eq!(l, want.iter().map(|x| (x.0.to_string(), x.1)).collect::<HashMap<_, _>>());
        let twice = s.active([("DA_Mel19", 1, none), ("DA_Mel19", 2, none)].into_iter());
        assert_eq!(twice.iter().find(|x| x.id == "DA_Arcanist19").unwrap().count, 1);
        let kda = s.active([("DA_Lillia19", 3, none), ("DA_Neeko19", 2, none)].into_iter());
        assert_eq!(kda.iter().find(|x| x.id == "DA_KDA19").unwrap().count, 5);
        let emblem = ["DA_Arcanist19_Emblem".to_string(), "DA_Arcanist19_Emblem".to_string()];
        let given = s.active([("DA_Vi19", 1, &emblem[..]), ("DA_Mel19", 1, none)].into_iter());
        assert_eq!(given[0], Active { id: "DA_Arcanist19".into(), count: 2, steps: vec![2, 4, 6] });
    }

    #[test]
    fn damaged_codes_are_refused() {
        let code = seal("KTL", "19", "u:S.Jinx");
        assert_eq!(unseal("KTL", "19", &format!("  {}\n{}", &code[..9], &code[9..])).unwrap(), "u:S.Jinx");
        for i in 0..code.len() {
            assert!(unseal("KTL", "19", &code[..i]).is_err());
            let mut b = code.clone().into_bytes();
            b[i] ^= 1;
            assert!(unseal("KTL", "19", &String::from_utf8(b).unwrap()).is_err());
        }
        assert!(unseal("KTP", "19", &code).is_err());
        assert!(unseal("KTL", "20", &code).unwrap_err().contains("19"));
        for bad in ["", "-", "---", "é-é-é-é", "KTL-19", &seal("KTL", "19", "<b>"), &seal("KTL", "99999", "u"), &"A".repeat(CODE_MAX + 1)] {
            assert!(unseal("KTL", "19", bad).is_err());
        }
    }

    #[test]
    fn shop_odds_sum_to_100() {
        assert!(SHOP_ODDS.iter().all(|row| row.iter().map(|&x| x as u16).sum::<u16>() == 100));
        assert_eq!(shop_odds(8), [18, 25, 32, 22, 3]);
        assert_eq!(shop_odds(1), [100, 0, 0, 0, 0]);
        assert_eq!(shop_odds(99), [5, 10, 20, 40, 25]);
        assert!((expected_hits(8, 4, 10) - 11.0).abs() < 1e-6);
        assert_eq!(expected_hits(8, 0, 10), 0.0);
        use slint::Model;
        assert_eq!(odds_list(8).lines.row_count(), 5);
        let facts = overlay_facts();
        assert!(facts.len() >= 6);
        assert_eq!(facts[0].label.as_str(), "Niv.");
    }
}
