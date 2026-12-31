use crate::lang::Tr;
use crate::page_profile::copy_text;
use crate::{ms, on_ui, opt, spawn, ss, store, App};
use base64::Engine;
use serde_json::Value;
use crate::{SensiAim, SensiData, SensiGame};
use serde::{Deserialize, Serialize};

const SENS: &str = "rw-valo-sensi";
const CROSS: &str = "rw-valo-viseurs";
const GAMES: [(&str, &str, f64); 3] = [("valo", "VALORANT", 0.07), ("cs2", "CS2", 0.022), ("apex", "Apex Legends", 0.022)];
const MAX_CODE: usize = 600;
const MAX_NAME: usize = 40;
const HOW: Tr = Tr("Dans VALORANT, le code se copie et se colle depuis Paramètres, puis Viseur.", "In VALORANT, copy and paste the code from Settings, then Crosshair.");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Sensi {
    pub game: String,
    pub sens: String,
    pub dpi: String,
}

impl Default for Sensi {
    fn default() -> Self {
        Sensi { game: "valo".into(), sens: String::new(), dpi: String::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Crosshair {
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auto {
    sens: Vec<(&'static str, String)>,
    aims: Vec<Crosshair>,
    raw: Vec<Value>,
    now: usize,
}

const PREFS: &str = "/playerPref/v3/getPreference/Ares.PlayerSettings";

fn unpack(v: &Value) -> Option<Value> {
    let raw = base64::engine::general_purpose::STANDARD.decode(v["data"].as_str()?).ok()?;
    serde_json::from_slice(&miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, 8 << 20).ok()?).ok()
}

fn setting<'a>(v: &'a Value, list: &str, name: &str) -> &'a Value {
    v[list].as_array().into_iter().flatten().find(|x| x["settingEnum"].as_str().is_some_and(|k| k.ends_with(name))).map(|x| &x["value"]).unwrap_or(&Value::Null)
}

const INKS: [u32; 8] = [0xffffff, 0x00ff00, 0x7fff00, 0xdfff00, 0xffff00, 0x00ffff, 0xff00ff, 0xff0000];

fn rgb(v: &Value) -> u32 {
    ["r", "g", "b"].iter().fold(0, |a, k| a << 8 | v[*k].as_u64().unwrap_or(255).min(255) as u32)
}

fn style(out: &mut Vec<String>, v: &Value, colors: [&str; 3], hex: &str, first: usize) -> bool {
    let (ink, own) = (rgb(&v[colors[0]]), rgb(&v[colors[1]]));
    let preset = INKS.iter().position(|c| *c == ink).filter(|_| v[colors[2]] != true);
    let shade = if v[colors[2]] == true { own } else if preset.is_none() { ink } else { 0xffffff };
    if preset != Some(first) {
        out.extend(["c".into(), preset.unwrap_or(8).to_string()]);
    }
    if shade != 0xffffff {
        out.extend([hex.into(), format!("{shade:06X}FF")]);
    }
    preset.is_none()
}

fn flag(out: &mut Vec<String>, key: &str, v: &Value, or: bool) {
    let on = v.as_bool().unwrap_or(or);
    if on != or {
        out.extend([key.into(), (on as u8).to_string()]);
    }
}

fn digit(out: &mut Vec<String>, key: &str, v: &Value, or: f64) {
    let t = short(v.as_f64().unwrap_or(or), 3);
    if t != short(or, 3) {
        out.extend([key.into(), t]);
    }
}

fn shape(v: &Value) -> Vec<String> {
    let mut out = vec![];
    let own = style(&mut out, v, ["color", "colorCustom", "bUseCustomColor"], "u", 0);
    flag(&mut out, "h", &v["bHasOutline"], true);
    digit(&mut out, "t", &v["outlineThickness"], 1.0);
    digit(&mut out, "o", &v["outlineOpacity"], 0.5);
    flag(&mut out, "d", &v["bDisplayCenterDot"], false);
    if own {
        out.extend(["b".into(), "1".into()]);
    }
    digit(&mut out, "z", &v["centerDotSize"], 2.0);
    digit(&mut out, "a", &v["centerDotOpacity"], 1.0);
    flag(&mut out, "f", &v["bFadeCrosshairWithFiringError"], true);
    flag(&mut out, "s", &v["bShowSpectatedPlayerCrosshair"], true);
    flag(&mut out, "m", &v["bFixMinErrorAcrossWeapons"], false);
    for (k, name, d, moves) in [("0", "innerLines", [2.0, 6.0, 3.0, 0.8], false), ("1", "outerLines", [2.0, 2.0, 10.0, 0.35], true)] {
        let l = &v[name];
        flag(&mut out, &format!("{k}b"), &l["bShowLines"], true);
        digit(&mut out, &format!("{k}t"), &l["lineThickness"], d[0]);
        digit(&mut out, &format!("{k}l"), &l["lineLength"], d[1]);
        digit(&mut out, &format!("{k}v"), &l["lineLengthVertical"], d[1]);
        flag(&mut out, &format!("{k}g"), &l["bAllowVertScaling"], false);
        digit(&mut out, &format!("{k}o"), &l["lineOffset"], d[2]);
        digit(&mut out, &format!("{k}a"), &l["opacity"], d[3]);
        flag(&mut out, &format!("{k}m"), &l["bShowMovementError"], moves);
        digit(&mut out, &format!("{k}s"), &l["movementErrorScale"], 1.0);
        flag(&mut out, &format!("{k}f"), &l["bShowShootingError"], true);
        digit(&mut out, &format!("{k}e"), &l["firingErrorScale"], 1.0);
    }
    out
}

pub fn encode(p: &Value) -> String {
    let mut out = vec!["0".to_string()];
    let (same, rich) = (p["bUsePrimaryCrosshairForADS"].as_bool().unwrap_or(true), p["bUseAdvancedOptions"] == true);
    flag(&mut out, "p", &Value::Bool(same), true);
    flag(&mut out, "c", &p["bUseCustomCrosshairOnAllPrimary"], false);
    flag(&mut out, "s", &Value::Bool(rich), false);
    let mut part = |k: &str, t: Vec<String>| {
        if !t.is_empty() {
            out.push(k.into());
            out.extend(t);
        }
    };
    part("P", shape(&p["primary"]));
    if rich && !same {
        part("A", shape(&p["aDS"]));
    }
    if rich {
        let (s, mut t) = (&p["sniper"], vec![]);
        flag(&mut t, "d", &s["bDisplayCenterDot"], true);
        if style(&mut t, s, ["centerDotColor", "centerDotColorCustom", "bUseCustomCenterDotColor"], "t", 7) {
            t.extend(["b".into(), "1".into()]);
        }
        digit(&mut t, "s", &s["centerDotSize"], 1.0);
        digit(&mut t, "o", &s["centerDotOpacity"], 0.75);
        part("S", t);
    }
    out.join(";")
}

fn account(v: &Value) -> Option<Auto> {
    let v = unpack(v)?;
    let sens = setting(&v, "floatSettings", "::MouseSensitivity").as_f64().filter(|x| *x > 0.0);
    let saved: Value = setting(&v, "stringSettings", "::SavedCrosshairProfileData").as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
    let aims = saved["profiles"].as_array().into_iter().flatten().enumerate().map(|(i, p)| Crosshair { name: p["profileName"].as_str().filter(|n| !n.trim().is_empty()).map(|n| n.chars().take(MAX_NAME).collect()).unwrap_or_else(|| tf!("Viseur {}", "Crosshair {}", i + 1)), code: encode(p) }).collect();
    Some(Auto { sens: sens.map(|x| ("valo", short(x, 4))).into_iter().collect(), aims, raw: saved["profiles"].as_array().cloned().unwrap_or_default(), now: saved["currentProfile"].as_u64().unwrap_or(0) as usize })
}

const SLOTS: usize = 15;

fn graft(prefs: &mut Value, aim: &Value) -> Result<String, String> {
    let gone = || tr!("Les viseurs de ce compte sont illisibles. Rien n'a été changé.", "This account's crosshairs can't be read. Nothing was changed.").to_string();
    let cell = prefs["stringSettings"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x["settingEnum"].as_str().is_some_and(|k| k.ends_with("::SavedCrosshairProfileData")))).ok_or_else(gone)?;
    let mut saved: Value = cell["value"].as_str().and_then(|t| serde_json::from_str(t).ok()).ok_or_else(gone)?;
    let all = saved["profiles"].as_array_mut().ok_or_else(gone)?;
    let code = encode(aim);
    if let Some(x) = all.iter().find(|x| encode(x) == code) {
        return Err(tf!("Ce compte a déjà ce viseur : {}", "This account already has this crosshair: {}", x["profileName"].as_str().unwrap_or_default()));
    }
    if all.len() >= SLOTS {
        return Err(tf!("Ce compte a déjà {SLOTS} viseurs. Supprimes-en un dans le jeu.", "This account already has {SLOTS} crosshairs. Delete one in the game."));
    }
    let name = aim["profileName"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Kairo").to_string();
    let name = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}"))).find(|n| all.iter().all(|x| x["profileName"] != n.as_str())).unwrap_or(name);
    let mut new = aim.clone();
    new["profileName"] = name.clone().into();
    all.push(new);
    cell["value"] = saved.to_string().into();
    Ok(name)
}

fn pack(v: &Value) -> String {
    base64::engine::general_purpose::STANDARD.encode(miniz_oxide::deflate::compress_to_vec(v.to_string().as_bytes(), 6))
}

async fn send(to: String, aim: Value) -> Result<String, String> {
    let busy = tokio::task::spawn_blocking(|| crate::net::process_running("VALORANT-Win64-Shipping.exe")).await.unwrap_or(true);
    if busy {
        return Err(tr!("Ferme VALORANT d'abord, sinon le jeu efface le changement.", "Close VALORANT first, or the game will undo the change.").into());
    }
    let id = to.clone();
    crate::riot_web::as_account(to, async move {
        let old = crate::net::valo("pref", "GET", PREFS, None).await?;
        let mut prefs = unpack(&old).ok_or_else(|| tr!("Les réglages de ce compte sont illisibles. Rien n'a été changé.", "This account's settings can't be read. Nothing was changed.").to_string())?;
        let name = graft(&mut prefs, &aim)?;
        let copy = store::data_dir().join("sauvegardes-valorant").join(format!("{id}-{}.json", crate::text::now_ms()));
        crate::net::write_json(&copy, &old);
        if !copy.exists() {
            return Err(tr!("Impossible de sauvegarder les réglages. Rien n'a été changé.", "Couldn't back up the settings. Nothing was changed.").into());
        }
        crate::net::valo("pref", "PUT", "/playerPref/v3/savePreference", Some(serde_json::json!({"type": "Ares.PlayerSettings", "data": pack(&prefs)}))).await?;
        let now = crate::net::valo("pref", "GET", PREFS, None).await?;
        let there = account(&now).is_some_and(|x| x.aims.iter().any(|y| y.name == name));
        there.then_some(name).ok_or_else(|| tr!("Riot n'a pas gardé le viseur. Tes réglages d'avant sont sauvegardés.", "Riot didn't keep the crosshair. Your previous settings are backed up.").into())
    })
    .await
}

fn targets(a: &App) -> Vec<crate::riot_web::Account> {
    crate::riot_web::everyone().into_iter().filter(|x| a.vself.as_deref() != Some(x.puuid.as_str())).collect()
}

fn ctx(a: &App, list: Vec<crate::Opt>) {
    a.data().set_ctx(ms(list));
    slint::Timer::single_shot(std::time::Duration::from_millis(1), || { crate::with_app(|a| a.ui.invoke_open_ctx()); });
}

fn share(a: &mut App, arg: &str) {
    let mut p = arg.splitn(3, ':');
    let (Some(i), to, sure) = (p.next().and_then(|i| i.parse::<usize>().ok()), p.next(), p.next().is_some()) else { return };
    let (Some(aim), Some(raw)) = (a.sensi_auto.aims.get(i).cloned(), a.sensi_auto.raw.get(i).cloned()) else { return };
    let to = to.and_then(|t| targets(a).into_iter().find(|x| x.puuid == t));
    match to {
        None => {
            let mut l = vec![opt(format!("viseur-jeu:{i}"), tr!("Copier le code", "Copy the code"), false)];
            l.extend(targets(a).iter().map(|x| opt(format!("viseur-vers:{i}:{}", x.puuid), tf!("Partager vers {}", "Share to {}", x.name), false)));
            if l.len() == 1 {
                l.push(opt("vc-login", tr!("Ajouter un compte Riot", "Add a Riot account"), false));
            }
            ctx(a, l);
        }
        Some(x) if !sure => ctx(a, vec![opt(format!("viseur-vers:{i}:{}:oui", x.puuid), tf!("Confirmer pour {}", "Confirm for {}", x.name), false), opt("viseur-non", tr!("Annuler", "Cancel"), false)]),
        Some(x) => {
            a.toast(tf!("Envoi de {} vers {}…", "Sending {} to {}…", aim.name, x.name));
            spawn(async move {
                let r = send(x.puuid.clone(), raw).await;
                on_ui(move |a| match r {
                    Ok(n) => a.toast(tf!("{n} ajouté au compte {}", "{n} added to {}", x.name)),
                    Err(e) if e == "RIOT_EXPIRE" || e == "VALO_CLOSED" => a.toast(tf!("Reconnecte {} : menu du compte, puis Ajouter un compte Riot.", "Sign in to {} again: account menu, then Add a Riot account.", x.name)),
                    Err(e) => a.toast(crate::text::friendly_error(&e)),
                });
            });
        }
    }
}

fn quoted(file: &str, key: &str) -> Option<String> {
    file.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        (w.next()?.trim_matches('"') == key).then(|| w.next().map(|x| x.trim_matches('"').to_string())).flatten()
    })
    .and_then(|x| number(&x))
    .map(|x| short(x, 4))
}

