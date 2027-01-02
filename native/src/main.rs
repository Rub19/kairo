#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod lang;
mod analyses;
mod etat;
mod horaires;
mod entrainement;
mod imprimer;
mod secours;
mod spire;
mod pubg;
mod wot;
mod osu;
mod wow;
mod minecraft;
mod notify;
mod mcp;
mod teamups;
mod fortnite;
mod gpu;
mod bande;
mod neuf;
mod patch;
mod otp;
mod replay;
mod saison;
mod temps;
mod voix;
mod suivi;
mod aram;
mod bilan;
mod build_live;
mod champ_tabs;
mod clips;
mod cod;
mod cod_pc;
mod cod_stats;
mod collection;
mod comptes;
mod annee;
mod wrapped;
mod onboard;
mod mes_builds;
mod meta_tabs;
mod match_tabs;
mod matchs;
mod moments;
mod ov_carnet;
mod ecran;
mod ov_extra;
#[cfg(feature = "e2e")]
mod bench;
#[cfg(not(feature = "e2e"))]
mod bench {
    pub fn step(_: &str) {}
}
#[cfg(feature = "e2e")]
mod e2e;
mod favs;
mod achats;
mod chaos;
mod duo;
mod rivals;
mod fiches;
mod lineups;
mod telephone;
mod tabs;
mod welcome;
mod jeu_lance;
mod joueurs;
mod build_data;
mod history;
mod hotkey;
mod discord;
mod echecs;
mod echiquier;
mod revue;
mod dota;
mod images;
mod jungle;
mod live_draft;
mod logo;
mod lol;
mod net;
mod opgg;
mod opgg_parse;
mod overlay;
mod page_builds;
mod jeux_plus;
mod jeux_stats;
mod cs2;
mod rocket;
mod page_jeux;
mod page_matchups;
mod page_misc;
mod page_profile;
mod page_valo;
mod public;
mod riot_web;
mod screen;
mod amis;
mod semaine;
mod seances;
mod problemes;
mod defis;
mod ranger;
mod sensi;
mod score;
mod store;
mod tetrio;
mod text;
mod tft_api;
mod tft_kit;
mod tft_liste;
mod tft_plateau;
mod tft_trios;
mod tray;
mod update;
mod valo_api;
mod valo_compte;
mod valo_direct;
mod video;
mod visee;
mod valo_meta;

slint::include_modules!();

use crate::lang::Tr;
use lol::{Summoner, DD};
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
pub static OVERLAY_NEXT: AtomicBool = AtomicBool::new(false);

pub fn spawn<F: std::future::Future<Output = ()> + Send + 'static>(f: F) {
    RT.get().unwrap().spawn(f);
}

thread_local! {
    pub static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

pub fn on_ui(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with_app(f);
    });
}

pub fn ms<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn squeeze<T: Clone + PartialEq + 'static>(old: &ModelRc<T>, v: &[T]) -> bool {
    let Some(rows) = old.as_any().downcast_ref::<VecModel<T>>() else { return false };
    let now: Vec<T> = rows.iter().collect();
    let least = now.len().min(v.len());
    let head = now.iter().zip(v).take_while(|(a, b)| a == b).count();
    let tail = now.iter().rev().zip(v.iter().rev()).take(least - head).take_while(|(a, b)| a == b).count();
    let (gone, fresh) = (now.len() - head - tail, &v[head..v.len() - tail]);
    if head + tail == 0 || gone.min(fresh.len()) > 3 || gone.abs_diff(fresh.len()) > 4 {
        return false;
    }
    for (i, x) in fresh.iter().enumerate() {
        if i >= gone {
            rows.insert(head + i, x.clone());
        } else if now[head + i] != *x {
            rows.set_row_data(head + i, x.clone());
        }
    }
    for _ in fresh.len()..gone {
        rows.remove(head + fresh.len());
    }
    true
}

pub fn refill<T: Clone + PartialEq + 'static>(old: ModelRc<T>, v: Vec<T>) -> ModelRc<T> {
    if old.row_count() != v.len() {
        return if squeeze(&old, &v) { old } else { ms(v) };
    }
    for (i, x) in v.into_iter().enumerate() {
        if old.row_data(i).as_ref() != Some(&x) {
            old.set_row_data(i, x);
        }
    }
    old
}

pub fn ss(s: impl AsRef<str>) -> SharedString {
    s.as_ref().into()
}

pub fn opt(key: impl AsRef<str>, label: impl AsRef<str>, on: bool) -> Opt {
    Opt { key: ss(key), label: ss(label), on, ..Default::default() }
}

pub fn stat(value: impl AsRef<str>, label: impl AsRef<str>, tone: i32) -> Stat {
    Stat { value: ss(value), label: ss(label), tone }
}

pub fn good(ok: bool) -> i32 {
    if ok {
        1
    } else {
        2
    }
}

pub const HOME: &str = "M2.5 7.2 8 2.5l5.5 4.7V13a.8.8 0 0 1-.8.8H10V10H6v3.8H3.3a.8.8 0 0 1-.8-.8z";
pub const PROFIL: &str = "M8 8a3 3 0 1 0 0-6a3 3 0 1 0 0 6M2.5 14c.6-2.8 2.8-4.2 5.5-4.2s4.9 1.4 5.5 4.2";
pub const LIVE: &str = "M8 9.2a1.2 1.2 0 1 0 0-2.4a1.2 1.2 0 1 0 0 2.4M5.2 5a4.2 4.2 0 0 0 0 6M10.8 5a4.2 4.2 0 0 1 0 6M2.9 3a7 7 0 0 0 0 10M13.1 3a7 7 0 0 1 0 10";
pub const META: &str = "M2 3.5c2-1 4-1 6 0v10c-2-1-4-1-6 0zM8 3.5c2-1 4-1 6 0v10c-2-1-4-1-6 0z";
pub const CHAMPS: &str = "M3 3l7 7M10 13l3-3M2.5 13.5l2-2M13 3l-7 7M6 13l-3-3M13.5 13.5l-2-2";
pub const VERSUS: &str = "M2.5 2.5 9 9M2.5 2.5h3M2.5 2.5v3M13.5 2.5 7 9M13.5 2.5h-3M13.5 2.5v3M5 11l-2.5 2.5M11 11l2.5 2.5";
pub const STAR: &str = "M8 2l1.8 3.7 4 .6-2.9 2.8.7 4L8 11.2 4.4 13.1l.7-4L2.2 6.3l4-.6z";
pub const CROWN: &str = "M2.5 12.5h11M3 11 2 4.5l3.5 3L8 3l2.5 4.5L14 4.5 13 11z";
pub const CLIP: &str = "M2 4.5h8.5v7H2zM10.5 7l3.5-2v6l-3.5-2";
pub const LAYERS: &str = "M8 2 14 5.5 8 9 2 5.5zM2 9.5l6 3.5 6-3.5";
pub const DECKS: &str = "M2.5 2.5h4.5v4.5h-4.5zM9 2.5h4.5v4.5H9zM2.5 9h4.5v4.5h-4.5zM9 9h4.5v4.5H9z";
pub const MAP: &str = "M2 4l4-1.5 4 1.5 4-1.5v9.5l-4 1.5-4-1.5-4 1.5zM6 2.5V12M10 4v9.5";
pub const AIM: &str = "M8 2.8a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 1 0 0-10.4M8 1v3.2M8 11.8V15M1 8h3.2M11.8 8H15";
pub const MOUSE: &str = "M8 1.6a4 4 0 0 1 4 4v4.8a4 4 0 0 1-8 0V5.6a4 4 0 0 1 4-4M8 4.4v2.4";
pub const SHOP: &str = "M3 5h10l-.7 8.5H3.7zM5.5 5V4.2a2.5 2.5 0 0 1 5 0V5";
pub const GROUP: &str = "M6 7.5a2.4 2.4 0 1 0 0-4.8a2.4 2.4 0 1 0 0 4.8M1.8 13.2c.4-2.4 2-3.6 4.2-3.6s3.8 1.2 4.2 3.6M10.5 3a2.2 2.2 0 0 1 0 4.2M12 9.9c1.3.5 2 1.6 2.2 3.3";
pub const CHART: &str = "M2.5 13.5h11M4 11V8M8 11V3.5M12 11V6";
pub const GIFT: &str = "M2.5 6h11v2.5h-11zM3.5 8.5h9V13.5h-9zM8 6v7.5M8 6C6.5 6 4.8 5.2 4.8 3.8S7.4 2.6 8 6M8 6c1.5 0 3.2-.8 3.2-2.2S8.6 2.6 8 6";
pub const MOBILE: &str = "M5 1.5h6a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1M7 12.2h2";
pub const HEXA: &str = "M8 1.8 13.4 4.9v6.2L8 14.2l-5.4-3.1V4.9z";
pub const LIST: &str = "M2.5 3.5h2M2.5 8h2M2.5 12.5h2M7 3.5h6.5M7 8h4.5M7 12.5h2.5";
pub const GEAR: &str = "M8 10a2 2 0 1 0 0-4a2 2 0 1 0 0 4M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4";

