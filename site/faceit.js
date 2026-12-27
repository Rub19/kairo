const HOST = "https://open.faceit.com/data/v4/players";
const ID = /^[0-9a-f-]{36}$/i;
const num = (v) => (Number.isFinite(Number(v)) ? Number(v) : 0);

export async function faceit(ask, steam) {
  const me = await ask(HOST, { game: "cs2", game_player_id: steam });
  const id = me?.player_id || "";
  if (!ID.test(id)) throw new Error("joueur");
  const [all, last] = await Promise.all([ask(`${HOST}/${id}/stats/cs2`).catch(() => null), ask(`${HOST}/${id}/games/cs2/stats`, { limit: "20" }).catch(() => null)]);
  const life = all?.lifetime || {};
  return {
    name: String(me.nickname || ""),
    level: num(me.games?.cs2?.skill_level),
    elo: num(me.games?.cs2?.faceit_elo),
    matches: num(life.Matches),
    wins: num(life["Win Rate %"]),
    kd: num(life["Average K/D Ratio"]),
    heads: num(life["Average Headshots %"]),
    games: (last?.items || []).map(({ stats: s = {} }) => ({ at: num(s["Match Finished At"]), map: String(s.Map || ""), win: s.Result === "1", kills: num(s.Kills), deaths: num(s.Deaths), score: String(s.Score || "") })),
  };
}
