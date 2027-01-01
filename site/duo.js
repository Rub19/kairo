export const LIFE = 30 * 60000;
const REPORTS = 3;
const KEY = /^[0-9a-f]{32}$/;
const RIOT = /^[\p{L}\p{N} ._-]{3,16}$/u;
const TAG = /^[\p{L}\p{N}]{2,5}$/u;
export const CHOICES = {
  jeu: ["lol", "valo", "tft"],
  region: ["euw", "eune", "na", "kr", "br", "lan", "las", "oce", "tr", "jp", "sea", "me", "eu", "ap", "latam"],
  rang: ["", "fer", "bronze", "argent", "or", "platine", "emeraude", "diamant", "ascendant", "maitre", "immortel", "grandmaitre", "challenger", "radiant"],
  role: ["tous", "top", "jungle", "mid", "adc", "support", "duelliste", "initiateur", "controleur", "sentinelle"],
  cherche: ["tous", "top", "jungle", "mid", "adc", "support", "duelliste", "initiateur", "controleur", "sentinelle"],
  but: ["monter", "detente", "apprendre"],
  micro: [0, 1],
  langue: ["fr", "en", "es", "de", "it", "pt", "pl", "tr"],
};
const FIELDS = ["nom", "tag", ...Object.keys(CHOICES)];

export function read(b) {
  if (!b || typeof b !== "object" || !KEY.test(b.cle) || !RIOT.test(b.nom) || !TAG.test(b.tag)) return null;
  if (Object.entries(CHOICES).some(([k, l]) => !l.includes(b[k]))) return null;
  return FIELDS.map((k) => b[k]);
}

const hash = async (s) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)))].map((x) => x.toString(16).padStart(2, "0")).join("");
const send = (v, status = 200) => Response.json(v, { status, headers: { "cache-control": "no-store" } });
const no = (erreur, status) => send({ erreur }, status);

export async function duo(req, env, now = Date.now()) {
  const url = new URL(req.url);
  const way = /^\/api\/duo(\/retirer|\/signaler)?$/.exec(url.pathname);
  if (!way) return null;
  if (!env.STATS) return no("Pas encore ouvert", 501);
  const ip = req.headers.get("cf-connecting-ip") || "";
  if (env.LIMIT && !(await env.LIMIT.limit({ key: "duo:" + ip })).success) return no("Trop de demandes", 429);
  const db = env.STATS;
  if (req.method === "GET" && !way[1]) {
    const jeu = url.searchParams.get("game"), region = url.searchParams.get("region");
    if (!CHOICES.jeu.includes(jeu) || !CHOICES.region.includes(region)) return no("Demande invalide", 400);
    const { results } = await db.prepare(`SELECT id, ${FIELDS.join(", ")}, cree FROM annonces WHERE jeu = ?1 AND region = ?2 AND cree > ?3 AND signale < ?4 ORDER BY cree DESC LIMIT 60`).bind(jeu, region, now - LIFE, REPORTS).all();
    return send({ annonces: results.map(({ cree, ...x }) => ({ ...x, depuis: Math.round((now - cree) / 1000) })) });
  }
  if (req.method !== "POST" || !(req.headers.get("user-agent") || "").startsWith("Kairo")) return no("Refusé", 403);
  const raw = await req.text();
  let b = null;
  try { b = raw.length < 600 ? JSON.parse(raw) : null; } catch {}
  if (way[1] === "/signaler") {
    if (!KEY.test(b?.id)) return no("Demande invalide", 400);
    const added = await db.prepare("INSERT OR IGNORE INTO signalements (annonce, par, cree) SELECT id, ?2, ?3 FROM annonces WHERE id = ?1").bind(b.id, await hash(b.id + ip), now).run();
    if (added.meta.changes) await db.prepare("UPDATE annonces SET signale = signale + 1 WHERE id = ?1").bind(b.id).run();
    return send({ ok: true });
  }
  if (way[1] === "/retirer") {
    if (!KEY.test(b?.cle)) return no("Demande invalide", 400);
    await db.prepare("DELETE FROM annonces WHERE cle = ?1").bind(await hash(b.cle)).run();
    return send({ ok: true });
  }
  const row = read(b);
  if (!row) return no("Demande invalide", 400);
  const owner = await hash(b.cle);
  const banned = await db.prepare("SELECT 1 AS x FROM annonces WHERE cle = ?1 AND cree > ?2 AND signale >= ?3").bind(owner, now - LIFE, REPORTS).first();
  if (banned) return no("Annonce retirée après plusieurs signalements", 403);
  const id = crypto.randomUUID().replaceAll("-", "");
  const marks = [...Array(FIELDS.length)].map((_, i) => "?" + (i + 4)).join(", ");
  await db.batch([
    db.prepare("DELETE FROM annonces WHERE cle = ?1 OR cree < ?2").bind(owner, now - LIFE),
    db.prepare("DELETE FROM signalements WHERE cree < ?1").bind(now - LIFE),
    db.prepare(`INSERT INTO annonces (id, cle, cree, ${FIELDS.join(", ")}) VALUES (?1, ?2, ?3, ${marks})`).bind(id, owner, now, ...row),
  ]);
  return send({ id, minutes: LIFE / 60000 });
}
