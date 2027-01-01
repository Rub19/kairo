use crate::page_profile::{col, row, toned};
use crate::text::{date_short_time, fr};
use crate::{ms, on_ui, opt, spawn, ss, stat, App, JeuxData};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const COINS: [(&str, &str); 3] = [("85ad13f7-3d1b-5128-9eb2-7cd8ee0b5741", "VP"), ("e59aa87c-4cbf-517a-5983-6e81511be9b7", "Radianite"), ("85ca954a-41f2-ce94-9b45-8ca3dd39a00d", "KC")];
const SHOWN: usize = 300;

pub fn is(view: &str) -> bool {
    view == "v-achats"
}

fn who() -> Option<crate::riot_web::Account> {
    let l = crate::riot_web::accounts();
    match crate::riot_web::chosen() {
        Some(p) => l.into_iter().find(|x| x.puuid == p),
        None => crate::riot_web::account().or_else(|| l.into_iter().next()),
    }
}

fn cache(puuid: &str) -> String {
    format!("vc:{puuid}:achats")
}

fn saved(puuid: &str) -> Value {
    crate::net::fake_value("riot:achats").or_else(|| crate::net::disk_json(&cache(puuid))).unwrap_or_default()
}

pub fn readable(v: &Value) -> bool {
    v["account"].is_object()
}

fn when(s: &str) -> i64 {
    let plain = chrono::DateTime::parse_from_rfc3339(s).map(|d| d.timestamp_millis());
    plain.ok().or_else(|| chrono::NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S%.3fZ").ok().map(|d| d.and_utc().timestamp_millis())).unwrap_or(0)
}

fn number(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.0)
}

fn money(n: f64, unit: &str) -> String {
    let cents = (n.abs() * 100.0).round() as i64;
    let text = format!("{}{}{:02}", fr(cents / 100), tr!(",", "."), cents % 100);
    let sign = if n < 0.0 { "-" } else { "" };
    let unit = match unit { "EUR" => "€", "USD" => "$", "GBP" => "£", x => x };
    format!("{sign}{text} {unit}")
}

fn method(id: &str) -> String {
    match id {
        "epay" => tr!("Carte cadeau Riot", "Riot gift card").into(),
        "adyen" | "adyencomponents-card" => tr!("Carte bancaire", "Bank card").into(),
        "paysafecard" => "Paysafecard".into(),
        "riotaccess" => "Riot Access".into(),
        "" => tr!("Autre moyen", "Other method").into(),
        x => x.chars().take(1).flat_map(char::to_uppercase).chain(x.chars().skip(1)).collect(),
    }
}

struct Paid {
    at: i64,
    amount: f64,
    unit: String,
    how: String,
    game: &'static str,
}

fn paid(v: &Value) -> Vec<Paid> {
    let text = |x: &Value| x.as_str().unwrap_or_default().to_string();
    let mut l: Vec<Paid> = v["account"]["billing"]["paymentHistory"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Paid { at: when(&text(&p["dateCreatedStr"])), amount: number(&p["amount"]), unit: text(&p["currency"]), how: method(&text(&p["paymentMethodId"])), game: if text(&p["storefrontAccountCode"]).starts_with("lol") { "League of Legends" } else { "VALORANT" } })
        .collect();
    l.sort_by_key(|p| std::cmp::Reverse(p.at));
    l
}

fn moves(v: &Value) -> Vec<(i64, i64, &'static str)> {
    let mut l: Vec<_> = v["account"]["ares"]["walletTransactions"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|t| {
            let at = when(t["createdTime"].as_str().unwrap_or_default());
            t["deltas"].as_array().into_iter().flatten().filter_map(move |d| {
                let coin = COINS.iter().find(|c| Some(c.0) == d["type"].as_str())?.1;
                Some((at, d["amount"].as_i64().filter(|n| *n != 0)?, coin))
            })
        })
        .collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l
}

fn totals(l: &[Paid]) -> Vec<(String, f64)> {
    let mut all: BTreeMap<String, f64> = BTreeMap::new();
    for p in l {
        *all.entry(p.unit.clone()).or_default() += p.amount;
    }
    all.into_iter().collect()
}

