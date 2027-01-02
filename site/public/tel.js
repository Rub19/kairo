const $ = (id) => document.getElementById(id);
const id = location.hash.slice(1);
const TIME = 12;
let ws, wait = 1000, phase = "", sound, timer, beat, lock, valo = null, last = {};

const words = {
  fin: ["Téléphone relié", "Lance une partie sur ton PC et garde cette page ouverte. League et TFT : tu acceptes ici. VALORANT : ta partie s'affiche ici."],
  attente: ["Recherche en cours", "Ton téléphone sonnera quand une partie sera trouvée."],
  trouvee: ["Partie trouvée !", ""],
  envoye: ["Accepté", "Ton PC accepte la partie."],
  acceptee: ["C'est parti", "La sélection des champions commence sur ton PC."],
};

const ring = () => {
  navigator.vibrate?.([300, 150, 300]);
  if (!sound) return;
  for (const [i, f] of [660, 880].entries()) {
    const o = sound.createOscillator(), g = sound.createGain(), t = sound.currentTime + i * 0.22;
    o.frequency.value = f;
    g.gain.setValueAtTime(0.3, t);
    g.gain.exponentialRampToValueAtTime(0.001, t + 0.2);
    o.connect(g).connect(sound.destination);
    o.start(t);
    o.stop(t + 0.2);
  }
};

const el = (tag, name, text) => {
  const e = document.createElement(tag);
  if (name) e.className = name;
  if (text) e.textContent = text;
  return e;
};

const image = (src, name, size) => {
  const e = el("img", name);
  e.alt = "";
  e.width = e.height = size;
  if (src) e.src = src;
  else e.style.visibility = "hidden";
  return e;
};

function player(r) {
  const row = el("li", r.me ? "moi" : "");
  const who = el("div", "qui"), name = el("b", "", r.name || "…");
  if (r.tag) name.append(el("i", "", `#${r.tag}`));
  who.append(name, el("span", "", [r.agent, r.level].filter(Boolean).join(", ")));
  const rank = el("b", "rang", r.rank || "…");
  rank.style.color = r.color;
  const known = (v) => v && v !== "–";
  const more = el("p", "plus"), stats = [known(r.wr) && `${r.wr} de victoires`, known(r.kd) && `K/D ${r.kd}`, known(r.hs) && `${r.hs} à la tête`].filter(Boolean).join(", ");
  if (r.party) {
    const mark = el("em", "", r.party);
    mark.style.color = r.tint;
    more.append(mark);
  }
  if (stats) more.append(el("span", "", stats));
  const face = image(r.face, r.locked ? "agent" : "agent choix", 46);
  row.append(face, who, rank, image(r.icon, "", 30));
  if (more.hasChildNodes()) row.append(more);
  return row;
}

function draw() {
  const box = $("partie");
  const on = !!valo && phase !== "trouvee" && phase !== "envoye";
  box.hidden = !on;
  document.body.classList.toggle("valo", on);
  if (!on) return box.replaceChildren();
  const head = el("header");
  if (valo.splash) head.style.backgroundImage = `linear-gradient(rgb(13 12 16 / .55), rgb(13 12 16 / .9)), url("${valo.splash}")`;
  head.append(el("span", "", [valo.phase, valo.queue].filter(Boolean).join(", ")), el("h2", "", valo.map));
  if (valo.ours && valo.theirs) {
    const score = el("p", "score");
    score.append(el("b", "", valo.ours), " – ", el("b", "", valo.theirs));
    head.append(score);
  }
  if (valo.side) head.append(el("p", `cote c${valo.tone}`, valo.side));
  const teams = valo.teams.map((t) => {
    const part = el("section", t.mine ? "equipe mienne" : "equipe"), top = el("h3", "", t.title), rows = el("ul");
    if (t.avg) top.append(el("span", "", `Rang moyen : ${t.avg}`));
    rows.append(...t.rows.map(player));
    part.append(top, rows);
    return part;
  });
  box.replaceChildren(head, ...teams);
}

function play(next) {
  const now = Date.now();
  const fresh = next && (last.map !== next.map || last.pre !== next.pre || (last.gone && now - last.gone > 120000));
  if (next) last = { map: next.map, pre: next.pre };
  else last.gone ||= now;
  valo = next;
  draw();
  if (fresh) ring();
}

function show(p, at) {
  phase = p;
  clearInterval(timer);
  const [title, text] = words[p] || words.fin;
  $("titre").textContent = title;
  $("texte").textContent = text;
  document.body.className = p;
  draw();
  const found = p === "trouvee";
  $("go").hidden = !found && !!sound;
  $("go").disabled = false;
  $("go").textContent = found ? "Accepter" : "Activer le son";
  $("reste").hidden = !found;
  if (!found) return;
  const end = Date.now() + TIME * 1000 - Math.max(0, Math.min(TIME * 1000, Date.now() - at));
  const tick = () => {
    const left = Math.ceil((end - Date.now()) / 1000);
    if (left <= 0) return show("attente");
    $("reste").textContent = `${left} s`;
    if (left % 2 === 0) ring();
  };
  ring();
  tick();
  timer = setInterval(tick, 1000);
}

function lost() {
  clearInterval(beat);
  clearInterval(timer);
  document.body.className = "";
  $("partie").hidden = true;
  $("titre").textContent = "Connexion perdue";
  $("texte").textContent = "Nouvel essai…";
  $("go").hidden = true;
  $("reste").hidden = true;
  setTimeout(join, wait);
  wait = Math.min(wait * 2, 15000);
}

function join() {
  ws = new WebSocket(`${location.origin.replace(/^http/, "ws")}/api/tel/ws?id=${id}`);
  ws.onopen = () => {
    wait = 1000;
    clearInterval(beat);
    beat = setInterval(() => ws.readyState === 1 && ws.send("ping"), 30000);
  };
  ws.onmessage = (e) => {
    if (e.data === "pong") return;
    const v = JSON.parse(e.data);
    if ("valo" in v) return play(v.valo);
    show(v.phase, v.at || Date.now());
  };
  ws.onclose = lost;
}

const awake = async () => {
  try { lock = await navigator.wakeLock?.request("screen"); } catch {}
};

$("go").onclick = () => {
  if (!sound) {
    const A = window.AudioContext || window.webkitAudioContext;
    sound = A && new A();
  }
  sound?.resume();
  awake();
  if (phase !== "trouvee") return show(phase || "fin");
  $("go").disabled = true;
  ws.send("accepter");
};
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && sound) awake();
});

if (/^[0-9a-f]{32}$/.test(id)) join();
else {
  $("titre").textContent = "Code manquant";
  $("texte").textContent = "Dans Kairo, ouvre League ou VALORANT, puis Téléphone, et scanne le code affiché.";
  $("go").hidden = true;
}
