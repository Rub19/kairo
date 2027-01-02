export const MODES = ["osu", "taiko", "fruits", "mania"];
export const NAME = /^[\p{L}\p{N}_\[\] -]{2,32}$/u;
const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : 0);

let token = null;

async function bearer(clientId, clientSecret) {
  if (token && token.until > Date.now()) return token.value;
  const r = await fetch("https://osu.ppy.sh/oauth/token", {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json" },
    body: JSON.stringify({ client_id: clientId, client_secret: clientSecret, grant_type: "client_credentials", scope: "public" }),
  });
  if (!r.ok) throw new Error(r.status === 401 ? "auth" : "amont");
  const v = await r.json();
  if (!v?.access_token) throw new Error("auth");
  token = { value: v.access_token, until: Date.now() + Math.max(60, num(v.expires_in) - 120) * 1000 };
  return token.value;
}

export function resetToken() {
  token = null;
}

export async function osu(ask, name, mode) {
  const m = MODES.includes(mode) ? mode : "osu";
  const u = await ask(`https://osu.ppy.sh/api/v2/users/${encodeURIComponent(name)}/${m}?key=username`);
  const id = String(u?.id || "");
  if (!/^\d{1,16}$/.test(id)) throw new Error("joueur");
  const [best, recent] = await Promise.all([
    ask(`https://osu.ppy.sh/api/v2/users/${id}/scores/best?mode=${m}&limit=10`).catch(() => []),
    ask(`https://osu.ppy.sh/api/v2/users/${id}/scores/recent?mode=${m}&include_fails=0&limit=8`).catch(() => []),
  ]);
  const s = u.statistics || {};
  const g = s.grade_counts || {};
  const past = Array.isArray(u.rank_history?.data) ? u.rank_history.data.map(num).filter((x) => x > 0) : [];
  const mapScore = (x) => ({
    title: String(x?.beatmapset?.title || ""),
    artist: String(x?.beatmapset?.artist || ""),
    version: String(x?.beatmap?.version || ""),
    stars: num(x?.beatmap?.difficulty_rating),
    pp: num(x?.pp),
    acc: num(x?.accuracy) * 100,
    rank: String(x?.rank || ""),
    mods: Array.isArray(x?.mods) ? x.mods.map(String) : [],
    combo: num(x?.max_combo),
    at: String(x?.created_at || ""),
  });
  return {
    id,
    name: String(u.username || name),
    country: String(u.country_code || ""),
    avatar: String(u.avatar_url || ""),
    mode: m,
    pp: num(s.pp),
    rank: num(s.global_rank),
    countryRank: num(s.country_rank),
    accuracy: num(s.hit_accuracy),
    playCount: num(s.play_count),
    playTime: num(s.play_time),
    level: num(s.level?.current),
    combo: num(s.maximum_combo),
    bestRank: num(u.rank_highest?.rank),
    rankBefore: past.length ? past[0] : 0,
    grades: { ss: num(g.ss) + num(g.ssh), s: num(g.s) + num(g.sh), a: num(g.a) },
    best: Array.isArray(best) ? best.map(mapScore) : [],
    recent: Array.isArray(recent) ? recent.map(mapScore) : [],
  };
}

export async function osuRelay(clientId, clientSecret, name, mode) {
  const tok = await bearer(clientId, clientSecret);
  const ask = async (url) => {
    const r = await fetch(url, { headers: { authorization: `Bearer ${tok}`, accept: "application/json" } });
    if (r.status === 404) throw new Error("joueur");
    if (r.status === 401) {
      resetToken();
      throw new Error("auth");
    }
    if (r.status === 429) throw new Error("limite");
    if (!r.ok) throw new Error("amont");
    return r.json();
  };
  return osu(ask, name, mode);
}