fn files() -> Vec<(&'static str, String)> {
    let read = |p: String| std::fs::read_to_string(p).unwrap_or_default();
    let cs = crate::page_jeux::steam_dir().zip(crate::page_jeux::steam_id()).and_then(|(d, i)| quoted(&read(format!("{d}/userdata/{i}/730/local/cfg/cs2_user_convars_0_slot0.vcfg")), "sensitivity"));
    let apex = std::env::var("USERPROFILE").ok().and_then(|h| quoted(&read(format!("{h}/Saved Games/Respawn/Apex/local/settings.cfg")), "mouse_sensitivity"));
    [("cs2", cs), ("apex", apex)].into_iter().filter_map(|(g, s)| Some((g, s?))).collect()
}

fn look_up(a: &App) {
    let gen = a.gen;
    spawn(async move {
        let mut got = crate::net::valo("pref", "GET", PREFS, None).await.ok().and_then(|v| account(&v)).unwrap_or_default();
        if !crate::net::faked() {
            got.sens.extend(tokio::task::spawn_blocking(files).await.unwrap_or_default());
        }
        on_ui(move |a| {
            if got.sens.is_empty() && got.aims.is_empty() {
                return;
            }
            let first = got.sens.first().cloned();
            a.sensi_auto = got;
            if a.gen != gen {
                return;
            }
            match first {
                Some((g, s)) if mine().sens.trim().is_empty() => take(a, g, s),
                _ => render(a),
            }
        });
    });
}

