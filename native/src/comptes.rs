use crate::{jeux_stats, joueurs, opt, public, riot_web, ss, store, App, Opt};

const MOST: usize = 12;
const LABELS: &str = "rw-comptes-labels";
const SYNCS: &str = "rw-comptes-sync";

pub fn set_label(id: &str, label: &str) {
    let mut map: std::collections::HashMap<String, String> = store::load(LABELS).unwrap_or_default();
    let clean = label.trim().to_string();
    if clean.is_empty() {
        map.remove(&id.to_lowercase());
    } else {
        map.insert(id.to_lowercase(), clean);
    }
    store::save(LABELS, &map);
}

pub fn active_id(a: &App) -> Option<String> {
    let game = a.game.as_str();
    if game == "valo" {
        return a.vself.clone().filter(|x| !x.is_empty());
    }
    if ["lol", "tft"].contains(&game) {
        return a.self_.as_ref().map(|s| format!("{}#{}", s.game_name, s.tag_line));
    }
    jeux_stats::current(game)
}

pub fn label_of(id: &str) -> String {
    let map: std::collections::HashMap<String, String> = store::load(LABELS).unwrap_or_default();
    map.get(&id.to_lowercase()).cloned().unwrap_or_default()
}

pub fn note_sync(id: &str) {
    if id.is_empty() {
        return;
    }
    let mut map: std::collections::HashMap<String, i64> = store::load(SYNCS).unwrap_or_default();
    map.insert(id.to_lowercase(), crate::text::now_ms());
    store::save(SYNCS, &map);
}

pub fn sync_age(id: &str, now_ms: i64) -> String {
    let map: std::collections::HashMap<String, i64> = store::load(SYNCS).unwrap_or_default();
    let Some(ts) = map.get(&id.to_lowercase()).copied() else { return String::new() };
    let mins = ((now_ms - ts).max(0)) / 60_000;
    if mins < 1 {
        tr!("à l'instant", "just now").into()
    } else if mins < 60 {
        tf!("il y a {mins} min", "{mins}m ago")
    } else if mins < 1440 {
        let h = mins / 60;
        tf!("il y a {h} h", "{h}h ago")
    } else {
        let d = mins / 1440;
        tf!("il y a {d} j", "{d}d ago")
    }
}

pub fn remove(game: &str, id: &str) -> bool {
    if game == "valo" {
        return riot_web::forget(id);
    }
    let old = list(game);
    let new: Vec<String> = old.iter().filter(|x| !x.eq_ignore_ascii_case(id)).cloned().collect();
    if new.len() < old.len() {
        store::save(&slot(game), &new);
        return true;
    }
    false
}

fn slot(game: &str) -> String {
    format!("rw-comptes-{}", if game == "tft" { "lol" } else { game })
}

fn put(mut all: Vec<String>, id: &str) -> Vec<String> {
    if !all.iter().any(|x| x.eq_ignore_ascii_case(id)) {
        all.insert(0, id.into());
        all.truncate(MOST);
    }
    all
}

fn list(game: &str) -> Vec<String> {
    store::load(&slot(game)).unwrap_or_default()
}

pub fn note(game: &str, id: &str) {
    let old = list(game);
    let new = put(old.clone(), id);
    if new != old {
        store::save(&slot(game), &new);
    }
}

fn row(key: String, name: &str, sub: &str, on: bool) -> Opt {
    Opt { sub: ss(sub), ..opt(key, name, on) }
}

fn row_rm(key: String, name: &str, sub: &str, on: bool, rm: String) -> Opt {
    Opt { sub: ss(sub), icon: ss(rm), ..opt(key, name, on) }
}

fn sub_with_meta(base: String, id: &str) -> String {
    let lbl = label_of(id);
    let age = sync_age(id, crate::text::now_ms());
    let mut parts = vec![base];
    if !lbl.is_empty() {
        parts.push(lbl);
    }
    if !age.is_empty() {
        parts.push(age);
    }
    parts.join(" · ")
}

pub fn valo_rows(all: &[riot_web::Account], now: &str, saved: Option<(String, String)>, pinned: bool) -> Vec<Opt> {
    let mut out: Vec<Opt> = all
        .iter()
        .map(|x| {
            let on = !now.is_empty() && x.puuid == now;
            let sub = sub_with_meta(format!("#{}", x.tag), &x.puuid);
            let rm = if on { String::new() } else { format!("compte-rm:{}", x.puuid) };
            row_rm(format!("compte:{}", x.puuid), &x.name, &sub, on, rm)
        })
        .collect();
    if let Some((n, t)) = saved.filter(|_| !all.is_empty() && !out.iter().any(|x| x.on)) {
        let tag = format!("#{t}");
        if let Some(hit) = out.iter_mut().find(|x| x.label.eq_ignore_ascii_case(&n) && x.sub.to_lowercase().starts_with(&tag.to_lowercase())) {
            hit.on = true;
            hit.icon = ss("");
        } else {
            out.insert(0, row(String::new(), &n, &tag, true));
        }
    }
    if pinned {
        out.push(row("compte:auto".into(), tr!("Suivre le jeu", "Follow the game"), "", false));
    }
    out.push(row("vc-login".into(), tr!("Ajouter un compte Riot", "Add a Riot account"), "", false));
    out
}

