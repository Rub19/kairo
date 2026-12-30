use crate::{jeux_stats, joueurs, opt, public, riot_web, ss, store, App, Opt};

const MOST: usize = 6;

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

pub fn valo_rows(all: &[riot_web::Account], now: &str, saved: Option<(String, String)>, pinned: bool) -> Vec<Opt> {
    let mut out: Vec<Opt> = all.iter().map(|x| row(format!("compte:{}", x.puuid), &x.name, &format!("#{}", x.tag), !now.is_empty() && x.puuid == now)).collect();
    if let Some((n, t)) = saved.filter(|_| !all.is_empty() && !out.iter().any(|x| x.on)) {
        let tag = format!("#{t}");
        if let Some(hit) = out.iter_mut().find(|x| x.label.eq_ignore_ascii_case(&n) && x.sub.eq_ignore_ascii_case(&tag)) {
            hit.on = true;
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
            Some(if riot { row(format!("compte:{id}"), x, &format!("#{y}"), on) } else { row(format!("compte:{id}"), y, plat(), on) })
        })
        .collect()
}

pub fn action(a: &mut App, key: &str) -> bool {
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
        assert_eq!((0..9).fold(vec![], |l, n| put(l, &n.to_string())).len(), MOST);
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
}
