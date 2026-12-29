use crate::lang::Tr;
use crate::page_jeux::{role, text, tint, ROLES};
use crate::text::fold;
use crate::{ms, opt, ss, JeuxData, JeuxSpell};
use serde_json::{json, Value};

const TITLE: Tr = Tr("Team-ups", "Team-ups");

fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn partner(effect: &str, names: &[(String, String)]) -> Option<String> {
    let low = effect.to_lowercase();
    let at = ["teaming up ", "teamed up ", "teams up "].iter().filter_map(|w| low.find(w).map(|i| i + w.len())).min()?;
    let rest = effect.get(at..)?;
    let rest = rest.strip_prefix("with ").unwrap_or(rest);
    let flat = key(rest);
    let known = names.iter().filter(|(k, _)| flat.starts_with(k.as_str())).max_by_key(|(k, _)| k.len());
    known.map(|(_, n)| n.clone()).or_else(|| Some(rest.split([',', '.']).next()?.trim().to_string()).filter(|n| !n.is_empty() && n.len() < 30))
}

pub fn parse(html: &str, plain: fn(&str) -> String, title: fn(&str) -> String) -> Option<Value> {
    let raw = html.split("window.__TEAMUP_DATA__ = ").nth(1)?;
    let all = serde_json::Deserializer::from_str(raw).into_iter::<Value>().next()?.ok()?;
    let all = all.as_array()?;
    let mut names: Vec<(String, String)> = all.iter().filter_map(|h| h["name"].as_str()).map(|n| (key(n), title(&spaced(n)))).collect();
    names.push(("jubilee".into(), "Jubilee".into()));
    let mut out = vec![];
    for h in all {
        let (Some(id), Some(name)) = (h["heroId"].as_str(), h["name"].as_str()) else { continue };
        for t in h["headers"].as_array().into_iter().flatten() {
            let (base, more) = (tidy(plain(text(&t["base"]))), tidy(plain(text(&t["enhanced"]))));
            let Some(with) = partner(&more, &names) else { continue };
            out.push(json!({"id": id, "hero": title(&spaced(name)), "with": with, "name": small(title(text(&t["name"]))), "key": text(&t["key"]), "base": base, "more": more}));
        }
    }
    (!out.is_empty()).then(|| json!(out))
}

fn tidy(s: String) -> String {
    s.replace(" .", ".").replace(" ,", ",").trim().to_string()
}

fn small(s: String) -> String {
    s.replace(" Of ", " of ").replace(" The ", " the ").replace(" And ", " and ")
}

fn spaced(s: &str) -> String {
    s.replace("JEFFTHE", "JEFF THE").replace("CLOAK&DAGGER", "CLOAK & DAGGER")
}

fn involves(t: &Value, hero: &str) -> bool {
    t["hero"] == hero || t["with"] == hero
}

fn fr_terms(s: &str) -> String {
    if crate::lang::en() {
        return s.to_string();
    }
    let pairs = [
        ("When teaming up with", "En duo avec"),
        ("When teamed up with", "En duo avec"),
        ("teams up with", "fait équipe avec"),
        ("Vanguard", "Avant-garde"),
        ("Duelist", "Duelliste"),
        ("Strategist", "Stratège"),
        ("Movement Speed", "Vitesse de déplacement"),
        ("Attack Speed", "Vitesse d'attaque"),
        ("Bonus Health", "Vie bonus"),
        ("Maximum Health", "Vie max"),
        ("Damage", "Dégâts"),
        ("damage", "dégâts"),
        ("Healing", "Soin"),
        ("healing", "soin"),
        ("Shield", "Bouclier"),
        ("Cooldown", "Délai"),
        ("seconds", "secondes"),
        ("second", "seconde"),
    ];
    pairs.iter().fold(s.to_string(), |acc, (en, fr)| acc.replace(en, fr))
}