fn take(a: &App, game: &str, sens: String) {
    let sens = crate::lang::dec(sens);
    a.data().set_sensi_sens(ss(&sens));
    edit(a, |s| (s.game, s.sens) = (game.into(), sens));
}

fn drawn(name: &str, code: &str) -> SensiAim {
    let mut t = code.split(';').skip(1);
    let mut p = std::collections::HashMap::new();
    let mut inside = false;
    while let Some(k) = t.next() {
        match k {
            "P" => inside = true,
            "A" | "S" => inside = false,
            _ => {
                let v = t.next().unwrap_or_default();
                if inside {
                    p.insert(k, v);
                }
            }
        }
    }
    let n = |k: &str, or: f32| p.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(or);
    let on = |k: &str, or: bool| p.get(k).map(|v| *v == "1").unwrap_or(or);
    let hex = p.get("u").and_then(|u| u32::from_str_radix(u.get(..6)?, 16).ok()).unwrap_or(0xffffff);
    let ink = INKS.get(n("c", 0.0) as usize).copied().unwrap_or(hex);
    let tall = |k: &str, l: f32| if on(&format!("{k}g"), false) { n(&format!("{k}v"), l) } else { l };
    let (il, ol) = (n("0l", 6.0), n("1l", 2.0));
    SensiAim {
        name: ss(name),
        code: ss(code),
        ink: slint::Color::from_argb_encoded(0xff00_0000 | ink),
        dot: if on("d", false) { n("z", 2.0) } else { 0.0 },
        edge: if on("h", true) { n("t", 1.0) } else { 0.0 },
        it: n("0t", 2.0),
        il,
        iv: tall("0", il),
        io: n("0o", 3.0),
        ia: if on("0b", true) { n("0a", 0.8) } else { 0.0 },
        ot: n("1t", 2.0),
        ol,
        ov: tall("1", ol),
        oo: n("1o", 10.0),
        oa: if on("1b", true) { n("1a", 0.35) } else { 0.0 },
        ..Default::default()
    }
}

