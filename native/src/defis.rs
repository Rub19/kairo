use crate::net::lcu;
use crate::text::fr;
use crate::{ms, on_ui, opt, spawn, ss, App, GsData, GsLine, GsList};
use serde_json::Value;
use std::cell::RefCell;

const PATH: &str = "/lol-challenges/v1/challenges/local-player";

#[derive(Clone, Debug, PartialEq)]
struct Task {
    name: String,
    text: String,
    family: String,
    level: String,
    part: f64,
    left: f64,
    have: f64,
    need: f64,
}

thread_local! {
    static STATE: RefCell<(Vec<Task>, String)> = const { RefCell::new((vec![], String::new())) };
}

fn family(k: &str) -> &'static str {
    match k {
        "COMBAT" | "TEAMWORK" => tr!("Combat et équipe", "Combat and teamwork"),
        "EXPERTISE" => tr!("Maîtrise", "Expertise"),
        "VETERANCY" => tr!("Expérience", "Veterancy"),
        "IMAGINATION" => tr!("Imagination", "Imagination"),
        "COLLECTION" => tr!("Collection", "Collection"),
        _ => tr!("Autres", "Others"),
    }
}

fn read(v: &Value, now: i64) -> Vec<Task> {
    let all: Vec<&Value> = match v {
        Value::Object(m) => m.values().collect(),
        Value::Array(l) => l.iter().collect(),
        _ => vec![],
    };
    let mut out: Vec<Task> = all
        .into_iter()
        .filter(|x| x["isCapstone"] != true && x["isReverseDirection"] != true)
        .filter(|x| x["retireTimestamp"].as_i64().is_none_or(|t| t <= 0 || t > now))
        .filter_map(|x| {
            let n = |k: &str| x[k].as_f64().unwrap_or(0.0);
            let (have, need, from) = (n("currentValue"), n("nextThreshold"), n("currentThreshold"));
            let name = x["name"].as_str().filter(|s| !s.is_empty())?;
            if need <= have || need <= from {
                return None;
            }
            Some(Task {
                name: name.into(),
                text: x["description"].as_str().unwrap_or_default().into(),
                family: x["category"].as_str().unwrap_or_default().into(),
                level: x["nextLevel"].as_str().unwrap_or_default().into(),
                part: ((have - from) / (need - from)).clamp(0.0, 1.0),
                left: need - have,
                have,
                need,
            })
        })
        .collect();
    out.sort_by(|a, b| b.part.total_cmp(&a.part).then(a.left.total_cmp(&b.left)).then(a.name.cmp(&b.name)));
    out
}

fn number(x: f64) -> String {
    if x.fract().abs() < 0.01 { fr(x.round() as i64) } else { crate::lang::dec(format!("{x:.1}")) }
}

fn line(t: &Task) -> GsLine {
    GsLine {
        title: ss(&t.name),
        sub: ss(&t.text),
        value: ss(format!("{} / {}", number(t.have), number(t.need))),
        note: ss(tf!("vers {}", "to {}", crate::lol::title_tier(&t.level))),
        bar: t.part.max(0.01) as f32,
        ..Default::default()
    }
}

