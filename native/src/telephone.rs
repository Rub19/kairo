use crate::page_builds::unanswered;
use crate::{ms, net, on_ui, opt, spawn, ss, store, App, JeuxData, PhoneData, PhoneRow, VLiveData};
use serde_json::{json, Value};
use slint::Model;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SITE: &str = "https://kairo.ethone.dev";
const KEY: &str = "rw-telephone";

pub fn is(view: &str) -> bool {
    ["telephone", "v-telephone"].contains(&view)
}

pub fn key() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("hasard du système");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn linked() -> Option<String> {
    store::get(KEY).filter(|k| k.len() == 32)
}

pub fn on() -> bool {
    linked().is_some()
}

#[cfg(feature = "e2e")]
fn trial() -> Option<String> {
    std::env::var("KAIRO_TEL").ok().filter(|s| s.starts_with("http://localhost:"))
}

#[cfg(not(feature = "e2e"))]
fn trial() -> Option<String> {
    None
}

fn address(id: &str) -> String {
    format!("{SITE}/tel#{id}")
}

pub fn picture(id: &str) -> Option<Vec<u8>> {
    let code = qrcodegen::QrCode::encode_text(&address(id), qrcodegen::QrCodeEcc::Medium).ok()?;
    const DOT: u32 = 10;
    const EDGE: i32 = 4;
    let side = (code.size() + EDGE * 2) as u32 * DOT;
    let im = image::GrayImage::from_fn(side, side, |x, y| image::Luma([if code.get_module((x / DOT) as i32 - EDGE, (y / DOT) as i32 - EDGE) { 0 } else { 255 }]));
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageLuma8(im).to_rgb8().write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn sample(valo: bool) -> PhoneData {
    let example = ss(tr!("Exemple de ce que ton téléphone affiche", "Example of what your phone shows"));
    if !valo {
        return PhoneData { on: true, top: ss(tr!("Partie trouvée !", "Game found!")), score: ss(tr!("8 secondes", "8 seconds")), side: ss(tr!("Accepter", "Accept")), example, ..Default::default() };
    }
    let row = |id: &str, name: &str, sub: String, rank: &str, color: u32, me: bool| PhoneRow {
        image: ss(format!("https://media.valorant-api.com/agents/{id}/displayicon.png")),
        name: ss(name),
        sub: ss(sub),
        rank: ss(rank),
        color: slint::Color::from_rgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8),
        me,
    };
    let (plat, diamond) = (tr!("Platine 2", "Platinum 2"), tr!("Diamant 1", "Diamond 1"));
    let wins = |n: i64| tf!("{n} % de victoires", "{n}% wins");
    PhoneData {
        on: true,
        valo,
        splash: ss("https://media.valorant-api.com/maps/2bee0dc9-4ffe-519b-1cbd-7fbe763a6047/splash.png"),
        top: ss(tr!("En partie, Compétition", "In game, Competitive")),
        map: ss("Haven"),
        score: ss("7 – 5"),
        side: ss(tr!("En attaque", "Attacking")),
        team: ss(tr!("Ton équipe", "Your team")),
        rows: ms(vec![
            row("add6443a-41bd-e414-f6ad-e58d267f4e95", tr!("Toi", "You"), wins(56), plat, 0x4fb3bf, true),
            row("569fdd95-4d10-43ab-ca70-79becc718b46", "Sage", wins(51), plat, 0x4fb3bf, false),
            row("8e253930-4c05-31dd-1b6c-968525494517", "Omen", wins(48), diamond, 0xd58be8, false),
            row("320b2a48-4d9b-a075-30f1-1f93a9b638fa", "Sova", wins(53), plat, 0x4fb3bf, false),
            row("a3bfb853-43b2-7238-a4f1-ad90e9e46bcc", "Reyna", wins(60), diamond, 0xd58be8, false),
        ]),
        example,
        ..Default::default()
    }
}