pub fn nav(game: &str) -> &'static [(&'static str, Tr, &'static str)] {
    match game {
        "tetrio" => &[("z-stats", Tr("Mes stats", "My stats"), CHART), ("z-amis", Tr("Amis", "Friends"), GROUP)],
        "echecs" => &[("e-stats", Tr("Mes stats", "My stats"), CHART), ("e-amis", Tr("Amis", "Friends"), GROUP), ("e-echiquier", Tr("Échiquier", "Board"), DECKS), ("e-problemes", Tr("Problèmes", "Puzzles"), CROWN), ("e-conseils", Tr("Conseils", "Tips"), STAR)],
        "pubg" => &[("p-stats", Tr("Mes stats", "My stats"), CHART), ("p-amis", Tr("Amis", "Friends"), GROUP)],
        "wot" => &[("x-stats", Tr("Mes stats", "My stats"), CHART)],
        "osu" => &[("u-stats", Tr("Mes stats", "My stats"), CHART)],
        "wow" => &[("b-stats", Tr("Personnage", "Character"), PROFIL)],
        "minecraft" => &[("m-stats", Tr("Profil", "Profile"), PROFIL), ("m-classement", Tr("Classement PvP", "PvP leaderboard"), CROWN)],
        "cod" => &[("w-accueil", Tr("Accueil", "Home"), HOME), ("w-stats", Tr("Mes stats", "My stats"), CHART), ("w-armes", Tr("Armes", "Weapons"), AIM), ("w-atouts", Tr("Atouts", "Perks"), STAR), ("w-classes", Tr("Mes classes", "My classes"), LIST)],
        "spire" => &[("s-stats", Tr("Mes stats", "My stats"), CHART)],
        "rocket" => &[("g-accueil", Tr("Accueil", "Home"), HOME), ("g-stats", Tr("Mes stats", "My stats"), CHART), ("g-direct", Tr("Partie en direct", "Live game"), LIVE)],
        "tft" => &[("t-accueil", Tr("Accueil", "Home"), HOME), ("t-profil", Tr("Profil", "Profile"), PROFIL), ("t-amis", Tr("Amis", "Friends"), GROUP), ("t-duo", Tr("Trouver un duo", "Find a duo"), GROUP), ("", Tr("", ""), ""), ("t-decks", Tr("Decks méta", "Meta comps"), DECKS), ("t-objets", Tr("Objets", "Items"), CROWN), ("t-augments", Tr("Augments", "Augments"), STAR), ("t-trios", Tr("Trios d'objets", "Item trios"), LAYERS), ("t-chances", Tr("Boutique", "Shop odds"), CHART), ("t-patch", Tr("Changements", "Changes"), CHART), ("", Tr("", ""), ""), ("t-plateau", Tr("Mes compos", "My comps"), HEXA), ("t-liste", Tr("Ma tier list", "My tier list"), LIST)],
        "valo" => &[("v-accueil", Tr("Accueil", "Home"), HOME), ("v-profil", Tr("Profil", "Profile"), PROFIL), ("v-partie", Tr("Partie en direct", "Live game"), LIVE), ("v-groupe", Tr("Groupe", "Party"), GROUP), ("v-duo", Tr("Trouver un duo", "Find a duo"), GROUP), ("v-telephone", Tr("Téléphone", "Phone"), MOBILE), ("", Tr("", ""), ""), ("v-boutique", Tr("Mon compte", "My account"), SHOP), ("v-collection", Tr("Collection", "Collection"), CROWN), ("", Tr("", ""), ""), ("v-agents", Tr("Méta", "Meta"), META), ("v-cartes", Tr("Cartes", "Maps"), MAP), ("v-armes", Tr("Armes", "Weapons"), AIM), ("v-sensi", Tr("Sensi et viseur", "Sens and crosshair"), MOUSE), ("v-lineups", Tr("Lineups", "Lineups"), VERSUS), ("v-fiches", Tr("Mes fiches", "My sheets"), DECKS), ("", Tr("", ""), ""), ("v-overlays", Tr("Overlays", "Overlays"), LAYERS)],
        "deadlock" => &[("d-accueil", Tr("Accueil", "Home"), HOME), ("d-profil", Tr("Profil", "Profile"), PROFIL), ("d-stats", Tr("Mes stats", "My stats"), CHART),("d-amis", Tr("Amis", "Friends"), GROUP), ("d-direct", Tr("Partie en direct", "Live game"), LIVE), ("", Tr("", ""), ""), ("d-heros", Tr("Héros", "Heroes"), CHAMPS), ("d-objets", Tr("Objets", "Items"), DECKS), ("d-classement", Tr("Classement", "Leaderboard"), CROWN)],
        "fortnite" => &[("f-accueil", Tr("Accueil", "Home"), HOME), ("f-stats", Tr("Mes stats", "My stats"), CHART),("f-amis", Tr("Amis", "Friends"), GROUP), ("f-boutique", Tr("Boutique", "Shop"), STAR), ("f-nouveautes", Tr("Nouveautés", "What's new"), DECKS), ("f-carte", Tr("Carte", "Map"), MAP)],
        "cs2" => &[("c-accueil", Tr("Accueil", "Home"), HOME), ("c-stats", Tr("Mes stats", "My stats"), CHART),("c-amis", Tr("Amis", "Friends"), GROUP), ("c-direct", Tr("Partie en direct", "Live game"), LIVE), ("", Tr("", ""), ""), ("c-skins", Tr("Skins", "Skins"), AIM), ("c-caisses", Tr("Caisses", "Cases"), DECKS), ("c-fiches", Tr("Mes fiches", "My sheets"), MAP)],
        "apex" => &[("a-accueil", Tr("Accueil", "Home"), HOME), ("a-stats", Tr("Mes stats", "My stats"), CHART), ("a-amis", Tr("Amis", "Friends"), GROUP), ("", Tr("", ""), ""), ("a-legendes", Tr("Légendes", "Legends"), CHAMPS), ("a-armes", Tr("Armes", "Weapons"), AIM)],
        "dota" => &[("o-accueil", Tr("Accueil", "Home"), HOME), ("o-stats", Tr("Mes stats", "My stats"), CHART), ("o-amis", Tr("Amis", "Friends"), GROUP), ("", Tr("", ""), ""), ("o-heros", Tr("Héros", "Heroes"), CHAMPS)],
        "rivals" => &[("r-accueil", Tr("Accueil", "Home"), HOME), ("r-stats", Tr("Mes stats", "My stats"), CHART), ("r-amis", Tr("Amis", "Friends"), GROUP), ("", Tr("", ""), ""), ("r-heros", Tr("Héros", "Heroes"), CHAMPS), ("r-teamups", Tr("Team-ups", "Team-ups"), GROUP)],
        _ => &[("accueil", Tr("Accueil", "Home"), HOME), ("profil", Tr("Profil", "Profile"), PROFIL), ("analyses", Tr("Analyses", "Analysis"), CHART), ("partie", Tr("Partie en direct", "Live game"), LIVE), ("amis", Tr("Amis", "Friends"), GROUP), ("duo", Tr("Trouver un duo", "Find a duo"), GROUP), ("telephone", Tr("Téléphone", "Phone"), MOBILE), ("collection", Tr("Collection", "Collection"), CROWN), ("defis", Tr("Défis", "Challenges"), STAR), ("", Tr("", ""), ""), ("tierlist", Tr("Méta", "Meta"), META), ("patch", Tr("Changements", "Changes"), CHART), ("champions", Tr("Champions", "Champions"), CHAMPS), ("matchups", Tr("Matchups", "Matchups"), VERSUS), ("favoris", Tr("Favoris", "Favorites"), STAR), ("matchs", Tr("Matchs pro", "Pro matches"), CROWN), ("clips", Tr("Clips", "Clips"), CLIP), ("", Tr("", ""), ""), ("overlays", Tr("Overlays", "Overlays"), LAYERS)],
    }
}

