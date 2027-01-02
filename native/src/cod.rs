use crate::cod_pc::{self, Found};
use crate::lang::Tr;
use crate::page_jeux::{list, text, tint};
use crate::text::{ago, fold, fr};
use crate::{ms, on_ui, opt, spawn, ss, stat, store, App, CodData, CodItem, CodRow, CodSlot, JeuxBar, JeuxCard, JeuxData, JeuxGroup, Opt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

const SAVED: &str = "rw-cod-classes";
const LAST: &str = "rw-cod-jeu";
const HQ: u32 = 1_938_090;
const APART: [(&str, &str, u32); 2] = [("hq", "Call of Duty", HQ), ("wz", "Warzone", 1_962_663)];

const GUNS: [(&str, Tr, u32); 11] = [
    ("ar", Tr("Fusils d'assaut", "Assault rifles"), 0xe08a3c),
    ("smg", Tr("Mitraillettes", "Submachine guns"), 0x4aa3d8),
    ("br", Tr("Fusils de combat", "Battle rifles"), 0xc9734a),
    ("rifle", Tr("Fusils", "Rifles"), 0xb98a4a),
    ("lmg", Tr("Mitrailleuses", "Light machine guns"), 0x7da35a),
    ("shotgun", Tr("Fusils à pompe", "Shotguns"), 0xd05b52),
    ("dmr", Tr("Fusils de précision", "Marksman rifles"), 0x9b7fd0),
    ("sniper", Tr("Fusils de sniper", "Sniper rifles"), 0x7a6be0),
    ("pistol", Tr("Armes de poing", "Handguns"), 0x5fae9d),
    ("launcher", Tr("Lanceurs", "Launchers"), 0xb0605f),
    ("melee", Tr("Corps à corps", "Melee"), 0x9aa0ae),
];

const GEAR: [(&str, Tr, u32); 9] = [
    ("p1", Tr("Atouts 1", "Perks 1"), 0xe0a63c),
    ("p2", Tr("Atouts 2", "Perks 2"), 0x4aa3d8),
    ("p3", Tr("Atouts 3", "Perks 3"), 0xd05b8c),
    ("lethal", Tr("Équipement mortel", "Lethal equipment"), 0xd05b52),
    ("tactical", Tr("Équipement tactique", "Tactical equipment"), 0x5fae9d),
    ("field", Tr("Améliorations de terrain", "Field upgrades"), 0x7da35a),
    ("wild", Tr("Jokers", "Wildcards"), 0x9b7fd0),
    ("streak", Tr("Séries", "Streaks"), 0xe08a3c),
    ("att", Tr("Conversions Apex", "Apex conversions"), 0xb98a4a),
];

const SLOTS: [(&str, Tr); 9] = [
    ("prim", Tr("Arme principale", "Primary weapon")),
    ("sec", Tr("Arme secondaire", "Secondary weapon")),
    ("p1", Tr("Atout 1", "Perk 1")),
    ("p2", Tr("Atout 2", "Perk 2")),
    ("p3", Tr("Atout 3", "Perk 3")),
    ("lethal", Tr("Mortel", "Lethal")),
    ("tactical", Tr("Tactique", "Tactical")),
    ("field", Tr("Terrain", "Field upgrade")),
    ("wild", Tr("Joker", "Wildcard")),
];

const MAIN: [&str; 8] = ["ar", "smg", "br", "rifle", "lmg", "shotgun", "dmr", "sniper"];
const SIDE: [&str; 3] = ["pistol", "launcher", "melee"];

struct Idea {
    id: &'static str,
    name: Tr,
    why: Tr,
    kind: &'static [&'static str],
    picks: [&'static [&'static str]; 8],
}

