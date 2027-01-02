use crate::page_builds::unanswered;
use crate::{ms, net, on_ui, opt, spawn, ss, store, App, JeuxData};
use serde_json::{json, Value};
use std::time::Duration;

const SITE: &str = "https://kairo.ethone.dev";
const KEY: &str = "rw-telephone";

pub fn is(view: &str) -> bool {
    view == "telephone"
}

pub fn key() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("hasard du système");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn linked() -> Option<String> {
    store::get(KEY).filter(|k| k.len() == 32)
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

pub fn page() -> JeuxData {
    let mut out = JeuxData { title: ss(tr!("Accepter depuis ton téléphone", "Accept from your phone")), ..Default::default() };
    let Some(id) = linked() else {
        out.empty = ss(tr!("Ton téléphone n'est pas relié", "Your phone isn't linked"));
        out.error = ss(tr!("Relie-le avec un code à scanner. Quand une partie League ou TFT est trouvée, il sonne et tu acceptes d'un appui. Rien à installer.", "Link it by scanning a code. When a League or TFT game is found, it rings and you accept with one tap. Nothing to install."));
        out.button = ss(tr!("Relier mon téléphone", "Link my phone"));
        out.key = ss("tel-relier");
        return out;
    };
    let auto = store::settings().auto_accept;
    out.text = ss(tr!("Scanne ce code avec l'appareil photo de ton téléphone, puis garde la page ouverte pendant la recherche de partie. Ne montre ce code à personne.", "Scan this code with your phone's camera, then keep the page open while you queue. Don't show this code to anyone."));
    out.flat = true;
    out.picture = ss(format!("qr:{id}"));
    out.actions = ms(vec![
        opt("tel-auto", if auto { tr!("Acceptation automatique : oui", "Auto accept: on") } else { tr!("Acceptation automatique : non", "Auto accept: off") }, false),
        opt("tel-relier", tr!("Changer le code", "Change the code"), false),
        opt("tel-couper", tr!("Ne plus relier", "Unlink"), false),
    ]);
    out.foot = ss(if auto { tr!("L'acceptation automatique est activée : Kairo accepte déjà à ta place au bout de 2 secondes. Coupe-la pour décider depuis ton téléphone.", "Auto accept is on: Kairo already accepts for you after 2 seconds. Turn it off to decide from your phone.") } else { "" });
    out
}

pub fn action(a: &mut App, act: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_private_and_can_be_scanned() {
        let (a, b) = (key(), key());
        assert!(a.len() == 32 && a != b && a.bytes().all(|c| c.is_ascii_hexdigit()));
        let im = image::load_from_memory(&picture(&a).unwrap()).unwrap();
        assert!(im.width() == im.height() && im.width() > 300);
        assert_eq!((phase_word(Some("ReadyCheck")), phase_word(Some("Lobby")), phase_word(None)), ("trouvee", "fin", "fin"));
    }
}
