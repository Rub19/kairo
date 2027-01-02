use crate::lang::Tr;
use crate::net::valo;
use crate::page_profile::{col, copy_text, iconed, lp_data, row, score_view, spark, toned, txt, LpPt};
use crate::store::settings;
use crate::text::*;
use crate::valo_api::*;
use crate::{good, ms, on_ui, opt, spawn, ss, stat, App};
use crate::{HomeData, HomeMetric, Opt, Perf, PlayerChip, RankRow, VDayAgent, VDayHead, VDot, VGearItem, VHalf, VKillV, VLiveData, VLiveGear, VLiveHalf, VLiveRow, VLiveTeam, VMatchData, VParty, VProfileData, VRoundBtn, VRowV, VTri, VWeapon};
use serde_json::Value;
use slint::{Model, ModelRc, VecModel};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

const PAGE: usize = 20;
const FILTERS: [(&str, Tr); 6] = [("", Tr("Toutes", "All")), ("competitive", Tr("Compétition", "Competitive")), ("unrated", Tr("Non classé", "Unrated")), ("swiftplay", Tr("Vélocité", "Swiftplay")), ("deathmatch", Tr("Combat à mort", "Deathmatch")), ("premier", Tr("Premier", "Premier"))];

#[derive(Default)]
pub struct ValoState {
    pub ticks: u32,
    pub pre: bool,
    pub d: Option<Arc<VD>>,
    pub names: HashMap<String, VName>,
    pub asked: HashSet<String>,
    pub who: String,
    pub name: Option<VName>,
    pub rank: Option<VRank>,
    pub rr: HashMap<String, VRR>,
    pub queue: String,
    pub act: String,
    pub ids: Option<Vec<String>>,
    pub more: String,
    pub by_id: HashMap<String, Arc<VMatch>>,
    pub failed: HashSet<String>,
    pub wait: bool,
    pub tab: String,
    pub err: String,
    pub rows: Option<Rc<VecModel<VRowV>>>,
    pub m: Option<Arc<VMatch>>,
    pub m_puuid: String,
    pub round: Option<usize>,
    pub mtab: String,
    pub dots: String,
    pub aim: String,
    pub aim_done: String,
    pub meta: crate::valo_meta::MetaState,
    pub live: Option<LiveGame>,
    pub ranks: HashMap<String, VRank>,
    pub forms: HashMap<String, Vec<i64>>,
    pub parties: HashMap<String, String>,
    pub guess: HashMap<String, String>,
    pub guess_key: String,
    pub recent: HashMap<String, crate::valo_direct::Recent>,
    pub seen: (i64, i64),
    pub log: Vec<i32>,
    pub log_id: String,
    pub gear: Option<String>,
    pub things: Option<Arc<Things>>,
    pub sending: bool,
    pub tick: u32,
    pub last: String,
}

#[derive(Clone, Default)]
pub struct LiveGame {
    pub id: String,
    pub map: String,
    pub queue: String,
    pub players: Vec<LiveP>,
    pub score: Option<(i64, i64)>,
    pub gear: HashMap<String, LiveGear>,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LiveGear {
    pub arms: HashMap<String, (String, String, String)>,
    pub sprays: Vec<String>,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LiveP {
    pub puuid: String,
    pub agent: String,
    pub team: String,
    pub incognito: bool,
    pub level: i64,
    pub locked: Option<bool>,
    pub card: String,
    pub title: String,
}

pub fn demo_live(d: Option<&VD>) -> VLiveData {
    let mut agents: Vec<_> = d.map(|d| d.agents.values().collect()).unwrap_or_default();
    agents.sort_by(|a, b| a.name.cmp(&b.name));
    let names = [("Brume", 14, 54, 2), (tr!("Toi", "You"), 15, 58, 3), ("Novembre", 13, 47, 1), ("Sable", 16, 51, 2), ("Azur", 12, 44, 0), ("Kestrel", 15, 49, 1), ("Mirage", 17, 61, 3), ("Corvus", 14, 52, 2), ("Pixel", 13, 46, 1), ("Lierre", 15, 50, 2)];
    let row = |i: usize| {
        let (name, tier, wr, wins) = names[i];
        let ag = agents.get(i * 2 % agents.len().max(1));
        let t = d.and_then(|d| d.tiers.get(&tier));
        VLiveRow {
            me: i == 1,
            face: ss(ag.map(|x| x.icon.clone()).unwrap_or_default()),
            name: ss(name),
            sub: ss(ag.map(|x| x.name.clone()).unwrap_or_default()),
            level: ss(tf!("niv. {}", "lv. {}", 40 + i * 23)),
            loaded: true,
            rank_icon: ss(t.map(|x| x.icon.clone()).unwrap_or_default()),
            rank: ss(t.map(|x| x.name.clone()).unwrap_or_default()),
            rank_color: t.map(|t| hex_color(&t.color)).unwrap_or(crate::lol::plain_color()),
            peak: ss(d.and_then(|d| d.tiers.get(&(tier + 2))).map(|t| format!("Max {}", t.name)).unwrap_or_default()),
            wr: ss(pct0(wr as f64 / 100.0)),
            wr_tone: good(wr >= 50),
            form: ms((0..5).map(|k| if k < wins + 1 { 1 } else { -1 }).collect::<Vec<i32>>()),
            ..Default::default()
        }
    };
    let team = |title: &str, mine: bool, from: usize| VLiveTeam { title: ss(title), mine, avg: ss(d.and_then(|d| d.tiers.get(&14)).map(|t| t.name.clone()).unwrap_or_default()), rows: ms((from..from + 5).map(row).collect::<Vec<_>>()), ..Default::default() };
    VLiveData { side: ss(tr!("Tu commences en défense", "You start on defense")), side_tone: 2, map: ss("Ascent"), queue: ss(tr!("Compétition", "Competitive")), score: ss("0 – 0"), teams: ms(vec![team(tr!("Ton équipe", "Your team"), true, 0), team(tr!("Adversaires", "Enemies"), false, 5)]), ..Default::default() }
}

pub fn vdata_ready(a: &mut App, then: fn(&mut App)) {
    let gen = a.gen;
    spawn(async move {
        match vdata().await {
            Ok(d) => on_ui(move |a| {
                a.valo.d = Some(d);
                if a.gen == gen {
                    then(a);
                }
            }),
            Err(e) => on_ui(move |a| {
                if a.gen == gen {
                    a.valo.err = e;
                    then(a);
                }
            }),
        }
    });
}

pub fn poll() {
    spawn(async {
        loop {
            let game = {
                let (tx, rx) = tokio::sync::oneshot::channel();
                on_ui(move |a| {
                    let _ = tx.send(a.game.clone());
                });
                rx.await.unwrap_or_default()
            };
            let running = game != "valo" && tokio::task::spawn_blocking(|| crate::net::process_running("VALORANT-Win64-Shipping.exe")).await.unwrap_or(false);
            if game != "valo" && !running {
                on_ui(|a| {
                    if a.vopen || a.vph.is_some() {
                        a.vopen = false;
                        a.vph = None;
                        crate::hotkey::in_valo(false);
                        a.valo.live = None;
                        crate::telephone::on_valo(None, &[]);
                    }
                });
            }
            let follow = settings().ov_valo || settings().discord_rpc || crate::telephone::on();
            if game == "valo" || (follow && running) {
                let s = valo("session", "GET", "", None).await.ok();
                let puuid = s.as_ref().and_then(|v| v["puuid"].as_str().map(String::from)).filter(|x| !x.is_empty());
                let seen = match &puuid {
                    Some(_) => valo("local", "GET", "/chat/v4/presences", None).await.unwrap_or(Value::Null),
                    None => Value::Null,
                };
                let here = crate::net::valo_here().await;
                if let Some(h) = &here {
                    let known = crate::riot_web::known(h).filter(|x| !x.name.is_empty());
                    if known.is_none() {
                        if let Some(n) = crate::riot_web::as_account(h.clone(), v_names(std::slice::from_ref(h))).await.ok().and_then(|l| l.into_iter().next()) {
                            crate::riot_web::note_seen(crate::riot_web::Account { puuid: h.clone(), name: n.game_name, tag: n.tag_line, region: s.as_ref().and_then(|v| v["region"].as_str()).unwrap_or_default().into(), dir: String::new() });
                        }
                    } else if let Some(x) = known {
                        crate::riot_web::note_seen(x);
                    }
                }
                let on = here.or(puuid.clone());
                let presence = on.as_ref().map(|p| phase_of(&seen, p));
                let score = on.as_ref().and_then(|p| round_score(&seen, p));
                on_ui(move |a| {
                    let old = a.valo_phase();
                    let found = a.vself != puuid && puuid.is_some();
                    if found {
                        a.compte = Default::default();
                        crate::valo_api::forget();
                    }
                    let opened = !a.vopen && presence.as_ref().is_some_and(|x| x.0);
                    if let (true, Some(p)) = (opened || found, puuid.clone()) {
                        on_open(p);
                    }
                    a.vself = puuid;
                    a.vopen = presence.as_ref().is_some_and(|x| x.0);
                    a.vph = presence.map(|x| x.1);
                    crate::hotkey::in_valo(a.vph.as_deref() == Some("INGAME"));
                    if matches!(a.vph.as_deref(), Some("PREGAME" | "INGAME")) {
                        crate::welcome::close(a);
                    }
                    if a.vph.as_deref() == Some("PREGAME") && old.as_deref() != Some("PREGAME") {
                        crate::notify::send("VALORANT", tr!("Sélection des agents commencée", "Agent select started"));
                        if settings().auto_open_live && a.game == "valo" {
                            a.go("v-partie");
                        }
                    }
                    let changed = old != a.vph;
                    if changed && old.as_deref() == Some("INGAME") {
                        crate::valo_api::forget();
                        a.valo.ranks.clear();
                        a.valo.forms.clear();
                        a.valo.recent.clear();
                        reload_later(a.route());
                        if let Some(p) = a.vself.clone() {
                            keep_after_game(p);
                        }
                    }
                    if changed && a.vph.as_deref() == Some("INGAME") {
                        a.valo.last.clear();
                    }
                    if found && ["v-accueil", "v-profil", "v-collection", "v-boutique", "v-equipement", "v-groupe", "v-missions", "v-passe", "v-objectifs"].contains(&a.route().as_str()) {
                        a.reload();
                    } else if a.game == "valo" {
                        a.refresh_view();
                    }
                    if changed && old.as_deref() == Some("INGAME") && a.vph.as_deref() == Some("MENUS") && a.game == "valo" && settings().auto_open_recap {
                        recap(a);
                    }
                    a.valo.ticks = a.valo.ticks.wrapping_add(1);
                    let busy = matches!(a.vph.as_deref(), Some("PREGAME" | "INGAME"));
                    let due = busy && follow && a.page() != "v-partie" && (a.vph.as_deref() == Some("PREGAME") || a.valo.ticks % 5 == 0);
                    let lost = a.vph.as_deref() == Some("INGAME") && a.valo.last.is_empty();
                    if changed || due || lost {
                        match a.valo.d.is_some() {
                            true => load_live(a),
                            false => vdata_ready(a, load_live),
                        }
                    }
                    if let Some(now) = score.filter(|_| a.vph.as_deref() == Some("INGAME")) {
                        note_score(&mut a.valo.seen, &mut a.valo.log, now);
                        if a.valo.live.as_ref().is_some_and(|g| g.score != Some(now)) {
                            if let Some(g) = a.valo.live.as_mut() {
                                g.score = Some(now);
                            }
                            render_live(a);
                        }
                    }
                });
            }
            tokio::time::sleep(Duration::from_secs(if settings().light_in_game && crate::jeu_lance::PLAYING.load(std::sync::atomic::Ordering::SeqCst) { 10 } else if settings().low_power { 6 } else if game == "valo" || running { 3 } else { 6 })).await;
        }
    });
}

fn reload_later(from: String) {
    if !["v-accueil", "v-profil"].contains(&from.as_str()) {
        return;
    }
    spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        crate::valo_api::forget();
        on_ui(move |a| {
            if a.route() == from {
                a.reload();
            }
        });
    });
}

fn recap(a: &mut App) {
    let (Some(me), from, id) = (a.vself.clone(), a.route(), a.valo.last.clone()) else { return };
    if id.is_empty() {
        return;
    }
    spawn(async move {
        for _ in 0..6 {
            tokio::time::sleep(Duration::from_secs(6)).await;
            if v_history(&me, 3, "", 0).await.is_ok_and(|l| l.contains(&id)) {
                on_ui(move |a| {
                    if a.game == "valo" && a.route() == from {
                        a.go(&format!("v-match/{id}/{me}"));
                    }
                });
                return;
            }
        }
    });
}

async fn keep_games(puuid: &str) {
    let _ = tokio::join!(crate::valo_api::try_rank(puuid), v_rr_updates(puuid));
    for id in v_history(puuid, PAGE, "", 0).await.unwrap_or_default() {
        let _ = v_match(&id).await;
    }
}

fn keep_after_game(puuid: String) {
    spawn(async move {
        for secs in [20, 60] {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            crate::valo_api::forget();
            keep_games(&puuid).await;
        }
    });
}

fn on_open(puuid: String) {
    spawn(async move {
        crate::valo_api::forget();
        if let Some(n) = v_names(std::slice::from_ref(&puuid)).await.ok().and_then(|l| l.into_iter().next()) {
            crate::public::remember_valo(&puuid, &n.game_name, &n.tag_line);
        }
        let _ = crate::valo_api::v_owned(&puuid).await;
        keep_games(&puuid).await;
        on_ui(|a| {
            if ["v-accueil", "v-profil", "v-collection", "v-boutique", "v-equipement", "v-groupe", "v-missions", "v-passe", "v-objectifs"].contains(&a.route().as_str()) {
                a.reload();
            }
        });
    });
}

impl App {
    fn valo_phase(&self) -> Option<String> {
        self.vph.clone()
    }
}

fn name_of(a: &App, subject: &str, p_name: &str, p_tag: &str) -> (String, String) {
    let n = a.valo.names.get(subject);
    let cached = || crate::public::valo_cached_name(subject);
    let name = if !p_name.is_empty() {
        p_name.to_string()
    } else if let Some(x) = n.filter(|x| !x.game_name.is_empty()) {
        x.game_name.clone()
    } else if let Some((cn, _)) = cached() {
        cn
    } else {
        String::new()
    };
    let tag = if !p_tag.is_empty() {
        p_tag.to_string()
    } else if let Some(x) = n.filter(|x| !x.tag_line.is_empty()) {
        x.tag_line.clone()
    } else if let Some((_, ct)) = cached() {
        ct
    } else {
        String::new()
    };
    (name, tag)
}

fn hidden_label(agent: &str) -> String {
    if agent.is_empty() {
        tr!("Joueur caché", "Hidden player").into()
    } else {
        tf!("{agent} (joueur caché)", "{agent} (hidden player)")
    }
}

fn use_real_id(a: &mut App) {
    let Some((name, tag)) = a.valo.who.strip_prefix("gg:").and_then(|x| x.rsplit_once('#')) else { return };
    let same = |x: &str, y: &str| x.to_lowercase() == y.to_lowercase();
    let real = a.valo.names.values().find(|n| !n.subject.starts_with("gg:") && same(&n.game_name, name) && same(&n.tag_line, tag)).map(|n| n.subject.clone());
    let route = format!("v-profil/{}", a.valo.who);
    if let Some(id) = real.filter(|_| a.route() == route) {
        let at = a.at;
        a.stack[at] = format!("v-profil/{id}");
        a.reload();
    }
}

fn ask_names(a: &mut App, list: Vec<String>) {
    let wanted: Vec<String> = list.into_iter().filter(|p| !a.valo.names.contains_key(p) && a.valo.asked.insert(p.clone())).collect();
    if wanted.is_empty() {
        return;
    }
    let gen = a.gen;
    spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        if let Ok(names) = v_names(&wanted).await {
            on_ui(move |a| {
                for n in names {
                    if !n.game_name.is_empty() {
                        crate::public::note_valo(&n.subject, &n.game_name, &n.tag_line);
                    }
                    a.valo.names.insert(n.subject.clone(), n);
                }
                match a.page().as_str() {
                    "v-profil" | "v-accueil" => {
                        rebuild_rows(a);
                        render_soon();
                        use_real_id(a);
                    }
                    "v-match" => render_match(a),
                    "v-partie" => render_live(a),
                    _ => {}
                }
            });
        } else {
            let again = wanted.clone();
            on_ui(move |a| {
                for p in &wanted {
                    a.valo.asked.remove(p);
                }
            });
            tokio::time::sleep(Duration::from_secs(5)).await;
            on_ui(move |a| {
                if a.gen == gen {
                    ask_names(a, again);
                }
            });
        }
    });
}

fn pct(x: f64) -> String {
    pct0(x)
}

fn agent_icon(d: &VD, id: &str) -> String {
    d.agents.get(&id.to_lowercase()).map(|x| x.icon.clone()).unwrap_or_default()
}

pub fn open_profile(a: &mut App, puuid: Option<String>) {
    let who = puuid.or(a.vself.clone()).unwrap_or_default();
    let page = a.page();
    let st = &mut a.valo;
    st.who = who.clone();
    st.name = None;
    st.rank = None;
    st.rr.clear();
    st.queue.clear();
    st.act.clear();
    st.ids = None;
    st.more = "idle".into();
    st.by_id.clear();
    st.failed.clear();
    let own = !who.is_empty() && a.vself.as_deref() == Some(who.as_str());
    let st = &mut a.valo;
    st.tab = if own && page == "v-profil" { "apercu" } else { "parties" }.into();
    st.err.clear();
    a.data().set_vprofile(VProfileData { loading: true, ids_loading: true, ..Default::default() });
    vdata_ready(a, |a| render_profile(a, true));
    let gen = a.gen;
    if who.is_empty() {
        spawn(async move {
            let r = valo("session", "GET", "", None).await;
            on_ui(move |a| {
                if a.gen != gen {
                    return;
                }
                match r.map(|v| v["puuid"].as_str().unwrap_or_default().to_string()) {
                    Ok(p) if !p.is_empty() => {
                        a.vself = Some(p);
                        a.reload();
                    }
                    r => {
                        a.valo.err = r.err().unwrap_or_else(|| "VALO_CLOSED".into());
                        render_profile(a, false);
                    }
                }
            });
        });
        return;
    }
    crate::valo_api::forget();
    if own && page == "v-profil" {
        crate::valo_compte::open(a);
    }
    let w = who.clone();
    spawn(async move {
        let names = v_names(std::slice::from_ref(&w)).await.ok();
        let (rank, rr) = tokio::join!(v_rank(&w), v_rr_updates(&w));
        on_ui(move |a| {
            if a.gen == gen {
                a.valo.name = names.and_then(|mut n| if n.is_empty() { None } else { Some(n.remove(0)) });
                if let Some(n) = a.valo.name.clone().filter(|n| !n.game_name.is_empty()) {
                    a.valo.names.insert(n.subject.clone(), n);
                    rebuild_rows(a);
                }
                a.valo.rank = Some(rank);
                a.valo.rr = rr.into_iter().collect();
                render_profile(a, false);
            }
        });
    });
    load_ids(a);
}