const IDEAS: [Idea; 4] = [
    Idea {
        id: "rush",
        name: Tr("Attaquant", "Rusher"),
        why: Tr("Pour courir, passer par les côtés et gagner les combats de près.", "Run, flank and win close fights."),
        kind: &["smg", "shotgun"],
        picks: [
            &["VEL 46", "Dravec 45", "Jackal PDW", "Lachmann Sub", "Striker", "MP5", "UMP45", "MSMC", "Kuda", "VMP", "MP40", "MP-40", "Thompson", "PPSh-41", "AK-74u"],
            &["Quick Fix", "Lightweight", "Gung-Ho", "Double Time", "Marathon", "Extreme Conditioning", "Scavenger", "Juggernaut"],
            &["Blood Rush", "Fast Hands", "Dexterity", "Quickdraw", "Sleight of Hand", "Scavenger", "Stopping Power"],
            &["Battle Hardened", "Lethal Reach", "Double Time", "Dead Silence", "Extreme Conditioning", "Ninja", "Steady Aim"],
            &["Semtex", "Throwing Knife", "Combat Axe", "Frag Grenade", "Frag", "Mk 2 Grenade"],
            &["Stim", "Stim Shot", "Flash Grenade", "Flashbang", "Stun Grenade", "Concussion Grenade", "Concussion"],
            &["Tactical Insertion", "Dead Silence", "Assault Pack", "War Cry"],
            &["Overkill", "Gunfighter"],
        ],
    },
    Idea {
        id: "poly",
        name: Tr("Polyvalent", "All-rounder"),
        why: Tr("Pour s'adapter à toutes les cartes, à moyenne distance.", "Fits every map, at medium range."),
        kind: &["ar", "rifle", "br"],
        picks: [
            &["M4", "M15 Mod 0", "XM4", "MCW", "M4A1", "Kilo 141", "AK-47", "KN-44", "M27", "STG44", "StG-44", "M1 Garand"],
            &["Resupply", "Gearhead", "Flak Jacket", "Scavenger", "Dexterity", "Bandolier"],
            &["Fast Hands", "Scavenger", "Hardline", "Quickdraw", "Stopping Power"],
            &["Scavenger", "Battle Hardened", "Tac Mask", "Tactical Mask", "Tracker", "Vigilance", "Steady Aim"],
            &["Frag Grenade", "Frag", "M67 Grenade", "Mk 2 Grenade", "Semtex"],
            &["Flash Grenade", "Flashbang", "Concussion Grenade", "Concussion", "Stun Grenade"],
            &["Munitions Box", "Assault Pack", "Supply Box", "Trophy System"],
            &["Gunfighter", "Overkill"],
        ],
    },
    Idea {
        id: "objectif",
        name: Tr("Objectif", "Objective"),
        why: Tr("Pour tenir une zone et protéger ton équipe.", "Hold a zone and protect your team."),
        kind: &["lmg", "ar"],
        picks: [
            &["FiNN LMG", "MK.78", "XMG", "PKM", "Holger 26", "RAAL MG", "M249 SAW", "M60", "Bren", "BAR", "MG42"],
            &["Quick Fix", "Flak Jacket", "E.O.D.", "Blast Shield", "Bomb Squad", "Juggernaut", "Tac Mask"],
            &["Bomb Squad", "Engineer", "Hardline", "Tech Mask", "Restock", "Fast Hands"],
            &["Combat Grid", "Guardian", "Battle Hardened", "Hard Wired", "Spotter", "Tune Up", "Bomb Squad"],
            &["Trip Wire", "Claymore", "Proximity Mine", "Trip Mine", "C4", "Bouncing Betty"],
            &["Smoke Grenade", "Smoke", "Smoke Screen", "Shock Stick", "Trophy System"],
            &["Trophy System", "Deployable Cover", "Riot Shield"],
            &["Tactical Expert", "Tac Expert", "Prepper"],
        ],
    },
    Idea {
        id: "sniper",
        name: Tr("Sniper", "Sniper"),
        why: Tr("Pour surveiller les longues lignes sans se faire voir.", "Watch long lanes without being seen."),
        kind: &["sniper", "dmr"],
        picks: [
            &["KG-7 Vulcan", "VS Recon", "LW3A1 Frostline", "KATT-AMR", "MCPR-300", "Pelington 703", "HDR", "Kar98k", "Locus", "Intervention", "DSR 50", "Ballista", "R700", "L96A1", "Springfield"],
            &["Ghost", "Ninja", "Cold-Blooded", "Cold Blooded", "Blind Eye", "Off the Grid"],
            &["Ninja", "Birdseye", "Fast Hands", "Ghost", "Quickdraw", "Sleight of Hand", "Hard Wired"],
            &["Cold-Blooded", "Ninja", "Dead Silence", "Focus", "Steady Aim", "Iron Lungs"],
            &["Claymore", "Proximity Mine", "Trip Mine", "Bouncing Betty", "Throwing Knife"],
            &["Heartbeat Sensor", "Spotter Scope", "Motion Sensor", "Prox Alarm", "Smoke Grenade"],
            &["Portable Radar", "Recon Drone", "Tactical Insertion", "Tactical Camera"],
            &["Overkill", "Gunfighter"],
        ],
    },
];

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
struct Class {
    game: String,
    name: String,
    note: String,
    slots: BTreeMap<String, String>,
}

#[derive(Default)]
struct State {
    view: String,
    game: String,
    kind: String,
    q: String,
    gun: String,
    class: Class,
    editing: Option<usize>,
    slot: String,
    pq: String,
    del: Option<usize>,
    found: Vec<Found>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(s.get_or_insert_with(State::default))
}

fn games() -> &'static serde_json::Map<String, Value> {
    static DB: OnceLock<Value> = OnceLock::new();
    static NONE: OnceLock<serde_json::Map<String, Value>> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(include_str!("../assets/cod.json")).unwrap_or_default())["games"].as_object().unwrap_or_else(|| NONE.get_or_init(Default::default))
}

fn order() -> Vec<(&'static str, &'static Value)> {
    let mut l: Vec<(&str, &Value)> = games().iter().map(|(k, v)| (k.as_str(), v)).collect();
    l.sort_by_key(|x| -x.1["year"].as_i64().unwrap_or(0));
    l
}

fn of<'a>(game: &str, kind: &str) -> &'a [Value] {
    games().get(game).and_then(|g| g[kind].as_array()).map_or(&[], |v| v.as_slice())
}

fn valid(game: &str) -> String {
    if games().contains_key(game) { game.into() } else { "mw4".into() }
}

fn art(e: &Value) -> String {
    format!("cover:arme/{}", text(&e["s"]))
}

fn words(e: &Value) -> String {
    let fr = text(&e["f"]);
    if fr.is_empty() && !text(&e["w"]).is_empty() && text(&e["d"]).contains("Apex attachment") {
        return tf!("Conversion Apex pour {}", "Apex conversion for {}", text(&e["w"]));
    }
    let t = if crate::lang::pick("fr", "en") == "fr" && !fr.is_empty() { fr } else { text(&e["d"]) };
    t.into()
}

fn tags(e: &Value) -> Vec<slint::SharedString> {
    let mut out = vec![];
    if let Some(l) = e["lvl"].as_i64() {
        out.push(ss(tf!("Niveau {l}", "Level {l}")));
    } else if e["pass"] == 1 {
        out.push(ss(tr!("Passe ou défi", "Pass or challenge")));
    }
    if let Some(m) = e["mag"].as_i64().filter(|m| *m > 1) {
        out.push(ss(tf!("{m} balles", "{m} rounds")));
    }
    if let Some(r) = e["rpm"].as_i64() {
        out.push(ss(tf!("{r}/min", "{r} rpm")));
    }
    let fire = match text(&e["fire"]) {
        "auto" => tr!("Auto", "Full auto"),
        "semi" => tr!("Semi-auto", "Semi-auto"),
        "burst" => tr!("Rafale", "Burst"),
        "bolt" => tr!("Verrou", "Bolt action"),
        "pump" => tr!("Pompe", "Pump action"),
        "lever" => tr!("Levier", "Lever action"),
        _ => "",
    };
    if !fire.is_empty() {
        out.push(ss(fire));
    }
    out
}

fn info(kind: &str) -> (&'static str, u32) {
    GUNS.iter().chain(GEAR.iter()).find(|x| x.0 == kind).map_or(("", 0x9aa0ae), |x| (x.1.get(), x.2))
}

