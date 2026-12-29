use serde_json::{json, Value};
use std::io::{BufRead, Write};

const FLAG: &str = "--mcp";

fn tools() -> Value {
    json!([
        {"name": "kairo_summary", "description": "Résumé de la configuration locale de Kairo", "inputSchema": {"type": "object", "properties": {}}},
        {"name": "kairo_games", "description": "Liste des jeux pris en charge par Kairo", "inputSchema": {"type": "object", "properties": {}}},
        {"name": "kairo_settings", "description": "Réglages non sensibles de Kairo", "inputSchema": {"type": "object", "properties": {}}}
    ])
}

fn call_tool(name: &str) -> Result<Value, String> {
    match name {
        "kairo_summary" => {
            let s = crate::store::settings();
            Ok(json!({
                "app": "Kairo",
                "version": env!("CARGO_PKG_VERSION"),
                "game": crate::store::get("rw-game").unwrap_or_else(|| "lol".into()),
                "lang": s.lang,
                "theme": s.theme,
                "colorSafe": s.color_safe,
                "softRender": s.soft_render,
                "lightInGame": s.light_in_game
            }))
        }
        "kairo_games" => Ok(json!(crate::annee::GAMES.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>())),
        "kairo_settings" => {
            let mut v = serde_json::to_value(crate::store::settings()).unwrap_or_else(|_| json!({}));
            if let Some(o) = v.as_object_mut() {
                o.retain(|k, _| !k.to_lowercase().contains("key") && !k.to_lowercase().contains("token"));
            }
            Ok(v)
        }
        _ => Err(format!("Outil inconnu : {name}")),
    }
}

pub fn handle(req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or_default();
    let out = match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "kairo", "version": env!("CARGO_PKG_VERSION")}
            }
        }),
        "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": tools()}}),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or_default();
            match call_tool(name) {
                Ok(data) => json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": data.to_string()}]}}),
                Err(msg) => json!({"jsonrpc": "2.0", "id": id, "result": {"isError": true, "content": [{"type": "text", "text": msg}]}}),
            }
        }
        "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
        _ => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}}),
    };
    Some(out)
}

pub fn child() -> bool {
    if std::env::args().nth(1).as_deref() != Some(FLAG) {
        return false;
    }
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        if let Ok(req) = serde_json::from_str::<Value>(&line) {
            if let Some(resp) = handle(&req) {
                let _ = writeln!(stdout, "{resp}");
                let _ = stdout.flush();
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responds_to_mcp_requests() {
        let init = handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"})).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "kairo");
        let list = handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 3);
        let games = handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "kairo_games"}})).unwrap();
        assert!(games["result"]["content"][0]["text"].as_str().unwrap().contains("minecraft"));
        assert!(handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
    }
}
