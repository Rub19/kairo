export const ID = /^[0-9a-f]{32}$/;
const PHASES = ["attente", "trouvee", "acceptee", "fin"];
const LIFE = 3600000;
const FOUND = 15000;
const MAX = 4;

export class Salon {
  constructor(ctx) {
    this.ctx = ctx;
  }

  async fetch(req) {
    const way = new URL(req.url).pathname;
    if (way === "/ws") return this.join();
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
    return new Response(null, { status: 101, webSocket: theirs });
  }

  async state() {
    const now = (await this.ctx.storage.get("etat")) || { phase: "fin", at: 0 };
    return now.phase === "trouvee" && Date.now() - now.at > FOUND ? { phase: "attente", at: now.at } : now;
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
  const way = /^\/api\/tel\/(ws|etat|reponse)$/.exec(url.pathname)?.[1];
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
  return room.fetch(new Request("https://salon/reponse"));
}
