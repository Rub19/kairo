const PARAMS = ["court", "end", "game", "id", "ids", "mode", "name", "part", "plat", "rank", "realm", "region", "role", "span", "start", "tag", "with"];
const KEPT = 1800;
const SPARE = 86400;
const STEP = 30;
const WAIT = 28000;
const MADE = "x-kairo-fait";
const running = new Map();

export function keyOf(url) {
  const clean = new URL(url.origin + url.pathname);
  for (const k of PARAMS) if (url.searchParams.has(k)) clean.searchParams.set(k, url.searchParams.get(k));
  return new Request(clean.toString());
}

export const life = (ttl, personal) => (personal ? Math.max(KEPT, ttl) : ttl + SPARE);

export function state(made, ttl, now = Date.now()) {
  const age = Math.max(0, (now - made) / 1000);
  return age < ttl ? "fraiche" : age < ttl * 2 ? "proche" : "ancienne";
}

const out = (text, status, max, kind) => new Response(text, { status, headers: { "content-type": "application/json", "cache-control": max ? `public, max-age=${max}` : "no-store", "x-kairo-cache": kind } });

function shared(id, make, ctx) {
  let job = running.get(id);
  if (!job) {
    job = make().finally(() => running.delete(id));
    running.set(id, job);
    ctx.waitUntil(job.catch(() => {}));
  }
  return job;
}

const patient = (job) => {
  let timer;
  const late = new Promise((_, no) => (timer = setTimeout(() => no(new Error("attente")), WAIT)));
  return Promise.race([job, late]).finally(() => clearTimeout(timer));
};

export async function reserve({ url, ctx, ttl, personal, allow, make, refuse }) {
  const key = keyOf(url);
  const store = caches.default;
  const old = await store.match(key);
  const made = Number(old?.headers.get(MADE));
  if (old && old.status !== 200) return out(await old.text(), Number(old.headers.get("x-kairo-statut")) || 404, 0, "refus");
  const age = old && state(made, ttl);
  const spare = old && (await old.text());
  if (age === "fraiche") return out(spare, 200, Math.max(1, Math.ceil(ttl - (Date.now() - made) / 1000)), age);
  const keep = (text, status, max, extra) => store.put(key, new Response(text, { status, headers: { "content-type": "application/json", "cache-control": `public, max-age=${max}`, ...extra } }));
  const work = async () => {
    const text = JSON.stringify(await make());
    ctx.waitUntil(keep(text, 200, life(ttl, personal), { [MADE]: String(Date.now()) }));
    return text;
  };
  if (!running.has(key.url) && !(await allow())) return spare ? out(spare, 200, STEP, "secours") : refuse({ status: 429 });
  const job = shared(key.url, work, ctx);
  if (age === "proche") return out(spare, 200, STEP, age);
  try {
    return out(await patient(job), 200, ttl, "neuve");
  } catch (e) {
    if (spare && e.status !== 404 && e.status !== 403) return out(spare, 200, STEP, "secours");
    const r = refuse(e);
    if (r.status === 404) ctx.waitUntil(keep(await r.clone().text(), 404, 60, { "x-kairo-statut": "404" }));
    return r;
  }
}
