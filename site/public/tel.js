const $ = (id) => document.getElementById(id);
const id = location.hash.slice(1);
const TIME = 12;
let ws, wait = 1000, phase = "", sound, timer, beat, lock;

const words = {
  fin: ["Téléphone relié", "Lance une recherche de partie sur ton PC. Garde cette page ouverte."],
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

function show(p, at) {
  phase = p;
  clearInterval(timer);
  const [title, text] = words[p] || words.fin;
  $("titre").textContent = title;
  $("texte").textContent = text;
  document.body.className = p;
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
  $("texte").textContent = "Dans Kairo, ouvre League puis Téléphone, et scanne le code affiché.";
  $("go").hidden = true;
}