pub fn yaw(game: &str) -> f64 {
    GAMES.iter().find(|g| g.0 == game).unwrap_or(&GAMES[0]).2
}

pub fn convert(sens: f64, from: &str, to: &str) -> f64 {
    sens * yaw(from) / yaw(to)
}

pub fn cm360(sens: f64, dpi: f64, game: &str) -> f64 {
    360.0 / (dpi * sens * yaw(game)) * 2.54
}

pub fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0 && *x <= 100_000.0)
}

pub fn short(x: f64, digits: usize) -> String {
    let t = format!("{x:.digits$}");
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}

#[allow(dead_code)]
pub fn crosshair_summary(raw: &str) -> String {
    let Some(code) = clean_code(raw) else { return String::new() };
    let parts: Vec<&str> = code.split(';').collect();
    let get = |k: &str| parts.windows(2).find(|w| w[0] == k).map(|w| w[1]);
    let color = match get("c").unwrap_or("0") {
        "0" => tr!("Blanc", "White"),
        "1" => tr!("Vert", "Green"),
        "2" => tr!("Vert clair", "Yellow-green"),
        "3" => tr!("Jaune", "Yellow"),
        "4" => tr!("Cyan", "Cyan"),
        "5" => tr!("Rose", "Pink"),
        "6" => tr!("Rouge", "Red"),
        _ => tr!("Perso", "Custom"),
    };
    let dot = if get("d") == Some("1") { tr!("point", "dot") } else { tr!("sans point", "no dot") };
    let outline = if get("h") == Some("0") { tr!("sans contour", "no outline") } else { tr!("contour", "outline") };
    format!("{color} · {dot} · {outline}")
}