pub const SETTINGS_NAV: &[(&str, Tr, &str)] = &[
    ("general", Tr("Général", "General"), GEAR),
    ("apparence", Tr("Apparence", "Appearance"), "M8 2.5a5.5 5.5 0 1 0 0 11zM8 2.5a5.5 5.5 0 0 1 0 11"),
    ("compte", Tr("Compte", "Account"), PROFIL),
    ("enregistrement", Tr("Enregistrement", "Recording"), "M8 13.5a5.5 5.5 0 1 0 0-11a5.5 5.5 0 1 0 0 11M8 10a2 2 0 1 0 0-4a2 2 0 1 0 0 4"),
    ("video", Tr("Vidéo et audio", "Video and audio"), CLIP),
    ("ia", Tr("Apps d'IA", "AI apps"), "M8 2c.6 3 2 4.4 5 5c-3 .6-4.4 2-5 5c-.6-3-2-4.4-5-5c3-.6 4.4-2 5-5z"),
    ("discord", Tr("Discord", "Discord"), "M3 3h10v7.5H7.5L4.5 13v-2.5H3z"),
    ("donnees", Tr("Données", "Data"), "M3 4c0-1 2.2-1.6 5-1.6s5 .6 5 1.6-2.2 1.6-5 1.6S3 5 3 4zM3 4v8c0 1 2.2 1.6 5 1.6s5-.6 5-1.6V4M3 8c0 1 2.2 1.6 5 1.6s5-.6 5-1.6"),
];

pub struct App {
    pub ov_tab: String,
    pub ui: AppWindow,
    pub stack: Vec<String>,
    pub at: usize,
    pub game: String,
    pub phase: Option<String>,
    pub self_: Option<Summoner>,
    pub d: Option<Arc<DD>>,
    pub vself: Option<String>,
    pub vph: Option<String>,
    pub vopen: bool,
    pub key: String,
    pub gen: u64,
    pub imported: i64,
    pub toast_timer: slint::Timer,
    pub search: page_misc::SearchState,
    pub profile: page_profile::ProfileState,
    pub an: analyses::AnState,
    pub news: Option<neuf::Neuf>,
    pub news_asked: bool,
    pub match_: page_profile::MatchState,
    pub tier: page_builds::TierState,
    pub champs: page_builds::ChampsState,
    pub builds: page_builds::BuildsState,
    pub live: page_builds::LiveState,
    pub draft: live_draft::DraftState,
    pub settings: page_misc::SettingsState,
    pub tft: page_misc::TftState,
    pub picker: page_misc::PickerState,
    pub update: update::UpdateState,
    pub jeux: page_jeux::JeuxState,
    pub gs: jeux_stats::StatsState,
    pub valo: page_valo::ValoState,
    pub compte: valo_compte::CompteState,
    pub script: Vec<String>,
    pub here: Option<favs::Fav>,
    pub tabs: Vec<tabs::Slot>,
    pub tab: usize,
    pub closed: Vec<tabs::Slot>,
    pub scroll: std::collections::HashMap<String, f32>,
    pub sensi_drop: Option<usize>,
    pub sensi_auto: sensi::Auto,
}

