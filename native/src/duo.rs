use crate::page_profile::{col, row, toned};
use crate::{ms, on_ui, opt, spawn, ss, store, App, JeuxData};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use crate::lang::Tr;

const API: &str = "https://kairo.ethone.dev/api/duo";
const KEY: &str = "rw-duo";
const SECRET: &str = "rw-duo-cle";
const LANES: [(&str, Tr); 6] = [("tous", Tr("Tous", "Any")), ("top", Tr("Top", "Top")), ("jungle", Tr("Jungle", "Jungle")), ("mid", Tr("Mid", "Mid")), ("adc", Tr("ADC", "ADC")), ("support", Tr("Support", "Support"))];
const AGENTS: [(&str, Tr); 5] = [("tous", Tr("Tous", "Any")), ("duelliste", Tr("Duelliste", "Duelist")), ("initiateur", Tr("Initiateur", "Initiator")), ("controleur", Tr("Contrôleur", "Controller")), ("sentinelle", Tr("Sentinelle", "Sentinel"))];
const AIMS: [(&str, Tr); 3] = [("monter", Tr("Monter", "Climb")), ("detente", Tr("Détente", "Chill")), ("apprendre", Tr("Apprendre", "Learn"))];
const RANKS: [(&str, Tr, &str); 14] = [
    ("", Tr("Non précisé", "Not set"), "lvt"),
    ("fer", Tr("Fer", "Iron"), "lvt"),
    ("bronze", Tr("Bronze", "Bronze"), "lvt"),
    ("argent", Tr("Argent", "Silver"), "lvt"),
    ("or", Tr("Or", "Gold"), "lvt"),
    ("platine", Tr("Platine", "Platinum"), "lvt"),
    ("emeraude", Tr("Émeraude", "Emerald"), "lt"),
    ("diamant", Tr("Diamant", "Diamond"), "lvt"),
    ("ascendant", Tr("Ascendant", "Ascendant"), "v"),
    ("maitre", Tr("Maître", "Master"), "lt"),
    ("grandmaitre", Tr("Grand maître", "Grandmaster"), "lt"),
    ("challenger", Tr("Challenger", "Challenger"), "lt"),
    ("immortel", Tr("Immortel", "Immortal"), "v"),
    ("radiant", Tr("Radiant", "Radiant"), "v"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Ad {
    rang: String,
    role: String,
    cherche: String,
    but: String,
    micro: bool,
}

impl Default for Ad {
    fn default() -> Self {
        Ad { rang: String::new(), role: "tous".into(), cherche: "tous".into(), but: "monter".into(), micro: true }
    }
}

pub fn is(view: &str) -> bool {
    ["duo", "v-duo", "t-duo"].contains(&view)
}

fn game(view: &str) -> &'static str {
    match view {
        "v-duo" => "valo",
        "t-duo" => "tft",
        _ => "lol",
    }
}

fn slot(game: &str) -> String {
    format!("{KEY}-{game}")
}

fn ad(game: &str) -> Ad {
    store::load(&slot(game)).unwrap_or_default()
}

fn roles(game: &str) -> &'static [(&'static str, Tr)] {
    if game == "valo" { &AGENTS } else { &LANES }
}

fn ranks(game: &str) -> Vec<(&'static str, Tr)> {
    RANKS.iter().filter(|r| r.2.contains(&game[..1])).map(|r| (r.0, r.1)).collect()
}

