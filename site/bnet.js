export const REGIONS = ["eu", "us", "kr", "tw"];
export const GAMES = ["wow", "sc2", "d3", "hs"];
export const NAME = /^[\p{L}\p{N}_'#\-:]{2,40}$/u;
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

export async function wowProfile(ask, region, realm, name, lang) {
  const reg = REGIONS.includes(region) ? region : "eu";
  const r = encodeURIComponent(String(realm || "").toLowerCase().trim());
  const n = encodeURIComponent(String(name || "").toLowerCase().trim());
  const host = `https://${reg}.api.blizzard.com`;
  const page = (path) => ask(`${host}/profile/wow/character/${r}/${n}${path}?namespace=profile-${reg}&locale=${lang === "en" ? "en_US" : "fr_FR"}`);
  const v = await page("");
  if (!v?.name) throw new Error("joueur");
  const [keys, raids, gear] = await Promise.all(["/mythic-keystone-profile", "/encounters/raids", "/equipment"].map((p) => page(p).catch(() => null)));
  const last = (x) => (Array.isArray(x) && x.length ? x[x.length - 1] : null);
  const raid = last(last(raids?.expansions)?.instances);
  return {
    game: "wow",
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
    mythic: Math.round(num(keys?.current_mythic_rating?.rating)),
    runs: (keys?.current_period?.best_runs || []).slice(0, 8).map((x) => ({
      name: String(x?.dungeon?.name || ""),
      level: num(x?.keystone_level),
      seconds: Math.round(num(x?.duration) / 1000),
      timed: Boolean(x?.is_completed_within_time),
    })),
    raid: raid ? { name: String(raid.instance?.name || ""), modes: (raid.modes || []).slice(0, 5).map((m) => ({ name: String(m?.difficulty?.name || ""), done: num(m?.progress?.completed_count), total: num(m?.progress?.total_count) })) } : null,
    gear: (gear?.equipped_items || []).slice(0, 20).map((i) => ({ slot: String(i?.slot?.name || ""), name: String(i?.name || ""), level: num(i?.level?.value) })),
  };
}

export async function sc2Profile(ask, region, realm, profileId) {
  const reg = REGIONS.includes(region) ? region : "eu";
  const regId = { us: 1, eu: 2, kr: 3, tw: 3 }[reg] || 2;
  const host = `https://${reg}.api.blizzard.com`;
  const v = await ask(`${host}/sc2/profile/${regId}/${encodeURIComponent(realm)}/${encodeURIComponent(profileId)}?locale=fr_FR`);
  const s = v?.summary;
  if (!s?.displayName) throw new Error("joueur");
  const total = num(s.totalSwarmGames) + num(s.totalProtossGames) + num(s.totalTerranGames) + num(s.totalZergGames);
  return {
    game: "sc2",
    name: String(s.displayName),
    region: reg,
    realm: String(realm),
    id: String(profileId),
    careerGames: num(v?.career?.totalCareerGames || total),
    bestSolo: String(v?.career?.best1v1Finish?.leagueName || ""),
    bestTeam: String(v?.career?.bestTeamFinish?.leagueName || ""),
    terranWins: num(v?.career?.terranWins),
    zergWins: num(v?.career?.zergWins),
    protossWins: num(v?.career?.protossWins),
    seasonGames: num(v?.career?.seasonTotalGames),
    achievementPoints: num(v?.swarmLevels?.level),
  };
}

export async function d3Profile(ask, region, battletag) {
  const reg = REGIONS.includes(region) ? region : "eu";
  const tag = encodeURIComponent(String(battletag || "").replace("#", "-").trim());
  const host = `https://${reg}.api.blizzard.com`;
  const v = await ask(`${host}/d3/profile/${tag}/?locale=fr_FR`);
  if (!v?.battleTag) throw new Error("joueur");
  const heroes = Array.isArray(v.heroes) ? v.heroes.slice(0, 6).map((h) => ({
    name: String(h.name || ""),
    class: String(h.class || ""),
    level: num(h.level),
    paragon: num(h.paragonLevel),
    hardcore: Boolean(h.hardcore),
    seasonal: Boolean(h.seasonal),
  })) : [];
  return {
    game: "d3",
    name: String(v.battleTag),
    region: reg,
    guild: String(v.guildName || ""),
    paragon: num(v.paragonLevel),
    paragonHardcore: num(v.paragonLevelHardcore),
    paragonSeason: num(v.paragonLevelSeason),
    monstersKilled: num(v.kills?.monsters),
    elitesKilled: num(v.kills?.elites),
    heroes,
  };
}

export async function hsCards(ask, region, query) {
  const reg = REGIONS.includes(region) ? region : "eu";
  const host = `https://${reg}.api.blizzard.com`;
  const v = await ask(`${host}/hearthstone/cards?locale=fr_FR&textFilter=${encodeURIComponent(query)}&pageSize=8`);
  const list = Array.isArray(v?.cards) ? v.cards : [];
  if (!list.length) throw new Error("joueur");
  const clean = (s) => String(s || "").replace(/<[^>]+>/g, "").trim();
  return {
    game: "hs",
    name: query,
    region: reg,
    count: num(v.cardCount),
    cards: list.slice(0, 8).map((c) => ({
      name: String(c.name || ""),
      cost: num(c.manaCost),
      attack: c.attack !== undefined ? num(c.attack) : null,
      health: c.health !== undefined ? num(c.health) : null,
      text: clean(c.text),
      image: String(c.image || ""),
    })),
  };
}

export async function bnetRelay(clientId, clientSecret, game, region, realm, name, lang) {
  if (!GAMES.includes(game)) throw new Error("inconnu");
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
  if (game === "sc2") return sc2Profile(ask, region, realm, name);
  if (game === "d3") return d3Profile(ask, region, name);
  if (game === "hs") return hsCards(ask, region, name);
  return wowProfile(ask, region, realm, name, lang);
}