fn load_ids(a: &mut App) {
    a.valo.ids = None;
    a.valo.more = "idle".into();
    let (who, queue, gen) = (a.valo.who.clone(), a.valo.queue.clone(), a.gen);
    spawn(async move {
        let r = v_history(&who, PAGE, &queue, 0).await;
        on_ui(move |a| {
            if a.gen != gen || a.valo.queue != queue {
                return;
            }
            match r {
                Ok(list) => {
                    if list.len() < PAGE {
                        a.valo.more = "end".into();
                    }
                    a.valo.ids = Some(list.clone());
                    render_profile(a, true);
                    track(a, list);
                }
                Err(e) => {
                    a.valo.err = e;
                    render_profile(a, false);
                }
            }
        });
    });
}

fn render_soon() {
    thread_local! {
        static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if ASKED.replace(true) {
        return;
    }
    slint::Timer::single_shot(Duration::from_millis(250), || {
        ASKED.set(false);
        crate::with_app(|a| {
            if matches!(a.page().as_str(), "v-profil" | "v-accueil") {
                render_profile(a, false);
            }
        });
    });
}

fn track(a: &mut App, list: Vec<String>) {
    let gen = a.gen;
    a.valo.wait = !list.is_empty();
    if list.is_empty() {
        return;
    }
    spawn(async move {
        let mut jobs = tokio::task::JoinSet::new();
        for id in list {
            jobs.spawn(async move {
                let r = v_match(&id).await;
                (id, r)
            });
        }
        let mut got = vec![];
        let mut due = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match tokio::time::timeout_at(due, jobs.join_next()).await {
                Ok(Some(x)) => got.extend(x.ok()),
                Ok(None) => break,
                Err(_) => {
                    due = tokio::time::Instant::now() + Duration::from_secs(5);
                    if !got.is_empty() {
                        let some = std::mem::take(&mut got);
                        on_ui(move |a| settle(a, gen, some, false));
                    }
                }
            }
        }
        on_ui(move |a| settle(a, gen, got, true));
    });
}

fn settle(a: &mut App, gen: u64, got: Vec<(String, Result<Arc<VMatch>, String>)>, last: bool) {
    if a.gen != gen {
        return;
    }
    a.valo.wait = !last;
    let mut names = vec![];
    for (id, r) in got {
        match r {
            Ok(m) => {
                a.valo.failed.remove(&id);
                names.extend(m.players.iter().filter(|p| p.game_name.is_empty()).map(|p| p.subject.clone()));
                a.valo.by_id.insert(id, m);
            }
            Err(_) => {
                a.valo.failed.insert(id);
            }
        }
    }
    names.sort();
    names.dedup();
    ask_names(a, names);
    rebuild_rows(a);
    render_profile(a, false);
    use_real_id(a);
}

fn in_act(st: &ValoState, m: &VMatch) -> bool {
    st.act.is_empty() || m.match_info.season_id == st.act
}

fn shown(st: &ValoState) -> Vec<String> {
    st.ids.iter().flatten().filter(|id| st.by_id.get(*id).is_none_or(|m| in_act(st, m))).cloned().collect()
}

fn day_heads(st: &ValoState, d: &VD) -> HashMap<String, VDayHead> {
    let mut days: Vec<(String, String, Mine)> = vec![];
    for id in shown(st) {
        let Some(m) = st.by_id.get(&id) else { continue };
        let Some(p) = m.players.iter().find(|p| p.subject == st.who && p.stats.is_some()) else { continue };
        let title = day_title(m.match_info.game_start_millis);
        match days.last_mut() {
            Some(x) if x.0 == title => x.2.push((m, p)),
            _ => days.push((title, id, vec![(m, p)])),
        }
    }
    days.into_iter()
        .map(|(title, id, list)| {
            let t = tally(&list, &st.who);
            let rr: Vec<i64> = list.iter().filter_map(|x| st.rr.get(&x.0.match_info.match_id)).map(|r| r.earned).collect();
            let sum: i64 = rr.iter().sum();
            let head = VDayHead {
                title: ss(title),
                record: ss(t.record()),
                wr: ss(pct(t.rate())),
                tone: good(t.rate() >= 0.5),
                kda: ss(format!("{} KDA", d2((t.k + t.a) / t.d.max(1.0)))),
                hs: ss(format!("{} HS", pct(t.hs / t.g))),
                rr: ss(if rr.is_empty() { String::new() } else { format!("{} RR", signed(sum)) }),
                rr_tone: good(sum >= 0),
                agents: ms(group(&list, &st.who, |_, p| p.character_id.to_lowercase()).into_iter().take(3).map(|(k, x)| VDayAgent { icon: ss(agent_icon(d, &k)), text: ss(x.record()) }).collect()),
            };
            (id, head)
        })
        .collect()
}

fn refresh_heads(a: &App, d: &VD) {
    let Some(m) = &a.valo.rows else { return };
    let mut heads = day_heads(&a.valo, d);
    for i in 0..m.row_count() {
        let Some(mut r) = m.row_data(i) else { continue };
        let h = heads.remove(r.id.as_str()).unwrap_or_default();
        let sig = |h: &VDayHead| (h.title.clone(), h.record.clone(), h.kda.clone(), h.rr.clone());
        if sig(&h) != sig(&r.head) {
            r.head = h;
            m.set_row_data(i, r);
        }
    }
}

fn rebuild_rows(a: &mut App) {
    let Some(d) = a.valo.d.clone() else { return };
    let ids = shown(&a.valo);
    match &a.valo.rows {
        Some(m) if m.row_count() == ids.len() => {
            for (i, id) in ids.iter().enumerate() {
                let head = m.row_data(i).filter(|r| r.id == id.as_str()).map(|r| r.head).unwrap_or_default();
                m.set_row_data(i, VRowV { head, ..v_row(a, id, &d) });
            }
        }
        _ => {
            let model = Rc::new(VecModel::from(ids.iter().map(|id| v_row(a, id, &d)).collect::<Vec<_>>()));
            a.valo.rows = Some(model);
        }
    }
}

fn played_for(ms: f64) -> String {
    let min = (ms / 60_000.0).round() as i64;
    if min >= 60 { format!("{} h {:02}", min / 60, min % 60) } else { format!("{min} min") }
}

fn teamed(x: &VPlayer, me: &VPlayer) -> bool {
    x.subject != me.subject && x.team_id == me.team_id && !x.party_id.is_empty() && x.party_id == me.party_id
}

fn v_row(a: &App, id: &str, d: &VD) -> VRowV {
    let st = &a.valo;
    let who = &st.who;
    let mut out = VRowV { id: ss(id), state: 1, ..Default::default() };
    if st.failed.contains(id) {
        out.state = 2;
        return out;
    }
    let Some(m) = st.by_id.get(id) else { return out };
    let Some(p) = m.players.iter().find(|x| &x.subject == who) else { return VRowV { id: ss(id), state: 3, ..Default::default() } };
    let Some(pst) = &p.stats else { return VRowV { id: ss(id), state: 3, ..Default::default() } };
    let stats = m.stats();
    let s = &stats[who];
    let dm = m.match_info.queue_id == "deathmatch";
    let kills_of = |x: &VPlayer| x.stats.as_ref().map(|s| s.kills).unwrap_or(0);
    let won = if dm && m.lite.is_none() { m.players.iter().max_by_key(|x| kills_of(x)).is_some_and(|x| &x.subject == who) } else { v_team_won(m, &p.team_id) };
    let draw = v_draw(m);
    let mut ranked: Vec<&VPlayer> = m.players.iter().collect();
    ranked.sort_by(|x, y| if dm && m.lite.is_none() { kills_of(y).cmp(&kills_of(x)) } else { stats[&y.subject].acs.total_cmp(&stats[&x.subject].acs) });
    let place = ranked.iter().position(|x| &x.subject == who).unwrap_or(0) + 1;
    let team_best = !dm && ranked.iter().find(|x| x.team_id == p.team_id).is_some_and(|x| &x.subject == who);
    let map = d.maps.get(&m.match_info.map_id);
    let rr = st.rr.get(id);
    let chip = |x: &VPlayer| {
        let (name, _) = name_of(a, &x.subject, &x.game_name, &x.tag_line);
        if name.is_empty() && (m.lite.is_some() || st.names.contains_key(&x.subject)) {
            let agent = d.agents.get(&x.character_id.to_lowercase()).map(|y| y.name.clone()).unwrap_or_default();
            return PlayerChip { icon: ss(agent_icon(d, &x.character_id)), name: ss(if agent.is_empty() { hidden_label("") } else { agent }), me: &x.subject == who, mate: false, route: ss("") };
        }
        let ag = d.agents.get(&x.character_id.to_lowercase()).map(|y| y.name.as_str()).unwrap_or_default();
        PlayerChip { icon: ss(agent_icon(d, &x.character_id)), name: ss(if !name.is_empty() { name } else if ag.is_empty() { hidden_label("") } else { ag.to_string() }), me: &x.subject == who, mate: teamed(x, p), route: ss(format!("v-profil/{}", x.subject)) }
    };
    let team1: Vec<PlayerChip> = m.players.iter().filter(|x| x.team_id == p.team_id).take(5).map(chip).collect();
    let team2: Vec<PlayerChip> = m.players.iter().filter(|x| x.team_id != p.team_id).take(5).map(chip).collect();
    let score = v_score(m, &p.team_id);
    let tier = d.tiers.get(&p.competitive_tier).filter(|_| p.competitive_tier > 2);
    let per = |x: String| ss(if pst.rounds_played > 1 { x } else { "–".into() });
    VRowV {
        head: Default::default(),
        id: ss(id),
        route: ss(format!("v-match/{id}/{who}")),
        state: 0,
        result: if draw { 2 } else if won { 0 } else { 1 },
        title: ss(if draw { tr!("Égalité", "Tie") } else if won { tr!("Victoire", "Victory") } else { tr!("Défaite", "Defeat") }),
        queue: ss(queue_label(&m.match_info.queue_id)),
        when: ss(ago(m.match_info.game_start_millis)),
        duration: ss(mmss(m.match_info.game_length_millis.unwrap_or(0) as f64 / 1000.0)),
        face: ss(agent_icon(d, &p.character_id)),
        tier: ss(tier.map(|t| t.icon.clone()).unwrap_or_default()),
        mvp: ss(if place == 1 { "MVP" } else if team_best { tr!("MVP équipe", "Team MVP") } else { "" }),
        multi: ss(mk_label(&s.mk).first().cloned().unwrap_or_default()),
        rr: ss(rr.filter(|r| !r.placement).map(|r| format!("{}{} RR", if r.earned > 0 { "+" } else { "" }, r.earned)).unwrap_or_default()),
        rr_up: rr.is_some_and(|r| r.earned >= 0),
        promo: ss(match rr {
            Some(r) if r.tier_after > r.tier_before => tf!("Promu {}", "Promoted {}", d.tiers.get(&r.tier_after).map(|t| t.name.clone()).unwrap_or_default()),
            Some(r) if r.tier_after < r.tier_before => tr!("Rétrogradé", "Demoted").to_string(),
            _ => String::new(),
        }),
        promo_up: rr.is_some_and(|r| r.tier_after > r.tier_before),
        map: ss(map.map(|x| x.2.clone()).unwrap_or_default()),
        map_name: ss(map.map(|x| x.0.clone()).unwrap_or_else(|| tr!("Carte", "Map").into())),
        score: ss(if score.is_empty() { crate::lang::nth(place) } else { score }),
        kda_k: ss(pst.kills.to_string()),
        kda_d: ss(pst.deaths.to_string()),
        kda_a: ss(pst.assists.to_string()),
        kd: ss(d2((pst.kills + pst.assists) as f64 / pst.deaths.max(1) as f64)),
        kd_good: s.kd >= 1.0,
        kpr: per(d2(pst.kills as f64 / pst.rounds_played.max(1) as f64)),
        adr: per((s.adr.round() as i64).to_string()),
        acs: per((s.acs.round() as i64).to_string()),
        hs: ss(pct(s.hs)),
        dm,
        team1: ms(team1),
        team2: ms(team2),
    }
}

#[derive(Clone, Copy, Default)]
struct Sum {
    time: f64,
    gap: f64,
    seen: f64,
    g: f64,
    w: f64,
    e: f64,
    k: f64,
    d: f64,
    a: f64,
    dmg: f64,
    spent: f64,
    hits: [f64; 3],
    acs: f64,
    hs: f64,
    adr: f64,
    kast: f64,
    r: f64,
    rw: f64,
}

impl Sum {
    fn rate(&self) -> f64 {
        self.w / (self.g - self.e).max(1.0)
    }

    fn record(&self) -> String {
        tf!("{}V {}D", "{}W {}L", self.w, self.g - self.e - self.w)
    }
}

fn tally(list: &[(&Arc<VMatch>, &VPlayer)], who: &str) -> Sum {
    let mut a = Sum::default();
    let mut timed = 0.0;
    for (m, p) in list {
        let s = &m.stats()[who];
        let ps = p.stats.as_ref().unwrap();
        a.g += 1.0;
        a.w += if v_team_won(m, &p.team_id) { 1.0 } else { 0.0 };
        a.e += if v_draw(m) { 1.0 } else { 0.0 };
        a.k += ps.kills as f64;
        a.d += ps.deaths as f64;
        a.a += ps.assists as f64;
        a.dmg += s.dmg as f64;
        a.spent += s.spent as f64;
        for (h, n) in a.hits.iter_mut().zip(s.hits) {
            *h += n as f64;
        }
        a.hs += s.hs;
        if ps.rounds_played > 1 {
            timed += 1.0;
            a.acs += s.acs;
            a.adr += s.adr;
            a.kast += s.kast;
            a.r += ps.rounds_played as f64;
            a.time += m.match_info.game_length_millis.unwrap_or(0) as f64;
            if m.lite.is_none() {
                a.gap += (s.dmg - s.taken) as f64;
                a.seen += ps.rounds_played as f64;
            }
            a.rw += v_rounds_won(m, &p.team_id) as f64;
        }
    }
    if timed > 0.0 {
        for x in [&mut a.acs, &mut a.adr, &mut a.kast] {
            *x *= a.g / timed;
        }
    }
    a
}

fn group<'a>(mine: &[(&'a Arc<VMatch>, &'a VPlayer)], who: &str, key: impl Fn(&VMatch, &VPlayer) -> String) -> Vec<(String, Sum)> {
    let mut g: Vec<(String, Vec<(&Arc<VMatch>, &VPlayer)>)> = vec![];
    for x in mine {
        let k = key(x.0, x.1);
        match g.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1.push(*x),
            None => g.push((k, vec![*x])),
        }
    }
    let mut out: Vec<(String, Sum)> = g.into_iter().map(|(k, l)| (k, tally(&l, who))).collect();
    out.sort_by(|x, y| y.1.g.total_cmp(&x.1.g));
    out
}

type Mine<'a> = Vec<(&'a Arc<VMatch>, &'a VPlayer)>;

fn mine_of<'a>(a: &'a App, who: &str) -> Mine<'a> {
    let st = &a.valo;
    st.ids.iter().flatten().filter_map(|id| st.by_id.get(id)).filter_map(|m| m.players.iter().find(|x| x.subject == who).filter(|p| p.stats.is_some()).map(|p| (m, p))).collect()
}

fn own(a: &App) -> Option<(String, Mine<'_>)> {
    let me = a.vself.clone().filter(|m| *m == a.valo.who)?;
    let list = mine_of(a, &me);
    Some((me, list))
}

pub fn my_stats(a: &App, keep: impl Fn(&VMatch, &VPlayer) -> bool) -> Vec<crate::Stat> {
    let Some((me, mut list)) = own(a) else { return vec![] };
    list.retain(|x| keep(x.0, x.1));
    if list.is_empty() {
        return vec![];
    }
    let t = tally(&list, &me);
    vec![
        stat(t.g.to_string(), if t.g > 1.0 { tr!("Parties", "Games") } else { tr!("Partie", "Game") }, 0),
        stat(pct(t.rate()), tr!("Winrate", "Win rate"), good(t.rate() >= 0.5)),
        stat(d2(t.k / t.d.max(1.0)), "K/D", good(t.k >= t.d)),
        stat(((t.acs / t.g).round() as i64).to_string(), "ACS", 0),
        stat(pct(t.hs / t.g), "Headshots", 0),
        stat(pct(t.kast / t.g), "KAST", 0),
    ]
}

pub fn map_record(a: &App, url: &str) -> String {
    let Some((me, mut list)) = own(a) else { return String::new() };
    list.retain(|x| x.0.match_info.map_id == url);
    if list.is_empty() {
        return String::new();
    }
    let t = tally(&list, &me);
    tf!("Toi : {}", "You: {}", t.record())
}

pub fn my_weapon_kills(a: &App) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if let Some((me, list)) = own(a) {
        for (m, _) in list {
            for (w, c) in v_weapon_kills(m, &me) {
                *out.entry(w).or_default() += c;
            }
        }
    }
    out
}

type Metric = (Tr, fn(&VStat) -> f64, usize, f64);

const METRICS: [Metric; 5] = [(Tr("ACS", "ACS"), |s| s.acs, 0, 210.0), (Tr("K/D", "K/D"), |s| s.kd, 2, 1.0), (Tr("Dégâts par manche", "Damage per round"), |s| s.adr, 0, 140.0), (Tr("Headshots (%)", "Headshots (%)"), |s| s.hs * 100.0, 0, 22.0), (Tr("KAST (%)", "KAST (%)"), |s| s.kast * 100.0, 0, 70.0)];

pub fn score_of(vals: &[f64], win: f64) -> i64 {
    let mut parts: Vec<f64> = vals.iter().zip(METRICS).map(|(v, m)| crate::score::part(*v, m.3)).collect();
    parts.push(win * 100.0);
    crate::score::total(&parts)
}

