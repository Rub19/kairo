use crate::lol::*;
use crate::opgg::{pos_label, Build};
use crate::text::pct1;
use crate::{store, App};
use std::path::PathBuf;

const STYLE: &str = "*{box-sizing:border-box;margin:0}body{font:15px/1.45 'Segoe UI',sans-serif;background:#15131a;color:#f3eee8;padding:28px;max-width:900px;margin:auto}\
header{display:flex;align-items:center;gap:18px;margin-bottom:22px}header img{width:84px;height:84px;border-radius:16px}h1{font-size:34px;line-height:1.1}\
h2{font-size:14px;margin:0 0 10px;color:#b9b1c4}p{color:#b9b1c4}.g{display:grid;grid-template-columns:1fr 1fr;gap:14px}\
section{background:#201d27;border-radius:14px;padding:16px;break-inside:avoid}.w{grid-column:1/-1}.r{display:flex;flex-wrap:wrap;gap:10px;align-items:flex-start}\
figure{width:66px;text-align:center;font-size:11.5px;line-height:1.25}figure img{width:42px;height:42px;border-radius:9px;display:block;margin:0 auto 4px}\
table{border-collapse:collapse;width:100%;table-layout:fixed}td{height:22px;text-align:center;font-size:12px;border:1px solid #3a3543}td:first-child{font-weight:700;border:0}.on{background:#e0a63c;color:#15131a;font-weight:700}\
footer{margin-top:16px;font-size:12px;color:#8d8598}\
@media print{body{background:#fff;color:#111;padding:0}section{background:#fff;border:1px solid #bbb}h2,p,footer{color:#444}td{border-color:#bbb}.on{background:#ddd;color:#111}*{-webkit-print-color-adjust:exact;print-color-adjust:exact}@page{margin:12mm}}";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn pic(url: &str, name: &str) -> String {
    let img = if url.starts_with("https://") { format!("<img src=\"{}\" alt=\"\">", esc(url)) } else { String::new() };
    format!("<figure>{img}{}</figure>", esc(name))
}

fn block(title: &str, body: String, wide: bool) -> String {
    if body.is_empty() { String::new() } else { format!("<section{}><h2>{}</h2><div class=\"r\">{body}</div></section>", if wide { " class=\"w\"" } else { "" }, esc(title)) }
}