pub fn page(a: &App, cat: &str, busy: bool, err: &str) -> JeuxData {
    let mut out = JeuxData { title: ss(tr!("Achats", "Purchases")), ..Default::default() };
    let Some(me) = who().filter(|_| !crate::offscreen() || crate::net::faked()).or_else(|| crate::net::faked().then(Default::default)) else {
        out.empty = ss(tr!("Connecte ton compte Riot", "Sign in to your Riot account"));
        out.error = ss(tr!("Connecte-toi dans Mon compte : Kairo pourra lire ton historique d'achats sur le site de Riot.", "Sign in from My account: Kairo can then read your purchase history on Riot's site."));
        out.button = ss(tr!("Ouvrir Mon compte", "Open My account"));
        out.key = ss("go:v-boutique");
        return out;
    };
    let v = saved(&me.puuid);
    if !readable(&v) {
        out.loading = busy;
        out.empty = ss(tr!("Ton historique d'achats", "Your purchase history"));
        out.error = ss(if err.is_empty() { tr!("Kairo le lit sur la page d'aide de Riot. Il reste sur ce PC et n'est envoyé nulle part.", "Kairo reads it from Riot's support page. It stays on this PC and is never sent anywhere.") } else { err });
        out.button = ss(tr!("Charger depuis Riot", "Load from Riot"));
        out.key = ss("achats-lire");
        return out;
    }
    let (list, coins) = (paid(&v), moves(&v));
    let second = cat == "monnaies";
    out.text = ss(tr!("Lu sur le site de Riot, gardé seulement sur ce PC.", "Read from Riot's site, kept only on this PC."));
    out.corners = ms(vec![opt("achats-vue:", tr!("Paiements", "Payments"), !second), opt("achats-vue:monnaies", tr!("Monnaies du jeu", "In-game currencies"), second)]);
    out.actions = ms(vec![opt("go:v-boutique", tr!("Revenir à la boutique", "Back to the shop"), false), opt("achats-lire", if busy { tr!("Lecture…", "Loading…") } else { tr!("Actualiser", "Refresh") }, busy)]);
    if second {
        out.stats = ms(COINS.iter().filter_map(|c| {
            let spent: i64 = coins.iter().filter(|m| m.2 == c.1 && m.1 < 0).map(|m| -m.1).sum();
            (spent > 0).then(|| stat(fr(spent), tf!("{} dépensés", "{} spent", c.1), 0))
        }).collect());
        out.cols = ms(vec![col(tr!("Date", "Date"), 0.0), col(tr!("Monnaie", "Currency"), 180.0), col(tr!("Mouvement", "Change"), 160.0)]);
        out.rows = ms(coins.iter().take(SHOWN).map(|m| row(vec![toned(date_short_time(m.0), 0), toned(m.2, 0), toned(format!("{}{}", if m.1 > 0 { "+" } else { "" }, fr(m.1)), if m.1 > 0 { 1 } else { 2 })], "")).collect());
    } else {
        let mut stats: Vec<_> = totals(&list).into_iter().map(|(unit, n)| stat(money(n, &unit), tr!("dépensés en tout", "spent in total"), 0)).collect();
        stats.push(stat(fr(list.len() as i64), tr!("paiements", "payments"), 0));
        out.stats = ms(stats);
        out.cols = ms(vec![col(tr!("Date", "Date"), 0.0), col(tr!("Moyen", "Method"), 220.0), col(tr!("Jeu", "Game"), 180.0), col(tr!("Montant", "Amount"), 140.0)]);
        out.rows = ms(list.iter().take(SHOWN).map(|p| row(vec![toned(date_short_time(p.at), 0), toned(&p.how, 0), toned(p.game, 4), toned(money(p.amount, &p.unit), 0)], "")).collect());
    }
    out.foot = ss(if !err.is_empty() { err } else if out.rows_empty() { tr!("Riot n'indique aucun mouvement ici.", "Riot lists nothing here.") } else { "" });
    out
}

trait Rows {
    fn rows_empty(&self) -> bool;
}

impl Rows for JeuxData {
    fn rows_empty(&self) -> bool {
        slint::Model::row_count(&self.rows) == 0
    }
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("achats-vue:") {
        a.jeux.set_cat(k);
        crate::page_jeux::render(a);
        return true;
    }
    if key != "achats-lire" {
        return false;
    }
    let Some(me) = who().filter(|_| !crate::net::faked() && !a.jeux.busy()) else { return true };
    a.jeux.note(true, "");
    crate::page_jeux::render(a);
    spawn(async move {
        let got = crate::riot_web::purchases(&me.dir).await;
        let text = match got {
            Ok(v) => {
                crate::net::write_json(&crate::images::disk(&cache(&me.puuid)), &json!({"account": v["account"]}));
                ""
            }
            Err(e) if e == "CONNEXION_ANNULEE" => tr!("Fenêtre fermée avant la fin. Connecte-toi sur la page de Riot, puis attends que l'historique s'affiche.", "Window closed too early. Sign in on Riot's page, then wait for the history to appear."),
            Err(_) => tr!("Riot n'a pas donné l'historique. Réessaie plus tard.", "Riot didn't return the history. Try again later."),
        };
        on_ui(move |a| {
            a.jeux.note(false, text);
            if is(&a.page()) {
                crate::page_jeux::render(a);
            }
        });
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payments_and_coins_are_read() {
        let v = json!({"account": {"billing": {"paymentHistory": [
            {"storefrontAccountCode": "ares", "dateCreatedStr": "2026-05-01T10:00:00Z", "paymentMethodId": "paysafecard", "amount": "9.99", "currency": "EUR"},
            {"storefrontAccountCode": "lol_euw", "dateCreatedStr": "2026-06-01T10:00:00Z", "paymentMethodId": "xbox", "amount": "1200.5", "currency": "EUR"}
        ]}, "ares": {"walletTransactions": [{"createdTime": "20260601T100000.000Z", "deltas": [{"amount": -1775, "type": COINS[0].0}, {"amount": 5, "type": "inconnu"}]}]}}});
        let l = paid(&v);
        assert!(readable(&v) && !readable(&json!({"error": 1})));
        assert_eq!((l[0].game, l[0].how.as_str(), l[1].how.as_str(), l.len()), ("League of Legends", "Xbox", "Paysafecard", 2));
        assert_eq!(moves(&v).iter().map(|m| (m.1, m.2)).collect::<Vec<_>>(), [(-1775, "VP")]);
        assert!(moves(&v)[0].0 == when("2026-06-01T10:00:00Z") && moves(&v)[0].0 > 0);
        assert!((totals(&l)[0].1 - 1210.49).abs() < 0.001);
        assert!(money(9.99, "EUR").ends_with("99 €"));
    }
}