fn word(l: &[(&'static str, Tr)], k: &str) -> String {
    l.iter().find(|x| x.0 == k).or(l.first()).map(|x| x.1.to_string()).unwrap_or_default()
}

fn next(l: &[(&'static str, Tr)], k: &str) -> String {
    let i = l.iter().position(|x| x.0 == k).map_or(0, |i| i + 1);
    l[i % l.len()].0.to_string()
}

fn region(game: &str) -> String {
    if game == "valo" {
        return crate::riot_web::account().map(|x| x.region).filter(|r| !r.is_empty()).unwrap_or_else(|| "eu".into());
    }
    crate::public::my_region()
}

fn secret() -> String {
    store::get(SECRET).filter(|k| k.len() == 32).unwrap_or_else(|| {
        let k = crate::telephone::key();
        store::set(SECRET, k.clone());
        k
    })
}

fn body(me: &(String, String), game: &str, region: &str, x: &Ad, key: &str) -> Value {
    json!({"cle": key, "nom": me.0, "tag": me.1, "jeu": game, "region": region, "rang": x.rang, "role": x.role, "cherche": x.cherche, "but": x.but, "micro": x.micro as i64, "langue": if crate::lang::en() { "en" } else { "fr" }})
}

async fn post(way: &str, v: Value) -> Result<Value, String> {
    if crate::net::readonly() {
        return Err("lecture".into());
    }
    let r = crate::net::net().web.post(format!("{API}{way}")).json(&v).send().await.map_err(|_| "réseau".to_string())?;
    let code = r.status().as_u16();
    if code == 200 { r.json().await.map_err(|_| "format".into()) } else { Err(code.to_string()) }
}

fn explain(e: &str) -> &'static str {
    match e {
        "403" => tr!("Ton annonce a été retirée après plusieurs signalements. Réessaie dans 30 minutes.", "Your ad was removed after several reports. Try again in 30 minutes."),
        "429" => tr!("Trop de demandes d'un coup. Attends une minute.", "Too many requests at once. Wait a minute."),
        "501" | "404" => tr!("La recherche de duo n'est pas encore ouverte sur le serveur de Kairo.", "Duo search isn't open on the Kairo server yet."),
        "lecture" => tr!("Mode lecture seule : rien n'est envoyé.", "Read-only mode: nothing is sent."),
        _ => tr!("Le serveur de Kairo ne répond pas. Réessaie plus tard.", "The Kairo server isn't responding. Try again later."),
    }
}

pub fn load(a: &mut App) {
    let view = a.page();
    if !is(&view) {
        return;
    }
    let (g, gen) = (game(&view), a.gen);
    let zone = region(g);
    a.jeux.note(true, "");
    crate::page_jeux::render(a);
    spawn(async move {
        let got = match crate::net::fake_value(&format!("duo:{g}")) {
            Some(v) => Ok(v),
            None => match crate::net::net().web.get(API).query(&[("game", g), ("region", zone.as_str())]).send().await {
                Ok(r) if r.status().is_success() => r.json().await.map_err(|_| "format".to_string()),
                Ok(r) => Err(r.status().as_u16().to_string()),
                Err(_) => Err("réseau".into()),
            },
        };
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match got {
                Ok(v) => {
                    a.jeux.keep("duo", v);
                    a.jeux.note(false, "");
                }
                Err(e) => a.jeux.note(false, explain(&e)),
            }
            crate::page_jeux::render(a);
        });
    });
}

pub fn page(view: &str, list: &Value, open: &str, busy: bool, err: &str) -> JeuxData {
    let g = game(view);
    let x = ad(g);
    let mut out = JeuxData { title: ss(tr!("Trouver un duo", "Find a duo")), ..Default::default() };
    out.text = ss(tr!("Publie ton annonce : elle reste visible 30 minutes, avec ton Riot ID. Le rang est celui que chaque joueur indique.", "Post your ad: it stays visible for 30 minutes, with your Riot ID. Ranks are the ones players enter themselves."));
    let (rl, kl) = (roles(g), ranks(g));
    let mine = store::get(&format!("{KEY}-id")).unwrap_or_default();
    let all: Vec<&Value> = list["annonces"].as_array().into_iter().flatten().collect();
    let live = all.iter().any(|p| !mine.is_empty() && p["id"] == mine.as_str());
    let mut acts = vec![opt("duo-rang", format!("{} : {}", tr!("Mon rang", "My rank"), word(&kl, &x.rang)), false)];
    if g != "tft" {
        acts.push(opt("duo-role", format!("{} : {}", tr!("Je joue", "I play"), word(rl, &x.role)), false));
        acts.push(opt("duo-cherche", format!("{} : {}", tr!("Je cherche", "Looking for"), word(rl, &x.cherche)), false));
    }
    acts.push(opt("duo-but", format!("{} : {}", tr!("But", "Goal"), word(&AIMS, &x.but)), false));
    acts.push(opt("duo-micro", if x.micro { tr!("Micro : oui", "Mic: yes") } else { tr!("Micro : non", "Mic: no") }, false));
    out.actions = ms(acts);
    out.corners = ms(vec![
        opt(if live { "duo-retirer" } else { "duo-publier" }, if live { tr!("Retirer mon annonce", "Remove my ad") } else { tr!("Publier mon annonce", "Post my ad") }, true),
        opt("duo-voir", if busy { tr!("Recherche…", "Searching…") } else { tr!("Actualiser", "Refresh") }, false),
    ]);
    if let Some(p) = all.iter().find(|p| !open.is_empty() && p["id"] == open) {
        let id = format!("{}#{}", p["nom"].as_str().unwrap_or_default(), p["tag"].as_str().unwrap_or_default());
        out.title = ss(&id);
        out.actions = ms(vec![]);
        out.corners = ms(vec![opt("duo-copier", tr!("Copier son Riot ID", "Copy their Riot ID"), true), opt("duo-profil", tr!("Voir ses stats", "See their stats"), false), opt("duo-signaler", tr!("Signaler", "Report"), false), opt("duo-fermer", tr!("Revenir à la liste", "Back to the list"), false)]);
        out.text = ss(tr!("Copie son Riot ID, puis ajoute ce joueur en ami dans le jeu. Ne donne jamais ton mot de passe ni une information personnelle.", "Copy their Riot ID, then add this player as a friend in the game. Never share your password or personal information."));
    }
    out.cols = ms(vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Rang", "Rank"), 120.0), col(tr!("Joue", "Plays"), 110.0), col(tr!("Cherche", "Wants"), 110.0), col(tr!("But", "Goal"), 100.0), col(tr!("Micro", "Mic"), 70.0), col(tr!("Publié", "Posted"), 100.0)]);
    out.rows = ms(all
        .iter()
        .map(|p| {
            let t = |k: &str| p[k].as_str().unwrap_or_default();
            let own = !mine.is_empty() && t("id") == mine;
            let name = format!("{}#{}{}", t("nom"), t("tag"), if own { tr!(" (toi)", " (you)") } else { "" });
            let min = p["depuis"].as_i64().unwrap_or(0) / 60;
            row(
                vec![toned(name, if own { 1 } else { 0 }), toned(word(&kl, t("rang")), 0), toned(word(rl, t("role")), 0), toned(word(rl, t("cherche")), 0), toned(word(&AIMS, t("but")), 0), toned(if p["micro"] == 1 { tr!("oui", "yes") } else { tr!("non", "no") }, 4), toned(if min < 1 { tr!("à l'instant", "just now").to_string() } else { tf!("il y a {min} min", "{min} min ago") }, 4)],
                if own { String::new() } else { format!("#duo-j/{}", t("id")) },
            )
        })
        .collect());
    out.foot = ss(if !err.is_empty() { err } else if busy { tr!("Recherche des annonces…", "Looking for ads…") } else if all.is_empty() { tr!("Aucune annonce pour l'instant dans ta région. Publie la tienne, elle sera en haut de la liste.", "No ads in your region yet. Post yours and it will be at the top.") } else { "" });
    out
}

pub fn action(a: &mut App, key: &str) -> bool {
    let view = a.page();
    if !is(&view) || !key.starts_with("duo-") {
        return false;
    }
    let g = game(&view);
    if let Some(id) = key.strip_prefix("duo-j/") {
        a.jeux.show(id);
        crate::page_jeux::render(a);
        return true;
    }
    let mut x = ad(g);
    let id = a.jeux.shown().to_string();
    let other = a.jeux.kept("duo")["annonces"].as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).map(|p| (format!("{}#{}", p["nom"].as_str().unwrap_or_default(), p["tag"].as_str().unwrap_or_default()), p["region"].as_str().unwrap_or_default().to_string()));
    match key {
        "duo-rang" => x.rang = next(&ranks(g), &x.rang),
        "duo-role" => x.role = next(roles(g), &x.role),
        "duo-cherche" => x.cherche = next(roles(g), &x.cherche),
        "duo-but" => x.but = next(&AIMS, &x.but),
        "duo-micro" => x.micro = !x.micro,
        "duo-voir" => {
            load(a);
            return true;
        }
        "duo-fermer" => a.jeux.show(""),
        "duo-copier" => {
            if let Some((n, _)) = other {
                crate::page_profile::copy_text(a, &n, "Riot ID");
            }
            return true;
        }
        "duo-profil" => {
            if let Some((n, zone)) = other {
                match g {
                    "valo" => a.go(&format!("v-profil/gg:{n}")),
                    _ => {
                        crate::public::note_region(&zone, &n);
                        crate::page_misc::open_player(a, &n);
                    }
                }
            }
            return true;
        }
        "duo-signaler" => {
            a.jeux.show("");
            a.toast(tr!("Signalement envoyé", "Report sent"));
            spawn(async move {
                let _ = post("/signaler", json!({"id": id})).await;
                on_ui(load);
            });
            return true;
        }
        "duo-retirer" => {
            spawn(async move {
                let r = post("/retirer", json!({"cle": secret()})).await;
                on_ui(move |a| {
                    match r {
                        Ok(_) => store::remove(&[format!("{KEY}-id")]),
                        Err(e) => a.toast(explain(&e)),
                    }
                    load(a);
                });
            });
            return true;
        }
        "duo-publier" => {
            let Some(me) = crate::public::saved(if g == "valo" { "valo" } else { "lol" }) else {
                a.toast(tr!("Ajoute d'abord ton Riot ID dans ton profil", "Add your Riot ID to your profile first"));
                return true;
            };
            let v = body(&me, g, &region(g), &x, &secret());
            spawn(async move {
                let r = post("", v).await;
                on_ui(move |a| match r {
                    Ok(v) => {
                        store::set(&format!("{KEY}-id"), v["id"].as_str().unwrap_or_default().to_string());
                        a.toast(tr!("Annonce publiée pour 30 minutes", "Ad posted for 30 minutes"));
                        load(a);
                    }
                    Err(e) => a.toast(explain(&e)),
                });
            });
            return true;
        }
        _ => return false,
    }
    store::save(&slot(g), &x);
    crate::page_jeux::render(a);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_turn_and_ads_are_listed() {
        assert_eq!((next(&LANES, "support").as_str(), next(&LANES, "tous").as_str(), next(&AIMS, "inconnu").as_str()), ("tous", "top", "monter"));
        assert!(ranks("valo").iter().any(|r| r.0 == "radiant") && !ranks("lol").iter().any(|r| r.0 == "radiant"));
        let v = body(&("Ami".into(), "EUW".into()), "lol", "euw", &Ad::default(), "k");
        assert_eq!((v["micro"].as_i64(), v["role"].as_str(), v["nom"].as_str()), (Some(1), Some("tous"), Some("Ami")));
        let list = json!({"annonces": [{"id": "x", "nom": "Ami", "tag": "EUW", "rang": "or", "role": "mid", "cherche": "jungle", "but": "detente", "micro": 0, "depuis": 130}]});
        let p = page("duo", &list, "x", false, "");
        assert_eq!((slint::Model::row_count(&p.rows), p.title.as_str(), slint::Model::row_count(&p.corners)), (1, "Ami#EUW", 4));
    }
}