fn home_view(mine: &Mine, who: &str, all: &Sum) -> HomeData {
    let long: Mine = mine.iter().filter(|x| x.1.stats.as_ref().is_some_and(|s| s.rounds_played > 1)).copied().collect();
    let recent: Vec<&VStat> = if long.is_empty() { mine } else { &long }.iter().take(20).rev().map(|x| &x.0.stats()[who]).collect();
    if recent.is_empty() {
        return HomeData { ready: true, score: ss("–"), score_title: ss(tr!("Aucune partie", "No games")), ..Default::default() };
    }
    let duel = tally(&mine[..mine.len().min(20)], who);
    let ratio = duel.k / duel.d.max(1.0);
    let mut avgs = vec![];
    let metrics = METRICS
        .iter()
        .map(|(label, f, dec, _)| {
            let vals: Vec<f64> = recent.iter().map(|s| f(s)).collect();
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
            let (old, new) = vals.split_at(vals.len().saturating_sub(5));
            let delta = (!old.is_empty()).then(|| mean(new) - mean(old));
            avgs.push(mean(&vals));
            HomeMetric {
                label: ss(label),
                value: ss(crate::lang::dec(format!("{:.*}", dec, if label.0 == "K/D" { ratio } else { mean(&vals) }))),
                delta: ss(delta.map(|d| crate::lang::dec(format!("{d:+.*}", dec))).unwrap_or_default()),
                tone: delta.map(|d| good(d >= 0.0)).unwrap_or(0),
                path: ss(spark(&vals, 304.0, 36.0)),
            }
        })
        .collect();
    let n = mine.len() as f64;
    let score = score_of(&avgs, all.rate());
    HomeData {
        queue: Default::default(),
        ready: true,
        count: ss(crate::text::last_games(mine.len())),
        queues: Default::default(),
        score: ss(score.to_string()),
        score_arc: ss(crate::page_profile::score_arc(score)),
        score_title: ss(format!("{}, {}", all.record(), pct(all.rate()))),
        score_sub: ss(tf!("{}, sur {n} parties", "{}, over {n} games", crate::page_profile::grade(score))),
        metrics: ms(metrics),
    }
}

fn sides_of(mine: &Mine) -> [(i64, i64); 2] {
    mine.iter().map(|(m, p)| v_sides(m, &p.team_id)).fold([(0, 0); 2], |a, b| [(a[0].0 + b[0].0, a[0].1 + b[0].1), (a[1].0 + b[1].0, a[1].1 + b[1].1)])
}

pub fn tips(maps: &[(String, f64, f64)], sides: [(i64, i64); 2], open: (i64, i64), kast: f64) -> Vec<String> {
    let mut out = vec![];
    let mut known: Vec<&(String, f64, f64)> = maps.iter().filter(|m| m.1 >= 3.0).collect();
    known.sort_by(|x, y| (y.2 / y.1).total_cmp(&(x.2 / x.1)));
    if let Some(m) = known.first().filter(|m| m.2 / m.1 >= 0.55) {
        out.push(tf!("Ta meilleure carte est {} : {} de victoires en {} parties.", "Your best map is {}: {} win rate in {} games.", m.0, pct(m.2 / m.1), m.1));
    }
    if let Some(m) = known.last().filter(|m| m.2 / m.1 <= 0.45) {
        out.push(tf!("{} te résiste : {} de victoires en {} parties.", "{} is hard for you: {} win rate in {} games.", m.0, pct(m.2 / m.1), m.1));
    }
    let [(aw, an), (dw, dn)] = sides;
    if an >= 40 && dn >= 40 {
        let (x, y) = (aw as f64 / an as f64, dw as f64 / dn as f64);
        if (x - y).abs() >= 0.08 {
            out.push(tf!("Tu gagnes {} de tes manches en attaque et {} en défense : travaille surtout {}.", "You win {} of your attack rounds and {} on defense: work mostly on {}.", pct(x), pct(y), if x < y { tr!("l'attaque", "attack") } else { tr!("la défense", "defense") }));
        }
    }
    if open.1 >= 10 && open.1 as f64 > open.0 as f64 * 1.2 {
        out.push(tf!("Tu meurs en premier {} fois pour {} premières éliminations : attends un allié avant d'ouvrir.", "You die first {} times for {} first kills: wait for a teammate before opening.", open.1, open.0));
    }
    if kast > 0.0 && kast < 0.66 {
        out.push(tf!("Ton KAST moyen est de {} : joue plus près de ton équipe pour être vengé.", "Your average KAST is {}: play closer to your team to get traded.", pct(kast)));
    }
    out
}

fn mates(a: &App, d: &VD, mine: &Mine) -> Vec<crate::TRow> {
    let mut g: HashMap<&str, (i64, i64, f64, f64, &VPlayer, i64)> = HashMap::new();
    for (m, p) in mine.iter().filter(|x| x.0.lite.is_none()) {
        for x in m.players.iter().filter(|x| x.team_id == p.team_id && x.subject != p.subject) {
            let s = &m.stats()[&x.subject];
            let e = g.entry(&x.subject).or_insert((0, 0, 0.0, 0.0, x, 0));
            e.0 += 1;
            e.1 += v_team_won(m, &p.team_id) as i64;
            e.2 += s.acs;
            e.3 += s.kd;
            e.5 += v_draw(m) as i64;
        }
    }
    let mut list: Vec<_> = g.into_iter().filter(|x| x.1 .0 > 1).collect();
    list.sort_by(|x, y| y.1 .0.cmp(&x.1 .0).then(x.0.cmp(y.0)));
    list.iter()
        .take(40)
        .map(|(id, (n, w, acs, kd, p, even))| {
            let (name, tag) = name_of(a, id, &p.game_name, &p.tag_line);
            let ag = d.agents.get(&p.character_id.to_lowercase()).map(|y| y.name.as_str()).unwrap_or_default();
            let mut c = iconed(if name.is_empty() { hidden_label(ag) } else { name }, agent_icon(d, &p.character_id));
            c.sub = ss(if tag.is_empty() { String::new() } else { format!("#{tag}") });
            let wr = *w as f64 / (n - even).max(1) as f64;
            row(vec![c, txt(n.to_string()), toned(pct(wr), good(wr >= 0.5)), txt(((acs / *n as f64).round() as i64).to_string()), txt(d2(kd / *n as f64))], format!("v-profil/{id}"))
        })
        .collect()
}

fn tier_rank(d: &VD, tier: i64, rr: Option<i64>, label: &str, sub: String) -> RankRow {
    let t = d.tiers.get(&tier).filter(|_| tier > 2);
    RankRow {
        emblem: ss(t.or(d.tiers.get(&0)).map(|x| x.icon.clone()).unwrap_or_default()),
        has: t.is_some(),
        label: ss(label),
        value: ss(match t {
            Some(x) => format!("{}{}", x.name, rr.map(|r| format!(", {r} RR")).unwrap_or_default()),
            None => tr!("Non classé", "Unrated").to_string(),
        }),
        color: t.map(|x| hex_color(&x.color)).unwrap_or(crate::lol::plain_color()),
        sub: ss(sub),
    }
}

fn outcome(m: &VMatch, team: &str) -> (&'static str, i32) {
    match (v_draw(m), v_team_won(m, team)) {
        (true, _) => (tr!("Égalité", "Tie"), 0),
        (_, true) => (tr!("Victoire", "Victory"), good(true)),
        _ => (tr!("Défaite", "Defeat"), good(false)),
    }
}

pub fn matches_csv(lines: &[Vec<String>]) -> String {
    let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let head = ["date", tr!("carte", "map"), "agent", "mode", tr!("résultat", "result"), "score", tr!("éliminations", "kills"), tr!("morts", "deaths"), tr!("assistances", "assists"), "ACS", "HS"];
    let mut out = vec![head.iter().map(|h| esc(h)).collect::<Vec<_>>().join(";")];
    out.extend(lines.iter().map(|l| l.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";")));
    format!("\u{feff}{}", out.join("\n"))
}

pub fn export_csv(a: &mut App) {
    let (Some(d), Some(me)) = (a.valo.d.clone(), a.vself.clone()) else {
        a.toast(tr!("Ouvre d'abord ton profil VALORANT", "Open your VALORANT profile first"));
        return;
    };
    let mut list: Vec<Arc<VMatch>> = a.valo.by_id.values().cloned().collect();
    list.sort_by_key(|m| std::cmp::Reverse(m.match_info.game_start_millis));
    let lines: Vec<Vec<String>> = list
        .iter()
        .filter_map(|m| {
            let p = m.players.iter().find(|x| x.subject == me)?;
            let ps = p.stats.as_ref()?;
            let s = m.stats().get(&me)?;
            Some(vec![
                crate::text::date_long_time(m.match_info.game_start_millis),
                d.maps.get(&m.match_info.map_id).map(|y| y.0.clone()).unwrap_or_else(|| m.match_info.map_id.clone()),
                d.agents.get(&p.character_id.to_lowercase()).map(|y| y.name.clone()).unwrap_or_default(),
                queue_label(&m.match_info.queue_id),
                outcome(m, &p.team_id).0.into(),
                v_score(m, &p.team_id),
                ps.kills.to_string(),
                ps.deaths.to_string(),
                ps.assists.to_string(),
                format!("{}", s.acs.round()),
                pct(s.hs),
            ])
        })
        .collect();
    if lines.is_empty() {
        a.toast(tr!("Aucune partie VALORANT chargée pour l'instant", "No VALORANT games loaded yet"));
        return;
    }
    let Some(path) = crate::page_misc::csv_path("kairo-valorant.csv") else { return };
    match std::fs::write(&path, matches_csv(&lines)) {
        Ok(()) => a.toast(tf!("{} parties VALORANT exportées", "{} VALORANT games exported", lines.len())),
        Err(e) => a.toast(tf!("Export impossible : {e}", "Export failed: {e}")),
    }
}