pub fn clean_code(raw: &str) -> Option<String> {
    let code: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let code = code.trim_end_matches(';');
    let fine = code.starts_with("0;") && code.len() <= MAX_CODE && code.split(';').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    fine.then(|| code.to_string())
}

#[derive(Debug, PartialEq)]
pub enum Refus {
    Code,
    Double(String),
}

pub fn add(list: &mut Vec<Crosshair>, name: &str, raw: &str) -> Result<String, Refus> {
    let code = clean_code(raw).ok_or(Refus::Code)?;
    if let Some(x) = list.iter().find(|x| x.code == code) {
        return Err(Refus::Double(x.name.clone()));
    }
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    let name = if name.is_empty() { (1..).map(|n| tf!("Viseur {n}", "Crosshair {n}")).find(|n| list.iter().all(|x| x.name != *n)).unwrap_or_default() } else { name };
    list.insert(0, Crosshair { name: name.clone(), code });
    Ok(name)
}

fn mine() -> Sensi {
    store::load(SENS).unwrap_or_default()
}

fn aims() -> Vec<Crosshair> {
    store::load(CROSS).unwrap_or_default()
}

pub fn open(a: &mut App) {
    let s = mine();
    let d = a.data();
    d.set_sensi_sens(ss(&s.sens));
    d.set_sensi_dpi(ss(&s.dpi));
    a.sensi_drop = None;
    render(a);
    look_up(a);
}

