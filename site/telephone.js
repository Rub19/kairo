export const ID = /^[0-9a-f]{32}$/;
const PHASES = ["attente", "trouvee", "acceptee", "fin"];
const LIFE = 3600000;
const FOUND = 15000;
const MAX = 4;
const STALE = 900000;
const BIG = 16000;
const PICS = "https://media.valorant-api.com/";

const word = (v, n) => (typeof v === "string" ? v.slice(0, n) : "");
const pic = (v) => (typeof v === "string" && v.length < 200 && v.startsWith(PICS) ? v : "");
const color = (v) => (/^#[0-9a-f]{6}$/.test(v) ? v : "");
const list = (v, n) => (Array.isArray(v) ? v.slice(0, n) : []).filter((x) => x && typeof x === "object");

export function clean(v) {
  if (!v || typeof v !== "object" || Array.isArray(v) || !word(v.map, 40)) return null;
  return {
    pre: v.pre === true, phase: word(v.phase, 40), map: word(v.map, 40), splash: pic(v.splash), queue: word(v.queue, 40),
    ours: word(v.ours, 3), theirs: word(v.theirs, 3), side: word(v.side, 60), tone: [1, 2].includes(v.tone) ? v.tone : 0,
    teams: list(v.teams, 14).map((t) => ({
      title: word(t.title, 40), mine: t.mine === true, avg: word(t.avg, 30), icon: pic(t.icon),
      rows: list(t.rows, 14).map((r) => ({
        me: r.me === true, name: word(r.name, 24), tag: word(r.tag, 8), agent: word(r.agent, 30), face: pic(r.face), locked: r.locked === true,
        level: word(r.level, 24), rank: word(r.rank, 40), icon: pic(r.icon), color: color(r.color), wr: word(r.wr, 8), games: word(r.games, 20),
        kd: word(r.kd, 8), hs: word(r.hs, 8), party: word(r.party, 30), tint: color(r.tint),
      })),
    })),
  };
}

export class Salon {
  constructor(ctx) {
    this.ctx = ctx;
  }

  async fetch(req) {
    const way = new URL(req.url).pathname;
    if (way === "/ws") return this.join();
    if (way === "/valo") return this.play(await req.json());
    if (way === "/etat") return this.say((await req.json()).phase);
    const at = (await this.ctx.storage.get("oui")) || 0;
    return Response.json({ accepte: Date.now() - at < FOUND });
  }

  async join() {
    const live = this.ctx.getWebSockets();
    if (live.length >= MAX) live[0].close(1000, "remplace");
    const [theirs, ours] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(ours);
    this.ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
    ours.send(JSON.stringify(await this.state()));
    ours.send(JSON.stringify({ valo: await this.game() }));
    return new Response(null, { status: 101, webSocket: theirs });
  }

  async state() {
    const now = (await this.ctx.storage.get("etat")) || { phase: "fin", at: 0 };
    return now.phase === "trouvee" && Date.now() - now.at > FOUND ? { phase: "attente", at: now.at } : now;
  }

  async game() {
    const kept = await this.ctx.storage.get("valo");
    return kept && Date.now() - kept.at < STALE ? kept.game : null;
  }

  async play(valo) {
    if (valo) await this.ctx.storage.put("valo", { game: valo, at: Date.now() });
    else await this.ctx.storage.delete("valo");
    await this.ctx.storage.setAlarm(Date.now() + LIFE);
    for (const ws of this.ctx.getWebSockets()) ws.send(JSON.stringify({ valo }));
    return Response.json({ ok: true });
  }

  async say(phase) {
    const now = { phase, at: Date.now() };
    await this.ctx.storage.put("etat", now);
    if (phase !== "acceptee") await this.ctx.storage.delete("oui");
    await this.ctx.storage.setAlarm(Date.now() + LIFE);
    for (const ws of this.ctx.getWebSockets()) ws.send(JSON.stringify(now));
    return Response.json({ ok: true, telephones: this.ctx.getWebSockets().length });
  }

  async webSocketMessage(ws, text) {
    if (text !== "accepter") return;
    const { phase } = await this.state();
    if (phase === "trouvee") await this.ctx.storage.put("oui", Date.now());
    ws.send(JSON.stringify({ phase: phase === "trouvee" ? "envoye" : phase }));
  }

  webSocketClose(ws) {
    try { ws.close(); } catch {}
  }

  async alarm() {
    for (const ws of this.ctx.getWebSockets()) ws.close(1000, "fini");
    await this.ctx.storage.deleteAll();
  }
}

const no = (erreur, status) => Response.json({ erreur }, { status, headers: { "cache-control": "no-store" } });

export async function telephone(req, env) {
  const url = new URL(req.url);
  const way = /^\/api\/tel\/(ws|etat|reponse|valo)$/.exec(url.pathname)?.[1];
  if (!way) return null;
  const id = url.searchParams.get("id") || "";
  if (!ID.test(id)) return no("Demande invalide", 400);
  if (!env.SALONS) return no("Pas encore ouvert", 501);
  if (env.LIMIT && !(await env.LIMIT.limit({ key: `tel:${way}:${id}` })).success) return no("Trop de demandes", 429);
  const room = env.SALONS.get(env.SALONS.idFromName(id));
  if (way === "ws") {
    if (req.headers.get("upgrade") !== "websocket") return no("Demande invalide", 426);
    if (req.headers.get("origin") !== url.origin) return no("Refusé", 403);
    return room.fetch(new Request("https://salon/ws", { headers: { upgrade: "websocket" } }));
  }
  if (way === "etat") {
    if (req.method !== "POST") return no("Demande invalide", 405);
    const raw = await req.text();
    let phase;
    try { phase = raw.length < 100 && JSON.parse(raw).phase; } catch {}
    if (!PHASES.includes(phase)) return no("Demande invalide", 400);
    return room.fetch(new Request("https://salon/etat", { method: "POST", body: JSON.stringify({ phase }) }));
  }
  if (way === "valo") {
    if (req.method !== "POST") return no("Demande invalide", 405);
    const raw = await req.text();
    let game;
    try { game = raw.length < BIG ? JSON.parse(raw) : undefined; } catch {}
    const valo = game === null ? null : clean(game);
    if (game !== null && !valo) return no("Demande invalide", 400);
    return room.fetch(new Request("https://salon/valo", { method: "POST", body: JSON.stringify(valo) }));
  }
  return room.fetch(new Request("https://salon/reponse"));
}