pub fn fill(duos: &Value, rivals: &Value, cat: &str, hero: &str, out: &mut JeuxData) {
    out.title = ss(&*TITLE);
    out.text = ss(tr!("Les pouvoirs que deux héros débloquent ensemble. Choisis ton héros pour voir avec qui jouer.", "The powers two heroes unlock together. Pick your hero to see who to play with."));
    out.foot = ss(tr!("Textes issus de marvelrivals.com (traduction automatique des termes courants).", "Official texts from marvelrivals.com."));
    out.search = false;
    out.advice = true;
    out.cats = ms(ROLES.iter().map(|(k, l)| opt(format!("jcat:{k}"), l, *k == cat)).collect());
    let list: Vec<&Value> = duos.as_array().into_iter().flatten().collect();
    let mut heroes: Vec<&str> = list.iter().map(|t| text(&t["hero"])).collect();
    heroes.sort_unstable_by_key(|n| fold(n));
    heroes.dedup();
    let mut pick = vec![opt("jduo:", tr!("Tous les héros", "All heroes"), hero.is_empty())];
    pick.extend(heroes.iter().map(|n| opt(format!("jduo:{n}"), n, *n == hero)));
    out.pick_label = ss(if hero.is_empty() { tr!("Tous les héros", "All heroes") } else { hero });
    out.pick = ms(pick);
    let set = rivals["sets"][0]["rows"].as_array();
    let job = |id: &str| set.into_iter().flatten().find(|r| r["id"] == id).map(|r| text(&r["role"])).unwrap_or_default();
    let kept = list.iter().filter(|t| (cat.is_empty() || job(text(&t["id"])) == cat) && (hero.is_empty() || involves(t, hero)));
    let spells: Vec<JeuxSpell> = kept
        .map(|t| {
            let id = text(&t["id"]);
            JeuxSpell {
                icon: ss(text(&rivals["heroes"][id]["image"])),
                kind: ss(format!("{} + {}", text(&t["hero"]), text(&t["with"]))),
                name: ss(text(&t["name"])),
                text: ss(format!("{}\n\n{}", fr_terms(text(&t["base"])), fr_terms(text(&t["more"])))),
                color: tint(role(job(id)).1),
                ..Default::default()
            }
        })
        .collect();
    if spells.is_empty() && !list.is_empty() {
        out.foot = ss(tr!("Aucun team-up avec ces choix.", "No team-up matches these choices."));
    }
    out.spells = ms(spells);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(s: &str) -> String {
        s.replace("<Buff>", "").replace("</>", "")
    }

    #[test]
    fn finds_the_partner_in_every_wording() {
        let names: Vec<(String, String)> = ["Thor", "The Thing", "Cloak & Dagger", "Captain America"].iter().map(|n| (key(n), n.to_string())).collect();
        let of = |s: &str| partner(s, &names);
        assert_eq!(of("When teaming up with Captain America, the slam hits.").as_deref(), Some("Captain America"));
        assert_eq!(of("When teaming up The Thing, the uppercut chains.").as_deref(), Some("The Thing"));
        assert_eq!(of("When Moon Knight teams up with Cloak & Dagger he heals.").as_deref(), Some("Cloak & Dagger"));
        assert_eq!(of("When teamed up with Newcomer, more damage.").as_deref(), Some("Newcomer"));
        assert_eq!(of("More damage."), None);
    }

    #[test]
    fn reads_the_official_page() {
        let html = r#"x window.__TEAMUP_DATA__ = [{"heroId":"a1","name":"HULK","headers":[{"name":"SLAM","key":"C","base":"Leap <Buff>high</>","enhanced":"When teaming up with Thor, more."}]},{"heroId":"b2","name":"THOR","headers":[]}]; y"#;
        let v = parse(html, same, |s| s.to_string()).unwrap();
        assert_eq!(v[0], json!({"id": "a1", "hero": "HULK", "with": "THOR", "name": "SLAM", "key": "C", "base": "Leap high", "more": "When teaming up with Thor, more."}));
        assert!(involves(&v[0], "THOR") && !involves(&v[0], "LOKI"));
        assert!(parse("rien", same, |s| s.to_string()).is_none());
    }

    #[test]
    fn texts_are_tidied() {
        assert_eq!(tidy("unlocks the Fastball Special . Then , jump ".into()), "unlocks the Fastball Special. Then, jump");
        assert_eq!(small("Gods Of Thunder".into()), "Gods of Thunder");
    }
}
