pub fn mode(flow: &serde_json::Value) -> bool {
    let queue = &flow["gameData"]["queue"];
    let map = flow["map"]["id"].as_i64().or(queue["mapId"].as_i64());
    queue["id"].as_i64() == Some(2400) || (map == Some(12) && queue["gameMode"].as_str().is_some_and(playing))
}

pub fn playing(mode: &str) -> bool {
    !mode.is_empty() && mode != "ARAM"
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_chaos_mode_drops_builds() {
        let flow = |id: i64, map: i64, mode: &str| serde_json::json!({"gameData": {"queue": {"id": id, "mapId": map, "gameMode": mode}}});
        assert!(super::mode(&flow(2400, 12, "KIWI")) && super::mode(&flow(9, 12, "KIWI")));
        assert!(!super::mode(&flow(450, 12, "ARAM")) && !super::mode(&flow(420, 11, "CLASSIC")) && !super::mode(&serde_json::Value::Null));
    }
}
