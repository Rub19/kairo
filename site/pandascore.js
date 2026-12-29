export const GAMES = ["lol", "csgo", "valorant", "dota2", "rl"];

export function mapMatch(m) {
  const teams = (Array.isArray(m?.opponents) ? m.opponents : []).map((o) => ({
    name: String(o?.opponent?.name || ""),
    acronym: String(o?.opponent?.acronym || ""),
    image: String(o?.opponent?.image_url || ""),
  }));
  return {
    id: Number(m?.id || 0),
    name: String(m?.name || ""),
    game: String(m?.videogame?.slug || ""),
    league: String(m?.league?.name || ""),
    leagueImage: String(m?.league?.image_url || ""),
    serie: String(m?.serie?.full_name || ""),
    at: String(m?.begin_at || m?.scheduled_at || ""),
    status: String(m?.status || ""),
    bo: Number(m?.number_of_games || 0),
    teams,
    results: (Array.isArray(m?.results) ? m.results : []).map((r) => Number(r?.score || 0)),
    winner: String(m?.winner?.name || ""),
  };
}

export async function esportGlobal(ask, game) {
  const slug = GAMES.includes(game) ? game : "";
  const base = slug ? `https://api.pandascore.co/${slug}/matches/` : "https://api.pandascore.co/matches/";
  const [next, past] = await Promise.all([
    ask(`${base}upcoming?per_page=15`),
    ask(`${base}past?per_page=15`).catch(() => []),
  ]);
  return {
    game: slug || "all",
    next: Array.isArray(next) ? next.map(mapMatch) : [],
    past: Array.isArray(past) ? past.map(mapMatch) : [],
  };
}