impl App {
    pub fn data(&self) -> Data<'_> {
        self.ui.global::<Data>()
    }

    pub fn route(&self) -> String {
        self.stack[self.at].clone()
    }

    pub fn page(&self) -> String {
        self.route().split('/').next().unwrap_or_default().to_string()
    }

    pub fn toast(&mut self, msg: impl AsRef<str>) {
        let d = self.data();
        d.set_toast(ss(msg));
        d.set_toast_show(true);
        self.toast_timer.start(slint::TimerMode::SingleShot, Duration::from_secs(6), || {
            with_app(|a| a.data().set_toast_show(false));
        });
    }

    pub fn go(&mut self, r: &str) {
        if self.route() == r {
            return;
        }
        self.stack.truncate(self.at + 1);
        self.stack.push(r.to_string());
        self.at = self.stack.len() - 1;
        self.scroll.remove(&format!("{}|{r}", self.page()));
        self.after_nav();
    }

    pub fn after_nav(&mut self) {
        images::turn_page();
        let owner = owner_of(&self.page());
        if owner.as_deref() == Some(self.game.as_str()) {
            store::set_later(&format!("rw-route-{}", self.game), self.route());
        }
        self.ui.set_account(false);
        self.ui.set_gmenu(false);
        self.ui.set_gsticky(false);
        self.refresh_view();
        self.ui.invoke_restore_focus();
    }

    pub fn switch_game(&mut self, g: &str) {
        self.ui.set_gmenu(false);
        self.ui.set_gsticky(false);
        if g == self.game {
            return;
        }
        self.game = g.to_string();
        joueurs::clear(self);
        store::set("rw-game", g.to_string());
        meta_tabs::prepare(g);
        self.ui.global::<Theme>().set_game(ss(g));
        self.data().set_game(ss(g));
        page_misc::render_games(self);
        welcome::skip(self);
        let saved = store::get(&format!("rw-route-{g}")).map(|r| normalize_route(&r)).filter(|r| !r.is_empty());
        let home = match g {
            "valo" => "v-accueil",
            g => page_jeux::home(g).unwrap_or("accueil"),
        };
        let target = saved.unwrap_or_else(|| home.to_string());
        if self.route() == target {
            self.refresh_view();
        } else {
            self.go(&target);
        }
    }

    pub fn refresh_view(&mut self) {
        let page = self.page();
        let route = self.route();
        let view = page.clone();
        let d = self.data();
        d.set_can_back(self.at > 0);
        d.set_can_fwd(self.at + 1 < self.stack.len());
        self.render_tabs();
        let key = format!("{view}|{route}");
        if key != self.key {
            let place = self.ui.global::<Act>();
            self.scroll.insert(std::mem::replace(&mut self.key, key), place.get_page_y());
            place.set_page_y(0.0);
            place.set_want_y(self.scroll.get(&self.key).copied().unwrap_or(0.0));
            self.gen += 1;
            favs::offer(self, None);
            self.start_view(&view, &route);
            let d = self.data();
            d.set_view(ss(""));
            d.set_jeu_view(false);
            d.set_cod_view(false);
            d.set_stats_view(false);
            d.set_pals_view(false);
            slint::Timer::single_shot(Duration::from_millis(0), || {
                with_app(|a| {
                    let v = a.page();
                    a.data().set_view(ss(&v));
                    a.data().set_pals_view(amis::is(&v));
                    a.data().set_stats_view(["semaine", "defis", "matchs", "t-chances"].contains(&v.as_str()) || page_jeux::game_of(&v).is_some() && v.ends_with("-stats"));
                    a.data().set_cod_view(v.starts_with("w-") && v != "w-stats");
                    a.data().set_jeu_view(!v.starts_with("w-") && (v == "offerts" || page_jeux::game_of(&v).is_some()) && !v.ends_with("-stats") && !amis::is(&v) && !["e-echiquier", "e-revue", "e-problemes"].contains(&v.as_str()));
                });
            });
        }
        self.render_shell();
    }

    fn start_view(&mut self, view: &str, route: &str) {
        let parts: Vec<&str> = route.split('/').collect();
        let arg = |i: usize| parts.get(i).filter(|_| parts[0] == view).map(|s| s.to_string());
        self.data().set_set_open(view == "reglages");
        match view {
            "profil" => page_profile::open_profile(self, arg(1)),
            "accueil" => {
                page_profile::open_profile(self, None);
                favs::home(self);
                clips::open(self);
            }
            "analyses" => analyses::open(self, arg(1), arg(2)),
            "match" => page_profile::open_match(self, arg(1).and_then(|x| x.parse().ok()).unwrap_or(0), arg(2).unwrap_or_default()),
            "tierlist" => page_builds::open_tier(self),
            "favoris" => favs::open(self),
            "nouveautes" => update::open_news(self),
            "semaine" => semaine::open(self),
            v if amis::is(v) => amis::open(self, v),
            "defis" => defis::open(self),
            "matchs" => matchs::open(self),
            "clips" => clips::open(self),
            "collection" => collection::open(self),
            "matchups" => page_matchups::open(self, arg(1).and_then(|x| x.parse().ok()), arg(2), arg(3).and_then(|x| x.parse().ok())),
            "champions" => page_builds::open_champs(self),
            "champion" => page_builds::open_builds(self, arg(1).and_then(|x| x.parse().ok()).unwrap_or(0), arg(2).unwrap_or_default(), false, "ranked"),
            "partie" => page_builds::open_live(self),
            "overlays" | "v-overlays" => page_misc::render_overlays(self),
            "reglages" => page_misc::open_settings(self, arg(1)),
            "t-profil" => page_misc::open_tft_profile(self, arg(1)),
            "t-decks" => page_misc::open_tft_decks(self),
            "patch" | "t-patch" => patch::open(self),
            "t-trios" => tft_trios::open(self, arg(1)),
            "t-chances" => tft_kit::open_odds(self),
            "t-liste" => tft_liste::open(self),
            "t-plateau" => tft_plateau::open(self),
            "g-stats" => {
                if let Some(id) = arg(1) {
                    rocket::choose(&id);
                }
                jeux_stats::open(self, "rocket", None)
            }
            "s-stats" => {
                spire::refresh();
                jeux_stats::open(self, "spire", None)
            }
            "w-stats" => cod_stats::open(self),
            v if v.starts_with("w-") => cod::open(self, v, arg(1)),
            v if v.ends_with("-stats") => jeux_stats::show(self, page_jeux::game_of(v).unwrap_or_default(), arg(1)),
            "e-echiquier" => echiquier::open(self),
            "e-problemes" => problemes::open(self),
            "e-revue" => revue::open(self, arg(1)),
            v if v == "offerts" || page_jeux::game_of(v).is_some() => page_jeux::open(self, v, arg(1)),
            "v-profil" => page_valo::open_profile(self, arg(1)),
            "v-match" => page_valo::open_match(self, arg(1).unwrap_or_default(), arg(2).unwrap_or_default()),
            "v-partie" => page_valo::open_live(self),
            "v-accueil" => page_valo::open_profile(self, None),
            "v-agents" => valo_meta::open_agents(self),
            "v-agent" => valo_meta::open_agent(self, arg(1).unwrap_or_default()),
            "v-cartes" => valo_meta::open_maps(self),
            "v-carte" => valo_meta::open_map(self, arg(1).unwrap_or_default()),
            "v-armes" => valo_meta::open_arms(self),
            "v-sensi" => sensi::open(self),
            "v-collection" => valo_meta::open_coll(self),
            "v-boutique" | "v-equipement" | "v-groupe" | "v-missions" | "v-passe" | "v-objectifs" | "v-maitrise" => valo_compte::open(self),
            _ => {}
        }
    }

    pub fn reload(&mut self) {
        self.key.clear();
        self.refresh_view();
        if !self.search.focused {
            self.ui.invoke_restore_focus();
        }
    }

    pub fn render_tabs(&self) {
        let page = self.page();
        let route = self.route();
        let foreign = (page == "profil" && route.contains('/') && !self.self_.as_ref().is_some_and(|s| route.ends_with(&s.puuid))) || (page == "v-profil" && route.contains('/') && !self.vself.as_ref().is_some_and(|s| route.ends_with(s)));
        let active = if page == "champion" {
            "champions".to_string()
        } else if page == "v-agent" {
            "v-agents".to_string()
        } else if page == "e-revue" {
            "e-stats".to_string()
        } else if page == "v-maitrise" {
            "v-profil".to_string()
        } else if ["v-equipement", "v-missions", "v-passe", "v-objectifs", "v-achats"].contains(&page.as_str()) || (page == "v-groupe" && !self.vopen) {
            "v-boutique".to_string()
        } else if let Some(p) = page.strip_suffix("-fiche") {
            p.to_string()
        } else if page == "v-carte" {
            "v-cartes".to_string()
        } else if foreign {
            String::new()
        } else {
            page
        };
        let tabs = nav(&self.game);
        let live_route = if self.game == "valo" { "v-partie" } else { "partie" };
        let in_game = self.in_game();
        let list = tabs
            .iter()
            .filter(|t| t.0 != "v-groupe" || self.vopen)
            .map(|(k, l, icon)| {
                if k.is_empty() {
                    return opt("sep", "", false);
                }
                let mut o = opt(format!("go:{k}"), l, active == *k);
                o.icon = ss(icon);
                if *k == live_route && in_game {
                    o.sub = ss("live");
                }
                o
            })
            .collect();
        let mut list: Vec<Opt> = list;
        if let Some(i) = list.iter().position(|o| o.key == "go:analyses" && o.on) {
            let tab = analyses::current(self);
            let subs = analyses::TABS.iter().map(|(k, l)| Opt { icon: ss(analyses::icon(k)), sub: ss("sub"), ..opt(format!("go:analyses/{k}"), l, tab == *k) });
            list.splice(i + 1..i + 1, subs);
        }
        self.data().set_tabs(refill(self.data().get_tabs(), list));
        let sub = if page_is(&route, "reglages") { route.split('/').nth(1).unwrap_or("general").to_string() } else { String::new() };
        let subs = SETTINGS_NAV
            .iter()
            .map(|(k, l, icon)| {
                let mut o = opt(format!("go:reglages/{k}"), l, sub == *k);
                o.icon = ss(icon);
                o
            })
            .collect();
        self.data().set_settings_nav(refill(self.data().get_settings_nav(), subs));
        tabs::render(self);
    }

    pub fn in_game(&self) -> bool {
        if self.game == "valo" {
            matches!(self.vph.as_deref(), Some("PREGAME") | Some("INGAME"))
        } else {
            matches!(self.phase.as_deref(), Some("ChampSelect") | Some("InProgress") | Some("Reconnect") | Some("GameStart"))
        }
    }

    fn account(&self) -> Option<(String, String, String, Vec<(String, &'static str)>)> {
        let game = self.game.as_str();
        let settings = ("go:reglages".to_string(), tr!("Paramètres", "Settings"));
        let kept: Option<[String; 3]> = store::load(&format!("rw-compte-{game}"));
        let icon = kept.as_ref().map(|k| k[2].clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| format!("cover:{game}"));
        if game == "valo" {
            let (name, tag) = public::saved(game)?;
            let vicon = self.vself.as_deref().and_then(page_valo::card_of).unwrap_or(icon);
            return Some((name, format!("#{tag}"), vicon, vec![("go:v-profil".into(), tr!("Mon profil", "My profile")), ("go:v-equipement".into(), tr!("Ma tenue", "My loadout")), ("go:v-groupe".into(), tr!("Mes amis", "My friends")), ("go:v-overlays".into(), "Overlays"), settings]));
        }
        if let Some(page) = joueurs::page(game).filter(|_| page_jeux::home(game).is_some()) {
            let stats = (format!("go:{page}"), tr!("Mes stats", "My stats"));
            let pals = nav(game).iter().find(|x| amis::is(x.0)).map(|x| (format!("go:{}", x.0), tr!("Mes amis", "My friends")));
            let linked = kept.is_some();
            let name = kept.map(|k| k[0].clone()).unwrap_or_else(|| tr!("Mon compte", "My account").into());
            let sub = if linked { annee::GAMES.iter().find(|x| x.0 == game).map(|x| x.1).unwrap_or_default().into() } else { tr!("Sans pseudo", "No name yet").into() };
            return Some((name, sub, icon, [stats].into_iter().chain(pals).chain([settings]).collect()));
        }
        let (s, dd) = (self.self_.as_ref()?, self.d.as_ref()?);
        let me = if game == "tft" { "go:t-profil" } else { "go:profil" };
        let pals = if game == "tft" { "go:t-amis" } else { "go:amis" };
        let menu = vec![(me.to_string(), tr!("Mon profil", "My profile")), (pals.into(), tr!("Mes amis", "My friends")), ("picker-open".into(), tr!("Changer d'avatar", "Change avatar")), ("go:overlays".into(), "Overlays"), settings];
        Some((s.game_name.clone(), format!("#{}, {}", s.tag_line, tf!("niv. {}", "lvl {}", s.summoner_level)), page_misc::avatar_or(&lol::img_icon(dd, s.profile_icon_id)), menu))
    }

    pub fn render_shell(&self) {
        let d = self.data();
        let valo = self.game == "valo";
        let tft = self.game == "tft";
        let autre = page_jeux::home(&self.game).is_some();
        d.set_searchable(joueurs::possible(&self.game));
        d.set_xmas(welcome::xmas_on());
        let year = wrapped::wrap_year();
        d.set_wrap_year(ss(year.map(|y| y.to_string()).unwrap_or_default()));
        d.set_wrap_here(year.is_some_and(|y| annee::known(y, &self.game)));
        d.set_search_hint(ss(if tft || autre { tr!("Un pseudo", "A player") } else { tr!("Rechercher", "Search") }));
        let connected = if valo { self.vopen } else { self.phase.is_some() };
        d.set_client_on(connected);
        let acc = self.account();
        d.set_has_account(acc.is_some());
        if let Some((name, sub, pic, menu)) = acc {
            d.set_acc_avatar(ss(pic));
            d.set_acc_name(ss(name));
            d.set_acc_sub(ss(sub));
            d.set_acc_pick(!valo && !autre);
            d.set_acc_menu(refill(d.get_acc_menu(), menu.into_iter().map(|(k, l)| opt(k, l, false)).collect()));
        }
        d.set_acc_list(refill(d.get_acc_list(), comptes::rows(self)));
        let page = self.page();
        let live_route = if valo { "v-partie" } else { "partie" };
        let banner = self.in_game() && page != live_route;
        d.set_banner(banner);
        if banner {
            let title = if valo {
                if self.vph.as_deref() == Some("PREGAME") {
                    tr!("Sélection des agents", "Agent select")
                } else {
                    tr!("Partie en cours", "Game in progress")
                }
            } else if self.phase.as_deref() == Some("ChampSelect") {
                tr!("Sélection des champions", "Champion select")
            } else {
                tr!("Partie en cours", "Game in progress")
            };
            d.set_banner_title(ss(title));
            d.set_banner_text(ss(if valo { tr!("Voir les rangs des joueurs", "See the players' ranks") } else { tr!("Voir les équipes, rangs et builds", "See teams, ranks and builds") }));
        }
    }
}