pub fn page(view: &str) -> JeuxData {
    let valo = view == "v-telephone";
    let id = linked();
    let auto = store::settings().auto_accept;
    let steps = [
        if id.is_some() { tr!("Scanne ce code avec l'appareil photo de ton téléphone.", "Scan this code with your phone's camera.") } else { tr!("Clique sur « Relier mon téléphone », puis scanne le code affiché.", "Click \"Link my phone\", then scan the code shown.") },
        tr!("Appuie sur « Activer le son » et garde la page ouverte.", "Turn the sound on and keep the page open."),
        if valo { tr!("Lance une partie : elle s'affiche dès la sélection des agents.", "Start a game: it shows up from agent select.") } else { tr!("Partie trouvée : ton téléphone sonne, accepte d'un appui.", "Game found: your phone rings, accept with one tap.") },
    ];
    let mut out = JeuxData {
        title: ss(if valo { tr!("Ta partie sur ton téléphone", "Your game on your phone") } else { tr!("Accepter depuis ton téléphone", "Accept from your phone") }),
        text: ss(if valo { tr!("La carte, le score, les agents et les rangs, sans quitter ton jeu. Rien à installer.", "The map, score, agents and ranks, without leaving your game. Nothing to install.") } else { tr!("Pour tes parties League et TFT, même loin de ton PC. Rien à installer.", "For your League and TFT games, even away from your PC. Nothing to install.") }),
        phone: PhoneData { qr: ss(id.as_ref().map(|id| format!("qr:{id}")).unwrap_or_default()), steps: ms(steps.iter().map(|s| ss(*s)).collect()), ..sample(valo) },
        ..Default::default()
    };
    if id.is_none() {
        (out.button, out.key) = (ss(tr!("Relier mon téléphone", "Link my phone")), ss("tel-relier"));
        return out;
    }
    let mut actions = vec![opt("tel-relier", tr!("Changer le code", "Change the code"), false), opt("tel-couper", tr!("Ne plus relier", "Unlink"), false)];
    if !valo {
        actions.insert(0, opt("tel-auto", if auto { tr!("Acceptation automatique : oui", "Auto accept: on") } else { tr!("Acceptation automatique : non", "Auto accept: off") }, false));
    }
    out.actions = ms(actions);
    out.foot = ss(if valo {
        tr!("Ne montre ce code à personne. Ta partie passe par le serveur de Kairo et s'efface à la fin ; les pseudos cachés dans VALORANT ne sont pas envoyés.", "Don't show this code to anyone. Your game goes through Kairo's server and is erased when it ends; names hidden in VALORANT aren't sent.")
    } else if auto {
        tr!("Ne montre ce code à personne. L'acceptation automatique est activée : Kairo accepte déjà à ta place au bout de 2 secondes. Coupe-la pour décider depuis ton téléphone.", "Don't show this code to anyone. Auto accept is on: Kairo already accepts for you after 2 seconds. Turn it off to decide from your phone.")
    } else {
        tr!("Ne montre ce code à personne : il permet d'accepter tes parties.", "Don't show this code to anyone: it lets them accept your games.")
    });
    out
}

pub fn action(a: &mut App, act: &str) -> bool {
    if ["tel-relier", "tel-couper"].contains(&act) {
        forget();
    }
    match act {
        "tel-relier" => store::set(KEY, key()),
        "tel-couper" => store::remove(&[KEY.to_string()]),
        "tel-auto" => {
            let mut s = store::settings();
            s.auto_accept = !s.auto_accept;
            store::save_settings(&s);
        }
        _ => return false,
    }
    crate::page_jeux::render(a);
    true
}

fn phase_word(p: Option<&str>) -> &'static str {
    match p {
        Some("Matchmaking") => "attente",
        Some("ReadyCheck") => "trouvee",
        Some("ChampSelect") => "acceptee",
        _ => "fin",
    }
}

