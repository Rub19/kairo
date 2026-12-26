import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

MAPS = ["Baltic_Main", "Desert_Main", "Neon_Main", "Tiger_Main", "Savage_Main"]


def mode(games, wins):
    return {"roundsPlayed": games, "wins": wins, "top10s": games // 2, "kills": games * 2, "damageDealt": games * 263.0, "headshotKills": games // 2, "longestKill": 412.7, "roundMostKills": 11}


def match(i):
    kind = ["squad-fpp", "duo", "solo"][i % 3]
    me = {"playerId": "account.test", "winPlace": [1, 4, 23, 9][i % 4], "kills": 7 - i % 6, "damageDealt": 640.5 - i * 40, "assists": i % 3, "timeSurvived": 1750 - i * 90, "DBNOs": 1}
    return {
        "data": {"attributes": {"createdAt": f"2026-12-{25 - i:02}T19:30:00Z", "gameMode": kind, "mapName": MAPS[i % 5], "matchType": "competitive" if i % 2 else "official", "duration": 1800}},
        "included": [{"type": "roster"}] * 25 + [{"type": "participant", "attributes": {"stats": me}}],
    }


def player(name):
    return {
        "id": "account.test",
        "name": name,
        "season": {"squad-fpp": mode(42, 5), "duo": mode(18, 1)},
        "life": {"solo": mode(210, 9), "duo": mode(340, 28), "squad-fpp": mode(805, 96)},
        "ranked": {"squad-fpp": {"currentTier": {"tier": "Gold", "subTier": "3"}, "currentRankPoint": 2250}},
        "matches": [f"m-{i}" for i in range(12)],
    }


class Web(BaseHTTPRequestHandler):
    def do_GET(self):
        strict = self.headers.get("Accept") in ("application/vnd.api+json", "application/json")
        if self.path.startswith("/api/stats-pubg"):
            body = None if "Inconnu" in self.path else player("Testeur")
        else:
            body = match(int(self.path.rsplit("-", 1)[1]))
        self.send_response(415 if not strict else 200 if body else 404)
        self.end_headers()
        self.wfile.write(json.dumps(body or {}).encode())

    def log_message(self, *a):
        pass


HTTPServer(("127.0.0.1", int(sys.argv[1])), Web).serve_forever()