pub fn render(a: &App) {
    let s = mine();
    let (sens, dpi) = (number(&s.sens), number(&s.dpi));
    let shown = |x: f64, n: usize| crate::lang::dec(short(x, n));
    let games = GAMES
        .iter()
        .map(|g| {
            let v = sens.map(|x| convert(x, &s.game, g.0));
            SensiGame {
                name: ss(g.1),
                value: ss(v.map(|x| shown(x, 3)).unwrap_or_else(|| "–".into())),
                sub: ss(v.zip(dpi).map(|(x, d)| format!("eDPI {}", shown(x * d, 1))).unwrap_or_default()),
                key: ss(if v.is_some() { format!("sensi-copy:{}", g.0) } else { String::new() }),
                on: g.0 == s.game,
            }
        })
        .collect();
    let cm = sens.zip(dpi).map(|(x, d)| cm360(x, d, &s.game));
    let wrong = |text: &str, n: Option<f64>| !text.trim().is_empty() && n.is_none();
    a.data().set_sensi(SensiData {
        from: ms(GAMES.iter().map(|g| opt(format!("sensi-game:{}", g.0), g.1, g.0 == s.game)).collect()),
        games: ms(games),
        cm: ss(cm.map(|x| format!("{} cm", shown(x, 1))).unwrap_or_else(|| "–".into())),
        inch: ss(cm.map(|x| tf!("{} pouces", "{} inches", shown(x / 2.54, 1))).unwrap_or_default()),
        note: ss(if wrong(&s.sens, sens) || wrong(&s.dpi, dpi) {
            tr!("Écris un nombre plus grand que zéro, par exemple 0,35.", "Type a number above zero, for example 0.35.")
        } else if sens.is_none() {
            tr!("Écris ta sensibilité pour voir les autres.", "Type your sensitivity to see the others.")
        } else if dpi.is_none() {
            tr!("Ajoute le DPI de ta souris pour voir l'eDPI et la distance. Il est réglé dans la souris, Kairo ne peut pas le lire.", "Add your mouse DPI to see the eDPI and the distance. It is set in the mouse itself, Kairo can't read it.")
        } else {
            ""
        }),
        aims: ms(aims()
            .iter()
            .enumerate()
            .map(|(i, x)| SensiAim { copy: ss(format!("viseur-copy:{i}")), drop: ss(format!("viseur-drop:{i}")), armed: a.sensi_drop == Some(i), ..drawn(&x.name, &x.code) })
            .chain(a.sensi_auto.aims.iter().enumerate().map(|(i, x)| SensiAim { copy: ss(format!("viseur-jeu:{i}")), share: ss(format!("viseur-vers:{i}")), mine: true, now: i == a.sensi_auto.now, ..drawn(&x.name, &x.code) }))
            .collect()),
        found: ms(a.sensi_auto.sens.iter().map(|(g, x)| opt(format!("sensi-auto:{g}"), &format!("{} {}", GAMES.iter().find(|y| y.0 == *g).map(|y| y.1).unwrap_or_default(), crate::lang::dec(x.clone())), s.game == *g && number(&s.sens) == number(x))).collect()),
        account: ss(if a.sensi_auto.aims.is_empty() { String::new() } else { tf!("{} viseurs lus sur ton compte VALORANT. Clic droit sur un viseur pour le partager vers un autre de tes comptes.", "{} crosshairs read from your VALORANT account. Right-click a crosshair to share it to another of your accounts.", a.sensi_auto.aims.len()) }),
        how: ss(HOW),
    });
}

fn edit(a: &App, f: impl FnOnce(&mut Sensi)) {
    let mut s = mine();
    f(&mut s);
    if let Ok(text) = serde_json::to_string(&s) {
        store::set_later(SENS, text);
    }
    render(a);
}

fn keep(a: &mut App) {
    let d = a.data();
    let (name, code) = (d.get_viseur_name(), d.get_viseur_code());
    let mut list = aims();
    match add(&mut list, &name, &code) {
        Ok(name) => {
            store::save(CROSS, &list);
            d.set_viseur_name(ss(""));
            d.set_viseur_code(ss(""));
            a.sensi_drop = None;
            a.toast(tf!("{name} gardé", "{name} saved"));
        }
        Err(Refus::Code) => a.toast(tr!("Ce texte ne ressemble pas à un code de viseur. Il commence par 0;", "This doesn't look like a crosshair code. It starts with 0;")),
        Err(Refus::Double(name)) => a.toast(tf!("Tu as déjà ce viseur : {name}", "You already have this crosshair: {name}")),
    }
    render(a);
}

fn discard(a: &mut App, i: usize) {
    if a.sensi_drop != Some(i) {
        a.sensi_drop = Some(i);
    } else {
        a.sensi_drop = None;
        let mut list = aims();
        if i < list.len() {
            let gone = list.remove(i);
            store::save(CROSS, &list);
            a.toast(tf!("{} supprimé", "{} deleted", gone.name));
        }
    }
    render(a);
}