fn page_is(route: &str, page: &str) -> bool {
    route.split('/').next() == Some(page)
}

pub const THEMES: [(&str, Tr); 6] = [("dark", Tr("Sombre", "Dark")), ("light", Tr("Clair", "Light")), ("minuit", Tr("Minuit", "Midnight")), ("amethyste", Tr("Améthyste", "Amethyst")), ("foret", Tr("Forêt", "Forest")), ("sakura", Tr("Sakura", "Sakura"))];

pub fn skin(theme: &str) -> i32 {
    THEMES.iter().position(|t| t.0 == theme).unwrap_or(0) as i32
}

pub const ACCENTS: [(&str, Tr); 8] = [
    ("", Tr("Celle du thème", "The theme's color")),
    ("ff5c5c", Tr("Rouge", "Red")),
    ("ff8a3d", Tr("Orange", "Orange")),
    ("e5b93c", Tr("Jaune", "Yellow")),
    ("3fbf7f", Tr("Vert", "Green")),
    ("35b6c9", Tr("Turquoise", "Turquoise")),
    ("4f9dff", Tr("Bleu", "Blue")),
    ("b07cff", Tr("Violet", "Purple")),
];

pub fn tint(theme: &Theme, hex: &str) {
    let rgb = ACCENTS.iter().find(|a| !a.0.is_empty() && a.0 == hex).and_then(|a| u32::from_str_radix(a.0, 16).ok());
    theme.set_tinted(rgb.is_some());
    if let Some(c) = rgb {
        theme.set_tint(slint::Color::from_argb_encoded(0xff000000 | c));
        theme.set_on_tint(slint::Color::from_argb_encoded(0xff000000 | (c >> 3 & 0x1f1f1f)));
    }
}

pub fn apply_look(ui: &AppWindow) {
    let s = store::settings();
    ui.global::<Data>().set_auto_accept(s.auto_accept);
    ui.global::<Theme>().set_skin(skin(&s.theme));
    ui.global::<Theme>().set_color_safe(s.color_safe);
    ui.global::<Theme>().set_compact(s.compact);
    tint(&ui.global::<Theme>(), &s.accent);
    logo::apply(ui);
    ui.global::<Data>().set_home_hide(HomeHide { news: !s.home_news });
    ranger::show(ui, &s);
    ui.global::<Motion>().set_reduced(s.reduced_motion || s.low_power || reduced_motion() || std::env::var("KAIRO_REDUCED").is_ok());
    rescale(ui);
}

fn fit(width: f32) -> f32 {
    if width < 1.0 {
        return 1.0;
    }
    ((width / 1240.0 * 50.0).floor() / 50.0).clamp(0.78, 1.0)
}

fn rescale(ui: &AppWindow) {
    let zoom = store::settings().ui_scale.clamp(80, 150) as f32 / 100.0;
    let win = ui.window();
    win.with_winit_window(|w: &winit::window::Window| {
        images::widen(w.inner_size().width);
        if w.is_minimized() == Some(true) {
            return;
        }
        let base = w.scale_factor() as f32 * zoom;
        let fit = fit(w.inner_size().width as f32 / base);
        ui.global::<Data>().set_grow(1.0 / fit);
        let scale_factor = base * fit;
        if (win.scale_factor() - scale_factor).abs() > 0.001 {
            win.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor });
            let size = w.inner_size().to_logical::<f32>(scale_factor as f64);
            win.dispatch_event(slint::platform::WindowEvent::Resized { size: slint::LogicalSize::new(size.width, size.height) });
        }
    });
}

fn owner_of(page: &str) -> Option<String> {
    if let Some(g) = page_jeux::game_of(page) {
        Some(g.into())
    } else if page.starts_with("v-") {
        Some("valo".into())
    } else if page.starts_with("t-") {
        Some("tft".into())
    } else if ["reglages", "nouveautes", "semaine"].contains(&page) {
        None
    } else {
        Some("lol".into())
    }
}

pub fn normalize_route(raw: &str) -> String {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return raw.to_string() };
    let s = |k: &str| v[k].as_str().map(String::from);
    let Some(page) = s("page") else { return String::new() };
    let mut out = page.clone();
    match page.as_str() {
        "profil" | "v-profil" => {
            if let Some(p) = s("puuid") {
                out += &format!("/{p}");
            }
        }
        "match" => out += &format!("/{}/{}", v["gameId"], s("puuid").unwrap_or_default()),
        "v-match" => out += &format!("/{}/{}", s("id").unwrap_or_default(), s("puuid").unwrap_or_default()),
        "champion" => {
            out += &format!("/{}", v["champ"]);
            if let Some(r) = s("role") {
                out += &format!("/{r}");
            }
        }
        _ => {}
    }
    out
}

