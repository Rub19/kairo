export const REGIONS = ["eu", "us", "kr", "tw"];
export const NAME = /^[\p{L}\p{N}_'-]{2,24}$/u;
const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : 0);

let token = null;

async function bearer(clientId, clientSecret) {
  if (token && token.until > Date.now()) return token.value;
  const auth = btoa(`${clientId}:${clientSecret}`);
  const r = await fetch("https://oauth.battle.net/token", {
    method: "POST",
    headers: { authorization: `Basic ${auth}`, "content-type": "application/x-www-form-urlencoded" },
    body: "grant_type=client_credentials",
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

export async function wowProfile(ask, region, realm, name) {
  const reg = REGIONS.includes(region) ? region : "eu";
  const r = encodeURIComponent(String(realm || "").toLowerCase().trim());
  const n = encodeURIComponent(String(name || "").toLowerCase().trim());
  const host = `https://${reg}.api.blizzard.com`;
  const v = await ask(`${host}/profile/wow/character/${r}/${n}?namespace=profile-${reg}&locale=fr_FR`);
  if (!v?.name) throw new Error("joueur");
  return {
    name: String(v.name),
    realm: String(v.realm?.name || realm),
    region: reg,
    level: num(v.level),
    itemLevel: num(v.equipped_item_level),
    faction: String(v.faction?.name || ""),
    race: String(v.race?.name || ""),
    class: String(v.character_class?.name || ""),
    spec: String(v.active_spec?.name || ""),
    guild: String(v.guild?.name || ""),
    achievementPoints: num(v.achievement_points),
  };
}

export async function bnetRelay(clientId, clientSecret, game, region, realm, name) {
  if (game !== "wow") throw new Error("inconnu");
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
  return wowProfile(ask, region, realm, name);
}
