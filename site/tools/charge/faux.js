import worker from "../../worker.js";

const seen = { sources: 0 };
globalThis.fetch = async (url) => {
  seen.sources++;
  await new Promise((r) => setTimeout(r, 300));
  if (String(url).includes("mcp-api.op.gg")) return Response.json({ result: { content: [{ text: JSON.stringify({ data: { positions: { mid: [{ champion: "AHRI", win: 1 }] }, summoner: { level: 30 } } }) }] } });
  return Response.json({ playerstats: { stats: [] } });
};

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    if (url.pathname === "/essai/etat") {
      const rows = await env.STATS.prepare("SELECT COALESCE(SUM(n), 0) AS n FROM compteurs WHERE type = ?1").bind(url.searchParams.get("type") || "page").first();
      return Response.json({ sources: seen.sources, compteurs: rows.n });
    }
    return worker.fetch(req, env, ctx);
  },
};