pub fn action(a: &mut App, key: &str) -> bool {
    if let Some(g) = key.strip_prefix("sensi-game:") {
        edit(a, |s| s.game = g.into());
    } else if let Some(t) = key.strip_prefix("sensi-sens:") {
        edit(a, |s| s.sens = t.into());
    } else if let Some(t) = key.strip_prefix("sensi-dpi:") {
        edit(a, |s| s.dpi = t.into());
    } else if let Some(g) = key.strip_prefix("sensi-copy:") {
        let s = mine();
        if let Some(x) = number(&s.sens) {
            copy_text(a, &short(convert(x, &s.game, g), 3), tr!("Nombre", "Number"));
        }
    } else if let Some(g) = key.strip_prefix("sensi-auto:") {
        if let Some((g, s)) = a.sensi_auto.sens.iter().find(|x| x.0 == g).cloned() {
            take(a, g, s);
        }
    } else if let Some(i) = key.strip_prefix("viseur-jeu:") {
        if let Some(x) = i.parse::<usize>().ok().and_then(|i| a.sensi_auto.aims.get(i).cloned()) {
            copy_text(a, &x.code, tr!("Code", "Code"));
        }
    } else if let Some(x) = key.strip_prefix("viseur-vers:") {
        share(a, x);
    } else if key == "viseur-non" {
    } else if key == "viseur-add" {
        keep(a);
    } else if let Some(i) = key.strip_prefix("viseur-copy:") {
        if let Some(x) = i.parse::<usize>().ok().and_then(|i| aims().into_iter().nth(i)) {
            copy_text(a, &x.code, tr!("Code", "Code"));
        }
    } else if let Some(i) = key.strip_prefix("viseur-drop:") {
        if let Ok(i) = i.parse() {
            discard(a, i);
        }
    } else {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn same_turn_in_every_game() {
        assert!(near(convert(1.0, "valo", "cs2"), 0.07 / 0.022));
        assert!(near(convert(1.0, "cs2", "apex"), 1.0));
        assert_eq!(short(convert(0.4, "valo", "cs2"), 3), "1.273");
        assert_eq!(short(convert(2.0, "cs2", "valo"), 3), "0.629");
        for (from, _, _) in GAMES {
            for (to, _, _) in GAMES {
                let there = convert(0.35, from, to);
                assert!(near(convert(there, to, from), 0.35));
                assert!(near(cm360(there, 800.0, to), cm360(0.35, 800.0, from)));
            }
        }
    }

    #[test]
    fn distance_for_a_full_turn() {
        assert!((cm360(3.09, 400.0, "cs2") - 33.627).abs() < 0.001);
        assert!((cm360(0.35, 800.0, "valo") - 46.653).abs() < 0.001);
        assert!(near(cm360(0.35, 1600.0, "valo") * 2.0, cm360(0.35, 800.0, "valo")));
    }

    #[test]
    fn numbers_typed_by_hand() {
        assert_eq!((number("0,35"), number(" 1.5 "), number("800")), (Some(0.35), Some(1.5), Some(800.0)));
        for t in ["", "0", "-1", "abc", "inf", "NaN", "1e99"] {
            assert_eq!(number(t), None);
        }
        assert_eq!((short(800.0, 1), short(0.35, 3), short(280.0, 0), short(0.0004, 3)), ("800".into(), "0.35".into(), "280".into(), "0".into()));
    }

    #[test]
    fn account_settings_become_codes() {
        let line = |t: i64, l: i64, o: i64, a: f64, show: bool, moves: bool| serde_json::json!({"lineThickness": t, "lineLength": l, "lineLengthVertical": l, "lineOffset": o, "bAllowVertScaling": false, "bShowMovementError": moves, "bShowShootingError": true, "opacity": a, "bShowLines": show, "firingErrorScale": 1.0000089, "movementErrorScale": 1.0000089});
        let mut p = serde_json::json!({"profileName": "Point", "bUsePrimaryCrosshairForADS": true, "primary": {"color": {"r": 255, "g": 255, "b": 255}, "colorCustom": {"r": 255, "g": 255, "b": 255}, "bHasOutline": true, "outlineThickness": 1, "outlineOpacity": 0.500006, "centerDotSize": 2, "centerDotOpacity": 1, "innerLines": line(2, 6, 3, 0.800003, true, false), "outerLines": line(2, 2, 10, 0.35000506, true, true)}});
        assert_eq!(encode(&p), "0");
        p["primary"]["color"] = serde_json::json!({"r": 0, "g": 255, "b": 255});
        p["primary"]["bHasOutline"] = false.into();
        p["primary"]["innerLines"] = line(2, 4, 2, 1.0, true, false);
        p["primary"]["outerLines"]["bShowLines"] = false.into();
        assert_eq!(encode(&p), "0;P;c;5;h;0;0l;4;0v;4;0o;2;0a;1;1b;0");
        p["primary"]["bUseCustomColor"] = true.into();
        p["primary"]["colorCustom"] = serde_json::json!({"r": 255, "g": 0, "b": 170});
        assert!(encode(&p).starts_with("0;P;c;8;u;FF00AAFF;h;0;b;1;"));
        assert!(clean_code(&encode(&p)).is_some());
        let d = drawn("x", &encode(&p));
        assert_eq!((d.il, d.io, d.oa, d.edge, d.dot), (4.0, 2.0, 0.0, 0.0, 0.0));
        let all = serde_json::json!({"floatSettings": [{"settingEnum": "EAresFloatSettingName::MouseSensitivityADS", "value": 0.7}, {"settingEnum": "EAresFloatSettingName::MouseSensitivity", "value": 0.25}], "stringSettings": [{"settingEnum": "EAresStringSettingName::SavedCrosshairProfileData", "value": serde_json::json!({"currentProfile": 0, "profiles": [p]}).to_string()}]});
        let pack = base64::engine::general_purpose::STANDARD.encode(miniz_oxide::deflate::compress_to_vec(all.to_string().as_bytes(), 6));
        let got = account(&serde_json::json!({"data": pack})).unwrap();
        assert_eq!((got.sens, got.aims[0].name.as_str(), got.aims.len()), (vec![("valo", "0.25".to_string())], "Point", 1));
        assert_eq!(account(&serde_json::json!({"data": "zz"})), None);
    }

    #[test]
    fn a_crosshair_moves_without_touching_the_rest() {
        let aim = |n: &str, l: i64| serde_json::json!({"profileName": n, "primary": {"innerLines": {"lineLength": l}}});
        let prefs = |l: Vec<Value>| serde_json::json!({"floatSettings": [1], "stringSettings": [{"settingEnum": "X::Autre", "value": "a"}, {"settingEnum": "EAresStringSettingName::SavedCrosshairProfileData", "value": serde_json::json!({"currentProfile": 0, "profiles": l}).to_string()}]});
        let mut p = prefs(vec![aim("Point", 4)]);
        assert_eq!(graft(&mut p, &aim("Point", 9)), Ok("Point 2".into()));
        let back = unpack(&serde_json::json!({"data": pack(&p)})).unwrap();
        assert_eq!((&back, &back["floatSettings"][0], &back["stringSettings"][0]["value"]), (&p, &serde_json::json!(1), &serde_json::json!("a")));
        let got = account(&serde_json::json!({"data": pack(&p)})).unwrap();
        assert_eq!((got.aims.len(), got.aims[1].name.as_str(), got.now), (2, "Point 2", 0));
        let same = p.clone();
        assert!(graft(&mut p, &aim("Autre", 9)).is_err() && p == same);
        assert!(graft(&mut prefs((0..SLOTS as i64).map(|n| aim("x", n + 20)).collect()), &aim("y", 3)).is_err());
        assert!(graft(&mut serde_json::json!({}), &aim("y", 3)).is_err());
    }

    #[test]
    fn settings_files_are_read() {
        assert_eq!(quoted("a \"1\"\nmouse_sensitivity \"5\"\n", "mouse_sensitivity").as_deref(), Some("5"));
        assert_eq!(quoted("\t\t\"sensitivity\"\t\t\"1.250000\"\n", "sensitivity").as_deref(), Some("1.25"));
        assert_eq!(quoted("rien", "sensitivity"), None);
    }

    #[test]
    fn crosshair_codes() {
        let code = "0;P;o;1;d;1;0b;0;1b;0";
        assert_eq!(clean_code(&format!("  {code}\n")).as_deref(), Some(code));
        assert_eq!(clean_code("0;s;1;P;c;5;u;FF00AAFF;h;0;0t;1.5").as_deref(), Some("0;s;1;P;c;5;u;FF00AAFF;h;0;0t;1.5"));
        for t in ["", "0", "0;", "P;c;5", "0;P;;c", "0;P;<x>", "https://exemple.fr"] {
            assert_eq!(clean_code(t), None);
        }
        assert_eq!(clean_code(&format!("0;{}", "a".repeat(MAX_CODE))), None);
        let mut l = vec![];
        assert_eq!(add(&mut l, " Point ", code), Ok("Point".into()));
        assert_eq!(add(&mut l, "Autre", code), Err(Refus::Double("Point".into())));
        assert_eq!(add(&mut l, "", "bonjour"), Err(Refus::Code));
        assert!(add(&mut l, "", "0;P;c;1").is_ok() && add(&mut l, "", "0;P;c;2").is_ok());
        assert_eq!((l.len(), l[2].name.as_str()), (3, "Point"));
        assert_ne!(l[0].name, l[1].name);
    }
}
