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

pub fn rows(a: &App) -> Vec<Opt> {
    let game = a.game.as_str();
    if game == "valo" {
        let all = riot_web::everyone();
        let now = a.vself.clone().unwrap_or_default();
        let pinned = riot_web::chosen().is_some();
        let mut out: Vec<Opt> = all.iter().map(|x| row(format!("compte:{}", x.puuid), &x.name, &format!("#{}", x.tag), x.puuid == now)).collect();
        if let Some((n, t)) = public::saved("valo").filter(|_| !all.is_empty() && !out.iter().any(|x| x.on)) {
            out.insert(0, row(String::new(), &n, &format!("#{t}"), true));
        }
        if pinned {
            out.push(row("compte:auto".into(), tr!("Suivre le jeu", "Follow the game"), "", false));
        }
        out.push(row("vc-login".into(), tr!("Ajouter un compte Riot", "Add a Riot account"), "", false));
        return out;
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
}