const LINK_DISCORD: &str = "";
const LINK_X: &str = "";
const LINK_BUG: &str = "";

fn act(key: &str) {
    let key = key.to_string();
    let run = move || {
        with_app(|a| dispatch(a, &key));
    };
    run();
}

fn switch_lang(a: &mut App, to: &str) {
    if to == lang::code() {
        return;
    }
    let mut s = store::settings();
    s.lang = to.into();
    store::save_settings(&s);
    lang::select(to);
    meta_tabs::forget();
    champ_tabs::forget();
    collection::forget();
    ov_extra::forget();
    a.news = None;
    a.news_asked = false;
    a.tft.data = None;
    a.valo.things = None;
    a.data().set_en(lang::en());
    a.data().set_toast_show(false);
    page_misc::render_games(a);
    onboard::render(a);
    overlay::bump();
    a.reload();
    let (now, valo) = (lang::en(), a.valo.d.is_some());
    spawn(async move {
        let dd = lol::ddragon().await.ok();
        let vd = if valo { valo_api::vdata().await.ok() } else { None };
        on_ui(move |a| {
            if lang::en() != now {
                return;
            }
            a.d = dd.or(a.d.take());
            a.valo.d = vd.or(a.valo.d.take());
            a.reload();
        });
    });
}

pub fn dispatch_pub(a: &mut App, key: &str) {
    dispatch(a, key);
}

fn dispatch(a: &mut App, key: &str) {
    let (newtab, middle) = {
        let g = a.ui.global::<Act>();
        (g.get_newtab(), g.get_middle())
    };
    if let Some(r) = key.strip_prefix("go:").filter(|r| newtab && tabs::openable(r)) {
        tabs::open_new(a, r);
        return;
    }
    if middle && !key.starts_with("search-pick:") && !key.starts_with("search-fav:") {
        return;
    }
    if let Some(k) = key.strip_prefix("go:#") {
        dispatch(a, k);
        return;
    }
    if let Some(r) = key.strip_prefix("go:") {
        if (r == "profil" || r == "accueil") && a.game != "lol" {
            a.switch_game("lol");
        }
        a.go(r);
        return;
    }
    if let Some(r) = key.strip_prefix("try:") {
        let page = r.split('/').next().unwrap_or_default();
        if let Some(g) = owner_of(page).filter(|_| page != "reglages") {
            a.switch_game(&g);
        }
        a.go(r);
        return;
    }
    if let Some(g) = key.strip_prefix("game:") {
        a.switch_game(g);
        return;
    }
    match key {
        "kbd" => a.ui.global::<Motion>().set_keyboard(true),
        "back" => {
            if a.at > 0 {
                a.at -= 1;
                a.after_nav();
            }
        }
        "fwd" => {
            if a.at + 1 < a.stack.len() {
                a.at += 1;
                a.after_nav();
            }
        }
        "drag" => {
            a.ui.window().with_winit_window(|w: &winit::window::Window| {
                let _ = w.drag_window();
            });
        }
        "win-min" => a.ui.window().set_minimized(true),
        "win-max" => {
            let m = !a.ui.window().is_maximized();
            a.ui.window().set_maximized(m);
            a.data().set_maximized(m);
        }
        "win-close" => {
            keep_window(a);
            if store::settings().close_to_tray && !offscreen() {
                tray::hide_window(a);
            } else {
                let _ = slint::quit_event_loop();
            }
        }
        "go-live" => {
            let r = if a.game == "valo" { "v-partie" } else { "partie" };
            a.go(r);
        }
        "toast-close" => a.data().set_toast_show(false),
        "link:info" => a.go("nouveautes"),
        "link:discord" | "link:x" | "link:bug" => {
            let (name, url) = match key {
                "link:discord" => (tr!("le Discord", "the Discord"), LINK_DISCORD),
                "link:x" => (tr!("le compte X", "the X account"), LINK_X),
                _ => (tr!("le formulaire de bug", "the bug report form"), LINK_BUG),
            };
            if std::env::var("KAIRO_READONLY").is_ok() {
                a.toast(tf!("Mode lecture seule : {name} ne s'ouvre pas", "Read-only mode: {name} won't open"));
            } else if url.is_empty() {
                a.toast(tf!("Le lien vers {name} arrive bientôt", "The link to {name} is coming soon"));
            } else if let Err(e) = net::open_url(url) {
                a.toast(tf!("Impossible d'ouvrir {name} : {e}", "Can't open {name}: {e}"));
            }
        }
        "retry" => {
            public::forget();
            a.reload();
        }
        "lang" => switch_lang(a, if lang::en() { "fr" } else { "en" }),
        "setlang:fr" | "setlang:en" => switch_lang(a, &key[8..]),
        _ => {
            if let Some(dir) = key.strip_prefix("resize:") {
                use winit::window::ResizeDirection as R;
                let d = match dir {
                    "w" => R::West,
                    "e" => R::East,
                    "s" => R::South,
                    "n" => R::North,
                    "se" => R::SouthEast,
                    _ => R::SouthWest,
                };
                a.ui.window().with_winit_window(|w: &winit::window::Window| {
                    let _ = w.drag_resize_window(d);
                });
                return;
            }
            if suivi::action(a, key) {
                page_misc::rerender_current(a);
                analyses::render(a);
                page_matchups::refresh(a);
                return;
            }
            let _ = duo::action(a, key) || telephone::action(a, key) || lineups::action(a, key) || achats::action(a, key) || imprimer::action(a, key) || comptes::action(a, key) || tft_kit::odds_action(a, key) || tft_trios::action(a, key) || tft_liste::action(a, key) || tft_plateau::action(a, key) || saison::action(a, key) || fiches::action(a, key) || echiquier::action(a, key) || revue::action(a, key) || problemes::action(a, key) || page_jeux::wish_action(a, key) || rocket::action(a, key) || tabs::action(a, key) || video::action(a, key) || replay::action(a, key) || bande::action(a, key) || semaine::action(a, key) || amis::action(a, key) || defis::action(a, key) || matchs::action(a, key) || ranger::action(a, key) || welcome::action(a, key) || discord::action(a, key) || favs::action(a, key) || analyses::action(a, key) || clips::action(a, key) || collection::action(a, key) || wrapped::action(a, key) || onboard::action(a, key) || page_misc::action(a, key) || page_profile::action(a, key) || mes_builds::action(a, key) || page_builds::action(a, key) || live_draft::action(a, key) || page_valo::action(a, key) || valo_meta::action(a, key) || valo_compte::action(a, key) || sensi::action(a, key) || update::action(a, key) || jeux_stats::action(a, key) || cod_stats::action(a, key) || cod::action(a, key) || page_jeux::action(a, key);
        }
    }
}

const CALM: Duration = Duration::from_secs(20);
const LOADING: u32 = 125;

thread_local! {
    static TOUCHED: std::cell::Cell<std::time::Instant> = std::cell::Cell::new(std::time::Instant::now());
    static AWAY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REV: slint::Timer = slint::Timer::default();
    static WANTED: std::cell::Cell<u32> = const { std::cell::Cell::new(LOADING) };
}

fn lively(focused: bool, seen: bool, playing: bool, still: Duration) -> bool {
    focused && seen && !playing && still < CALM
}

fn breathe(a: &App) {
    let w = a.ui.window();
    let focused = w.with_winit_window(|x: &winit::window::Window| x.has_focus()).unwrap_or(false);
    let playing = matches!(a.phase.as_deref(), Some("GameStart" | "InProgress" | "Reconnect")) || a.vph.as_deref() == Some("INGAME") || jeu_lance::PLAYING.load(Ordering::SeqCst);
    let awake = lively(focused, w.is_visible() && !w.is_minimized(), playing, TOUCHED.get().elapsed());
    if a.ui.global::<Motion>().get_awake() && !awake {
        std::thread::spawn(tray::free_heap);
    }
    a.ui.global::<Motion>().set_awake(awake);
    let away = !focused && (playing || w.is_minimized());
    if away && !AWAY.replace(away) {
        if w.is_minimized() || !w.is_visible() {
            images::trim_away();
        }
        tray::rest();
    } else {
        AWAY.set(away);
    }
}