pub fn page(d: &DD, champ: i64, b: &Build, sub: &str) -> Option<String> {
    let c = d.champs.get(&champ)?;
    let item = |id: &i64| pic(&img_item(d, *id), d.items.get(id).map(|x| x.name.as_str()).unwrap_or_default());
    let items = |ids: &[i64]| ids.iter().map(item).collect::<String>();
    let x = b.extra.as_deref();
    let of = |o: Option<&crate::opgg::Opt>, rest: &[i64]| items(o.map(|o| o.ids.as_slice()).unwrap_or(rest));
    let runes: String = b.perks.iter().take(6).map(|id| pic(&img_rune(d, *id), d.runes.get(id).map(|r| r.name.as_str()).unwrap_or_default())).collect();
    let spells: String = b.spells.iter().map(|id| pic(&img_spell(d, *id), d.spells.get(id).map(|s| s.1.as_str()).unwrap_or_default())).collect();
    let mut body = block(tr!("Runes", "Runes"), runes, false) + &block(tr!("Sorts d'invocateur", "Summoner spells"), spells, false);
    body += &block(tr!("Départ", "Starter"), of(x.and_then(|x| x.start_opt.as_ref()), &b.start), false);
    body += &block(tr!("Bottes", "Boots"), of(x.and_then(|x| x.boots_opt.as_ref()), &b.boots), false);
    body += &block(tr!("Build principal", "Main build"), of(x.and_then(|x| x.core_opt.as_ref()), if b.order.is_empty() { &b.core } else { &b.order }), true);
    if let Some(x) = x {
        let mut late: Vec<i64> = x.fourth.iter().chain(&x.fifth).chain(&x.sixth).flat_map(|o| o.ids.iter().copied()).collect();
        let mut seen = std::collections::HashSet::new();
        late.retain(|i| seen.insert(*i));
        late.truncate(8);
        body += &block(tr!("Ensuite, au choix", "Then, pick from"), items(&late), true);
    }
    if b.skills.iter().any(|s| *s != 0) {
        let head: String = (1..=b.skills.len()).map(|i| format!("<td>{i}</td>")).collect();
        let rows: String = ["Q", "W", "E", "R"].iter().enumerate().map(|(k, l)| format!("<tr><td>{l}</td>{}</tr>", b.skills.iter().map(|s| if *s == k as i64 + 1 { format!("<td class=\"on\">{l}</td>") } else { "<td></td>".into() }).collect::<String>())).collect();
        body += &format!("<section class=\"w\"><h2>{}</h2><table><tr><td></td>{head}</tr>{rows}</table></section>", esc(tr!("Sorts à monter, niveau par niveau", "Skill order, level by level")));
    }
    if let Some(x) = x {
        let foes = |l: &[crate::opgg::Counter]| l.iter().take(5).map(|k| pic(&img_champ(d, k.champ), &format!("{} {}", d.champs.get(&k.champ).map(|c| c.name.as_str()).unwrap_or(&k.name), pct1(k.my_win)))).collect::<String>();
        body += &block(tr!("Difficile contre", "Hard against"), foes(&x.weak), false);
        body += &block(tr!("Facile contre", "Easy against"), foes(&x.strong), false);
    }
    let lang = crate::lang::pick("fr", "en");
    Some(format!(
        "<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{0}</title><style>{STYLE}</style><header><img src=\"{1}\" alt=\"\"><div><h1>{0}</h1><p>{2}</p></div></header><div class=\"g\">{body}</div><footer>{3}</footer></html>",
        esc(&c.name),
        esc(&img_champ(d, champ)),
        esc(sub),
        esc(&tf!("Patch {}. Fiche créée par Kairo. Kairo n'est pas soutenu par Riot Games.", "Patch {}. Sheet made by Kairo. Kairo isn't endorsed by Riot Games.", d.v)),
    ))
}

fn write(name: &str, html: &str) -> std::io::Result<PathBuf> {
    let dir = store::data_dir().join("fiches-champion");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{name}.html"));
    std::fs::write(&path, html)?;
    Ok(path)
}

pub fn action(a: &mut App, key: &str) -> bool {
    if key != "fiche-champion" {
        return false;
    }
    let (Some(d), Some(b)) = (a.d.clone(), a.builds.b.clone()) else { return true };
    let (champ, aram) = (a.builds.champ, a.builds.mode == "aram");
    let sub = if a.builds.mode == "chaos" { tr!("Build ARAM du chaos", "ARAM: Mayhem build").to_string() } else if aram { tr!("Build ARAM", "ARAM build").to_string() } else { tf!("Build {}", "{} build", pos_label(&a.builds.role)) };
    let id = d.champs.get(&champ).map(|c| c.id.clone()).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric()));
    let done = id.zip(page(&d, champ, &b, &sub)).and_then(|(id, html)| write(&id, &html).ok());
    let Some(path) = done else {
        a.toast(tr!("Fiche impossible à créer", "Couldn't create the sheet"));
        return true;
    };
    if !crate::offscreen() {
        let _ = std::process::Command::new("explorer").arg(&path).spawn();
    }
    a.toast(tr!("Fiche ouverte dans ton navigateur. Ctrl P pour l'imprimer.", "Sheet opened in your browser. Ctrl P to print it."));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_holds_the_build_and_escapes_names() {
        let mut d = DD::default();
        d.v = "16.1.1".into();
        d.champs.insert(1, Champ { id: "Ahri".into(), name: "Ahri <b>".into(), ..Default::default() });
        d.items.insert(3089, Item { name: "Coiffe & cie".into(), ..Default::default() });
        let b = Build { core: vec![3089], skills: vec![1, 3, 2, 1, 1, 4], ..Default::default() };
        let html = page(&d, 1, &b, "Build Mid").unwrap();
        assert!(html.contains("Ahri &lt;b&gt;") && !html.contains("Ahri <b>"));
        assert!(html.contains("Coiffe &amp; cie") && html.contains("item/3089.png"));
        assert_eq!(html.matches("class=\"on\"").count(), 6);
        assert!(page(&d, 2, &b, "").is_none());
    }
}
