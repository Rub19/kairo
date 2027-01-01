use crate::text::ago;
use crate::{ms, ss, stat, GsData, GsLine, GsList};
use serde_json::Value;
use std::path::PathBuf;

pub const API: &str = "https://api.mojang.com/users/profiles/minecraft";
pub const VERSIONS: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

pub fn valid(name: &str) -> bool {
    let n = name.len();
    (3..=16).contains(&n) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn local_saves() -> Vec<(String, i64)> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return vec![] };
    let saves = PathBuf::from(appdata).join(".minecraft").join("saves");
    let Ok(entries) = std::fs::read_dir(saves) else { return vec![] };
    let mut out: Vec<(String, i64)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let ms = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
            Some((name, ms))
        })
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out.truncate(8);
    out
}

pub fn stats(out: &mut GsData, get: &dyn Fn(&str) -> std::sync::Arc<Value>, mine: bool) {
    let p = get("joueur");
    let ver = get("versions");
    let id = text(&p["id"]);
    let name = text(&p["name"]);
    if !name.is_empty() {
        out.name = ss(name);
        out.avatar = ss(format!("https://mc-heads.net/avatar/{id}/128"));
        out.rank = ss(tr!("Profil vérifié", "Verified profile"));
        out.rank_sub = ss(if id.len() >= 8 { format!("UUID {}…", &id[..8]) } else { id.into() });
    } else {
        out.name = ss("Minecraft");
    }
    let latest = text(&ver["latest"]["release"]);
    let snap = text(&ver["latest"]["snapshot"]);
    out.sub = ss(if latest.is_empty() { String::new() } else { tf!("Dernière version : {latest}", "Latest version: {latest}") });
    let saves = if crate::net::faked() || !mine { vec![] } else { local_saves() };
    if mine {
        out.big = stat(saves.len().to_string(), tr!("Mondes locaux", "Local worlds"), 0);
    }
    let mut versions = vec![stat(if latest.is_empty() { "–" } else { latest }, tr!("Version stable", "Release"), 0)];
    if !snap.is_empty() && snap != latest {
        versions.push(stat(snap, "Snapshot", 0));
    }
    out.stats = ms(versions);
    let mut right = vec![];
    if !saves.is_empty() {
        right.push(GsList {
            title: ss(tr!("Tes mondes sur ce PC", "Your worlds on this PC")),
            note: ss(tr!("Lu en local dans .minecraft/saves.", "Read locally from .minecraft/saves.")),
            lines: ms(saves.into_iter().map(|(n, at)| GsLine { title: ss(n), value: ss(ago(at)), ..Default::default() }).collect()),
        });
    }
    if !id.is_empty() {
        right.push(GsList {
            title: ss(tr!("Infos du compte", "Account info")),
            note: ss(""),
            lines: ms(vec![
                GsLine { title: ss("UUID"), value: ss(id), ..Default::default() },
                GsLine { title: ss(tr!("Pseudo", "Username")), value: ss(name), ..Default::default() },
            ]),
        });
    }
    out.right = ms(right);
    out.note = ss(tr!("Données publiques Mojang (aucune clé requise). Mojang ne fournit pas d'API globale de statistiques de jeu.", "Public Mojang data (no key required). Mojang doesn't provide a global gameplay stats API."));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn validates_usernames_and_builds_profile() {
        assert!(valid("Notch") && valid("Rub_19") && !valid("a") && !valid("a/b"));
        let mut out = GsData::default();
        let get = |k: &str| Arc::new(if k == "joueur" { json!({"id": "069a79f444e94726a5befca90e38aaf5", "name": "Notch"}) } else { json!({"latest": {"release": "1.21.4", "snapshot": "25w02a"}}) });
        stats(&mut out, &get, true);
        assert_eq!((out.name.as_str(), out.stats.row_count()), ("Notch", 2));
        use slint::Model;
        assert_eq!(out.stats.row_data(0).unwrap().value.as_str(), "1.21.4");
    }
}