pub fn load_img(url: &str) -> slint::Image {
    if WANTED.replace(LOADING) == 0 {
        REV.with(|t| t.set_interval(Duration::from_millis(80)));
    }
    images::img(url)
}

fn watch_images() {
    let tick = || {
        if images::take_dirty() {
            with_app(|a| {
                let api = a.ui.global::<Api>();
                api.set_rev(api.get_rev() + 1);
                overlay::bump();
            });
        }
        let left = WANTED.get();
        if left == 1 {
            REV.with(|t| t.set_interval(Duration::from_secs(1)));
        }
        WANTED.set(left.saturating_sub(1));
    };
    REV.with(|t| t.start(slint::TimerMode::Repeated, Duration::from_millis(80), tick));
}

fn poll_lcu() {
    spawn(async {
        let mut real = false;
        loop {
            let p = net::get("/lol-gameflow/v1/gameflow-phase").await.ok().map(|v| v.as_str().unwrap_or_default().to_string());
            let phase = p.clone();
            on_ui(move |a| {
                page_builds::on_phase(a, phase);
                breathe(a);
            });
            let back = p.is_some() && !real && net::lcu("GET", "/lol-summoner/v1/current-summoner", None).await.is_ok();
            real = p.is_some() && (real || back);
            if back || with_self_missing().await {
                if let Ok(s) = lol::me().await {
                    if back {
                        public::remember("lol", &s.game_name, &s.tag_line);
                        spawn(collection::refresh());
                        lol::keep_after(vec![15]);
                        if let Ok(dd) = lol::ddragon().await {
                            on_ui(move |a| a.d = Some(dd));
                        }
                    }
                    on_ui(move |a| {
                        let new = a.self_.as_ref().map(|x| &x.puuid) != Some(&s.puuid);
                        let changed = new && a.self_.is_some();
                        if changed {
                            a.toast(tf!("Compte League : {}#{}", "League account: {}#{}", s.game_name, s.tag_line));
                        }
                        a.self_ = Some(s);
                        if changed || (new && ["profil", "accueil", "analyses", "t-profil", "collection"].contains(&a.page().as_str())) {
                            a.reload();
                        } else {
                            a.refresh_view();
                        }
                        onboard::render(a);
                        welcome::refresh(a);
                    });
                }
            }
            tokio::time::sleep(Duration::from_secs(if p.is_some() { 2 } else { 4 })).await;
        }
    });
}

async fn with_self_missing() -> bool {
    let (tx, rx) = tokio::sync::oneshot::channel();
    on_ui(move |a| {
        let _ = tx.send(a.self_.is_none());
    });
    rx.await.unwrap_or(false)
}

fn stay_open() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsIconic, ShowWindowAsync, SW_SHOWNOACTIVATE};
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> i32 {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == std::process::id() && IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
        1
    }
    std::thread::spawn(|| loop {
        unsafe { EnumWindows(Some(each), 0) };
        std::thread::sleep(Duration::from_millis(200));
    });
}

fn ctrl_held() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    (unsafe { GetAsyncKeyState(VK_CONTROL as i32) }) < 0
}

pub fn offscreen() -> bool {
    std::env::var("KAIRO_OFFSCREEN").is_ok()
}

fn keep_window(a: &App) {
    let w = a.ui.window();
    if offscreen() || !w.is_visible() || w.is_minimized() {
        return;
    }
    let old = store::load::<Place>("rw-window");
    let (p, s) = (w.position(), w.size());
    let new = match (w.is_maximized(), old) {
        (true, Some(o)) => (o.0, o.1, o.2, o.3, true),
        (max, _) => (p.x, p.y, s.width, s.height, max),
    };
    if old != Some(new) {
        store::save("rw-window", &new);
    }
}

type Place = (i32, i32, u32, u32, bool);

fn on_screen(p: &Place) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};
    let mid = p.0 + p.2 as i32 / 2;
    let bar = RECT { left: mid - 50, top: p.1 + 10, right: mid + 50, bottom: p.1 + 40 };
    p.2 >= 600 && p.3 >= 400 && !unsafe { MonitorFromRect(&bar, MONITOR_DEFAULTTONULL) }.is_null()
}

fn reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut on: i32 = 1;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0);
    }
    on == 0
}

fn install_img(ui: &AppWindow) {
    ui.global::<Api>().on_img(|url, _| load_img(&url));
    ui.global::<Act>().on_act(|k| act(&k));
}