async fn tell(id: &str, word: &str) -> bool {
    let r = net::net().web.post(format!("{SITE}/api/tel/etat?id={id}")).json(&json!({"phase": word})).send().await;
    r.is_ok_and(|r| r.status().is_success())
}

async fn said_yes(id: &str) -> bool {
    let Ok(r) = net::net().web.get(format!("{SITE}/api/tel/reponse?id={id}")).send().await else { return false };
    r.json::<Value>().await.is_ok_and(|v| v["accepte"] == true)
}

pub fn on_phase(old: Option<&str>, now: Option<&str>) {
    let (before, word) = (phase_word(old), phase_word(now));
    if before == word || crate::offscreen() || net::readonly() {
        return;
    }
    let Some(id) = linked() else { return };
    spawn(async move {
        if !tell(&id, word).await || word != "trouvee" {
            return;
        }
        for _ in 0..14 {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let Ok(check) = net::get("/lol-matchmaking/v1/ready-check").await else { return };
            if !unanswered(&check) {
                return;
            }
            if said_yes(&id).await {
                let done = net::lcu("POST", "/lol-matchmaking/v1/ready-check/accept", None).await.is_ok();
                on_ui(move |a| a.toast(if done { tr!("Partie acceptée depuis ton téléphone", "Game accepted from your phone") } else { tr!("Kairo n'a pas pu accepter la partie : accepte-la dans le client", "Kairo couldn't accept the game: accept it in the client") }));
                return;
            }
        }
    });
}

#[derive(Default)]
struct Sender {
    want: (String, String),
    sent: (String, String),
    at: Option<Instant>,
    hold: Option<Instant>,
    busy: bool,
}

const SPACE: Duration = Duration::from_secs(3);
const AGAIN: Duration = Duration::from_secs(300);
const HOLD: Duration = Duration::from_secs(30);

static SENDER: Mutex<Sender> = Mutex::new(Sender { want: (String::new(), String::new()), sent: (String::new(), String::new()), at: None, hold: None, busy: false });

impl Sender {
    fn due(&self) -> bool {
        if self.hold.is_some_and(|t| t.elapsed() < HOLD) {
            return false;
        }
        if self.want.1.is_empty() {
            return !self.sent.1.is_empty() && self.want.0 == self.sent.0;
        }
        self.want != self.sent || self.at.is_none_or(|t| t.elapsed() > AGAIN)
    }
}

fn hex(c: slint::Color) -> String {
    let c = c.to_argb_u8();
    if c.alpha == 0 { String::new() } else { format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue) }
}

fn game(d: &VLiveData, masked: &[String]) -> Value {
    let teams: Vec<Value> = d
        .teams
        .iter()
        .map(|t| {
            let rows: Vec<Value> = t
                .rows
                .iter()
                .map(|r| {
                    let quiet = r.hidden || (!r.me && masked.iter().any(|m| m == r.id.as_str()));
                    let (name, tag) = if quiet { (tr!("Masqué", "Hidden").to_string(), String::new()) } else { (r.name.to_string(), r.tag.to_string()) };
                    json!({
                        "me": r.me, "name": name, "tag": tag, "agent": r.sub.as_str(), "face": r.face.as_str(), "locked": r.locked || !d.pre,
                        "level": r.level.as_str(), "rank": if r.loaded { r.rank.as_str() } else { "" }, "icon": if r.loaded { r.rank_icon.as_str() } else { "" }, "color": hex(r.rank_color),
                        "wr": r.wr.as_str(), "games": r.games.as_str(), "kd": r.kd.as_str(), "hs": r.hs.as_str(), "party": r.party.as_str(), "tint": hex(r.party_color),
                    })
                })
                .collect();
            json!({"title": t.title.as_str(), "mine": t.mine, "avg": t.avg.as_str(), "icon": t.avg_icon.as_str(), "rows": rows})
        })
        .collect();
    json!({"pre": d.pre, "phase": d.phase.as_str(), "map": d.map.as_str(), "splash": d.splash.as_str(), "queue": d.queue.as_str(), "ours": d.ours.as_str(), "theirs": d.theirs.as_str(), "side": d.side.as_str(), "tone": d.side_tone, "teams": teams})
}

