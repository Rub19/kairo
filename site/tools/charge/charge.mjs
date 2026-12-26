const base = process.argv[2] || "http://127.0.0.1:8799";
if (!/^http:\/\/(127\.0\.0\.1|localhost):\d+$/.test(base)) throw new Error("Seulement sur ce PC");
const people = +process.argv[3] || 1000;
const get = (p, o) => fetch(base + p, o);
const state = async (t = "page") => (await get("/essai/etat?type=" + t)).json();
const pct = (l, p) => Math.round(l[Math.min(l.length - 1, Math.floor(l.length * p))]);

async function wave(name, path, make = () => undefined) {
  const before = (await state()).sources;
  const [times, codes] = [[], {}];
  const start = performance.now();
  await Promise.all(Array.from({ length: people }, async (_, i) => {
    const t = performance.now();
    let code = "coupe";
    try {
      const r = await get(typeof path === "function" ? path(i) : path, make(i));
      await r.arrayBuffer();
      code = r.status;
    } catch {}
    times.push(performance.now() - t);
    codes[code] = (codes[code] || 0) + 1;
  }));
  times.sort((a, b) => a - b);
  console.log(JSON.stringify({ essai: name, codes, sources: (await state()).sources - before, ms_milieu: pct(times, 0.5), ms_95: pct(times, 0.95), duree: Math.round(performance.now() - start) }));
  return codes;
}

await get("/api/league?name=lck");
await wave("tout le monde demande la même chose, sans cache", "/api/meta");
await wave("la même chose, avec le cache", "/api/meta");
await wave("adresses piégées avec un mot en trop", (i) => "/api/meta?x=" + i);
const first = new AbortController();
const gone = get("/api/esport", { signal: first.signal }).catch(() => {});
setTimeout(() => first.abort(), 60);
await new Promise((r) => setTimeout(r, 30));
await wave("le premier visiteur ferme la page", "/api/esport");
await gone;
await wave("page d'accueil", "/");
const n = (await state()).compteurs;
await wave("mille visites comptées", "/api/vu", () => ({ method: "POST", body: '{"p":"accueil"}', headers: { origin: base } }));
await new Promise((r) => setTimeout(r, 2500));
console.log(JSON.stringify({ visites_notees: (await state()).compteurs - n, attendues: people }));
