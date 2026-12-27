use crate::store::{self, Settings};
use crate::{ms, opt, ss, App, AppWindow, Data};
use slint::ComponentHandle;
use std::cell::Cell;

const CARDS: [&str; 6] = ["goal", "time", "perf", "champs", "clips", "favs"];

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
}

fn order(saved: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![];
    for k in saved.iter().filter_map(|s| CARDS.iter().find(|c| *c == s)).chain(CARDS.iter()) {
        if !out.contains(k) {
            out.push(k);
        }
    }
    out
}

fn flag<'a>(s: &'a mut Settings, key: &str) -> Option<&'a mut bool> {
    Some(match key {
        "goal" => &mut s.home_goal,
        "time" => &mut s.home_time,
        "perf" => &mut s.home_perf,
        "champs" => &mut s.home_champs,
        "clips" => &mut s.home_clips,
        "favs" => &mut s.home_favs,
        _ => return None,
    })
}

fn name(key: &str) -> &'static str {
    match key {
        "goal" => tr!("Un seul objectif", "One goal"),
        "time" => tr!("J'ai le temps ?", "Do I have time?"),
        "perf" => "Performance",
        "champs" => "Champions",
        "clips" => "Clips",
        _ => tr!("Favoris", "Favorites"),
    }
}

pub fn show(ui: &AppWindow, s: &Settings) {
    let mut s = s.clone();
    let cards: Vec<(&'static str, bool)> = order(&s.home_order).into_iter().map(|k| (k, flag(&mut s, k).is_some_and(|x| *x))).collect();
    let data = ui.global::<Data>();
    data.set_home_edit(OPEN.get());
    data.set_home_order(ms(cards.iter().filter(|x| x.1).map(|x| ss(x.0)).collect()));
    data.set_home_rows(ms(cards.iter().map(|(k, on)| opt(k, name(k), *on)).collect()));
}

fn up(saved: &[String], key: &str) -> Vec<String> {
    let mut l = order(saved);
    if let Some(i) = l.iter().position(|k| *k == key).filter(|i| *i > 0) {
        l.swap(i, i - 1);
    }
    l.into_iter().map(String::from).collect()
}

pub fn action(a: &mut App, key: &str) -> bool {
    let mut s = store::settings();
    if key == "home-edit" {
        OPEN.set(!OPEN.get());
    } else if let Some(k) = key.strip_prefix("home-up:") {
        s.home_order = up(&s.home_order, k);
        store::save_settings(&s);
    } else if let Some(k) = key.strip_prefix("home-show:") {
        if let Some(on) = flag(&mut s, k) {
            *on = !*on;
        }
        store::save_settings(&s);
    } else {
        return false;
    }
    show(&a.ui, &s);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_survives_unknown_and_missing_cards() {
        let saved: Vec<String> = ["favs", "vieux", "goal", "favs"].map(String::from).to_vec();
        assert_eq!(order(&saved), ["favs", "goal", "time", "perf", "champs", "clips"]);
        assert_eq!(up(&saved, "goal")[..2], ["goal", "favs"]);
        assert_eq!(up(&[], "goal"), CARDS);
        assert!(CARDS.iter().all(|k| flag(&mut Settings::default(), k).is_some()));
    }
}
