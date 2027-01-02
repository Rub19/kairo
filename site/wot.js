const HOSTS = { eu: "eu", na: "com", asia: "asia" };
export const REGIONS = Object.keys(HOSTS);
export const NAME = /^[\p{L}\p{N}_]{3,24}$/u;
const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : 0);

export async function wot(ask, name, region) {
  const host = `https://api.worldoftanks.${HOSTS[region] || "eu"}/wot/`;
  const list = await ask(host + "account/list/", { search: name, type: "exact", limit: "1" });
  const me = list?.data?.[0];
  const id = String(me?.account_id || "");
  if (!/^\d{1,20}$/.test(id)) throw new Error("joueur");
  const [info, tanks] = await Promise.all([
    ask(host + "account/info/", { account_id: id }),
    ask(host + "account/tanks/", { account_id: id }).catch(() => null),
  ]);
  const p = info?.data?.[id];
  if (!p) throw new Error("joueur");
  const all = p.statistics?.all || {};
  const garage = tanks?.data?.[id] || [];
  const best = garage
    .slice()
    .sort((a, b) => num(b.statistics?.battles) - num(a.statistics?.battles))
    .slice(0, 100);
  const ids = best.map((t) => t.tank_id).filter((x) => /^\d+$/.test(String(x)));
  const enc = ids.length ? await ask(host + "encyclopedia/vehicles/", { tank_id: ids.join(","), fields: "name,tier,type,nation" }).catch(() => null) : null;
  const meta = enc?.data || {};
  const types = {};
  for (const t of best) {
    const k = String(meta[String(t.tank_id)]?.type || "");
    if (!k) continue;
    const x = (types[k] ||= { battles: 0, wins: 0, tanks: 0 });
    x.battles += num(t.statistics?.battles);
    x.wins += num(t.statistics?.wins);
    x.tanks += 1;
  }
  return {
    id,
    name: String(p.nickname || me.nickname || name),
    region: HOSTS[region] ? region : "eu",
    rating: num(p.global_rating),
    last: num(p.last_battle_time),
    battles: num(all.battles),
    wins: num(all.wins),
    frags: num(all.frags),
    damage: num(all.damage_dealt),
    survived: num(all.survived_battles),
    xp: num(all.battle_avg_xp),
    maxXp: num(all.max_xp),
    maxFrags: num(all.max_frags),
    maxDamage: num(all.max_damage),
    hits: num(all.hits_percents),
    owned: garage.length,
    aces: garage.filter((t) => num(t.mark_of_mastery) === 4).length,
    types,
    tanks: best.slice(0, 12).map((t) => {
      const m = meta[String(t.tank_id)] || {};
      return {
        id: num(t.tank_id),
        name: String(m.name || `#${t.tank_id}`),
        tier: num(m.tier),
        type: String(m.type || ""),
        nation: String(m.nation || ""),
        battles: num(t.statistics?.battles),
        wins: num(t.statistics?.wins),
        mark: num(t.mark_of_mastery),
      };
    }),
  };
}