fn item(key: String, kind: &str, e: &Value) -> CodItem {
    let (label, color) = info(kind);
    let gun = GUNS.iter().any(|g| g.0 == kind);
    CodItem { key: ss(key), image: ss(art(e)), title: ss(text(&e["n"])), kind: ss(label), text: ss(words(e)), tags: ms(if gun { tags(e) } else { vec![] }), color: tint(color), on: false }
}

fn hit(e: &Value, q: &str) -> bool {
    q.is_empty() || fold(text(&e["n"])).contains(q) || fold(&words(e)).contains(q)
}

fn rows(game: &str, kinds: &[(&'static str, Tr, u32)], only: &str, q: &str, key: impl Fn(&str, usize) -> String) -> Vec<CodRow> {
    let q = fold(q.trim());
    kinds
        .iter()
        .filter(|k| only.is_empty() || k.0 == only)
        .filter_map(|(k, label, _)| {
            let items: Vec<CodItem> = of(game, k).iter().enumerate().filter(|(_, e)| hit(e, &q)).map(|(i, e)| item(key(k, i), k, e)).collect();
            (!items.is_empty()).then(|| CodRow { title: ss(label), note: ss(items.len().to_string()), items: ms(items) })
        })
        .collect()
}

fn at(game: &str, id: &str) -> Option<(&'static str, &'static Value)> {
    let (kind, i) = id.split_once('~')?;
    let kind = GUNS.iter().chain(GEAR.iter()).find(|g| g.0 == kind)?.0;
    Some((kind, of(game, kind).get(i.parse::<usize>().ok()?)?))
}

fn named(game: &str, slot: &str, name: &str) -> Option<(&'static str, &'static Value)> {
    let find = |k: &'static str| of(game, k).iter().find(|e| text(&e["n"]) == name).map(|e| (k, e));
    match slot {
        "prim" => MAIN.into_iter().find_map(find),
        "sec" => SIDE.into_iter().chain(MAIN).find_map(find),
        _ => find(GEAR.iter().find(|g| g.0 == slot)?.0),
    }
}

fn has(game: &str, slot: &str) -> bool {
    match slot {
        "prim" => MAIN.iter().any(|k| !of(game, k).is_empty()),
        "sec" => SIDE.iter().any(|k| !of(game, k).is_empty()),
        _ => !of(game, slot).is_empty(),
    }
}

fn idea(game: &str, i: &Idea) -> Class {
    let mut c = Class { game: game.into(), name: i.name.get().into(), ..Default::default() };
    let gun = |n: &&&str| i.kind.iter().any(|k| of(game, k).iter().any(|e| text(&e["n"]) == **n));
    let first = i.picks[0].iter().find(gun).map(|n| n.to_string()).or_else(|| i.kind.iter().find_map(|k| of(game, k).first()).map(|e| text(&e["n"]).into()));
    c.slots.extend(first.map(|n| ("prim".into(), n)));
    c.slots.extend(of(game, "pistol").iter().min_by_key(|e| e["lvl"].as_i64().unwrap_or(99)).map(|e| ("sec".into(), text(&e["n"]).into())));
    for (slot, names) in SLOTS[2..].iter().zip(&i.picks[1..]) {
        c.slots.extend(names.iter().find(|n| named(game, slot.0, n).is_some()).map(|n| (slot.0.into(), n.to_string())));
    }
    c
}

fn kind_notes(kind: &str) -> &'static [Tr] {
    match kind {
        "smg" => &[Tr("Reste près des murs et des portes : cette arme gagne à courte distance.", "Stay near walls and doors: this weapon wins at short range."), Tr("Évite les longues lignes droites, un fusil te battra.", "Avoid long open lanes, a rifle will beat you there.")],
        "ar" | "br" | "rifle" => &[Tr("Vise la moyenne distance, là où les mitraillettes perdent en efficacité.", "Look for medium range, where submachine guns get weaker."), Tr("Tire par petites rafales de loin pour garder le contrôle.", "Fire short bursts at range to stay in control.")],
        "lmg" => &[Tr("Installe-toi derrière un abri et couvre une ligne : bouger avec est lent.", "Set up behind cover and hold a lane: moving with it is slow."), Tr("Recharge seulement à couvert, c'est long.", "Reload only behind cover, it takes a while.")],
        "shotgun" => &[Tr("Attends l'ennemi dans un angle ou une petite pièce.", "Wait for enemies in a corner or a small room."), Tr("Garde une arme de poing pour la moyenne distance.", "Keep a handgun for medium range.")],
        "sniper" | "dmr" => &[Tr("Change de place après une ou deux éliminations.", "Move after one or two kills."), Tr("Prends une arme rapide en second pour te défendre de près.", "Carry a fast second weapon to defend yourself up close.")],
        "pistol" => &[Tr("Changer d'arme est souvent plus rapide que recharger.", "Swapping weapons is often faster than reloading.")],
        "launcher" => &[Tr("Garde-le pour les séries et les véhicules ennemis.", "Save it for enemy streaks and vehicles.")],
        _ => &[Tr("Passe dans le dos de l'ennemi, sans te montrer de face.", "Get behind enemies, never face them head on.")],
    }
}

fn ttk_ms(dmg: f64, rpm: f64, hp: f64) -> Option<i64> {
    if dmg <= 0.0 || rpm <= 0.0 || hp <= 0.0 {
        return None;
    }
    let shots = (hp / dmg).ceil();
    Some((((shots - 1.0).max(0.0) * 60_000.0) / rpm).round() as i64)
}

fn gun_notes(game: &str, kind: &str, e: &Value) -> Vec<slint::SharedString> {
    let mut out: Vec<slint::SharedString> = kind_notes(kind).iter().map(ss).collect();
    let (mag, rpm, dmg) = (e["mag"].as_i64().unwrap_or(0), e["rpm"].as_i64().unwrap_or(0), e["dmg"].as_f64().unwrap_or(0.0));
    if let Some(ms) = ttk_ms(dmg, rpm as f64, 100.0) {
        out.push(ss(tf!("TTK estimé (100 PV) : {ms} ms.", "Estimated TTK (100 HP): {ms} ms.")));
    }
    let avg_rpm: Vec<f64> = of(game, kind).iter().filter_map(|x| x["rpm"].as_f64().filter(|v| *v > 0.0)).collect();
    if rpm > 0 && avg_rpm.len() >= 2 {
        let mean = avg_rpm.iter().sum::<f64>() / avg_rpm.len() as f64;
        let diff = ((rpm as f64 - mean) / mean * 100.0).round() as i64;
        if diff.abs() >= 5 {
            out.push(ss(if diff > 0 { tf!("Cadence +{diff} % par rapport à la moyenne de la catégorie.", "Fire rate +{diff}% vs category average.") } else { tf!("Cadence {diff} % par rapport à la moyenne de la catégorie.", "Fire rate {diff}% vs category average.") }));
        }
    }
    if (2..=20).contains(&mag) && ["ar", "smg", "br", "lmg"].contains(&kind) {
        out.push(ss(tf!("Petit chargeur de {mag} balles : pense à un chargeur plus grand.", "Small {mag}-round magazine: consider a bigger one.")));
    }
    if rpm >= 900 && mag > 0 {
        out.push(ss(tf!("Le chargeur se vide en {} s : lâche la détente entre deux cibles.", "The magazine empties in {} s: release the trigger between targets.", crate::text::d1(mag as f64 * 60.0 / rpm as f64))));
    }
    out
}

fn bars(game: &str, e: &Value) -> Vec<JeuxBar> {
    let all = || GUNS.iter().flat_map(|k| of(game, k.0));
    [("rpm", tr!("Cadence", "Fire rate"), true), ("mag", tr!("Chargeur", "Magazine"), true), ("load", tr!("Rechargement", "Reload"), false)]
        .into_iter()
        .filter_map(|(k, label, more)| {
            let v = e[k].as_f64().filter(|v| *v > 0.0)?;
            let top = all().filter_map(|x| x[k].as_f64()).fold(0.0, f64::max).max(v);
            let shown = match k {
                "rpm" => tf!("{} coups/min", "{} rpm", fr(v as i64)),
                "mag" => tf!("{} balles", "{} rounds", v as i64),
                _ => format!("{} s", crate::text::d2(v)),
            };
            Some(JeuxBar { label: ss(label), value: ss(shown), part: if more { v / top } else { 1.0 - v / top } as f32 })
        })
        .collect()
}

fn random(game: &str, mut seed: u64) -> Class {
    let mut roll = |n: usize| {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    };
    let mut c = Class { game: game.into(), name: tr!("Classe au hasard", "Random class").into(), ..Default::default() };
    for (slot, _) in SLOTS {
        let kinds: &[&str] = match slot {
            "prim" => &MAIN,
            "sec" => &SIDE,
            _ => std::slice::from_ref(&slot),
        };
        let all: Vec<&Value> = kinds.iter().flat_map(|k| of(game, k)).collect();
        if let Some(e) = all.get(roll(all.len())) {
            c.slots.insert(slot.into(), text(&e["n"]).into());
        }
    }
    c
}

fn class_notes(c: &Class) -> Vec<slint::SharedString> {
    let g = c.game.as_str();
    let slot = |s: &str| c.slots.get(s).and_then(|n| named(g, s, n));
    let (main, side) = (slot("prim").map(|x| x.0), slot("sec").map(|x| x.0));
    let perk = |n: &str| c.slots.values().any(|x| x == n);
    let exists = |n: &str| GEAR.iter().any(|k| of(g, k.0).iter().any(|e| text(&e["n"]) == n));
    let mut out = vec![];
    let empty = SLOTS.iter().filter(|s| has(g, s.0) && !c.slots.contains_key(s.0)).count();
    if empty > 0 {
        out.push(if empty == 1 { tr!("Il reste une case vide.", "One slot is still empty.").to_string() } else { tf!("Il reste {empty} cases vides.", "{empty} slots are still empty.") });
    }
    if side.is_some_and(|k| MAIN.contains(&k)) && exists("Overkill") && !perk("Overkill") {
        out.push(tr!("Deux armes principales : il te faut Overkill.", "Two primary weapons: you need Overkill.").into());
    }
    if main.is_some_and(|k| ["sniper", "dmr"].contains(&k)) && side.is_some_and(|k| k == "launcher") {
        out.push(tr!("Avec un sniper, une arme de poing te sauve de près. Un lanceur ne le fera pas.", "With a sniper, a handgun saves you up close. A launcher won't.").into());
    }
    if main == Some("lmg") && perk("Blood Rush") {
        out.push(tr!("Une mitrailleuse est lourde : Blood Rush sert plus avec une mitraillette.", "A machine gun is heavy: Blood Rush is better with a submachine gun.").into());
    }
    if g == "mw4" && perk("Heartbeat Sensor") && main == Some("smg") {
        out.push(tr!("Le capteur cardiaque se regarde à l'arrêt : Stim aide plus un joueur qui court.", "You stand still to read the heartbeat sensor: Stim helps a running player more.").into());
    }
    if main == Some("sniper") && exists("Ghost") && !perk("Ghost") {
        out.push(tr!("Ghost te cache des drones UAV, utile quand tu restes au même endroit.", "Ghost hides you from UAVs, useful when you hold a spot.").into());
    }
    if let Some((k, e)) = slot("prim") {
        out.extend(gun_notes(g, k, e).into_iter().map(|x| x.to_string()));
    }
    out.truncate(5);
    out.into_iter().map(ss).collect()
}

fn saved() -> Vec<Class> {
    store::load(SAVED).unwrap_or_default()
}

fn class_item(key: String, c: &Class, note: &str) -> CodItem {
    let main = c.slots.get("prim").and_then(|n| named(&c.game, "prim", n));
    let (_, color) = info(main.map_or("", |x| x.0));
    let game = games().get(&c.game).map(|g| text(&g["name"])).unwrap_or_default();
    let list: Vec<slint::SharedString> = ["prim", "sec", "p1", "p2", "p3"].iter().filter_map(|s| c.slots.get(*s)).map(ss).collect();
    CodItem { key: ss(key), image: ss(main.map(|x| art(x.1)).unwrap_or_default()), title: ss(&c.name), kind: ss(game), text: ss(note), tags: ms(list), color: tint(color), on: false }
}

fn as_text(c: &Class) -> String {
    let game = games().get(&c.game).map(|g| text(&g["name"])).unwrap_or_default();
    let mut out = format!("{} ({game})", if c.name.is_empty() { tr!("Ma classe", "My class") } else { &c.name });
    for (k, label) in SLOTS {
        if let Some(n) = c.slots.get(k) {
            out += &format!("\n{label} : {n}");
        }
    }
    if !c.note.trim().is_empty() {
        out += &format!("\n{}", c.note.trim());
    }
    out
}

fn picks(s: &State) -> Vec<CodRow> {
    let kinds: Vec<&(&str, Tr, u32)> = match s.slot.as_str() {
        "prim" => GUNS.iter().filter(|g| MAIN.contains(&g.0)).collect(),
        "sec" => SIDE.iter().chain(&MAIN).filter_map(|k| GUNS.iter().find(|g| g.0 == *k)).collect(),
        k => GEAR.iter().filter(|g| g.0 == k).collect(),
    };
    let on = s.class.slots.get(&s.slot).cloned().unwrap_or_default();
    kinds.into_iter().flat_map(|k| rows(&s.class.game, &[*k], "", &s.pq, |k, i| format!("cod-set:{k}~{i}"))).map(|r| CodRow { items: ms(slint::Model::iter(&r.items).map(|i| CodItem { on: i.title == on.as_str(), ..i }).collect()), ..r }).collect()
}

fn credit() -> slint::SharedString {
    ss(tr!("Données du wiki Call of Duty (Fandom, CC BY-SA). Photos : Wikimedia Commons, icônes : game-icons.net (CC BY 3.0). Kairo n'est pas lié à Activision.", "Data from the Call of Duty Wiki (Fandom, CC BY-SA). Photos: Wikimedia Commons, icons: game-icons.net (CC BY 3.0). Kairo is not affiliated with Activision."))
}

fn page(s: &State) -> CodData {
    let menu = |on: &str| ms(order().into_iter().map(|(k, v)| opt(format!("cod-game:{k}"), text(&v["name"]), k == on)).collect::<Vec<Opt>>());
    let name = |g: &str| ss(games().get(g).map(|v| text(&v["name"])).unwrap_or_default());
    let kinds = |all: &[(&'static str, Tr, u32)], none: &str| {
        let mut l = vec![opt("cod-kind:", none, s.kind.is_empty())];
        l.extend(all.iter().filter(|k| !of(&s.game, k.0).is_empty()).map(|k| opt(format!("cod-kind:{}", k.0), k.1, s.kind == k.0)));
        let label = l.iter().find(|x| x.on).map(|x| x.label.clone()).unwrap_or_default();
        (ms(l), label)
    };
    let mut out = CodData { games: menu(&s.game), game_label: name(&s.game), foot: credit(), ..Default::default() };
    match s.view.as_str() {
        "w-armes" => {
            out.page = 1;
            out.title = ss(tr!("Armes", "Weapons"));
            out.text = ss(tr!("Choisis un jeu, puis clique sur une arme pour voir sa fiche et des conseils.", "Pick a game, then click a weapon for its sheet and tips."));
            (out.kinds, out.kind_label) = kinds(&GUNS, tr!("Toutes les armes", "All weapons"));
            out.rows = ms(rows(&s.game, &GUNS, &s.kind, &s.q, |k, i| format!("go:w-arme/{}~{k}~{i}", s.game)));
        }
        "w-atouts" => {
            out.page = 3;
            out.title = ss(tr!("Atouts et équipement", "Perks and equipment"));
            out.text = ss(if s.game == "mw4" { tr!("Ce que fait chaque atout, équipement et série du jeu.", "What every perk, equipment and streak in the game does.") } else { tr!("Ce que fait chaque atout, équipement et série du jeu. Les textes viennent du jeu, en anglais.", "What every perk, equipment and streak in the game does.") });
            (out.kinds, out.kind_label) = kinds(&GEAR, tr!("Tout voir", "Show all"));
            out.rows = ms(rows(&s.game, &GEAR, &s.kind, &s.q, |_, _| String::new()));
        }
        "w-arme" => {
            out.page = 2;
            let Some((kind, e)) = at(&s.game, &s.gun) else {
                out.title = ss(tr!("Arme introuvable", "Weapon not found"));
                return out;
            };
            out.item = item(String::new(), kind, e);
            out.title = ss(text(&e["n"]));
            out.text = name(&s.game);
            let mut st = vec![];
            if let Some(d) = e["dmg"].as_str() {
                st.push(stat(d.replace('-', tr!(" à ", " to ")), tr!("Dégâts", "Damage"), 0));
            }
            let more: Vec<String> = list(&e["mags"]).filter_map(|m| m.as_i64()).filter(|m| *m > 1).map(|m| m.to_string()).collect();
            if !more.is_empty() {
                st.push(stat(more.join(", "), tr!("Autres chargeurs", "Other magazines"), 0));
            }
            out.stats = ms(st);
            out.bars = ms(bars(&s.game, e));
            out.notes = ms(gun_notes(&s.game, kind, e));
            let full = text(&e["n"]);
            out.apex = ms(of(&s.game, "att").iter().filter(|x| text(&x["w"]).split(", ").any(|w| w == full)).map(|x| item(String::new(), "att", x)).collect::<Vec<_>>());
            out.others = ms(of(&s.game, kind).iter().enumerate().filter(|(_, x)| text(&x["n"]) != full).map(|(i, x)| item(format!("go:w-arme/{}~{kind}~{i}", s.game), kind, x)).take(8).collect::<Vec<_>>());
            out.build = ss(format!("cod-with:{}~{}", s.game, s.gun));
        }
        _ => {
            let c = &s.class;
            out.page = 4;
            out.title = ss(tr!("Mes classes", "My classes"));
            out.text = ss(tr!("Prends une idée ou pars de zéro, puis clique sur une case pour la changer. Tes classes restent sur ce PC.", "Start from an idea or from scratch, then click a slot to change it. Your classes stay on this PC."));
            out.games = menu(&c.game);
            out.game_label = name(&c.game);
            out.ideas = ms(IDEAS.iter().filter(|i| i.kind.iter().any(|k| !of(&c.game, k).is_empty())).map(|i| class_item(format!("cod-idea:{}", i.id), &idea(&c.game, i), i.why.get())).collect::<Vec<_>>());
            out.slots = ms(SLOTS.iter().filter(|x| has(&c.game, x.0)).map(|(k, label)| {
                let got = c.slots.get(*k).and_then(|n| named(&c.game, k, n));
                CodSlot { key: ss(format!("cod-pick:{k}")), clear: ss(format!("cod-clear:{k}")), label: ss(label), full: got.is_some(), item: got.map(|(kind, e)| item(String::new(), kind, e)).unwrap_or_default() }
            }).collect::<Vec<_>>());
            out.notes = ms(if c.slots.is_empty() { vec![] } else { class_notes(c) });
            out.saved = ms(saved().iter().enumerate().map(|(i, c)| CodItem { on: s.del == Some(i), text: ss(i.to_string()), ..class_item(format!("cod-load:{i}"), c, "") }).collect::<Vec<_>>());
            out.editing = s.editing.is_some();
            out.picking = !s.slot.is_empty();
            if out.picking {
                out.pick_title = ss(SLOTS.iter().find(|x| x.0 == s.slot).map(|x| x.1).unwrap_or_default());
                out.picks = ms(picks(s));
            }
        }
    }
    out
}

fn render(a: &App) {
    a.data().set_cod(with(|s| page(s)));
}

pub fn open(a: &mut App, view: &str, arg: Option<String>) {
    let arg = arg.unwrap_or_default();
    with(|s| {
        if s.game.is_empty() {
            s.game = valid(&store::get(LAST).unwrap_or_default());
            s.class.game = s.game.clone();
        }
        s.view = view.into();
        (s.q, s.kind, s.slot, s.del) = Default::default();
        match view {
            "w-armes" | "w-atouts" if !arg.is_empty() => s.game = valid(&arg),
            "w-arme" => {
                if let Some((g, gun)) = arg.split_once('~') {
                    (s.game, s.gun) = (valid(g), gun.into());
                }
            }
            _ => {}
        }
        if view == "w-classes" && s.class.slots.is_empty() && s.editing.is_none() {
            s.class.game = s.game.clone();
        }
    });
    a.data().set_cod_q(ss(""));
    let (name, note) = with(|s| (s.class.name.clone(), s.class.note.clone()));
    a.data().set_cod_name(ss(name));
    a.data().set_cod_note(ss(note));
    if !["w-accueil", "w-jeu"].contains(&view) {
        return render(a);
    }
    a.data().set_cod(CodData::default());
    crate::page_jeux::open(a, view, Some(arg));
    let gen = a.gen;
    spawn(async move {
        let got = tokio::task::spawn_blocking(cod_pc::found).await.unwrap_or_default();
        on_ui(move |a| {
            if with(|s| s.found != got && { s.found = got; true }) && a.gen == gen {
                crate::page_jeux::render(a);
            }
        });
    });
}

pub fn started(a: &mut App, key: &'static str) {
    if games().contains_key(key) {
        store::set(LAST, key.to_string());
        with(|s| {
            s.game = key.into();
            if s.class.slots.is_empty() && s.editing.is_none() {
                s.class.game = key.into();
            }
        });
    }
    let page = a.page();
    if a.game != "cod" || !["w-accueil", "w-jeu"].contains(&page.as_str()) {
        return;
    }
    if key.is_empty() || !store::settings().follow_game {
        a.reload();
    } else {
        a.go(&format!("w-jeu/{key}"));
    }
}

pub fn shown(key: &str) -> (String, String) {
    let g = games().get(key);
    let name = g.and_then(|g| g["name"].as_str()).unwrap_or_default();
    let title = if name.is_empty() || name.starts_with("Call of Duty") { if name.is_empty() { "Call of Duty".into() } else { name.to_string() } } else { format!("Call of Duty: {name}") };
    (title, g.and_then(|g| g["art"].as_str()).unwrap_or_default().to_string())
}

pub fn app_of(key: &str) -> u32 {
    APART.iter().find(|x| x.0 == key).map(|x| x.2).or_else(|| games().get(key)?["app"].as_u64().map(|x| x as u32)).unwrap_or(HQ)
}

fn hours(minutes: i64) -> String {
    if minutes < 60 { tf!("{minutes} min", "{minutes} min") } else { tf!("{} h", "{} h", fr(minutes / 60)) }
}

fn place(f: &Found) -> &'static str {
    match (f.ready, f.battlenet) {
        (true, true) => tr!("Sur Battle.net", "On Battle.net"),
        (true, _) => tr!("Installé", "Installed"),
        _ if f.size > 0 => tr!("En téléchargement", "Downloading"),
        _ => tr!("Déjà joué", "Played before"),
    }
}

pub fn home(out: &mut JeuxData) {
    out.title = ss("Call of Duty");
    let found = with(|s| s.found.clone());
    let steam = |app: u32| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app}/library_600x900_2x.jpg");
    let card = |key: &str, name: &str, cover: String, sub: String, value: String| JeuxCard { image: ss(cover), title: ss(name), sub: ss(sub), value: ss(value), color: tint(0x9aa0ae), route: ss(format!("go:w-jeu/{key}")), ..Default::default() };
    let all: Vec<(&str, &str, u32, String, String)> = APART
        .iter()
        .map(|(k, n, app)| (*k, *n, *app, steam(*app), String::new()))
        .chain(order().into_iter().map(|(k, v)| (k, text(&v["name"]), v["app"].as_u64().unwrap_or(0) as u32, text(&v["art"]).to_string(), v["year"].to_string())))
        .collect();
    let mine: Vec<JeuxCard> = found.iter().filter_map(|f| all.iter().find(|x| x.2 == f.app).map(|x| card(x.0, x.1, x.3.clone(), if x.0 == crate::jeu_lance::cod_now() { tr!("En cours", "Running now").into() } else { place(f).into() }, if f.minutes > 0 { hours(f.minutes) } else { String::new() }))).collect();
    let rest: Vec<JeuxCard> = all.iter().filter(|x| x.0 != "hq").map(|x| card(x.0, x.1, x.3.clone(), x.4.clone(), String::new())).collect();
    out.groups = ms(vec![JeuxGroup { title: ss(tr!("Tes Call of Duty", "Your Call of Duty games")), cards: ms(mine), cols: 6, tall: true, ..Default::default() }, JeuxGroup { title: ss(tr!("Toute la série", "The whole series")), cards: ms(rest), cols: 6, tall: true, ..Default::default() }]);
    out.foot = credit();
}