pub fn render_profile(a: &mut App, rows_too: bool) {
    crate::annee::valorant(a);
    if !a.valo.err.is_empty() {
        let e = &a.valo.err;
        let ask = !a.route().contains('/') && e.contains("_CLOSED");
        a.data().set_vprofile(VProfileData { ask, error: ss(if ask { crate::public::ask_text("valo") } else if a.route().contains('/') && e.contains("_CLOSED") { tr!("Aucune partie VALORANT trouvée pour ce joueur.", "No VALORANT games found for this player.").into() } else { crate::text::friendly_error(e) }), ..Default::default() });
        return;
    }
    let Some(d) = a.valo.d.clone() else { return };
    if rows_too {
        a.valo.rows = None;
        rebuild_rows(a);
    }
    let st = &a.valo;
    let who = st.who.clone();
    let mut mine = mine_of(a, &who);
    if a.vself.as_deref() == Some(who.as_str()) {
        if let Some(card) = mine.iter().filter(|x| !x.1.player_card.is_empty()).max_by_key(|x| x.0.match_info.game_start_millis).map(|x| x.1.player_card.to_lowercase()) {
            keep_card_for(a, &who, &card);
        }
    }
    mine.retain(|x| in_act(st, x.0));
    refresh_heads(a, &d);
    let agg = tally(&mine, &who);
    let n = agg.g.max(1.0);
    let agents = group(&mine, &who, |_, p| p.character_id.to_lowercase());
    let maps = group(&mine, &who, |m, _| m.match_info.map_id.clone());
    let role_of = |p: &VPlayer| d.agents.get(&p.character_id.to_lowercase()).map(|y| y.role.clone()).filter(|r| !r.is_empty()).unwrap_or_else(|| "?".into());
    let roles = group(&mine, &who, |_, p| role_of(p));
    let fav = agents.first().and_then(|x| d.agents.get(&x.0));
    let kd = |x: &Sum| d2(x.k / x.d.max(1.0));
    let mut quick = vec![];
    if !mine.is_empty() {
        quick.push(stat(pct(agg.rate()), tr!("Winrate", "Win rate"), good(agg.rate() >= 0.5)));
        quick.push(stat(kd(&agg), "K/D", 0));
        quick.push(stat(((agg.acs / n).round() as i64).to_string(), tr!("ACS moyen", "Average ACS"), 0));
        quick.push(stat(((agg.adr / n).round() as i64).to_string(), tr!("ADR moyen", "Average ADR"), 0));
        quick.push(stat(pct(agg.hs / n), "Headshots", 0));
        if agg.spent > 0.0 {
            quick.push(stat(((agg.dmg / agg.spent * 1000.0).round() as i64).to_string(), tr!("Score éco", "Econ rating"), 0));
        }
    }
    let midnight = midnight_ms();
    let today: Vec<(&Arc<VMatch>, &VPlayer)> = mine.iter().filter(|x| x.0.match_info.game_start_millis >= midnight).copied().collect();
    let ta = tally(&today, &who);
    let today_rr: i64 = today.iter().filter_map(|x| st.rr.get(&x.0.match_info.match_id)).map(|r| r.earned).sum();
    let has_rr = today.iter().any(|x| st.rr.contains_key(&x.0.match_info.match_id));
    let today_matches: Vec<&VMatch> = today.iter().map(|x| x.0.as_ref()).collect();
    let (sw, sl, _, sk, sd, sa) = crate::valo_api::session_recap(&today_matches, &who);
    let mut session = vec![stat(ta.record(), tf!("{} de victoires", "{} win rate", pct(ta.rate())), 0), stat(kd(&ta), "K/D", 0)];
    if sw + sl > 0 && (sk + sd + sa) > 0 {
        session.push(stat(format!("{sk}/{sd}/{sa}"), tr!("Bilan K/D/A", "K/D/A total"), good(sk >= sd)));
    }
    if has_rr {
        session.push(stat(format!("{} RR", signed(today_rr)), tr!("Compétition", "Competitive"), good(today_rr >= 0)));
    }
    let (now, acts) = act_ranks(&who);
    let act_id = if st.act.is_empty() { now.clone() } else { st.act.clone() };
    let act = acts.get(&act_id).cloned().unwrap_or_default();
    let act_name = |id: &str| d.acts.iter().find(|x| x.0 == id).map(|x| x.1.clone());
    let rank = if st.act.is_empty() { st.rank } else { st.rank.map(|r| VRank { peak: r.peak, ..act.rank }) };
    let mut act_opts = vec![opt("vact:", tr!("Tous les actes", "All acts"), st.act.is_empty())];
    act_opts.extend(d.acts.iter().filter(|x| x.0 == now || acts.get(&x.0).is_some_and(|y| y.rank.games > 0) || st.by_id.values().any(|m| m.match_info.season_id == x.0)).take(9).map(|x| opt(format!("vact:{}", x.0), &x.1, st.act == x.0)));
    let tris: Vec<VTri> = if act.best.is_empty() {
        vec![]
    } else {
        (0..9usize)
            .map(|i| {
                let y = if i == 0 { 0 } else if i < 4 { 1 } else { 2 };
                let k = i - y * y;
                let up = k.is_multiple_of(2);
                let icon = act.best.get(i).and_then(|t| d.tiers.get(t)).map(|t| if up { t.up.clone() } else { t.down.clone() }).unwrap_or_default();
                VTri { x: k as i32 - y as i32, y: y as i32, up, icon: ss(icon) }
            })
            .collect()
    };
    let hits_all: f64 = agg.hits.iter().sum();
    let trend: Vec<f64> = mine.iter().take(20).rev().map(|x| x.0.stats()[&who].hs * 100.0).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let (before, last) = trend.split_at(trend.len().saturating_sub(5));
    let hs_delta = (!before.is_empty()).then(|| mean(last) - mean(before));
    let top = rank.and_then(|r| d.tiers.get(&r.tier).filter(|_| r.tier > 2).map(|t| (t.clone(), r.rr)));
    let past: Vec<Perf> = d
        .acts
        .iter()
        .filter(|x| x.0 != now)
        .filter_map(|x| acts.get(&x.0).map(|y| (x, y.rank)).filter(|y| y.1.games > 0))
        .take(6)
        .map(|(x, r)| {
            let t = d.tiers.get(&r.tier).filter(|_| r.tier > 2);
            Perf {
                icon: ss(t.or(d.tiers.get(&0)).map(|t| t.icon.clone()).unwrap_or_default()),
                title: ss(t.map_or_else(|| tr!("Non classé", "Unrated").to_string(), |t| format!("{}, {} RR", t.name, r.rr))),
                sub: ss(&x.1),
                right: ss(pct(r.wins as f64 / r.games as f64)),
                right_sub: ss(tf!("{} parties", "{} games", r.games)),
                tone: good(r.wins * 2 >= r.games),
                route: ss(format!("vact:{}", x.0)),
            }
        })
        .collect();
    let ranks = match rank {
        Some(r) => {
            let gains: Vec<i64> = st.rr.values().map(|x| x.earned).filter(|g| *g > 0).collect();
            let avg_gain = if gains.is_empty() { 20 } else { (gains.iter().sum::<i64>() / gains.len() as i64).max(1) };
            let goal_note = if r.tier >= 3 && r.tier < 27 && r.rr >= 0 && r.rr < 100 {
                let need = crate::valo_api::wins_to_goal(r.rr, 100, avg_gain);
                let next = d.tiers.get(&(r.tier + 1)).map(|t| t.name.as_str()).unwrap_or("");
                if need > 0 && !next.is_empty() {
                    tf!(" · ~{need}V pour {next}", " · ~{need}W to {next}")
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let base = if r.games > 0 { tf!("{}V {}D ({})", "{}W {}L ({})", r.wins, r.games - r.wins, pct(r.wins as f64 / r.games as f64)) } else { String::new() };
            vec![
                tier_rank(&d, r.tier, Some(r.rr).filter(|x| r.tier > 2 && *x >= 0), &act_name(&act_id).map(|x| tf!("Compétition, {x}", "Competitive, {x}")).unwrap_or_else(|| tr!("Compétition, acte en cours", "Competitive, current act").into()), format!("{base}{goal_note}")),
                tier_rank(&d, r.peak, None, tr!("Meilleur rang", "Best rank"), String::new()),
            ]
        }
        None => vec![],
    };
    let perfs = agents
        .iter()
        .take(5)
        .map(|(k, x)| Perf {
            icon: ss(d.agents.get(k).map(|y| y.icon.clone()).unwrap_or_default()),
            title: ss(d.agents.get(k).map(|y| y.name.clone()).unwrap_or_else(|| "?".into())),
            sub: ss(format!("{} K/D, {} ACS", kd(x), (x.acs / x.g).round())),
            right: ss(pct(x.rate())),
            right_sub: ss(format!("{} {}", x.g, if x.g > 1.0 { tr!("parties", "games") } else { tr!("partie", "game") })),
            tone: good(x.rate() >= 0.5),
            route: ss(format!("v-agent/{k}")),
        })
        .collect();
    let place = |url: &str| d.places.iter().find(|p| p.1.url == url).map(|p| format!("v-carte/{}", p.0)).unwrap_or_default();
    let map_perfs = maps
        .iter()
        .take(5)
        .map(|(k, x)| Perf {
            icon: ss(d.maps.get(k).map(|y| y.1.clone()).unwrap_or_default()),
            title: ss(d.maps.get(k).map(|y| y.0.clone()).unwrap_or_else(|| "?".into())),
            sub: ss(format!("{} K/D, {} ACS", kd(x), (x.acs / x.g).round())),
            right: ss(pct(x.rate())),
            right_sub: ss(x.record()),
            tone: good(x.rate() >= 0.5),
            route: ss(place(k)),
        })
        .collect();
    let sides = sides_of(&mine);
    let only_matches: Vec<&VMatch> = mine.iter().map(|x| x.0.as_ref()).collect();
    let (atk_fk, atk_fd, def_fk, def_fd) = crate::valo_api::entry_duels(&only_matches, &who);
    let open = mine.iter().map(|x| &x.0.stats()[&who]).fold((0, 0), |o, s| (o.0 + s.fk, o.1 + s.fd));
    let named: Vec<(String, f64, f64)> = maps.iter().filter_map(|(k, x)| d.maps.get(k).map(|m| (m.0.clone(), x.g - x.e, x.w))).collect();
    let advice = tips(&named, sides, open, agg.kast / n);
    let side_stats = [(tr!("Attaque", "Attack"), sides[0]), (tr!("Défense", "Defense"), sides[1])]
        .iter()
        .filter(|x| x.1 .1 > 0)
        .map(|(l, (w, t))| stat(pct(*w as f64 / *t as f64), *l, good(*w * 2 >= *t)))
        .chain((open.0 + open.1 > 0 && sides[0].1 + sides[1].1 > 0).then(|| stat(format!("{} / {}", open.0, open.1), tr!("Premiers duels", "First duels"), good(open.0 >= open.1))))
        .collect();
    let mut curve: Vec<LpPt> = st.rr.values().filter(|r| r.at > 0 && r.total > 300).map(|r| LpPt { t: r.at, v: r.total }).collect();
    curve.sort_by_key(|p| p.t);
    let tab = st.tab.clone();
    let source = match tab.as_str() {
        "agents" => &agents,
        "roles" => &roles,
        _ => &maps,
    };
    let route = |k: &str| match tab.as_str() {
        "agents" => format!("v-agent/{k}"),
        "roles" => String::new(),
        _ => place(k),
    };
    let mut rr: HashMap<String, i64> = HashMap::new();
    for (m, p) in &mine {
        if let Some(r) = st.rr.get(&m.match_info.match_id) {
            let key = match tab.as_str() {
                "agents" => p.character_id.to_lowercase(),
                "roles" => role_of(p),
                _ => m.match_info.map_id.clone(),
            };
            *rr.entry(key).or_default() += r.earned;
        }
    }
    let mut by_map: HashMap<&str, [(i64, i64); 2]> = HashMap::new();
    let mut duo: HashMap<(&str, String), (i64, i64)> = HashMap::new();
    for (m, p) in &mine {
        let id = m.match_info.map_id.as_str();
        let s = v_sides(m, &p.team_id);
        let e = by_map.entry(id).or_default();
        (0..2).for_each(|i| *e = std::array::from_fn(|j| if i == j { (e[j].0 + s[j].0, e[j].1 + s[j].1) } else { e[j] }));
        if !v_draw(m) {
            let e = duo.entry((id, p.character_id.to_lowercase())).or_default();
            *e = (e.0 + 1, e.1 + i64::from(v_team_won(m, &p.team_id)));
        }
    }
    let table = source
        .iter()
        .map(|(k, x)| {
            let c0 = if tab == "roles" {
                iconed(k.clone(), d.agents.values().find(|y| y.role == *k).map(|y| y.role_icon.clone()).unwrap_or_default())
            } else if tab == "agents" {
                iconed(d.agents.get(k).map(|y| y.name.clone()).unwrap_or_else(|| "?".into()), d.agents.get(k).map(|y| y.icon.clone()).unwrap_or_default())
            } else {
                iconed(d.maps.get(k).map(|y| y.0.clone()).unwrap_or_else(|| "?".into()), d.maps.get(k).map(|y| y.1.clone()).unwrap_or_default())
            };
            let whole = |v: f64| txt(((v / x.g).round() as i64).to_string());
            let gap = x.gap / x.seen.max(1.0);
            let delta = if x.seen > 0.0 { toned(signed(gap.round() as i64), good(gap >= 0.0)) } else { txt("–") };
            let rate = toned(pct(x.rate()), good(x.rate() >= 0.5));
            let mut r = if tab == "cartes" {
                row(vec![c0, rate, txt(format!("{} – {}", x.w, x.g - x.e - x.w)), txt(kd(x)), whole(x.adr), whole(x.acs), delta], route(k))
            } else {
                row(vec![c0, txt(played_for(x.time)), txt(x.g.to_string()), rate, txt(kd(x)), whole(x.adr), whole(x.acs), delta, txt(pct(x.hs / x.g)), rr.get(k).map_or_else(|| txt("–"), |v| toned(signed(*v), good(*v >= 0)))], route(k))
            };
            if tab == "cartes" {
                let mut cells: Vec<crate::Cell> = r.cells.iter().collect();
                let s = by_map.get(k.as_str()).copied().unwrap_or_default();
                let side = |(w, n): (i64, i64)| if n > 0 { toned(pct(w as f64 / n as f64), good(w * 2 >= n)) } else { txt("–") };
                cells.extend([side(s[0]), side(s[1])]);
                cells.push(match best_agent(&duo, k) {
                    Some((id, n, w)) => {
                        let v = d.agents.get(id);
                        let mut c = iconed(v.map_or("?", |v| v.name.as_str()), v.map_or("", |v| v.icon.as_str()));
                        c.sub = ss(tf!("{} en {n} parties", "{} in {n} games", pct(w as f64 / n as f64)));
                        c
                    }
                    None => txt("–"),
                });
                r.cells = ms(cells);
            }
            r
        })
        .collect::<Vec<_>>();
    let mut arms: HashMap<String, crate::valo_api::VArm> = HashMap::new();
    for (m, p) in &mine {
        for (w, own, x) in crate::valo_api::v_arms(m, &who) {
            let key = if own || d.weapons.contains_key(&w) || w == "melee" || w == "ability" { crate::visee::weapon_key(&d, w, &p.character_id) } else { "ability".into() };
            let e = arms.entry(key).or_default();
            e.kills += x.kills;
            e.deaths += x.deaths;
            e.rounds += x.rounds;
            e.held += x.held;
            e.dmg += x.dmg;
            e.far = e.far.max(x.far);
            e.hits.iter_mut().zip(x.hits).for_each(|(a, b)| *a += b);
        }
    }
    let total: i64 = arms.values().map(|x| x.kills).sum::<i64>().max(1);
    let mut arms: Vec<(String, crate::valo_api::VArm)> = arms.into_iter().filter(|x| x.1.kills + x.1.deaths > 0).collect();
    arms.sort_by(|a, b| (b.1.kills, a.1.deaths, &a.0).cmp(&(a.1.kills, b.1.deaths, &b.0)));
    let weapons = arms
        .iter()
        .map(|(w, x)| {
            let (icon, label) = crate::visee::weapon_face(&d, w);
            let shots: i64 = x.hits.iter().sum();
            let per = |v: f64, n: i64| if n > 0 { v / n as f64 } else { 0.0 };
            let or = |ok: bool, v: String| ss(if ok { v } else { "–".into() });
            VWeapon {
                icon: ss(icon),
                agent: w.starts_with("agent:"),
                label: ss(label),
                kills: ss(x.kills.to_string()),
                part: ss(pct(x.kills as f64 / total as f64)),
                hs: or(shots > 0, pct(per(x.hits[0] as f64, shots))),
                cells: ms(vec![
                    ss(x.deaths.to_string()),
                    or(shots > 0, pct(per(x.hits[0] as f64, shots))),
                    or(x.rounds > 0, per(x.dmg as f64, x.rounds).round().to_string()),
                    or(x.rounds > 0, d2(per(x.held as f64, x.rounds))),
                    or(x.far > 0.0, format!("{} m", x.far.round())),
                ]),
            }
        })
        .collect::<Vec<_>>();
    let tabs: Vec<Opt> = [("apercu", tr!("Aperçu", "Overview")), ("parties", tr!("Parties", "Games")), ("agents", "Agents"), ("roles", tr!("Rôles", "Roles")), ("cartes", tr!("Cartes", "Maps")), ("armes", tr!("Armes", "Weapons")), ("economie", tr!("Économie", "Economy")), ("avec", tr!("Joué avec", "Played with"))].iter().filter(|x| x.0 != "apercu" || a.vself.as_deref() == Some(who.as_str())).map(|(k, l)| opt(format!("vtab:{k}"), l, tab == *k)).collect();
    let more = st.more.as_str();
    let name = st.name.clone();
    let (cols, table) = if tab == "avec" {
        (vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Parties", "Games"), 90.0), col(tr!("Winrate ensemble", "Win rate together"), 150.0), col("ACS", 80.0), col("K/D", 80.0)], mates(a, &d, &mine))
    } else if tab == "economie" {
        (vec![col(tr!("Type de manche", "Round type"), 0.0), col(tr!("Manches", "Rounds"), 110.0), col(tr!("Gagnées", "Won"), 110.0), col(tr!("Réussite", "Success"), 110.0), col(tr!("Équipement moyen", "Average loadout"), 170.0)], eco_total(&mine))
    } else if tab == "cartes" {
        (vec![col(tr!("Carte", "Map"), 0.0), col(tr!("Winrate", "Win rate"), 66.0), col(tr!("V – D", "W – L"), 56.0), col("K/D", 50.0), col("ADR", 50.0), col("ACS", 50.0), col(tr!("Écart", "Diff"), 54.0), col(tr!("Attaque", "Attack"), 64.0), col(tr!("Défense", "Defense"), 68.0), col(tr!("Meilleur agent", "Best agent"), 140.0)], table)
    } else {
        (vec![col(match tab.as_str() { "agents" => "Agent", "roles" => tr!("Rôle", "Role"), _ => tr!("Carte", "Map") }, 0.0), col(tr!("Temps", "Time"), 66.0), col(tr!("Parties", "Games"), 62.0), col(tr!("Winrate", "Win rate"), 68.0), col("K/D", 52.0), col("ADR", 52.0), col("ACS", 52.0), col(tr!("Écart", "Diff"), 54.0), col("HS", 54.0), col("RR", 54.0)], table)
    };
    let home = a.vself.as_deref() == Some(who.as_str());
    let data = VProfileData {
        link: home && crate::public::only_shared(&who),
        note: ss(if home && crate::public::only_shared(&who) { tr!("VALORANT est fermé : voici les parties gardées sur ce PC. Connecte ton compte Riot pour voir les dernières.", "VALORANT is closed: here are the games kept on this PC. Sign in to your Riot account to see the latest ones.") } else if crate::public::only_shared(&who) { tr!("Le jeu est fermé et OP.GG ne connaît pas ce joueur : voici vos parties en commun. Ouvre VALORANT pour voir toute sa carrière.", "The game is closed and OP.GG doesn't know this player: here are your shared games. Open VALORANT to see their full career.") } else { "" }),
        own: a.page() == "v-profil" && a.vself.as_deref() == Some(who.as_str()),
        ask: false,
        loading: false,
        error: ss(""),
        queue_label: ss(FILTERS.iter().find(|x| x.0 == st.queue && !x.0.is_empty()).map(|x| x.1.get()).unwrap_or(tr!("Tous les modes", "All modes"))),
        act: ss(if st.act.is_empty() { tr!("Tous les actes", "All acts").to_string() } else { act_name(&st.act).unwrap_or_default() }),
        acts: ms(act_opts),
        tri_text: ss(match act.best.first().and_then(|t| d.tiers.get(t)) {
            Some(t) => tf!("Meilleure victoire : {}", "Best win: {}", t.name),
            None => String::new(),
        }),
        tris: ms(tris),
        hits: ms(if hits_all > 0.0 { agg.hits.iter().map(|h| ss(pct(h / hits_all))).collect() } else { vec![] }),
        hs_path: ss(spark(&trend, 268.0, 44.0)),
        hs_text: ss(tf!("HS sur {} parties", "HS over {} games", trend.len())),
        hs_delta: ss(hs_delta.map(|x| format!("{x:+.0} pts")).unwrap_or_default()),
        hs_tone: hs_delta.map(|x| good(x >= 0.0)).unwrap_or(0),
        home: home_view(&mine, &who, &agg),
        has_rr: curve.len() > 1,
        rr: lp_data(&curve, "RR"),
        tips: ms(advice.iter().map(ss).collect()),
        maps: ms(map_perfs),
        sides: ms(side_stats),
        feats: ms([(atk_fk, atk_fd, tr!("Duels en attaque", "Attack duels")), (def_fk, def_fd, tr!("Duels en défense", "Defense duels"))]
            .into_iter()
            .filter(|x| x.0 + x.1 > 0)
            .map(|(k, d, l)| stat(format!("{k} / {d}"), l, good(k >= d)))
            .chain(crate::valo_api::distinctions(&only_matches, &who).into_iter().take(4).filter(|x| x.1 > 0).map(|(l, n, _)| stat(n.to_string(), l, 0)))
            .collect()),
        portrait: ss(fav.map(|f| f.portrait.clone()).unwrap_or_default()),
        name: ss(name.as_ref().map(|n| n.game_name.clone()).unwrap_or_else(|| "…".into())),
        tag: ss(name.as_ref().map(|n| n.tag_line.clone()).unwrap_or_default()),
        can_copy: name.is_some(),
        quick: ms(quick),
        rank_icon: ss(top.as_ref().map(|t| t.0.icon.clone()).or_else(|| rank.and(d.tiers.get(&0)).map(|t| t.icon.clone())).unwrap_or_default()),
        rank_name: ss(top.as_ref().map(|t| t.0.name.clone()).unwrap_or_default()),
        rank_color: top.as_ref().map(|t| hex_color(&t.0.color)).unwrap_or_default(),
        rank_rr: ss(top.as_ref().filter(|t| t.1 >= 0).map(|t| format!("{} RR", t.1)).unwrap_or_default()),
        tabs: ms(tabs),
        tab: ss(&tab),
        filters: ms(FILTERS.iter().map(|(k, l)| opt(format!("vq:{k}"), if k.is_empty() { tr!("Tous les modes", "All modes") } else { l }, st.queue == *k)).collect()),
        me: a.vself.as_deref() == Some(who.as_str()),
        session_text: ss(if today.is_empty() { tf!("Aucune partie aujourd'hui{}.", "No games today{}.", if st.queue.is_empty() { "" } else { tr!(" dans ce mode", " in this mode") }) } else { String::new() }),
        session: ms(session),
        session_strip: ms(today.iter().filter(|x| !v_draw(x.0)).take(14).collect::<Vec<_>>().into_iter().rev().map(|x| v_team_won(x.0, &x.1.team_id)).collect()),
        ranks: ms(ranks),
        past: ms(past),
        title: ss(if agg.g > 1.0 { tf!("{} parties analysées", "{} games analyzed", agg.g) } else { tf!("{} partie analysée", "{} game analyzed", agg.g) }),
        wr: agg.rate() as f32,
        wr_text: ss(tf!("{}V, {}D, {} de manches gagnées", "{}W, {}L, {} rounds won", agg.w, agg.g - agg.e - agg.w, if agg.r > 0.0 { pct(agg.rw / agg.r) } else { "0%".to_string() })),
        perfs: ms(perfs),
        ids_loading: st.ids.is_none() || (st.wait && st.by_id.is_empty()),
        empty: ss(if st.ids.is_some() && shown(st).is_empty() { tf!("Aucune partie récente{}.", "No recent games{}.", if !st.act.is_empty() { tr!(" de cet acte dans celles que Riot garde", " from this act among those Riot keeps") } else if st.queue.is_empty() { "" } else { tr!(" dans ce mode", " in this mode") }) } else { String::new() }),
        more: ss(match more {
            "end" => String::new(),
            "loading" => tr!("Chargement…", "Loading…").to_string(),
            _ => tf!("Charger {PAGE} parties de plus", "Load {PAGE} more games"),
        }),
        more_enabled: more == "idle",
        weapons_empty: weapons.is_empty(),
        arms_top: ms(weapons.iter().filter(|w| w.kills != "0").take(3).cloned().collect()),
        weapons: ms(weapons),
        cols: ms(cols),
        table: ms(table),
    };
    a.data().set_vrows(a.valo.rows.clone().map(ModelRc::from).unwrap_or_default());
    a.data().set_vprofile(data);
    let fav = fav.map(|f| f.name.clone()).unwrap_or_default();
    crate::welcome::valo(a, &fav, agg.g as i64, st.rank.is_some());
}

pub fn open_match(a: &mut App, id: String, puuid: String) {
    a.valo.m = None;
    a.valo.m_puuid = puuid;
    a.valo.round = None;
    a.valo.mtab = "resume".into();
    a.valo.dots = "tout".into();
    a.valo.err.clear();
    a.data().set_vmatch(VMatchData { loading: true, ..Default::default() });
    let gen = a.gen;
    spawn(async move {
        let (m, d) = tokio::join!(v_match(&id), vdata());
        on_ui(move |a| {
            if a.gen != gen {
                return;
            }
            match (m, d) {
                (Ok(m), Ok(d)) => {
                    a.valo.m = Some(m.clone());
                    a.valo.d = Some(d);
                    let names: Vec<String> = m.players.iter().filter(|p| p.game_name.is_empty()).map(|p| p.subject.clone()).collect();
                    ask_names(a, names);
                    render_match(a);
                }
                (Err(e), _) | (_, Err(e)) => a.data().set_vmatch(VMatchData { error: ss(crate::text::friendly_error(&e)), ..Default::default() }),
            }
        });
    });
}

fn result_fr(r: &str) -> String {
    match r {
        "Eliminated" => tr!("Élimination", "Elimination"),
        "Bomb detonated" => tr!("Spike explosé", "Spike detonated"),
        "Bomb defused" => tr!("Spike désamorcé", "Spike defused"),
        "Round timer expired" => tr!("Temps écoulé", "Time expired"),
        "Surrendered" => tr!("Abandon", "Surrender"),
        x => x,
    }
    .to_string()
}

fn result_path(r: &str) -> &'static str {
    match r {
        "Eliminated" => "M8 2v3M8 11v3M2 8h3M11 8h3M8 5a3 3 0 1 0 0 6a3 3 0 1 0 0-6",
        "Bomb detonated" => "M8 1.5 9.6 5.5 14 4.2 11.6 8 14 11.8 9.6 10.5 8 14.5 6.4 10.5 2 11.8 4.4 8 2 4.2 6.4 5.5z",
        "Bomb defused" => "M8 1.8 13 3.8V8c0 3-2.2 5-5 6.2C5.2 13 3 11 3 8V3.8zM5.8 8l1.6 1.6 3-3.2",
        "Round timer expired" => "M8 2a6 6 0 1 0 0 12a6 6 0 1 0 0-12M8 5v3.2l2.2 1.4",
        "Surrendered" => "M4 14V2.5h7.5L9.8 5.3l1.7 2.8H4",
        _ => "M7 8a1 1 0 1 0 2 0a1 1 0 1 0-2 0",
    }
}

fn split_halves(btns: Vec<VRoundBtn>, half: usize) -> Vec<VHalf> {
    let names = [tr!("1re mi-temps", "1st half"), tr!("2e mi-temps", "2nd half"), tr!("Prolongations", "Overtime")];
    let mut parts: Vec<Vec<VRoundBtn>> = vec![vec![]; 3];
    for (i, b) in btns.into_iter().enumerate() {
        parts[(i / half.max(1)).min(2)].push(b);
    }
    parts.into_iter().zip(names).filter(|x| !x.0.is_empty()).map(|(r, n)| VHalf { label: ss(n), rounds: ms(r) }).collect()
}

pub fn standing(mine: f64, all: &[f64]) -> i64 {
    if all.len() < 2 {
        return 50;
    }
    let below = all.iter().filter(|v| **v < mine).count() as f64;
    let same = all.iter().filter(|v| **v == mine).count().saturating_sub(1) as f64;
    ((below + same / 2.0) / (all.len() - 1) as f64 * 100.0).round() as i64
}

fn best_agent<'a>(all: &'a HashMap<(&str, String), (i64, i64)>, map: &str) -> Option<(&'a str, i64, i64)> {
    all.iter().filter(|(k, v)| k.0 == map && v.0 >= 3).map(|(k, v)| (k.1.as_str(), v.0, v.1)).max_by(|x, y| (x.2 * y.1).cmp(&(y.2 * x.1)).then(x.1.cmp(&y.1)).then(y.0.cmp(x.0)))
}

fn eco_total(mine: &Mine) -> Vec<crate::TRow> {
    let mut all: HashMap<&str, (i64, i64, i64)> = HashMap::new();
    for (m, p) in mine.iter().filter(|(m, _)| matches!(m.match_info.queue_id.as_str(), "competitive" | "unrated" | "premier")) {
        for ((value, kind), r) in v_economy(m, &p.team_id).into_iter().zip(m.round_results.iter().flatten()).filter(|x| x.1.played()) {
            let e = all.entry(kind).or_default();
            *e = (e.0 + 1, e.1 + i64::from(r.winning_team == p.team_id), e.2 + value);
        }
    }
    [(tr!("Pistolet", "Pistol"), tr!("Pistolet", "Pistol")), (tr!("Éco", "Eco"), tr!("Éco", "Eco")), (tr!("Semi-éco", "Semi-eco"), tr!("Semi-éco", "Semi-eco")), ("Semi", tr!("Achat partiel", "Half buy")), ("Full", tr!("Achat complet", "Full buy"))]
        .iter()
        .filter_map(|(k, label)| {
            let (n, w, v) = all.get(k)?;
            Some(row(vec![txt(label), txt(n.to_string()), txt(w.to_string()), toned(pct(*w as f64 / *n as f64), good(w * 2 >= *n)), txt(fr(v / n))], ""))
        })
        .collect()
}

fn eco_rows(eco: &[(i64, &'static str)], other: &[(i64, &'static str)], rounds: &[VRound], team: &str) -> Vec<crate::TRow> {
    [tr!("Pistolet", "Pistol"), tr!("Éco", "Eco"), tr!("Semi-éco", "Semi-eco"), "Semi", "Full"]
        .iter()
        .filter_map(|kind| {
            let list: Vec<usize> = (0..rounds.len().min(eco.len())).filter(|i| eco[*i].1 == *kind && rounds[*i].played()).collect();
            if list.is_empty() {
                return None;
            }
            let n = list.len() as i64;
            let won = list.iter().filter(|i| rounds[**i].winning_team == team).count() as i64;
            let mean = |e: &[(i64, &str)]| list.iter().filter_map(|i| e.get(*i)).map(|x| x.0).sum::<i64>() / n;
            let r = won as f64 / n as f64;
            let label = match *kind {
                "Semi" => tr!("Achat partiel", "Half buy"),
                "Full" => tr!("Achat complet", "Full buy"),
                x => x,
            };
            Some(row(vec![txt(label), txt(n.to_string()), txt(won.to_string()), toned(pct(r), good(r >= 0.5)), txt(fr(mean(eco))), txt(fr(mean(other)))], ""))
        })
        .collect()
}

pub fn render_match(a: &mut App) {
    let (Some(m), Some(d)) = (a.valo.m.clone(), a.valo.d.clone()) else { return };
    let puuid = a.valo.m_puuid.clone();
    let st = m.stats();
    let me = m.players.iter().find(|x| x.subject == puuid);
    let my_team = me.map(|x| x.team_id.clone()).unwrap_or_else(|| "Blue".into());
    let dm = m.match_info.queue_id == "deathmatch";
    let mut teams = vec![my_team.clone()];
    for p in &m.players {
        if !dm && !teams.contains(&p.team_id) {
            teams.push(p.team_id.clone());
        }
    }
    let map = d.maps.get(&m.match_info.map_id);
    let max_acs = st.values().map(|s| s.acs).fold(1.0, f64::max);
    let eco = v_economy(&m, &my_team);
    let enemy = teams.iter().find(|t| **t != my_team).cloned().unwrap_or_else(|| my_team.clone());
    let eco_enemy = v_economy(&m, &enemy);
    let mut quick = vec![];
    let score = v_score(&m, &my_team);
    if me.is_some() && !score.is_empty() {
        let (word, tone) = outcome(&m, &my_team);
        quick.push(stat(score, word, tone));
    }
    quick.push(stat(mmss(m.match_info.game_length_millis.unwrap_or(0) as f64 / 1000.0), tr!("Durée", "Duration"), 0));
    quick.push(stat(date_short_time(m.match_info.game_start_millis), "Date", 0));
    let rounds = m.round_results.clone().unwrap_or_default();
    let round = a.valo.round;
    let btns = rounds
        .iter()
        .map(|r| {
            let i = r.round_num as usize;
            let e = eco.get(i).filter(|x| x.0 > 0);
            VRoundBtn {
                path: ss(result_path(&r.round_result)),
                won: r.winning_team == my_team,
                selected: round == Some(i),
                eco: ss(e.map(|x| x.1).unwrap_or("")),
                eco_tone: match e.map(|x| x.1) {
                    Some("Full") => 1,
                    Some("Semi") => 2,
                    _ => 0,
                },
                key: ss(format!("vround:{i}")),
            }
        })
        .collect::<Vec<_>>();
    let half = half_of(&m.match_info.queue_id);
    let groups = crate::valo_api::match_parties(&m.players, &puuid);
    let player = |id: &str| m.players.iter().find(|x| x.subject == id);
    let label = |id: &str| {
        player(id)
            .map(|x| {
                let (name, _) = name_of(a, &x.subject, &x.game_name, &x.tag_line);
                if !name.is_empty() {
                    name
                } else {
                    d.agents.get(&x.character_id.to_lowercase()).map(|y| y.name.clone()).unwrap_or_else(|| "?".into())
                }
            })
            .unwrap_or_else(|| "?".into())
    };
    let face = |id: &str| player(id).map(|x| agent_icon(&d, &x.character_id)).unwrap_or_default();
    let ally = |id: &str| player(id).is_some_and(|x| x.team_id == my_team);
    let mut data = VMatchData {
        loading: false,
        error: ss(""),
        splash: ss(map.map(|x| x.2.clone()).unwrap_or_default()),
        map: ss(map.map(|x| x.0.clone()).unwrap_or_else(|| tr!("Carte", "Map").into())),
        queue: ss(queue_label(&m.match_info.queue_id)),
        badges: ms(crate::valo_direct::badges(&m, &puuid).iter().map(ss).collect()),
        quick: ms(quick),
        has_rounds: !rounds.is_empty() && half.is_some(),
        halves: ms(half.map(|h| split_halves(btns, h)).unwrap_or_default()),
        selected: false,
        ..Default::default()
    };
    if let Some(r) = round.and_then(|i| rounds.get(i)) {
        let i = round.unwrap();
        data.selected = true;
        data.detail_won = r.winning_team == my_team;
        data.detail_title = ss(tf!("Manche {} : {}", "Round {}: {}", i + 1, if data.detail_won { tr!("gagnée", "won") } else { tr!("perdue", "lost") }));
        data.detail_result = ss(result_fr(&r.round_result));
        data.detail_eco = ss(eco.get(i).map(|x| tf!("Équipement : {} contre {} crédits", "Loadout: {} vs {} credits", fr(x.0), fr(eco_enemy.get(i).map(|y| y.0).unwrap_or(0)))).unwrap_or_default());
        if let Some(pl) = r.bomb_planter.as_deref().filter(|x| !x.is_empty()) {
            let mut s = tf!("Spike posé{} à {} par {}", "Spike planted{} at {} by {}", r.plant_site.as_deref().filter(|x| !x.is_empty()).map(|x| tf!(" sur le site {x}", " on site {x}")).unwrap_or_default(), mmss(r.plant_round_time.unwrap_or(0) as f64 / 1000.0), label(pl));
            if let Some(de) = r.bomb_defuser.as_deref().filter(|x| !x.is_empty()) {
                s += &tf!(", désamorcé à {} par {}", ", defused at {} by {}", mmss(r.defuse_round_time.unwrap_or(0) as f64 / 1000.0), label(de));
            }
            data.spike = ss(s);
        }
        let mut kills: Vec<&VKill> = r.player_stats.iter().flat_map(|p| p.kills.iter().flatten()).collect();
        kills.sort_by_key(|k| k.round_time);
        data.kills = ms(kills
            .iter()
            .map(|k| {
                let (wi, wt) = match &k.finishing_damage {
                    Some(f) if f.damage_type == "Weapon" => match d.weapons.get(&f.damage_item.to_lowercase()) {
                        Some(w) => (w.1.clone(), String::new()),
                        None => (String::new(), tr!("Arme d'agent", "Agent weapon").to_string()),
                    },
                    Some(f) => (String::new(), match f.damage_type.as_str() {
                        "Melee" => tr!("Couteau", "Knife"),
                        "Bomb" => "Spike",
                        _ => tr!("Compétence", "Ability"),
                    }.to_string()),
                    None => (String::new(), String::new()),
                };
                VKillV { time: ss(mmss(k.round_time as f64 / 1000.0)), killer: ss(label(&k.killer)), killer_icon: ss(face(&k.killer)), killer_ally: ally(&k.killer), victim: ss(label(&k.victim)), victim_icon: ss(face(&k.victim)), victim_ally: ally(&k.victim), weapon_icon: ss(wi), weapon_text: ss(wt) }
            })
            .collect());
    }
    data.cols = ms(vec![col(tr!("Joueur", "Player"), 0.0), col(tr!("Rang", "Rank"), 60.0), col("Score", 66.0), col("ACS", 130.0), col("K / D / A", 120.0), col("+/-", 60.0), col("ADR", 70.0), col("HS", 70.0), col("FK", 54.0), col("FD", 54.0), col("Multi", 96.0)]);
    let mut rows = vec![];
    for t in &teams {
        let mut list: Vec<&VPlayer> = m.players.iter().filter(|x| dm || &x.team_id == t).collect();
        let frags = |x: &VPlayer| x.stats.as_ref().map_or(0, |s| s.kills);
        list.sort_by(|x, y| if dm && m.lite.is_none() { frags(y).cmp(&frags(x)) } else { st[&y.subject].acs.total_cmp(&st[&x.subject].acs) });
        if teams.len() > 1 {
            let (word, tone) = outcome(&m, t);
            let mut head = toned(word, tone);
            head.sub = ss(if *t == my_team { tr!("Ton équipe", "Your team") } else { tr!("Adversaires", "Enemies") });
            let mut hr = row(vec![head, txt(""), txt(""), txt(""), txt(""), txt(""), txt(""), txt(""), txt(""), txt(""), txt("")], "");
            hr.header = true;
            rows.push(hr);
        }
        for x in list {
            let s = &st[&x.subject];
            let (name, tag) = name_of(a, &x.subject, &x.game_name, &x.tag_line);
            let blind = m.lite.as_ref().is_some_and(|l| l.who != x.subject);
            let ag_name = d.agents.get(&x.character_id.to_lowercase()).map(|y| y.name.as_str()).unwrap_or_default();
            let ps = x.stats.clone().unwrap_or_default();
            let diff = ps.kills - ps.deaths;
            let tier = d.tiers.get(&x.competitive_tier).filter(|_| x.competitive_tier > 2);
            let mut c0 = iconed(if name.is_empty() { hidden_label(ag_name) } else { name }, agent_icon(&d, &x.character_id));
            let group = groups.get(&x.subject);
            c0.sub = ss(if tag.is_empty() { String::new() } else { format!("#{tag}") });
            c0.mark = crate::history::mark_color(group);
            c0.label = crate::history::mark_label(group);
            let mut rk = txt(if tier.is_some() { "" } else { "–" });
            if let Some(t) = tier {
                rk.kind = 2;
                rk.icons = ms(vec![ss(&t.icon)]);
            }
            let mut acs = txt(((s.acs.round()) as i64).to_string());
            acs.bar = (s.acs / max_acs) as f32;
            let note = match x.note("TempValueF") {
                Some(n) => toned(n.to_string(), if n >= 330 { 1 } else if n < 200 { 2 } else { 0 }),
                None => txt("–"),
            };
            let mk = mk_label(&s.mk).join(", ");
            let mut r = row(
                vec![c0, rk, note, acs, txt(format!("{} / {} / {}", ps.kills, ps.deaths, ps.assists)), toned(format!("{}{diff}", if diff > 0 { "+" } else { "" }), if diff > 0 { 1 } else if diff < 0 { 2 } else { 0 }), txt((s.adr.round() as i64).to_string()), txt(pct(s.hs)), txt(s.fk.to_string()), txt(s.fd.to_string()), txt(if mk.is_empty() { "–".to_string() } else { mk })],
                if blind { String::new() } else { format!("v-profil/{}", x.subject) },
            );
            if blind {
                let known: Vec<_> = r.cells.iter().take(4).collect();
                r.cells = ms(known.into_iter().chain((0..7).map(|_| txt("–"))).collect());
            }
            r.me = x.subject == puuid;
            rows.push(r);
        }
    }
    data.rows = ms(rows);
    data.note = ss(if m.lite.is_some() { tr!("Partie lue sans le jeu. Ouvre VALORANT pour voir les stats des autres joueurs et le détail des manches.", "Game read without the client. Open VALORANT to see the other players' stats and the round details.") } else { "" });
    let place = d.places.values().find(|p| p.url == m.match_info.map_id);
    let mut tabs = vec![("resume", tr!("Résumé", "Summary"))];
    if me.is_some() && !rounds.is_empty() {
        tabs.extend([("temps", tr!("Temps forts", "Highlights")), ("analyse", tr!("Analyse", "Analysis")), ("duels", "Duels"), ("carte", tr!("Carte des duels", "Duel map")), ("eco", tr!("Économie", "Economy"))]);
    }
    if crate::visee::known(&m, &puuid) {
        tabs.insert(tabs.len().min(3), ("visee", tr!("Visée", "Aim")));
    }
    let tab = a.valo.mtab.clone();
    data.tabs = ms(tabs.iter().filter(|t| (t.0 != "carte" || place.is_some()) && (half.is_some() || !["temps", "eco"].contains(&t.0))).map(|(k, l)| opt(format!("vmtab:{k}"), l, tab == *k)).collect());
    data.tab = ss(&tab);
    match tab.as_str() {
        "analyse" => {
            let face = |id: &str| m.players.iter().find(|p| p.subject == id).and_then(|p| d.agents.get(&p.character_id.to_lowercase())).map(|x| ss(&x.icon));
            let ally = |id: &str| m.players.iter().any(|p| p.subject == id && p.team_id == my_team);
            let scores: Vec<(f64, f64)> = m.round_results.iter().flatten().map(|r| round_scores(r, &puuid)).collect();
            let top = scores.iter().map(|x| x.0.max(x.1)).fold(1.0, f64::max);
            data.rds = ms(m
                .round_results
                .iter()
                .flatten()
                .zip(&scores)
                .enumerate()
                .map(|(i, (r, (mine, avg)))| {
                    let mut kills: Vec<&VKill> = r.player_stats.iter().flat_map(|p| p.kills.iter().flatten()).collect();
                    kills.sort_by_key(|k| k.round_time);
                    let of = |own: bool| ms(kills.iter().filter(|k| ally(&k.killer) == own && ally(&k.victim) != own).filter_map(|k| face(&k.killer)).take(6).collect());
                    crate::VRd { n: ss((i + 1).to_string()), won: r.winning_team == my_team, a: of(true), b: of(false), value: ss((mine.round() as i64).to_string()), me: (mine / top) as f32, avg: (avg / top) as f32 }
                })
                .collect());
            let kept: Vec<(f64, f64)> = rounds.iter().zip(&scores).filter(|x| x.0.played()).map(|x| *x.1).collect();
            let n = kept.len().max(1) as f64;
            data.rd_text = ss(tf!("Ta moyenne : {}. Moyenne de la partie : {}.", "Your average: {}. Game average: {}.", (kept.iter().map(|x| x.0).sum::<f64>() / n).round(), (kept.iter().map(|x| x.1).sum::<f64>() / n).round()));
            let all: Vec<&VStat> = st.values().collect();
            let none = VStat::default();
            let mine = st.get(&puuid).unwrap_or(&none);
            let (mut scores, mut up, mut down) = (vec![], vec![], vec![]);
            for (label, f, dec, _) in METRICS {
                let vals: Vec<f64> = all.iter().map(|s| f(s)).collect();
                let (v, mean) = (f(mine), vals.iter().sum::<f64>() / vals.len() as f64);
                scores.push(score_view(&label, standing(v, &vals)));
                let gap = (v / mean.max(0.01) - 1.0) * 100.0;
                let line = tf!("{label} : {}, {:+.0} % par rapport à la moyenne de la partie.", "{label}: {}, {:+.0}% compared to the game average.", crate::lang::dec(format!("{v:.*}", dec)), gap);
                if gap >= 10.0 {
                    up.push(line);
                } else if gap <= -10.0 {
                    down.push(line);
                }
            }
            if mine.fk + mine.fd >= 3 {
                let line = tf!("Premiers duels : {} gagnés, {} perdus.", "First duels: {} won, {} lost.", mine.fk, mine.fd);
                if mine.fk > mine.fd { up.push(line) } else if mine.fd > mine.fk { down.push(line) }
            }
            data.scores = ms(scores);
            if let Some(p) = me {
                for (group, keys) in PERF_PARTS {
                    for (k, l) in keys {
                        match p.scores["TempValueL"][group][k].as_str() {
                            Some("double_up") => up.push(tf!("{l} : très au-dessus des joueurs de ton niveau.", "{l}: far above players of your level.")),
                            Some("up") => up.push(tf!("{l} : au-dessus des joueurs de ton niveau.", "{l}: above players of your level.")),
                            Some("down") => down.push(tf!("{l} : en dessous des joueurs de ton niveau.", "{l}: below players of your level.")),
                            Some("double_down") => down.push(tf!("{l} : très en dessous des joueurs de ton niveau.", "{l}: far below players of your level.")),
                            _ => {}
                        }
                    }
                }
            }
            data.x_good = ms(up.iter().map(ss).collect());
            data.x_work = ms(down.iter().map(ss).collect());
            let notes = me.into_iter().flat_map(|p| [(tr!("Score de performance sur 500", "Performance score out of 500"), "TempValueF"), (tr!("Combats", "Fights"), "TempValueG"), ("Assistance", "TempValueH")].map(|(l, k)| p.note(k).map(|n| stat(n.to_string(), l, if n >= 330 { 1 } else if n < 200 { 2 } else { 0 })))).flatten();
            data.x_stats = ms(notes.chain([(tr!("Manches gagnées en attaque", "Attack rounds won"), 0), (tr!("Manches gagnées en défense", "Defense rounds won"), 1)].iter().map(|(l, i)| (*l, v_sides(&m, &my_team)[*i])).filter(|x| x.1 .1 > 0).map(|(l, (w, n))| stat(tf!("{w} sur {n}", "{w} of {n}"), l, good(w * 2 >= n)))).collect());
        }
        "temps" => {
            let kbr = crate::valo_api::kills_by_round(&m, &puuid);
            if !kbr.is_empty() {
                let summary = kbr.iter().map(|(rn, k, w)| format!("M{rn}:{k}{}", if *w { "✓" } else { "·" })).collect::<Vec<_>>().join("  ");
                data.note = ss(tf!("Tués par manche : {summary}", "Kills per round: {summary}"));
            }
            data.x_cols = ms(vec![col(tr!("Période", "Period"), 0.0), col(tr!("Manches gagnées", "Rounds won"), 150.0), col("K / D / A", 130.0), col("ACS", 80.0), col("ADR", 80.0), col("HS", 80.0)]);
            data.x_rows = ms(crate::moments::halves(&m, &puuid)
                .iter()
                .map(|h| {
                    let mut c = txt(h.name);
                    c.sub = ss(h.side);
                    let r = h.rounds as f64;
                    let hits = h.hits.iter().sum::<i64>().max(1) as f64;
                    row(vec![c, toned(tf!("{} sur {}", "{} over {}", h.won, h.rounds), good(h.won * 2 >= h.rounds)), txt(h.kda.map(|x| x.to_string()).join(" / ")), txt(((h.score / r).round() as i64).to_string()), txt(((h.dmg as f64 / r).round() as i64).to_string()), txt(pct(h.hits[0] as f64 / hits))], "")
                })
                .collect());
            data.m_cols = ms(vec![col("Moment", 0.0), col(tr!("Manche", "Round"), 90.0), col(tr!("Éliminés", "Killed"), 220.0), col(tr!("Résultat", "Result"), 120.0)]);
            data.m_rows = ms(crate::moments::highlights(&m, &puuid)
                .iter()
                .map(|x| row(vec![txt(&x.label), txt((x.round + 1).to_string()), crate::match_tabs::icons(x.victims.iter().map(|v| face(v)).collect()), toned(if x.won { tr!("Gagnée", "Won") } else { tr!("Perdue", "Lost") }, good(x.won))], format!("#vmoment:{}", x.round)))
                .collect());
        }
        "visee" => crate::visee::fill(a, &m, &d, &puuid, &mut data),
        "duels" => {
            let duels = v_duels(&m, &puuid);
            let mut list: Vec<(&VPlayer, (i64, i64))> = m.players.iter().filter(|x| x.team_id != my_team || (teams.len() == 1 && x.subject != puuid)).map(|x| (x, duels.get(&x.subject).copied().unwrap_or_default())).collect();
            list.sort_by_key(|x| std::cmp::Reverse((x.1 .0 - x.1 .1, x.1 .0)));
            data.x_cols = ms(vec![col(tr!("Adversaire", "Opponent"), 0.0), col(tr!("Rang", "Rank"), 70.0), col(tr!("Tu l'as éliminé", "You killed them"), 140.0), col(tr!("T'a éliminé", "Killed you"), 140.0), col(tr!("Écart", "Gap"), 90.0)]);
            data.x_rows = ms(list
                .iter()
                .map(|(x, (k, v))| {
                    let mut c = iconed(label(&x.subject), agent_icon(&d, &x.character_id));
                    c.sub = ss(d.agents.get(&x.character_id.to_lowercase()).map(|y| y.name.clone()).unwrap_or_default());
                    let mut rk = txt("–");
                    if let Some(t) = d.tiers.get(&x.competitive_tier).filter(|_| x.competitive_tier > 2) {
                        rk = txt("");
                        rk.kind = 2;
                        rk.icons = ms(vec![ss(&t.icon)]);
                    }
                    row(vec![c, rk, txt(k.to_string()), txt(v.to_string()), toned(if k == v { "0".into() } else { signed(k - v) }, if k > v { 1 } else if k < v { 2 } else { 4 })], format!("v-profil/{}", x.subject))
                })
                .collect());
            if teams.len() > 1 {
                let (allies, enemies, grid) = crate::valo_api::duel_matrix(&m, &my_team);
                let mut rows_all: Vec<crate::TRow> = data.x_rows.iter().collect();
                let mut hdr = row(vec![toned(tr!("Matrice 5×5 (alliés vs ennemis)", "5×5 matrix (allies vs enemies)"), 0), txt(""), txt(""), txt(""), txt("")], String::new());
                hdr.header = true;
                rows_all.push(hdr);
                for (ai, ag_id) in allies.iter().enumerate() {
                    let ag_name = d.agents.get(&ag_id.to_lowercase()).map(|y| y.name.clone()).unwrap_or_else(|| "?".into());
                    let summary = enemies
                        .iter()
                        .enumerate()
                        .map(|(ei, e_ag)| {
                            let en = d.agents.get(&e_ag.to_lowercase()).map(|y| y.name.chars().take(3).collect::<String>()).unwrap_or_else(|| "?".into());
                            let (k, dd) = grid[ai][ei];
                            format!("{en} {k}-{dd}")
                        })
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let tk: i64 = grid[ai].iter().map(|x| x.0).sum();
                    let td: i64 = grid[ai].iter().map(|x| x.1).sum();
                    rows_all.push(row(vec![iconed(ag_name, agent_icon(&d, ag_id)), txt(summary), txt(tk.to_string()), txt(td.to_string()), toned(signed(tk - td), good(tk >= td))], String::new()));
                }
                data.x_rows = ms(rows_all);
            }
        }
        "carte" => {
            if let Some(p) = place {
                let what = a.valo.dots.clone();
                let mut dots = vec![];
                for k in rounds.iter().flat_map(|r| r.player_stats.iter()).flat_map(|p| p.kills.iter().flatten()) {
                    let tone = if k.killer == puuid && k.victim != puuid { 1 } else if k.victim == puuid { 2 } else { 0 };
                    let keep = match what.as_str() {
                        "kills" => tone == 1,
                        "morts" => tone == 2,
                        _ => tone > 0,
                    };
                    if let (true, Some(l)) = (keep, k.victim_location) {
                        let (x, y) = p.place(l.x, l.y);
                        dots.push(VDot { x: x as f32, y: y as f32, tone });
                    }
                }
                data.mini = ss(&p.mini);
                data.dots = ms(dots);
                data.dot_opts = ms([("tout", tr!("Tout", "All")), ("kills", tr!("Tes éliminations", "Your kills")), ("morts", tr!("Tes morts", "Your deaths"))].iter().map(|(k, l)| opt(format!("vdots:{k}"), l, what == *k)).collect());
            }
        }
        "eco" => {
            data.x_cols = ms(vec![col(tr!("Achat de ton équipe", "Your team's buy"), 0.0), col(tr!("Manches", "Rounds"), 90.0), col(tr!("Gagnées", "Won"), 90.0), col(tr!("Winrate", "Win rate"), 90.0), col(tr!("Équipement moyen", "Average loadout"), 150.0), col(tr!("Équipement adverse", "Enemy loadout"), 160.0)]);
            data.x_rows = ms(eco_rows(&eco, &eco_enemy, &rounds, &my_team));
        }
        _ => {}
    }
    a.data().set_vmatch(data);
}

pub fn round_scores(r: &crate::valo_api::VRound, who: &str) -> (f64, f64) {
    let mine = r.player_stats.iter().find(|p| p.subject == who).map(|p| p.score).unwrap_or(0.0);
    (mine, r.player_stats.iter().map(|p| p.score).sum::<f64>() / r.player_stats.len().max(1) as f64)
}

const PERF_PARTS: [(&str, &[(&str, Tr)]); 2] = [
    ("TempValueP", &[("damage", Tr("Dégâts", "Damage")), ("killImpact", Tr("Impact des éliminations", "Kill impact")), ("deathImpact", Tr("Impact de tes morts", "Death impact")), ("trades", Tr("Échanges", "Trades"))]),
    ("TempValueQ", &[("assists", Tr("Assistances", "Assists")), ("plants", Tr("Poses de spike", "Spike plants")), ("defuses", Tr("Désamorçages", "Defuses")), ("utilityUsage", Tr("Usage des compétences", "Ability usage"))]),
];

pub fn open_live(a: &mut App) {
    a.valo.live = None;
    close_gear(a);
    vdata_ready(a, |a| {
        render_live(a);
        load_live(a);
    });
    render_live(a);
    crate::valo_meta::warm(a, render_live);
    let gen = a.gen;
    spawn(async move {
        loop {
            let (tx, rx) = tokio::sync::oneshot::channel();
            on_ui(move |a| {
                let alive = a.gen == gen;
                let pre = a.vph.as_deref() == Some("PREGAME");
                if alive && a.valo.d.is_some() {
                    load_live(a);
                } else if alive {
                    vdata_ready(a, load_live);
                }
                let _ = tx.send((alive, pre));
            });
            let (alive, pre) = rx.await.unwrap_or((false, false));
            if !alive {
                return;
            }
            tokio::time::sleep(Duration::from_secs(if pre { 3 } else { 15 })).await;
        }
    });
}

const SHOWN: [&str; 3] = ["9c82e19d-4575-0200-1a81-3eacf00cf872", "ee8e8d15-496b-07ac-e5f6-8fae5d4c7b1a", "2f59173c-4bed-b6c3-2191-dea9b58be9c7"];

pub fn parse_gear(g: &Value, players: &[LiveP]) -> HashMap<String, LiveGear> {
    let id = |v: &Value| v.as_str().unwrap_or_default().to_lowercase();
    let mut out = HashMap::new();
    for (i, x) in g["Loadouts"].as_array().into_iter().flatten().enumerate() {
        let l = if x["Loadout"].is_object() { &x["Loadout"] } else { x };
        let who = l["Subject"].as_str().or(players.get(i).map(|p| p.puuid.as_str())).unwrap_or_default();
        let worn = |arm: &Value, socket: &str| arm["Sockets"].as_object().and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(socket))).map(|x| id(&x.1["Item"]["ID"])).unwrap_or_default();
        let arms = l["Items"].as_object().into_iter().flatten().map(|(k, v)| (k.to_lowercase(), (worn(v, "bcef87d6-209b-46c6-8b19-fbe40bd95abc"), worn(v, "3ad1b2b2-acdb-4524-852f-954a76ddae0a"), worn(v, "dd3bf334-87f3-40bd-b043-682a57a8dc3a")))).collect();
        let list = |v: &Value, key: &str| v.as_array().into_iter().flatten().map(|x| id(&x[key])).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        let mut sprays = list(&l["Expressions"]["AESSelections"], "AssetID");
        if sprays.is_empty() {
            sprays = list(&l["Sprays"]["SpraySelections"], "SprayID");
        }
        out.insert(who.to_string(), LiveGear { arms, sprays });
    }
    out
}