async fn tell_game(id: &str, body: &str) -> bool {
    let body = if body.is_empty() { "null" } else { body };
    let r = net::net().web.post(format!("{}/api/tel/valo?id={id}", trial().unwrap_or_else(|| SITE.into()))).header("content-type", "application/json").body(body.to_string()).send().await;
    r.is_ok_and(|r| r.status().is_success())
}

fn forget() {
    let old = {
        let mut s = SENDER.lock().unwrap();
        let old = std::mem::take(&mut s.sent);
        s.want = Default::default();
        old
    };
    if !old.1.is_empty() {
        spawn(async move {
            tell_game(&old.0, "").await;
        });
    }
}

pub fn on_valo(d: Option<&VLiveData>, masked: &[String]) {
    if (crate::offscreen() || net::readonly()) && trial().is_none() {
        return;
    }
    let Some(id) = linked() else { return };
    let want = (id, d.map(|d| game(d, masked).to_string()).unwrap_or_default());
    {
        let mut s = SENDER.lock().unwrap();
        s.want = want;
        if s.busy || !s.due() {
            return;
        }
        s.busy = true;
    }
    spawn(async {
        loop {
            let next = {
                let mut s = SENDER.lock().unwrap();
                if !s.due() {
                    s.busy = false;
                    return;
                }
                s.want.clone()
            };
            let done = tell_game(&next.0, &next.1).await;
            {
                let mut s = SENDER.lock().unwrap();
                if done && s.want.0 == next.0 {
                    (s.sent, s.at, s.hold) = (next, Some(Instant::now()), None);
                } else if !done {
                    s.hold = Some(Instant::now());
                }
            }
            tokio::time::sleep(SPACE).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_goes_out_once_and_hidden_names_stay_home() {
        let row = |id: &str, me: bool| crate::VLiveRow { id: ss(id), me, name: ss(format!("Nom{id}")), tag: ss("EUW"), loaded: true, rank: ss("Or 2"), ..Default::default() };
        let team = crate::VLiveTeam { title: ss("Ton équipe"), mine: true, rows: ms(vec![row("a", true), row("b", false), row("c", false)]), ..Default::default() };
        let d = VLiveData { pre: true, map: ss("Haven"), teams: ms(vec![team]), ..Default::default() };
        let v = game(&d, &["a".to_string(), "b".to_string()]);
        let rows = &v["teams"][0]["rows"];
        assert_eq!((rows[0]["name"].as_str(), rows[2]["name"].as_str(), rows[1]["tag"].as_str()), (Some("Noma"), Some("Nomc"), Some("")));
        assert!(!v.to_string().contains("Nomb") && rows[1]["rank"] == "Or 2");
        let pair = |x: &str| ("id".to_string(), x.to_string());
        let mut s = Sender::default();
        assert!(!s.due());
        s.want = pair("1");
        assert!(s.due());
        (s.sent, s.at) = (pair("1"), Some(Instant::now()));
        assert!(!s.due());
        s.want = pair("");
        assert!(s.due());
        s.hold = Some(Instant::now());
        assert!(!s.due());
    }

    #[test]
    fn the_code_is_private_and_can_be_scanned() {
        let (a, b) = (key(), key());
        assert!(a.len() == 32 && a != b && a.bytes().all(|c| c.is_ascii_hexdigit()));
        let im = image::load_from_memory(&picture(&a).unwrap()).unwrap();
        assert!(im.width() == im.height() && im.width() > 300);
        assert_eq!((phase_word(Some("ReadyCheck")), phase_word(Some("Lobby")), phase_word(None)), ("trouvee", "fin", "fin"));
    }
}