pub fn sheet(out: &mut JeuxData, key: &str, feed: &Value) {
    let app = app_of(key);
    let v = games().get(key);
    let apart = APART.iter().find(|x| x.0 == key);
    out.search = false;
    out.home = true;
    out.error = ss("");
    out.title = ss(apart.map(|x| x.1.to_string()).or_else(|| v.map(|v| text(&v["name"]).into())).unwrap_or_default());
    out.banner = ss(format!("hd:500:50:30:{}", v.map(|v| text(&v["hero"]).to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| crate::jeux_plus::banner(app))));
    let mut st = vec![];
    if let Some(v) = v {
        out.text = ss(tf!("Sorti en {}", "Released in {}", v["year"]));
        let count = |all: &[(&'static str, Tr, u32)]| all.iter().map(|k| of(key, k.0).len()).sum::<usize>();
        st.push(stat(count(&GUNS).to_string(), tr!("Armes", "Weapons"), 0));
        st.push(stat(count(&GEAR).to_string(), tr!("Atouts et équipements", "Perks and equipment"), 0));
    }
    if key == crate::jeu_lance::cod_now() {
        st.push(stat(tr!("En cours", "Running now"), tr!("Jeu ouvert", "Game open"), 1));
    }
    let mut keys = vec![];
    if let Some(f) = with(|s| s.found.iter().find(|f| f.app == app).cloned()) {
        if f.minutes > 0 {
            st.push(stat(hours(f.minutes), tr!("Temps de jeu sur Steam", "Playtime on Steam"), 0));
        }
        if f.last > 0 {
            st.push(stat(ago(f.last * 1000), tr!("Dernière partie", "Last played"), 0));
        }
        if f.ready && !f.battlenet {
            keys.push(opt(format!("cod-play:{app}"), tr!("Lancer le jeu", "Launch the game"), true));
        }
    }
    if v.is_some() {
        keys.push(opt(format!("go:w-armes/{key}"), tr!("Voir les armes", "See the weapons"), false));
        keys.push(opt(format!("go:w-atouts/{key}"), tr!("Atouts et équipement", "Perks and equipment"), false));
        keys.push(opt(format!("cod-start:{key}"), tr!("Préparer une classe", "Build a class"), false));
    }
    out.stats = ms(st);
    out.actions = ms(keys);
    let mut news = crate::jeux_plus::news(feed, app);
    news.truncate(12);
    out.news_title = ss(tr!("Actualités et patchs", "News and patches"));
    if news.is_empty() {
        out.foot = ss(tr!("Pas d'actualité récente pour ce jeu sur Steam.", "No recent news for this game on Steam."));
    }
    out.news = ms(news.into_iter().map(|n| JeuxCard { image: ss(n.image), title: ss(n.title), sub: ss(n.text), value: ss(ago(n.at)), route: ss(format!("open:{}", n.link)), ..Default::default() }).collect::<Vec<_>>());
}

fn export_code(c: &Class) -> String {
    use base64::Engine;
    let raw = serde_json::to_vec(c).unwrap_or_default();
    let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw).replace('-', ".");
    crate::tft_kit::seal("KCD", "1", &body)
}

fn import_code(code: &str) -> Result<Class, String> {
    use base64::Engine;
    let body = crate::tft_kit::unseal("KCD", "1", code)?.replace('.', "-");
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).map_err(|_| crate::tft_kit::broken())?;
    serde_json::from_slice(&raw).map_err(|_| crate::tft_kit::broken())
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some((what, arg)) = key.strip_prefix("cod-").map(|k| k.split_once(':').unwrap_or((k, ""))) else { return false };
    let mut fields = false;
    match what {
        "play" => {
            if let Err(e) = arg.parse().map_err(|_| String::new()).and_then(cod_pc::launch) {
                a.toast(e);
            }
            return true;
        }
        "game" => with(|s| {
            let g = valid(arg);
            store::set(LAST, g.clone());
            s.kind.clear();
            if s.view == "w-classes" && s.class.game != g {
                s.class.slots.clear();
                s.class.game = g.clone();
                s.editing = None;
            }
            s.game = g;
        }),
        "kind" => with(|s| s.kind = arg.into()),
        "q" => with(|s| s.q = arg.into()),
        "pq" => with(|s| s.pq = arg.into()),
        "nom" => {
            with(|s| s.class.name = arg.into());
            return true;
        }
        "note" => {
            with(|s| s.class.note = arg.into());
            return true;
        }
        "pick" => {
            a.data().set_cod_pick_q(ss(""));
            with(|s| (s.slot, s.pq) = (arg.into(), String::new()));
        }
        "close" => with(|s| s.slot.clear()),
        "clear" => with(|s| {
            s.class.slots.remove(arg);
        }),
        "set" => with(|s| {
            if let Some((_, e)) = at(&s.class.game, arg) {
                s.class.slots.insert(std::mem::take(&mut s.slot), text(&e["n"]).into());
            }
        }),
        "idea" => {
            fields = true;
            with(|s| {
                if let Some(i) = IDEAS.iter().find(|i| i.id == arg) {
                    s.class = idea(&s.class.game, i);
                    s.editing = None;
                }
            });
        }
        "random" => {
            let on = a.page() == "w-classes";
            with(|s| {
                let g = if s.class.game.is_empty() { valid(&store::get(LAST).unwrap_or_default()) } else { s.class.game.clone() };
                s.class = random(&g, crate::text::now_ms() as u64);
                s.game = g;
                s.editing = None;
            });
            if !on {
                a.go("w-classes");
                return true;
            }
            fields = true;
        }
        "with" | "start" => {
            let (g, id) = arg.split_once('~').unwrap_or((arg, ""));
            with(|s| {
                s.game = valid(g);
                s.class = Class { game: s.game.clone(), ..Default::default() };
                s.editing = None;
                if let Some((k, e)) = at(&s.game, id) {
                    s.class.slots.insert(if SIDE.contains(&k) { "sec" } else { "prim" }.into(), text(&e["n"]).into());
                }
            });
            a.go("w-classes");
            return true;
        }
        "new" => {
            fields = true;
            with(|s| {
                s.class = Class { game: s.class.game.clone(), ..Default::default() };
                s.editing = None;
            });
        }
        "save" => {
            fields = true;
            let ok = with(|s| {
                if s.class.slots.is_empty() {
                    return false;
                }
                if s.class.name.trim().is_empty() {
                    s.class.name = tr!("Ma classe", "My class").into();
                }
                let mut l = saved();
                match s.editing.filter(|i| *i < l.len()) {
                    Some(i) => l[i] = s.class.clone(),
                    None => {
                        l.push(s.class.clone());
                        s.editing = Some(l.len() - 1);
                    }
                }
                store::save(SAVED, &l);
                true
            });
            a.toast(if ok { tr!("Classe enregistrée", "Class saved") } else { tr!("Choisis au moins une arme ou un atout", "Pick at least one weapon or perk") });
        }
        "load" => {
            fields = true;
            with(|s| {
                if let Some((i, c)) = arg.parse().ok().and_then(|i: usize| Some((i, saved().get(i)?.clone()))) {
                    s.game = valid(&c.game);
                    s.class = c;
                    s.editing = Some(i);
                    s.del = None;
                }
            });
        }
        "export" => {
            let code = with(|s| export_code(&s.class));
            crate::tft_kit::copy(a, code);
        }
        "import" => {
            let raw = crate::tft_kit::paste();
            match import_code(&raw) {
                Ok(c) => {
                    fields = true;
                    with(|s| {
                        s.game = valid(&c.game);
                        s.class = c;
                        s.editing = None;
                    });
                    a.toast(tr!("Classe importée", "Class imported"));
                }
                Err(e) => a.toast(e),
            }
        }
        "del" => with(|s| {
            let i = arg.parse::<usize>().ok();
            if s.del != i {
                s.del = i;
                return;
            }
            let mut l = saved();
            if let Some(i) = i.filter(|i| *i < l.len()) {
                l.remove(i);
                store::save(SAVED, &l);
                s.editing = match s.editing {
                    Some(e) if e == i => None,
                    Some(e) if e > i => Some(e - 1),
                    e => e,
                };
            }
            s.del = None;
        }),
        "copy" => {
            let t = with(|s| as_text(&s.class));
            crate::page_profile::copy_text(a, &t, tr!("Classe", "Class"));
        }
        _ => return false,
    }
    if !["del", "load"].contains(&what) {
        with(|s| s.del = None);
    }
    if fields {
        let (name, note) = with(|s| (s.class.name.clone(), s.class.note.clone()));
        a.data().set_cod_name(ss(name));
        a.data().set_cod_note(ss(note));
    }
    render(a);
    if ["close", "set"].contains(&what) {
        a.ui.invoke_restore_focus();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_has_weapons_and_a_steam_page() {
        assert!(games().len() >= 23);
        for (k, v) in order() {
            assert!(has(k, "prim") && has(k, "sec"), "{k}");
            assert!(cod_pc::APPS.contains(&app_of(k)) && !text(&v["name"]).is_empty() && !text(&v["art"]).is_empty(), "{k}");
        }
        assert_eq!(order()[0].0, "mw4");
        for g in GUNS.iter().chain(&GEAR) {
            assert!(of("mw4", g.0).iter().all(|e| !text(&e["n"]).is_empty() && !text(&e["s"]).is_empty()), "{}", g.0);
        }
    }

    #[test]
    fn ideas_use_real_items() {
        for (g, _) in order() {
            for i in &IDEAS {
                let c = idea(g, i);
                assert!(c.slots.iter().all(|(s, n)| named(g, s, n).is_some()), "{g} {}", i.id);
            }
        }
        let c = idea("mw4", &IDEAS[0]);
        assert_eq!(c.slots.len(), 8);
        assert_eq!((c.slots["prim"].as_str(), c.slots["p2"].as_str()), ("VEL 46", "Blood Rush"));
        assert!(IDEAS.iter().all(|i| ["mw4", "bo7", "bo6"].iter().all(|g| idea(g, i).slots.len() >= 7)), "{:?}", IDEAS.iter().map(|i| ["mw4", "bo7", "bo6"].map(|g| idea(g, i).slots.len())).collect::<Vec<_>>());
    }

    #[test]
    fn random_classes_use_real_items() {
        for (g, _) in order() {
            for seed in 0..20 {
                let c = random(g, seed);
                assert!(c.slots.contains_key("prim") && c.slots.iter().all(|(s, n)| named(g, s, n).is_some()), "{g} {seed} {:?}", c.slots);
            }
        }
        assert_ne!(random("mw4", 1).slots, random("mw4", 2).slots);
    }

    #[test]
    fn a_class_warns_about_two_primaries() {
        let mut c = idea("mw4", &IDEAS[3]);
        let two = |c: &Class| class_notes(c).iter().any(|x| x.contains("Overkill"));
        assert!(!two(&c));
        c.slots.insert("sec".into(), "VEL 46".into());
        assert!(two(&c));
        c.slots.insert("p1".into(), "Overkill".into());
        assert!(!two(&c));
        assert!(as_text(&c).contains("VEL 46"));
        let back = import_code(&export_code(&c)).unwrap();
        assert_eq!(back.slots, c.slots);
    }

    #[test]
    fn unknown_ids_are_refused() {
        assert!(at("mw4", "ar~0").is_some() && at("mw4", "ar~999").is_none() && at("mw4", "x~0").is_none() && at("x", "ar~0").is_none());
        assert_eq!((valid("bo7"), valid("rien"), app_of("wz"), app_of("rien")), ("bo7".into(), "mw4".into(), 1_962_663, HQ));
        assert_eq!(ttk_ms(25.0, 600.0, 100.0), Some(300));
        assert_eq!(ttk_ms(0.0, 600.0, 100.0), None);
    }
}
