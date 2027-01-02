use crate::lol::DD;
use crate::opgg::Build;

const SITE: &str = "https://op.gg/lol/modes/aram-mayhem";
pub const LENT: &str = "aram";

pub fn mode(flow: &serde_json::Value) -> bool {
    let queue = &flow["gameData"]["queue"];
    let map = flow["map"]["id"].as_i64().or(queue["mapId"].as_i64());
    queue["id"].as_i64() == Some(2400) || (map == Some(12) && queue["gameMode"].as_str().is_some_and(playing))
}

pub fn playing(mode: &str) -> bool {
    !mode.is_empty() && mode != "ARAM"
}

fn rows<'a>(html: &'a str, caption: &str) -> Vec<&'a str> {
    let Some(at) = html.find(&format!("{caption} Table</caption>")) else { return vec![] };
    let end = html[at..].find("</table>").map_or(html.len(), |n| at + n);
    html[at..end].split("<tr").skip(1).collect()
}

fn pictures<'a>(row: &'a str, folder: &str) -> Vec<&'a str> {
    row.split(&format!("/{folder}/")).skip(1).filter_map(|x| x.split('.').next()).filter(|x| x.len() < 30 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).collect()
}

fn items(row: &str) -> Vec<i64> {
    let mut l: Vec<i64> = vec![];
    for id in pictures(row, "item").into_iter().filter_map(|x| x.parse().ok()) {
        if l.last() != Some(&id) {
            l.push(id);
        }
    }
    l
}

fn letters(row: &str) -> Vec<i64> {
    let mut l = vec![];
    for part in row.split('<') {
        let text = part.split_once('>').map_or("", |x| x.1).trim();
        if let Some(n) = ["Q", "W", "E", "R"].iter().position(|k| *k == text) {
            l.push(n as i64 + 1);
        }
    }
    l
}

fn read(d: &DD, html: &str) -> Option<Build> {
    let first = |caption: &str| rows(html, caption).iter().map(|r| items(r)).find(|l| !l.is_empty()).unwrap_or_default();
    let builds: Vec<Vec<i64>> = rows(html, "Builds").iter().map(|r| items(r)).filter(|l| !l.is_empty()).collect();
    let order = builds.first().cloned()?;
    let mut core = vec![];
    for id in builds.iter().skip(1).flatten() {
        if !order.contains(id) && !core.contains(id) {
            core.push(*id);
        }
    }
    let spell = |k: &str| d.spells.iter().find(|s| s.1.0 == k).map(|s| *s.0);
    let spells = rows(html, "SummonerSpells").iter().map(|r| pictures(r, "spell").into_iter().filter_map(spell).collect::<Vec<_>>()).find(|l| l.len() == 2).unwrap_or_default();
    let keys = rows(html, "SkillOrder").first().map(|r| letters(r)).unwrap_or_default();
    let skills = if keys.len() >= 18 { keys[3..].to_vec() } else { vec![] };
    Some(Build { source: "opgg", start: first("Items"), boots: first("Boots"), order, core, spells, skills, ..Default::default() })
}

fn thin(b: &Build) -> bool {
    b.order.iter().chain(&b.core).filter(|i| !b.boots.contains(i)).count() < 2
}

fn borrow(found: Option<Build>, classic: Option<Build>) -> Option<Build> {
    let Some(c) = classic else { return found };
    let b = found.unwrap_or_default();
    let or = |a: Vec<i64>, b: Vec<i64>| if a.is_empty() { b } else { a };
    Some(Build { source: LENT, start: or(b.start, c.start), boots: or(b.boots, c.boots), order: c.order, core: c.core, spells: or(b.spells, c.spells), skills: or(b.skills, c.skills), ..Default::default() })
}

pub async fn build(d: &DD, champ: i64) -> Result<Option<Build>, String> {
    let Some(c) = d.champs.get(&champ) else { return Ok(None) };
    let url = reqwest::Url::parse(&format!("{SITE}/{}/build", c.id.to_lowercase())).map_err(|_| "format".to_string())?;
    let html = crate::jeux_stats::ask(url, None).await?;
    let title = format!("{}, {}", c.name, tr!("ARAM du chaos", "ARAM: Mayhem"));
    let found = read(d, &html);
    if found.as_ref().is_some_and(|b| !thin(b)) {
        return Ok(found.map(|b| Build { title, ..b }));
    }
    let classic = crate::opgg::opgg_build(d, champ, Some("mid"), "aram", "all").await.ok().flatten();
    Ok(borrow(found, classic).map(|b| Build { title, ..b }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_champions_borrow_classic_items() {
        let poor = Build { source: "opgg", boots: vec![3111, 3047], order: vec![3111], core: vec![3047], skills: vec![1; 15], ..Default::default() };
        let rich = Build { source: "opgg", boots: vec![3020], order: vec![3118, 4645], ..Default::default() };
        assert!(thin(&poor) && !thin(&rich));
        let b = borrow(Some(poor), Some(Build { spells: vec![4, 32], perks: vec![8010], ..rich.clone() })).unwrap();
        assert_eq!((b.source, b.boots.len(), b.order, b.spells, b.skills.len(), b.perks.len()), (LENT, 2, vec![3118, 4645], vec![4, 32], 15, 0));
        assert!(borrow(None, None).is_none() && borrow(None, Some(rich)).is_some_and(|b| b.boots == [3020]));
    }

    #[test]
    fn the_page_gives_items_without_runes() {
        let html = r#"<table><caption>x SummonerSpells Table</caption><tr><td><img src="https://a/spell/SummonerFlash.png?x=1"/><img src="https://a/spell/SummonerSnowball.png"/></td></tr></table>
<table><caption>x SkillOrder Table</caption><tr><b>Q</b><b>W</b><b>E</b><i>Q</i><i>W</i><i>E</i><i>Q</i><i>Q</i><i>R</i><i>Q</i><i>W</i><i>Q</i><i>W</i><i>R</i><i>W</i><i>W</i><i>E</i><i>E</i></tr></table>
<table><caption>x Items Table</caption><tr><img src="/item/2031.png"/></tr></table><table><caption>x Boots Table</caption><tr><img src="/item/3020.png"/></tr></table>
<table><caption>x Builds Table</caption><tr><img src="/item/3118.png"/><img src="/item/4645.png"/></tr><tr><img src="/item/3118.png"/><img src="/item/3089.png"/></tr></table>"#;
        let b = read(&DD::default(), html).unwrap();
        assert_eq!((b.start, b.boots, b.order, b.core), (vec![2031], vec![3020], vec![3118, 4645], vec![3089]));
        assert!(b.perks.is_empty() && b.skills.len() == 15 && b.skills[5] == 4);
        assert!(read(&DD::default(), "<html></html>").is_none());
    }

    #[test]
    fn only_the_chaos_mode_drops_runes() {
        let flow = |id: i64, map: i64, mode: &str| serde_json::json!({"gameData": {"queue": {"id": id, "mapId": map, "gameMode": mode}}});
        assert!(super::mode(&flow(2400, 12, "KIWI")) && super::mode(&flow(9, 12, "KIWI")));
        assert!(!super::mode(&flow(450, 12, "ARAM")) && !super::mode(&flow(420, 11, "CLASSIC")) && !super::mode(&serde_json::Value::Null));
    }
}