fn worn_skin<'a>(d: &'a VD, skin: &str, chroma: &str) -> Option<(&'a Skin, &'a str, &'a str)> {
    let s = d.skins.iter().find(|s| s.id == skin)?;
    match s.chromas.iter().skip(1).find(|c| c.0 == chroma && !c.2.is_empty()) {
        Some(c) => Some((s, c.2.as_str(), c.1.as_str())),
        None => Some((s, s.pic.as_str(), "")),
    }
}

fn veiled(_p: &LiveP, _me: &str) -> bool {
    false
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Worn {
    p: LiveP,
    gear: LiveGear,
    at: i64,
}

pub fn card_of(puuid: &str) -> Option<String> {
    if puuid.is_empty() {
        return None;
    }
    crate::store::get(&format!("rw-card-{}", puuid.to_lowercase())).filter(|s| !s.is_empty())
}

pub fn keep_card_for(a: &App, puuid: &str, card: &str) {
    let cid = card.trim().to_lowercase();
    if cid.is_empty() {
        return;
    }
    let url = format!("https://media.valorant-api.com/playercards/{cid}/smallart.png");
    if !puuid.is_empty() {
        let key = format!("rw-card-{}", puuid.to_lowercase());
        if crate::store::get(&key).as_deref() != Some(url.as_str()) {
            crate::store::set(&key, url.clone());
        }
    }
    if puuid.is_empty() || a.vself.as_deref() == Some(puuid) {
        crate::jeux_stats::keep_account(a, "valo", "VALORANT", "", &url);
    }
}

fn worn_slot(id: &str) -> String {
    format!("rw-skins-{id}")
}

fn keep_worn(game: &LiveGame, friends: &Value) {
    let mates: Vec<&str> = friends["friends"].as_array().into_iter().flatten().filter_map(|f| f["puuid"].as_str()).collect();
    for p in game.players.iter().filter(|p| mates.contains(&p.puuid.as_str())) {
        if let Some(gear) = game.gear.get(&p.puuid).filter(|g| !g.arms.is_empty()) {
            crate::store::save(&worn_slot(&p.puuid), &Worn { p: p.clone(), gear: gear.clone(), at: crate::text::now_ms() });
        }
    }
}

fn live_menu(id: &str, hidden: bool, me: bool, near: bool) -> Vec<Opt> {
    let all = [("go:v-profil/", tr!("Voir le profil", "View profile"), !hidden), ("vlive-gear:", tr!("Voir tout l'équipement", "View full loadout"), true), ("vlive-inv:", tr!("Inviter dans le groupe", "Invite to party"), !hidden && !me && !near), ("vlive-ami:", tr!("Ajouter en ami", "Add friend"), !hidden && !me), ("vlive-copy:", tr!("Copier le Riot ID", "Copy Riot ID"), !hidden)];
    all.iter().filter(|x| x.2).map(|x| opt(format!("{}{id}", x.0), x.1, false)).collect()
}

fn close_gear(a: &mut App) {
    if a.valo.gear.take().is_some() {
        a.data().set_vgear(VLiveGear::default());
    }
}

fn open_gear(a: &mut App, id: &str) {
    a.valo.gear = Some(id.to_string());
    if a.valo.d.is_none() {
        vdata_ready(a, |a| render_gear(a));
    }
    render_gear(a);
    if a.valo.things.is_some() {
        return;
    }
    spawn(async move {
        if let Ok(t) = v_things().await {
            on_ui(move |a| {
                a.valo.things = Some(t);
                render_gear(a);
            });
        }
    });
}

fn arms_of(st: &ValoState, d: &VD, gear: &LiveGear) -> Vec<(bool, VGearItem)> {
    let thing = |id: &str| st.things.as_ref().and_then(|t| t.get(id)).cloned().unwrap_or_default();
    let mut arms: Vec<(bool, VGearItem)> = d
        .arms
        .iter()
        .filter_map(|arm| {
            let (skin, chroma, charm) = gear.arms.get(&arm.id)?;
            let charm = ss(thing(charm).1);
            Some(match worn_skin(d, skin, chroma) {
                Some((s, pic, tone)) => (true, VGearItem { pic: ss(pic), gun: ss(&arm.name), name: ss(&s.name), sub: ss(tone), charm, color: slint::Color::from_argb_encoded(0xff000000 | crate::valo_meta::rarity(&s.tier).map_or(0x9d95a3, |r| r.1)) }),
                None => (false, VGearItem { pic: ss(&arm.pic), gun: ss(&arm.name), name: ss(d.plain.get(skin).map_or(tr!("Apparence de base", "Standard look"), |x| x.as_str())), charm, ..Default::default() }),
            })
        })
        .collect();
    arms.sort_by_key(|x| !x.0);
    arms
}

fn render_gear(a: &App) {
    let st = &a.valo;
    let (Some(id), Some(d)) = (&st.gear, &st.d) else { return };
    let now = st.live.as_ref().and_then(|g| Some(Worn { p: g.players.iter().find(|p| &p.puuid == id)?.clone(), gear: g.gear.get(id).cloned().unwrap_or_default(), at: 0 }));
    let live = now.is_some();
    let Some(Worn { p, gear, at }) = now.or_else(|| crate::store::load(&worn_slot(id))) else {
        a.data().set_vgear(VLiveGear { open: true, title: ss(tr!("Skins pas encore vus", "Skins not seen yet")), note: ss(tr!("Riot montre les skins d'un joueur seulement pendant une partie avec lui. Joue avec cet ami : Kairo les gardera ici.", "Riot only shows a player's skins during a match with them. Play with this friend and Kairo will keep them here.")), ..Default::default() });
        return;
    };
    let hidden = false;
    let agent = d.agents.get(&p.agent.to_lowercase());
    let name = st.names.get(id).map(|n| n.game_name.clone()).filter(|n| !hidden && !n.is_empty()).or(agent.map(|x| x.name.clone()));
    let thing = |id: &str| st.things.as_ref().and_then(|t| t.get(id)).cloned().unwrap_or_default();
    let arms: Vec<VGearItem> = arms_of(st, d, &gear).into_iter().map(|x| x.1).collect();
    let sprays: Vec<VGearItem> = gear.sprays.iter().map(|x| thing(x)).filter(|x| !x.1.is_empty()).map(|x| VGearItem { name: ss(x.0), pic: ss(x.1), ..Default::default() }).collect();
    a.data().set_vgear(VLiveGear {
        open: true,
        loading: st.things.is_none(),
        title: ss(name.map_or(tr!("Équipement", "Loadout").to_string(), |n| tf!("Équipement : {n}", "Loadout: {n}"))),
        sub: ss(if !live { tf!("Vus {}", "Seen {}", crate::text::ago(at)) } else if hidden { tr!("Joueur masqué", "Hidden player").to_string() } else { agent.map(|x| x.name.clone()).unwrap_or_default() }),
        face: ss(agent.map(|x| x.icon.clone()).unwrap_or_default()),
        note: ss(if arms.is_empty() { tr!("Riot n'a pas encore donné les armes de ce joueur. Réessaie dans quelques secondes.", "Riot hasn't shared this player's weapons yet. Try again in a few seconds.") } else { "" }),
        card: ss(if p.card.is_empty() { String::new() } else { format!("https://media.valorant-api.com/playercards/{}/largeart.png", p.card) }),
        card_name: ss(thing(&p.card).0),
        player_title: ss(thing(&p.title).0),
        arms: ms(arms.chunks(4).map(|x| ms(x.to_vec())).collect()),
        sprays: ms(sprays),
    });
}

fn reach(a: &mut App, id: &str, friend: bool) {
    let open = a.valo.live.as_ref().is_some_and(|g| g.players.iter().any(|p| p.puuid == id));
    let name = a.valo.names.get(id).filter(|n| open && !n.game_name.is_empty()).cloned();
    let (Some(n), Some(me)) = (name, a.vself.clone()) else { return a.toast(tr!("Le Riot ID de ce joueur n'est pas disponible", "This player's Riot ID isn't available")) };
    if a.valo.sending {
        return;
    }
    a.valo.sending = true;
    spawn(async move {
        let r = if friend { v_befriend(&n.game_name, &n.tag_line).await } else { v_invite(&me, &n.game_name, &n.tag_line).await };
        on_ui(move |a| {
            a.valo.sending = false;
            let who = format!("{}#{}", n.game_name, n.tag_line);
            a.toast(match r {
                Ok(()) if friend => tf!("Demande d'ami envoyée à {who}", "Friend request sent to {who}"),
                Ok(()) => tf!("Invitation envoyée à {who}", "Invite sent to {who}"),
                Err(e) if friend && (e.starts_with("400") || e.starts_with("409")) => tf!("Riot refuse la demande pour {who} : vous êtes peut-être déjà amis, ou une demande attend déjà.", "Riot refused the request for {who}: you may already be friends, or a request is already pending."),
                Err(e) => friendly_error(&e),
            });
        });
    });
}

fn find_groups(a: &App, me: String, key: String) {
    let Some(game) = &a.valo.live else { return };
    let ranked = game.queue == "competitive";
    let now = game.id.clone();
    let teams: Vec<(String, String)> = game.players.iter().filter(|p| !veiled(p, &me)).map(|p| (p.puuid.clone(), p.team.clone())).collect();
    let known = a.valo.parties.clone();
    let mine = me.clone();
    spawn(async move {
        tokio::time::sleep(Duration::from_secs(if crate::net::faked() { 1 } else { 8 })).await;
        let mut lists = vec![];
        for (p, team) in &teams {
            let list: Vec<String> = v_recent(p, ranked).await.into_iter().filter(|x| *x != now).collect();
            lists.push((p.clone(), team.clone(), list));
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        let mut seen = vec![];
        for id in shared_matches(&lists, &known, &me).into_iter().take(8) {
            seen.extend(v_match(&id).await.ok());
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        on_ui(move |a| {
            if a.valo.guess_key == key {
                a.valo.guess = probable_groups(&teams, &seen, &a.valo.parties, &me);
                render_live(a);
            }
        });
        lists.sort_by_key(|x| x.0 != mine);
        for (p, _, list) in lists {
            let many = if p == mine { crate::valo_direct::MINE } else { crate::valo_direct::GAMES };
            let mut got = vec![];
            for id in list.iter().take(many) {
                got.extend(v_match(id).await.ok());
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            let r = crate::valo_direct::recent(got.iter().map(|m| m.as_ref()), &p);
            let (tx, rx) = tokio::sync::oneshot::channel();
            on_ui(move |a| {
                let on = matches!(a.vph.as_deref(), Some("PREGAME" | "INGAME"));
                if on && r.games > 0 {
                    a.valo.recent.insert(p, r);
                    render_live(a);
                }
                let _ = tx.send(on);
            });
            if !rx.await.unwrap_or(false) {
                return;
            }
        }
    });
}

fn steady(old: &VLiveData, teams: Vec<VLiveTeam>) -> ModelRc<VLiveTeam> {
    let same = old.teams.row_count() == teams.len() && old.teams.iter().zip(&teams).all(|(o, n)| o.rows.row_count() == n.rows.row_count() && o.rows.iter().zip(n.rows.iter()).all(|(x, y)| x.id == y.id));
    if !same {
        return ms(teams);
    }
    for (i, mut team) in teams.into_iter().enumerate() {
        let Some(o) = old.teams.row_data(i) else { continue };
        for (k, mut r) in team.rows.iter().enumerate() {
            if let Some(x) = o.rows.row_data(k) {
                r.skins = crate::refill(x.skins, r.skins.iter().collect());
                r.form = crate::refill(x.form, r.form.iter().collect());
                r.menu = crate::refill(x.menu, r.menu.iter().collect());
            }
            o.rows.set_row_data(k, r);
        }
        team.rows = o.rows;
        old.teams.set_row_data(i, team);
    }
    old.teams.clone()
}

fn range(map: &str) -> bool {
    map.contains("/Poveglia")
}

pub fn parse_live(m: &Value, pre: bool) -> LiveGame {
    let raw = if pre { m["AllyTeam"]["Players"].as_array() } else { m["Players"].as_array() };
    let ally = m["AllyTeam"]["TeamID"].as_str().unwrap_or_default();
    let queue = m["QueueID"].as_str().or(m["MatchmakingData"]["QueueID"].as_str()).unwrap_or_default();
    let players = raw
        .into_iter()
        .flatten()
        .map(|x| LiveP {
            puuid: x["Subject"].as_str().unwrap_or_default().into(),
            agent: if range(m["MapID"].as_str().unwrap_or_default()) { String::new() } else { x["CharacterID"].as_str().unwrap_or_default().into() },
            team: if queue == "deathmatch" { String::new() } else { x["TeamID"].as_str().unwrap_or(ally).into() },
            incognito: x["PlayerIdentity"]["Incognito"] == true,
            level: x["PlayerIdentity"]["AccountLevel"].as_i64().unwrap_or(0),
            locked: if pre { Some(x["CharacterSelectionState"] == "locked") } else { None },
            card: x["PlayerIdentity"]["PlayerCardID"].as_str().unwrap_or_default().to_lowercase(),
            title: x["PlayerIdentity"]["PlayerTitleID"].as_str().unwrap_or_default().to_lowercase(),
        })
        .collect();
    LiveGame { id: m["ID"].as_str().or(m["MatchID"].as_str()).unwrap_or_default().into(), map: m["MapID"].as_str().unwrap_or_default().into(), queue: queue.into(), players, ..Default::default() }
}

pub fn load_live(a: &mut App) {
    let phase = a.vph.clone().unwrap_or_default();
    let local_live = phase == "PREGAME" || phase == "INGAME";
    let remote_me = if !local_live { a.vself.clone().filter(|p| !p.is_empty() && crate::riot_web::accounts().iter().any(|x| &x.puuid == p)) } else { None };
    if !local_live && remote_me.is_none() {
        if a.valo.live.take().is_some() {
            close_gear(a);
            render_live(a);
        }
        return;
    }
    let Some(me) = remote_me.clone().or_else(|| crate::riot_web::here().map(|x| x.puuid)).or_else(|| a.vself.clone()) else { return };
    spawn(async move {
        let (phase_found, r, seen, gear, mates) = crate::riot_web::as_account(me.clone(), async {
            let candidates: Vec<(bool, &str)> = if local_live {
                vec![(phase == "PREGAME", if phase == "PREGAME" { "pregame" } else { "core-game" })]
            } else {
                vec![(false, "core-game"), (true, "pregame")]
            };
            let mut picked: Option<(bool, &str, Value)> = None;
            for (pre, base) in candidates {
                if let Ok(p) = valo("glz", "GET", &format!("/{base}/v1/players/{me}"), None).await {
                    let mid = p["MatchID"].as_str().unwrap_or_default();
                    if !mid.is_empty() {
                        if let Ok(m) = valo("glz", "GET", &format!("/{base}/v1/matches/{mid}"), None).await {
                            picked = Some((pre, base, m));
                            break;
                        }
                    }
                }
            }
            let Some((pre, base, m)) = picked else { return (String::new(), Err(String::new()), Value::Null, Err(String::new()), Ok(Value::Null)) };
            let game = parse_live(&m, pre);
            let gear = format!("/{base}/v1/matches/{}/loadouts", game.id);
            let (seen, gear, mates) = if local_live {
                tokio::join!(valo("local", "GET", "/chat/v4/presences", None), valo("glz", "GET", &gear, None), valo("local", "GET", "/chat/v4/friends", None))
            } else {
                (Ok(Value::Null), valo("glz", "GET", &gear, None).await, Ok(Value::Null))
            };
            (if pre { "PREGAME" } else { "INGAME" }.to_string(), Ok(game), seen.unwrap_or(Value::Null), gear, mates)
        })
        .await;
        let Ok(mut game) = r else {
            if remote_me.is_some() {
                on_ui(|a| {
                    if a.vph.is_none() && a.valo.live.take().is_some() {
                        close_gear(a);
                        render_live(a);
                    }
                });
            }
            return;
        };
        let pre = phase_found == "PREGAME";
        let id = game.id.clone();
        game.score = if pre || !local_live { None } else { round_score(&seen, &me) };
        game.gear = gear.map(|g| parse_gear(&g, &game.players)).unwrap_or_default();
        keep_worn(&game, &mates.unwrap_or(Value::Null));
        let ids: Vec<String> = game.players.iter().map(|p| p.puuid.clone()).collect();
        let parties = crate::riot_web::as_account(me.clone(), v_parties(&seen, &ids, &me)).await;
        on_ui(move |a| {
            if local_live && a.vph.as_deref() != Some(phase.as_str()) {
                return;
            }
            a.valo.pre = pre;
            let with_me = |p: &LiveP| parties.get(&me).is_some_and(|x| parties.get(&p.puuid) == Some(x)) || a.valo.live.as_ref().is_some_and(|g| g.id == id && g.players.iter().any(|x| x.puuid == p.puuid && !x.incognito));
            game.players.iter_mut().filter(|p| with_me(p)).for_each(|p| p.incognito = false);
            if a.valo.log_id != id {
                a.valo.log_id = id.clone();
                a.valo.log.clear();
                a.valo.seen = (0, 0);
                a.valo.guess.clear();
            }
            if let Some(now) = game.score {
                if a.valo.log.is_empty() {
                    note_score(&mut a.valo.seen, &mut a.valo.log, now);
                } else {
                    game.score = Some(a.valo.seen);
                }
            }
            if let Some(old) = a.valo.live.as_ref().filter(|g| g.id == id && game.gear.is_empty()) {
                game.gear = old.gear.clone();
            }
            let key = format!("{id}:{}", ids.len());
            let shown: Vec<String> = game.players.iter().map(|p| p.puuid.clone()).collect();
            let rated: Vec<String> = game.players.iter().filter(|p| !veiled(p, &me)).map(|p| p.puuid.clone()).collect();
            let teams = game.queue != "deathmatch";
            if !pre {
                a.valo.last = id;
            }
            if let Some(card) = game.players.iter().find(|p| p.puuid == me).map(|p| p.card.clone()).filter(|c| !c.is_empty()) {
                keep_card_for(a, &me, &card);
            }
            a.valo.parties = parties;
            a.valo.live = Some(game);
            ask_names(a, shown);
            if teams && a.valo.guess_key != key {
                a.valo.guess_key = key.clone();
                find_groups(a, me, key);
            }
            if a.valo.gear.is_some() && a.data().get_vgear().arms.row_count() == 0 {
                render_gear(a);
            }
            let need: Vec<String> = rated.iter().filter(|p| !a.valo.ranks.contains_key(*p) && a.valo.asked.insert(format!("rang:{p}"))).cloned().collect();
            for p in need {
                spawn(async move {
                    let (r, u) = tokio::join!(try_rank(&p), v_rr_updates(&p));
                    let form: Vec<i64> = u.iter().take(5).map(|x| x.1.earned).collect();
                    let Some(r) = r else {
                        tokio::time::sleep(Duration::from_secs(20)).await;
                        return on_ui(move |a| {
                            a.valo.asked.remove(&format!("rang:{p}"));
                        });
                    };
                    on_ui(move |a| {
                        a.valo.asked.remove(&format!("rang:{p}"));
                        a.valo.ranks.insert(p.clone(), r);
                        a.valo.forms.insert(p, form);
                        render_live(a);
                    });
                });
            }
            render_live(a);
        });
    });
}

fn spike_slot() -> &'static std::sync::Mutex<Option<std::time::Instant>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Option<std::time::Instant>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

fn spike_started() -> Option<std::time::Instant> {
    let mut slot = spike_slot().lock().unwrap();
    if slot.is_some_and(|t| t.elapsed().as_secs_f64() >= 45.0) {
        *slot = None;
    }
    *slot
}

fn toggle_spike() -> bool {
    let mut slot = spike_slot().lock().unwrap();
    if slot.is_some() {
        *slot = None;
        false
    } else {
        *slot = Some(std::time::Instant::now());
        true
    }
}

pub fn render_live(a: &mut App) {
    let st = &a.valo;
    let phase = a.vph.clone().unwrap_or_default();
    let active = phase == "PREGAME" || phase == "INGAME";
    let (Some(game), Some(d)) = (&st.live, &st.d) else {
        crate::overlay::show_valo(None, false);
        if !active {
            crate::telephone::on_valo(None, &[]);
        }
        let mine = own(a);
        let rank = match (&st.d, &st.rank, &mine) {
            (Some(d), Some(r), Some(_)) => tier_rank(d, r.tier, Some(r.rr), "", String::new()),
            _ => RankRow::default(),
        };
        let last = mine.as_ref().and_then(|m| m.1.first()).map(|x| x.0.match_info.map_id.clone()).unwrap_or_default();
        let splash = st.d.as_ref().and_then(|d| d.maps.get(&last)).map(|x| x.2.clone()).unwrap_or_default();
        a.data().set_vlive(VLiveData { overlay: settings().ov_valo, waiting: true, own: mine.is_some() && st.rows.as_ref().is_some_and(|r| r.row_count() > 0), rank, splash: ss(splash), status: ss(if active { tr!("Chargement de la partie", "Loading the game") } else { tr!("En attente d'une partie", "Waiting for a game") }), ..Default::default() });
        crate::valo_meta::render_maps(a);
        return;
    };
    let self_ = crate::riot_web::here().map(|x| x.puuid).or_else(|| a.vself.clone()).unwrap_or_default();
    let my_team = game.players.iter().find(|p| p.puuid == self_).map(|p| p.team.clone()).unwrap_or_default();
    let mut teams = vec![my_team.clone()];
    for p in &game.players {
        if !teams.contains(&p.team) {
            teams.push(p.team.clone());
        }
    }
    let group = |id: &str| st.parties.get(id).or(st.guess.get(id)).map_or("", |x| x.as_str());
    let guessed: HashSet<&str> = game.players.iter().filter(|p| !st.parties.contains_key(&p.puuid)).filter_map(|p| st.guess.get(&p.puuid)).map(|x| x.as_str()).collect();
    let mut party = party_marks(&game.players.iter().map(|p| (p.puuid.as_str(), group(&p.puuid), p.team.as_str())).collect::<Vec<_>>(), &self_);
    for (_, mark) in party.iter_mut().filter(|x| guessed.contains(group(x.0))) {
        mark.0.push_str(tr!(" probable", " (likely)"));
    }
    let near = |id: &str| id == self_ || st.parties.get(id).is_some_and(|x| st.parties.get(&self_) == Some(x));
    let pre = phase == "PREGAME";
    let locked = game.players.iter().filter(|p| p.locked == Some(true)).count();
    let tlist: Vec<VLiveTeam> = teams
        .iter()
        .filter(|t| !t.is_empty() || teams.len() == 1)
        .map(|t| {
            let list: Vec<&LiveP> = game.players.iter().filter(|p| &p.team == t).collect();
            let tiers: Vec<i64> = list.iter().filter(|p| !veiled(p, &self_)).filter_map(|p| st.ranks.get(&p.puuid).map(|r| r.tier)).filter(|x| *x > 2).collect();
            let avg = if tiers.is_empty() { 0 } else { (tiers.iter().sum::<i64>() as f64 / tiers.len() as f64).round() as i64 };
            let at = d.tiers.get(&avg).filter(|_| avg > 0);
            let mut seen = vec![];
            let mut parties = vec![];
            for p in &list {
                if let Some(x) = party.get(&p.puuid) {
                    if !seen.contains(&x.1) {
                        seen.push(x.1);
                        parties.push(VParty { text: ss(&x.0), color: crate::history::mark_color(Some(x)) });
                    }
                }
            }
            let rows = list
                .iter()
                .map(|p| {
                    let ag = d.agents.get(&p.agent.to_lowercase());
                    let hidden = false;
                    let name = st.names.get(&p.puuid);
                    let veil = veiled(p, &self_);
                    let r = st.ranks.get(&p.puuid).filter(|_| !veil);
                    let tier = r.and_then(|r| d.tiers.get(&r.tier).filter(|_| r.tier > 2));
                    let form = st.forms.get(&p.puuid).filter(|_| !veil);
                    let past = st.recent.get(&p.puuid).filter(|_| !veil);
                    let net: i64 = form.map(|f| f.iter().sum()).unwrap_or(0);
                    let pinfo = party.get(&p.puuid);
                    let gear = game.gear.get(&p.puuid);
                    let skins: Vec<_> = SHOWN.iter().filter_map(|g| gear?.arms.get(*g)).filter_map(|w| worn_skin(d, &w.0, &w.1)).map(|x| ss(x.1)).collect();
                    VLiveRow {
                        id: ss(&p.puuid),
                        tint: ag.filter(|x| !x.tint.is_empty()).map(|x| hex_color(&x.tint)).unwrap_or_default(),
                        menu: ms(live_menu(&p.puuid, hidden, p.puuid == self_, near(&p.puuid))),
                        skins: ms(skins),
                        me: p.puuid == self_,
                        hidden,
                        route: ss(if hidden { String::new() } else { format!("v-profil/{}", p.puuid) }),
                        face: ss(ag.map(|x| x.icon.clone()).unwrap_or_default()),
                        hover: p.locked == Some(false),
                        role_icon: ss(ag.map(|x| x.role_icon.clone()).unwrap_or_default()),
                        name: ss(if hidden { tr!("Joueur masqué", "Hidden player").to_string() } else { name.map(|n| n.game_name.clone()).unwrap_or_else(|| "…".into()) }),
                        tag: ss(if hidden { String::new() } else { name.map(|n| n.tag_line.clone()).unwrap_or_default() }),
                        sub: ss(ag.map(|x| x.name.clone()).unwrap_or_else(|| tr!("Pas encore choisi", "Not picked yet").into())),
                        party: crate::history::mark_label(pinfo),
                        party_color: crate::history::mark_color(pinfo),
                        in_party: pinfo.is_some(),
                        locked: p.locked == Some(true),
                        level: ss(if veil { String::new() } else if p.level > 0 { tf!("niv. {}", "lv. {}", p.level) } else { tr!("niveau masqué", "hidden level").into() }),
                        loaded: veil || r.is_some(),
                        rank_icon: ss(tier.or_else(|| d.tiers.get(&0).filter(|_| !veil)).map(|x| x.icon.clone()).unwrap_or_default()),
                        rank: ss(match (tier, r) {
                            (Some(t), Some(r)) if r.rr < 0 => t.name.clone(),
                            (Some(t), Some(r)) => format!("{}, {} RR", t.name, r.rr),
                            _ if veil => tr!("Stats masquées", "Hidden stats").to_string(),
                            _ => tr!("Non classé", "Unrated").to_string(),
                        }),
                        rank_color: tier.map(|t| hex_color(&t.color)).unwrap_or(crate::lol::plain_color()),
                        peak: ss(r.filter(|r| r.peak > 2).and_then(|r| d.tiers.get(&r.peak)).map(|t| format!("Max {}", t.name)).unwrap_or_else(|| if veil { "" } else { tr!("Pas de rang max", "No peak rank") }.into())),
                        wr: ss(r.filter(|r| r.games > 0).map(|r| pct(r.wins as f64 / r.games as f64)).unwrap_or_else(|| "–".into())),
                        wr_tone: r.map(|r| good(r.games > 0 && r.wins as f64 / r.games.max(1) as f64 >= 0.5)).unwrap_or(4),
                        games: ss(r.filter(|r| r.games > 0).map(|r| tf!("{} parties", "{} games", r.games)).unwrap_or_default()),
                        hs: ss(past.and_then(|x| x.hs()).map_or("–".into(), pct)),
                        kd: ss(past.and_then(|x| x.kd()).map_or("–".into(), d2)),
                        kd_tone: past.and_then(|x| x.kd()).map_or(4, |k| good(k >= 1.0)),
                        form: ms(form.map(|f| f.iter().rev().map(|x| *x as i32).collect()).unwrap_or_default()),
                        net: ss(if form.is_some_and(|f| !f.is_empty()) { format!("{} RR", signed(net)) } else { "–".to_string() }),
                        net_tone: good(net >= 0),
                    }
                })
                .collect();
            VLiveTeam {
                title: ss(if game.queue == "deathmatch" { tr!("Joueurs", "Players") } else if *t == my_team { tr!("Ton équipe", "Your team") } else { tr!("Adversaires", "Enemies") }),
                mine: *t == my_team,
                parties: ms(parties),
                avg_icon: ss(at.map(|x| x.icon.clone()).unwrap_or_default()),
                avg: ss(at.map(|x| x.name.clone()).unwrap_or_default()),
                avg_color: at.map(|x| hex_color(&x.color)).unwrap_or_default(),
                rows: ms(rows),
            }
        })
        .collect();
    let map = d.maps.get(&game.map);
    let taken: Vec<String> = game.players.iter().filter(|p| p.locked == Some(true)).map(|p| p.agent.to_lowercase()).collect();
    let picks = if pre { crate::valo_meta::best_on(a, &game.map) } else { vec![] };
    let picks: Vec<Perf> = picks
        .iter()
        .filter(|x| !taken.contains(&x.id))
        .filter_map(|x| d.agents.get(&x.id).map(|ag| (x, ag)))
        .take(4)
        .map(|(x, ag)| Perf { icon: ss(&ag.icon), title: ss(&ag.name), sub: ss(&ag.role), right: ss(pct1(x.wr)), right_sub: ss(format!("{} K/D", d2(x.kd))), tone: good(x.wr >= 0.5), route: ss(format!("v-agent/{}", x.id)) })
        .collect();
    let attack = start_side(&game.queue, &my_team);
    let half = half_of(&game.queue);
    let score = game.score.filter(|_| !pre && game.queue != "deathmatch");
    let swapped = half.is_some_and(|h| (h..h * 2).contains(&st.log.len()));
    let facing = if pre { attack } else { attack.filter(|_| score.is_some() && half.is_some_and(|h| st.log.len() < h * 2)).map(|x| x != swapped) };
    let halves: Vec<VLiveHalf> = match (half, score) {
        (Some(h), Some(_)) => live_halves(&st.log, h, attack).into_iter().map(|(label, score, marks)| VLiveHalf { label: ss(label), score: ss(score), marks: ms(marks) }).collect(),
        _ => vec![],
    };
    let old = a.data().get_vlive();
    let mine = match game.gear.get(&self_).filter(|g| !g.arms.is_empty()) {
        Some(g) => arms_of(st, d, g),
        None => crate::store::load::<Worn>(&worn_slot(&self_)).map(|w| arms_of(st, d, &w.gear)).unwrap_or_default(),
    };
    let mine: Vec<VGearItem> = mine.into_iter().take(6).map(|x| x.1).collect();
    let now = score.map(|score| crate::valo_direct::Now { log: &st.log, score, queue: &game.queue, attack });
    let tips = crate::valo_direct::tips(now, st.recent.get(&self_)).into_iter().map(|(title, sub)| Perf { title: ss(title), sub: ss(sub), ..Default::default() }).collect();
    let data = VLiveData {
        arms: crate::refill(old.arms.clone(), mine),
        arms_key: ss(format!("vlive-gear:{self_}")),
        tips: crate::refill(old.tips.clone(), tips),
        own: false,
        rank: RankRow::default(),
        side: ss(match (pre, facing) {
            (true, Some(true)) => tr!("Tu commences en attaque", "You start on attack"),
            (true, Some(false)) => tr!("Tu commences en défense", "You start on defense"),
            (false, Some(true)) => tr!("En attaque", "On attack"),
            (false, Some(false)) => tr!("En défense", "On defense"),
            _ => "",
        }),
        side_tone: facing.map_or(0, |x| if x { 1 } else { 2 }),
        ours: ss(score.map(|x| x.0.to_string()).unwrap_or_default()),
        theirs: ss(score.map(|x| x.1.to_string()).unwrap_or_default()),
        halves_note: ss(if !halves.is_empty() && st.log.contains(&0) { tr!("En gris : manches dont Kairo ne connaît pas l'ordre, jouées pendant qu'il ne suivait pas la partie.", "In gray: rounds whose order Kairo doesn't know, played while it wasn't following the game.") } else { "" }),
        halves: ms(halves),
        overlay: settings().ov_valo,
        picks: crate::refill(old.picks.clone(), picks),
        waiting: false,
        status: ss(""),
        splash: ss(map.map(|x| x.2.clone()).unwrap_or_default()),
        pre,
        phase: ss(if pre { tr!("Sélection des agents", "Agent select") } else { tr!("En partie", "In game") }),
        map: ss(map.map(|x| x.0.clone()).unwrap_or_else(|| tr!("Carte", "Map").into())),
        score: ss(score.map(|(x, y)| format!("{x} – {y}")).unwrap_or_default()),
        queue: ss(queue_label(&game.queue)),
        text: ss({
            let base = if pre { tf!("{locked} agent{} verrouillé{} sur {}. Les adversaires apparaîtront au lancement de la partie.", "{locked} agent{} locked{:.0} out of {}. Enemies will show up when the game starts.", crate::lang::s(locked as usize), crate::lang::s(locked as usize), game.players.len()) } else { tr!("Clique sur un joueur pour ouvrir son profil, clic droit pour plus d'actions.", "Click a player to open their profile, right-click for more actions.").to_string() };
            let mut extra = vec![base];
            if let Some(at) = spike_started() {
                let (state, left, _) = spike_timer(at.elapsed().as_secs_f64());
                extra.push(tf!("Spike : {left:.1} s — {state}.", "Spike: {left:.1} s — {state}."));
            }
            extra.join(" ")
        }),
        teams: steady(&old, tlist),
    };
    let masked: Vec<String> = game.players.iter().filter(|p| p.incognito).map(|p| p.puuid.clone()).collect();
    crate::telephone::on_valo(Some(&data).filter(|_| !range(&game.map)), &masked);
    crate::overlay::show_valo(Some(data.clone()).filter(|_| !range(&game.map)), pre);
    a.data().set_vlive(data);
}

fn load_more(a: &mut App) {
    if a.valo.more != "idle" {
        return;
    }
    let Some(ids) = a.valo.ids.clone() else { return };
    a.valo.more = "loading".into();
    render_profile(a, false);
    let (who, queue, gen) = (a.valo.who.clone(), a.valo.queue.clone(), a.gen);
    spawn(async move {
        let r = v_history(&who, PAGE, &queue, ids.len()).await;
        on_ui(move |a| {
            if a.gen != gen || a.valo.queue != queue {
                return;
            }
            match r {
                Ok(h) => {
                    let list: Vec<String> = h.into_iter().filter(|x| !ids.contains(x)).collect();
                    a.valo.more = if list.len() < PAGE { "end".into() } else { "idle".into() };
                    let mut all = ids.clone();
                    all.extend(list.clone());
                    a.valo.ids = Some(all);
                    render_profile(a, true);
                    track(a, list);
                }
                Err(_) => {
                    a.valo.more = "idle".into();
                    render_profile(a, false);
                }
            }
        });
    });
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(k) = key.strip_prefix("vtab:") {
        a.valo.tab = k.into();
        render_profile(a, false);
    } else if let Some(k) = key.strip_prefix("vq:") {
        a.valo.queue = k.into();
        load_ids(a);
        render_profile(a, true);
    } else if let Some(k) = key.strip_prefix("vact:") {
        a.valo.act = k.into();
        render_profile(a, true);
    } else if let Some(id) = key.strip_prefix("vretry:") {
        a.valo.failed.remove(id);
        rebuild_rows(a);
        track(a, vec![id.to_string()]);
    } else if key == "vlive-spike" {
        let on = toggle_spike();
        if on {
            a.toast(tr!("Timer Spike 45 s lancé", "45 s Spike timer started"));
        } else {
            a.toast(tr!("Timer Spike arrêté", "Spike timer stopped"));
        }
        render_live(a);
    } else if key == "vlive-ov" {
        let mut s = settings();
        s.ov_valo = !s.ov_valo;
        s.ov_enabled |= s.ov_valo;
        crate::store::save_settings(&s);
        render_live(a);
    } else if key == "vlive-gear-close" {
        close_gear(a);
        a.ui.invoke_restore_focus();
    } else if let Some(id) = key.strip_prefix("vlive-gear:") {
        open_gear(a, id);
    } else if let Some(id) = key.strip_prefix("vlive-inv:") {
        reach(a, id, false);
    } else if let Some(id) = key.strip_prefix("vlive-ami:") {
        reach(a, id, true);
    } else if let Some(id) = key.strip_prefix("vlive-copy:") {
        let shown = a.vself.as_deref() == Some(id) || a.valo.live.as_ref().is_some_and(|g| g.players.iter().any(|p| p.puuid == id));
        match a.valo.names.get(id).filter(|n| shown && !n.game_name.is_empty()).cloned() {
            Some(n) => copy_text(a, &format!("{}#{}", n.game_name, n.tag_line), "Riot ID"),
            None => a.toast(tr!("Le Riot ID de ce joueur n'est pas disponible", "This player's Riot ID isn't available")),
        }
    } else if key == "vmore" {
        load_more(a);
    } else if let Some(k) = key.strip_prefix("vround:") {
        let i: usize = k.parse().unwrap_or(0);
        a.valo.round = if a.valo.round == Some(i) { None } else { Some(i) };
        render_match(a);
    } else if let Some(k) = key.strip_prefix("vmoment:") {
        a.valo.round = k.parse().ok();
        a.valo.mtab = "resume".into();
        render_match(a);
    } else if let Some(k) = key.strip_prefix("vmtab:") {
        a.valo.mtab = k.into();
        if k == "visee" {
            crate::visee::load(a);
        }
        render_match(a);
    } else if let Some(k) = key.strip_prefix("vdots:") {
        a.valo.dots = k.into();
        render_match(a);
    } else if key == "copy-id" && a.game == "valo" {
        if let Some(n) = a.valo.name.clone() {
            copy_text(a, &format!("{}#{}", n.game_name, n.tag_line), "Riot ID");
        }
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_scores_and_halves() {
        let maps = vec![("Ascent".to_string(), 8.0, 6.0), ("Bind".to_string(), 4.0, 1.0), ("Haven".to_string(), 1.0, 0.0)];
        let t = tips(&maps, [(20, 50), (30, 50)], (4, 12), 0.6);
        assert_eq!(t.len(), 5);
        assert!(t[0].contains("Ascent") && t[1].contains("Bind") && t[2].contains("l'attaque"));
        assert!(tips(&[], [(0, 0); 2], (0, 0), 0.0).is_empty());
        assert_eq!(score_of(&[210.0, 1.0, 140.0, 22.0, 70.0], 0.5), 64);
        assert_eq!((standing(3.0, &[1.0, 2.0, 3.0]), standing(1.0, &[1.0, 2.0, 3.0]), standing(1.0, &[1.0, 1.0, 1.0])), (100, 0, 50));
        let h = split_halves(vec![VRoundBtn::default(); 26], 12);
        assert_eq!(h.iter().map(|x| x.rounds.row_count()).collect::<Vec<_>>(), vec![12, 12, 2]);
    }

    #[test]
    fn draws_are_neither_won_nor_lost() {
        let s = Sum { g: 5.0, w: 2.0, e: 1.0, ..Default::default() };
        assert_eq!((s.record().as_str(), s.rate()), ("2V 2D", 0.5));
        assert_eq!(Sum::default().rate(), 0.0);
        let m = |blue: bool| serde_json::from_value::<VMatch>(json!({"matchInfo": {"queueID": "competitive"}, "teams": [{"teamId": "Blue", "won": blue}, {"teamId": "Red", "won": false}]})).unwrap();
        assert_eq!((outcome(&m(false), "Blue").0, outcome(&m(true), "Blue").0, outcome(&m(true), "Red").0), ("Égalité", "Victoire", "Défaite"));
    }

    #[test]
    fn valorant_csv_escapes_and_has_a_header() {
        let csv = matches_csv(&[vec!["1 nov".into(), "Ascent".into(), "Jett".into(), "Compétition".into(), "Victoire".into(), "13-7".into(), "20".into(), "10".into(), "5".into(), "250".into(), "25%".into()]]);
        assert!(csv.starts_with("\u{feff}\"date\";\"carte\""));
        assert!(csv.contains("\"Ascent\";\"Jett\""));
        assert_eq!(csv.lines().count(), 2);
    }
    use serde_json::json;

    #[test]
    fn live_parse() {
        let m = json!({"AllyTeam": {"TeamID": "Blue", "Players": [{"Subject": "a", "CharacterID": "X", "CharacterSelectionState": "locked", "PlayerIdentity": {"AccountLevel": 7}}, {"Subject": "b", "CharacterSelectionState": "selected", "PlayerIdentity": {"Incognito": true, "HideAccountLevel": true, "AccountLevel": 9}}]}, "MapID": "/m"});
        let g = parse_live(&m, true);
        assert_eq!(g.players.len(), 2);
        assert_eq!(g.players[0].team, "Blue");
        assert_eq!(g.players[0].locked, Some(true));
        assert!(g.players[1].incognito);
        assert_eq!(g.players[1].level, 9);
        let solo = parse_live(&json!({"MatchID": "z", "MatchmakingData": {"QueueID": "deathmatch"}, "Players": [{"Subject": "a", "TeamID": "a"}, {"Subject": "b", "TeamID": "b"}]}), false);
        assert_eq!((solo.id.as_str(), solo.players[0].team.as_str(), solo.players[1].team.as_str()), ("z", "", ""));
    }

    #[test]
    fn gear_has_every_weapon_and_spray() {
        let item = json!({"Sockets": {"BCEF87D6-209b-46c6-8b19-fbe40bd95abc": {"Item": {"ID": "SKIN"}}, "3ad1b2b2-acdb-4524-852f-954a76ddae0a": {"Item": {"ID": "TONE"}}}});
        let g = parse_gear(&json!({"Loadouts": [{"Loadout": {"Subject": "a", "Items": {"GUN": item}, "Expressions": {"AESSelections": [{"AssetID": "S1"}]}}}, {"Sprays": {"SpraySelections": [{"SprayID": "S2"}]}}]}), &[LiveP::default(), LiveP { puuid: "b".into(), ..Default::default() }]);
        assert_eq!(g["a"].arms["gun"], ("skin".to_string(), "tone".to_string(), String::new()));
        assert_eq!((g["a"].sprays[0].as_str(), g["b"].sprays[0].as_str()), ("s1", "s2"));
        let d = VD { skins: vec![Skin { id: "skin".into(), pic: "p".into(), chromas: vec![("base".into(), "".into(), "p".into()), ("tone".into(), "Rouge".into(), "q".into())], ..Default::default() }], ..Default::default() };
        assert_eq!(worn_skin(&d, "skin", "tone").map(|x| (x.1, x.2)), Some(("q", "Rouge")));
        assert_eq!(worn_skin(&d, "skin", "base").map(|x| (x.1, x.2)), Some(("p", "")));
        assert!(worn_skin(&d, "autre", "tone").is_none());
    }

    #[test]
    fn only_my_own_party_is_colored() {
        let p = |id: &str, party: &str, team: &str| VPlayer { subject: id.into(), party_id: party.into(), team_id: team.into(), ..Default::default() };
        let me = p("me", "a", "Blue");
        assert!(teamed(&p("x", "a", "Blue"), &me));
        assert!(!teamed(&me, &me) && !teamed(&p("x", "b", "Blue"), &me) && !teamed(&p("x", "a", "Red"), &me));
        assert!(!teamed(&p("x", "", "Blue"), &p("me", "", "Blue")));
    }

    #[test]
    fn masked_players_show_their_stats() {
        let p = LiveP { puuid: "x".into(), incognito: true, ..Default::default() };
        assert!(!veiled(&p, "me") && !veiled(&p, "x"));
        assert!(!veiled(&LiveP { incognito: false, ..p }, "me"));
    }

    #[test]
    fn masked_players_only_show_their_gear() {
        let keys = |hidden, me, near| live_menu("x", hidden, me, near).iter().map(|o| o.key.to_string()).collect::<Vec<_>>();
        assert_eq!(keys(true, false, false), vec!["vlive-gear:x"]);
        assert_eq!(keys(false, false, false).len(), 5);
        assert_eq!(keys(false, true, true).len(), 3);
        assert!(!keys(false, false, true).contains(&"vlive-inv:x".to_string()));
    }
}