pub fn rows(a: &App) -> Vec<Opt> {
    let game = a.game.as_str();
    if game == "valo" {
        return valo_rows(&riot_web::everyone(), a.vself.as_deref().unwrap_or_default(), public::saved("valo"), riot_web::chosen().is_some());
    }
    let riot = ["lol", "tft"].contains(&game);
    let now = if riot { a.self_.as_ref().map(|s| format!("{}#{}", s.game_name, s.tag_line)) } else { jeux_stats::current(game) };
    let all = now.iter().fold(list(game), |l, id| put(l, id));
    if all.len() < 2 {
        return vec![];
    }
    let cut = if riot { '#' } else { ':' };
    all.iter()
        .filter_map(|id| {
            let (x, y) = id.split_once(cut)?;
            let on = now.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(id));
            let plat = || jeux_stats::platforms(game).iter().find(|p| p.0 == x).map_or("", |p| p.1);
            let rm = if on { String::new() } else { format!("compte-rm:{id}") };
            Some(if riot {
                row_rm(format!("compte:{id}"), x, &sub_with_meta(format!("#{y}"), id), on, rm)
            } else {
                row_rm(format!("compte:{id}"), y, &sub_with_meta(plat().to_string(), id), on, rm)
            })
        })
        .collect()
}

pub fn sync_all_quiet() {
    if crate::offscreen() || std::env::var("KAIRO_READONLY").is_ok() {
        return;
    }
    let valos = riot_web::everyone();
    if valos.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for acc in valos.into_iter().take(MOST) {
            if !acc.puuid.is_empty() {
                note_sync(&acc.puuid);
            }
        }
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(id) = key.strip_prefix("compte-rm:") {
        let game = a.game.clone();
        if remove(&game, id) {
            a.toast(tr!("Compte retiré de la liste", "Account removed from list"));
            a.render_shell();
        }
        return true;
    }
    let Some(id) = key.strip_prefix("compte:") else { return false };
    let game = a.game.clone();
    match game.as_str() {
        "valo" => {
            if id == "auto" {
                riot_web::free();
                a.compte = Default::default();
                crate::valo_api::forget();
                a.toast(tr!("Suivi du compte ouvert dans le jeu", "Following the in-game account"));
                a.reload();
                a.render_shell();
                return true;
            }
            if a.vself.as_deref() == Some(id) {
                return true;
            }
            let before = a.vself.clone().zip(public::saved("valo")).map(|(puuid, (name, tag))| riot_web::Account { puuid, name, tag, ..Default::default() });
            let Some(x) = riot_web::pick(id, before) else { return true };
            public::remember_valo(&x.puuid, &x.name, &x.tag);
            crate::valo_api::forget();
            a.compte = Default::default();
            a.sensi_auto = Default::default();
            a.vself = Some(x.puuid);
            a.toast(tf!("Compte affiché : {}#{}", "Showing account: {}#{}", x.name, x.tag));
            a.reload();
            a.render_shell();
        }
        "lol" | "tft" => {
            let own = a.self_.as_ref().is_some_and(|s| id.eq_ignore_ascii_case(&format!("{}#{}", s.game_name, s.tag_line)));
            if own {
                a.go(if game == "tft" { "t-profil" } else { "profil" });
            } else {
                crate::page_misc::open_player(a, id);
            }
        }
        _ => {
            jeux_stats::switch_to(&game, id);
            a.render_shell();
            match joueurs::page(&game) {
                Some(p) if a.route() == p => a.reload(),
                Some(p) => a.go(&p),
                None => {}
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_are_listed_once() {
        let l = put(put(put(vec![], "Ami#EUW"), "ami#euw"), "Autre#1");
        assert_eq!(l, ["Autre#1", "Ami#EUW"]);
        assert_eq!((0..15).fold(vec![], |l, n| put(l, &n.to_string())).len(), MOST);
    }

    #[test]
    fn valo_rows_never_duplicate_active_account() {
        let all = vec![riot_web::Account { puuid: "p1".into(), name: "Rub19".into(), tag: "Boss".into(), region: "eu".into(), dir: String::new() }];
        let rows = valo_rows(&all, "", Some(("rub19".into(), "boss".into())), false);
        assert_eq!(rows.iter().filter(|r| r.label == "Rub19").count(), 1);
        assert!(rows[0].on);
        assert_eq!(rows[0].key.as_str(), "compte:p1");
        let other = valo_rows(&all, "", Some(("Autre".into(), "EUW".into())), false);
        assert_eq!(other.iter().filter(|r| r.on).count(), 1);
        assert_eq!(other[0].label.as_str(), "Autre");
    }

    #[test]
    fn sync_age_formats_cleanly() {
        let now = 10_000_000i64;
        store::save(SYNCS, &std::collections::HashMap::from([("p1".to_string(), now - 30_000), ("p2".to_string(), now - 12 * 60_000), ("p3".to_string(), now - 3 * 3_600_000), ("p4".to_string(), now - 2 * 86_400_000)]));
        assert_eq!(sync_age("p1", now), "à l'instant");
        assert_eq!(sync_age("p2", now), "il y a 12 min");
        assert_eq!(sync_age("p3", now), "il y a 3 h");
        assert_eq!(sync_age("p4", now), "il y a 2 j");
        set_label("p1", "Smurf");
        assert_eq!(label_of("P1"), "Smurf");
        set_label("p1", "");
        assert_eq!(label_of("p1"), "");
    }
}