fn show(l: &[Task], pick: &str) -> GsData {
    let mut out = GsData {
        title: ss("League of Legends"),
        name: ss(tr!("Tes défis", "Your challenges")),
        sub: ss(tr!("Ceux que tu peux finir le plus vite", "The ones you can finish soonest")),
        ..Default::default()
    };
    let mut kinds: Vec<&'static str> = l.iter().map(|t| family(&t.family)).collect();
    kinds.sort_unstable();
    kinds.dedup();
    if kinds.len() > 1 {
        out.periods = ms(std::iter::once(opt("defis:", tr!("Tous", "All"), pick.is_empty())).chain(kinds.iter().map(|k| opt(format!("defis:{k}"), k, *k == pick))).collect());
    }
    let kept: Vec<&Task> = l.iter().filter(|t| pick.is_empty() || family(&t.family) == pick).collect();
    if kept.is_empty() {
        (out.tip_title, out.tip_text) = (ss(tr!("Aucun défi en cours", "No challenge in progress")), ss(tr!("Joue une partie, puis reviens ici.", "Play a game, then come back here.")));
        return out;
    }
    let near: Vec<&&Task> = kept.iter().take(12).collect();
    let mut small: Vec<&&Task> = kept.iter().skip(12).filter(|t| t.left <= 3.0).collect();
    small.sort_by(|a, b| a.left.total_cmp(&b.left));
    out.left = ms(vec![GsList { title: ss(tr!("Les plus proches", "The closest ones")), note: ss(tr!("La barre montre le chemin vers le prochain palier.", "The bar shows the way to the next tier.")), lines: ms(near.into_iter().map(|t| line(t)).collect()) }]);
    if !small.is_empty() {
        out.right = ms(vec![GsList { title: ss(tr!("Il reste très peu", "Very little left")), note: ss(tr!("Trois ou moins à faire.", "Three or fewer to do.")), lines: ms(small.into_iter().take(12).map(|t| line(t)).collect()) }]);
    }
    out
}

pub fn open(a: &mut App) {
    a.data().set_gs(GsData { loading: true, title: ss("League of Legends"), name: ss(tr!("Tes défis", "Your challenges")), ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let r = lcu("GET", PATH, None).await;
        let (got, cached) = match r {
            Ok(v) => {
                let copy = v.clone();
                let _ = tokio::task::spawn_blocking(move || crate::net::write_json(&crate::images::disk("defis:lol"), &copy)).await;
                (Some(v), false)
            }
            Err(_) => {
                let old = tokio::task::spawn_blocking(|| crate::net::disk_json("defis:lol").or_else(|| crate::net::disk_json(&format!("lcu:{PATH}")))).await.ok().flatten();
                (old, true)
            }
        };
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            a.data().set_gs(match got {
                Some(v) => STATE.with_borrow_mut(|s| {
                    s.0 = read(&v, crate::text::now_ms());
                    let mut d = show(&s.0, &s.1);
                    if cached {
                        d.note = ss(tr!("Client fermé : derniers défis enregistrés.", "Client closed: last saved challenges."));
                    }
                    d
                }),
                None => GsData { title: ss("League of Legends"), name: ss(tr!("Tes défis", "Your challenges")), error: ss(tr!("Ouvre League une première fois pour enregistrer tes défis : Kairo les garde ensuite, même client fermé.", "Open League once to save your challenges: Kairo keeps them afterwards, even with the client closed.")), ..Default::default() },
            });
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    let Some(k) = key.strip_prefix("defis:") else { return false };
    let data = STATE.with_borrow_mut(|s| {
        s.1 = k.into();
        show(&s.0, &s.1)
    });
    a.data().set_gs(data);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use slint::Model;

    #[test]
    fn the_closest_challenges_come_first() {
        let c = |name: &str, from: f64, have: f64, need: f64, more: Value| {
            let mut v = json!({"name": name, "category": "COMBAT", "nextLevel": "GOLD", "currentThreshold": from, "currentValue": have, "nextThreshold": need});
            more.as_object().unwrap().iter().for_each(|(k, x)| v[k] = x.clone());
            v
        };
        let v = json!({"1": c("Loin", 0.0, 1.0, 100.0, json!({})), "2": c("Près", 100.0, 190.0, 200.0, json!({"category": "EXPERTISE"})), "3": c("Fini", 0.0, 9.0, 5.0, json!({})), "4": c("Groupe", 0.0, 9.0, 10.0, json!({"isCapstone": true})), "5": c("Retiré", 0.0, 9.0, 10.0, json!({"retireTimestamp": 5}))});
        let l = read(&v, 1000);
        assert_eq!(l.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Près", "Loin"]);
        assert_eq!((l[0].part, l[0].left), (0.9, 10.0));
        assert_eq!(show(&l, "").left.row_data(0).unwrap().lines.row_count(), 2);
        assert_eq!(show(&l, family("EXPERTISE")).left.row_data(0).unwrap().lines.row_count(), 1);
        assert!(read(&Value::Null, 0).is_empty() && show(&[], "").tip_title != "");
    }
}