fn main() {
    bench::step("debut");
    let init_cfg = store::settings();
    if init_cfg.soft_render && std::env::var_os("SLINT_BACKEND").is_none() {
        std::env::set_var("SLINT_BACKEND", "winit-software");
    }
    lang::set(&init_cfg.lang);
    if mcp::child() || riot_web::child() || video::child() || gpu::restarted() {
        return;
    }
    secours::watch();
    secours::check();
    if std::env::var_os("SLINT_BACKEND").is_none() {
        gpu::warm();
    }
    RT.set(tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build().unwrap()).ok();
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attrs| {
            if OVERLAY_NEXT.load(Ordering::SeqCst) || offscreen() {
                use winit::platform::windows::WindowAttributesExtWindows;
                attrs.with_skip_taskbar(true).with_active(false).with_window_level(winit::window::WindowLevel::AlwaysOnTop).with_transparent(true).with_decorations(false)
            } else {
                attrs
            }
        })
        .select()
        .unwrap();
    bench::step("moteur");
    let ui = AppWindow::new().unwrap();
    bench::step("fenetre");
    install_img(&ui);
    let saved = store::settings();
    lang::select(&saved.lang);
    ui.global::<Data>().set_en(lang::en());
    if saved.ov_rev < store::Settings::default().ov_rev {
        store::save_settings(&store::lean(saved));
    }
    bench::step("reglages");
    apply_look(&ui);
    bench::step("apparence");
    let game = store::get("rw-game").filter(|g| g == "valo" || g == "tft" || page_jeux::home(g).is_some()).unwrap_or_else(|| "lol".to_string());
    ui.global::<Theme>().set_game(ss(&game));
    ui.global::<Data>().set_game(ss(&game));
    let home = match game.as_str() {
        "valo" => "v-accueil",
        g => page_jeux::home(g).unwrap_or("accueil"),
    };
    let first = store::get(&format!("rw-route-{game}")).map(|r| normalize_route(&r)).filter(|r| !r.is_empty()).unwrap_or_else(|| home.to_string());
    let script = std::env::var("KAIRO_SCRIPT").map(|s| s.split(';').map(String::from).collect()).unwrap_or_default();
    let (tabs, tab) = tabs::saved(&first);
    let app = App {
        ov_tab: String::new(),
        ui: ui.clone_strong(),
        stack: vec![first.clone()],
        at: 0,
        game,
        phase: None,
        self_: None,
        d: None,
        vself: None,
        vph: None,
        vopen: false,
        key: String::new(),
        gen: 0,
        imported: 0,
        toast_timer: slint::Timer::default(),
        search: Default::default(),
        profile: Default::default(),
        an: Default::default(),
        news: None,
        news_asked: false,
        match_: Default::default(),
        tier: Default::default(),
        champs: Default::default(),
        builds: Default::default(),
        live: Default::default(),
        draft: Default::default(),
        settings: Default::default(),
        tft: Default::default(),
        picker: Default::default(),
        update: Default::default(),
        jeux: Default::default(),
        gs: Default::default(),
        valo: Default::default(),
        compte: Default::default(),
        script,
        here: None,
        tabs,
        tab,
        closed: vec![],
        scroll: Default::default(),
        sensi_drop: None,
        sensi_auto: Default::default(),
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    let dd_ui = ui.as_weak();
    spawn(async move {
        if let Ok(dd) = lol::ddragon().await {
            let _ = dd_ui;
            on_ui(move |a| {
                a.d = Some(dd);
                a.render_shell();
                page_misc::rerender_current(a);
            });
        }
    });
    with_app(|a| {
        bench::step("app");
        page_misc::render_games(a);
        bench::step("jeux");
        a.refresh_view();
        bench::step("vue");
        update::after_update(a);
        onboard::start(a, false);
        welcome::enter(a);
        meta_tabs::prepare(&a.game);
    });
    bench::step("pages");
    poll_lcu();
    page_valo::poll();
    jeu_lance::start();
    jeux_stats::daily();
    page_jeux::watch_wishes();
    overlay::start();
    ov_extra::watch_keys();
    if !offscreen() {
        hotkey::start();
        std::thread::spawn(cs2::listen);
        std::thread::spawn(rocket::listen);
    }
    update::start();
    discord::start();
    if !offscreen() {
        spawn(async {
            tokio::time::sleep(Duration::from_secs(3)).await;
            patch::remember().await;
            let _ = tokio::task::spawn_blocking(images::prune_disk_cache).await;
            tray::free_heap();
        });
    }
    watch_images();
    let hooked = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(50), move || {
        let Some(ui) = hooked.upgrade() else { return };
        ui.window().on_winit_window_event(|_w, e| {
            use winit::event::{ElementState, MouseButton, WindowEvent};
            if offscreen() && matches!(e, WindowEvent::Resized(s) if s.height < 200) {
                return slint::winit_030::EventResult::PreventDefault;
            }
            if matches!(e, WindowEvent::CursorMoved { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::KeyboardInput { .. } | WindowEvent::Focused(true)) {
                TOUCHED.set(std::time::Instant::now());
                with_app(|a| {
                    if !a.ui.global::<Motion>().get_awake() {
                        breathe(a);
                    }
                });
            }
            match e {
                WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => {
                    with_app(|a| a.ui.global::<Motion>().set_keyboard(false));
                    if *button == MouseButton::Back {
                        slint::Timer::single_shot(Duration::ZERO, || {
                            with_app(|a| dispatch(a, "back"));
                        });
                    }
                    if *button == MouseButton::Forward {
                        slint::Timer::single_shot(Duration::ZERO, || {
                            with_app(|a| dispatch(a, "fwd"));
                        });
                    }
                }
                WindowEvent::MouseWheel { delta, .. } if ctrl_held() => {
                    let up = match delta {
                        winit::event::MouseScrollDelta::LineDelta(_, y) => *y > 0.0,
                        winit::event::MouseScrollDelta::PixelDelta(p) => p.y > 0.0,
                    };
                    slint::Timer::single_shot(Duration::ZERO, move || {
                        with_app(|a| dispatch(a, if up { "zoom:1" } else { "zoom:-1" }));
                    });
                    return slint::winit_030::EventResult::PreventDefault;
                }
                WindowEvent::ScaleFactorChanged { .. } => {
                    slint::Timer::single_shot(Duration::ZERO, || {
                        with_app(|a| apply_look(&a.ui));
                    });
                }
                WindowEvent::Focused(f) => {
                    with_app(|a| {
                        breathe(a);
                        if !*f {
                            keep_window(a);
                        }
                    });
                }
                WindowEvent::Resized(_) => {
                    slint::Timer::single_shot(Duration::ZERO, || {
                        with_app(|a| rescale(&a.ui));
                    });
                    with_app(|a| {
                        let m = a.ui.window().is_maximized();
                        a.data().set_maximized(m);
                        images::widen(a.ui.window().size().width);
                        breathe(a);
                    });
                }
                _ => {}
            }
            slint::winit_030::EventResult::Propagate
        });
        ui.window().with_winit_window(|w: &winit::window::Window| {
            use winit::platform::windows::WindowExtWindows;
            w.set_undecorated_shadow(true);
        });
        apply_look(&ui);
        with_app(|a| breathe(a));
    });
    page_misc::start_script();
    if let Some(h) = std::env::var("KAIRO_H").ok().and_then(|h| h.parse::<f32>().ok()) {
        ui.window().set_size(slint::LogicalSize::new(1360.0, h));
    }
    if offscreen() {
        ui.window().set_position(slint::PhysicalPosition::new(-20000, -20000));
        stay_open();
    }
    if let Some(p) = store::load::<Place>("rw-window").filter(|p| !offscreen() && on_screen(p)) {
        ui.window().set_position(slint::PhysicalPosition::new(p.0, p.1));
        ui.window().set_size(slint::PhysicalSize::new(p.2, p.3));
        ui.window().set_maximized(p.4);
    }
    ui.show().unwrap();
    bench::step("affichage");
    #[cfg(feature = "e2e")]
    bench::start(&ui);
    #[cfg(feature = "e2e")]
    e2e::start(&ui, "KAIRO", std::rc::Rc::new(|ui: &AppWindow, name: &str| {
        if let (Ok(dir), true) = (std::env::var("KAIRO_E2E_SNAP"), name.starts_with("jeu-")) {
            return overlay::snapshot_overlay(&format!("{dir}/{name}.png"));
        }
        if let (Ok(dir), true) = (std::env::var("KAIRO_E2E_SNAP"), name.starts_with("icone-")) {
            return tray::snapshot(&format!("{dir}/{name}.png"));
        }
        if let (Ok(dir), Ok(shot)) = (std::env::var("KAIRO_E2E_SNAP"), ui.window().take_snapshot()) {
            let _ = image::save_buffer(format!("{dir}/{name}.png"), shot.as_bytes(), shot.width(), shot.height(), image::ColorType::Rgba8);
        }
    }));
    if !offscreen() {
        tray::start();
    }
    slint::Timer::single_shot(Duration::from_secs(8), secours::started);
    slint::run_event_loop_until_quit().unwrap();
    secours::started();
    tray::close();
    store::flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_grow_in_place() {
        let list = |m: &ModelRc<i32>| m.iter().collect::<Vec<_>>();
        let first = ms(vec![1, 2, 3, 4, 5]);
        for (want, kept) in [(vec![1, 2, 9, 3, 4, 5], true), (vec![1, 2, 3, 4, 5], true), (vec![1, 2, 8, 7, 4, 5], true), (vec![1, 5], true), (vec![1, 6, 5, 5], true), (vec![], false), (vec![7, 8], false)] {
            let next = refill(first.clone(), want.clone());
            assert_eq!((list(&next), next == first), (want, kept));
        }
        assert_eq!(list(&refill(ms(vec![1, 2, 3, 4, 5]), vec![9; 12])), vec![9; 12]);
    }

    #[test]
    fn small_windows_shrink_the_content() {
        assert_eq!((fit(1360.0), fit(1240.0), fit(0.0)), (1.0, 1.0, 1.0));
        assert!((1240.0..1300.0).contains(&(1000.0 / fit(1000.0))) && fit(300.0) == 0.78);
    }

    #[test]
    fn window_place_needs_a_screen() {
        assert!(!on_screen(&(-90000, -90000, 1360, 800, false)));
        assert!(!on_screen(&(100, 100, 50, 50, false)));
    }

    #[test]
    fn snow_rests() {
        let (now, late) = (Duration::ZERO, CALM);
        assert!(lively(true, true, false, now));
        assert!(!lively(false, true, false, now) && !lively(true, false, false, now) && !lively(true, true, true, now) && !lively(true, true, false, late));
    }

    #[test]
    fn old_routes() {
        assert_eq!(normalize_route(r#"{"page":"profil"}"#), "profil");
        assert_eq!(normalize_route(r#"{"page":"profil","puuid":"x"}"#), "profil/x");
        assert_eq!(normalize_route(r#"{"page":"match","gameId":12,"puuid":"x"}"#), "match/12/x");
        assert_eq!(normalize_route(r#"{"page":"champion","champ":7,"role":"mid"}"#), "champion/7/mid");
        assert_eq!(normalize_route(r#"{"page":"v-match","id":"a","puuid":"b"}"#), "v-match/a/b");
        assert_eq!(normalize_route("tierlist"), "tierlist");
        assert_eq!((skin("dark"), skin("sakura"), skin("inconnu")), (0, 5, 0));
    }
}
