// Themora's window. Talks to the Rust side through Tauri; in a plain browser it
// runs with a stand-in so the design can be checked without Windows.
const T = window.__TAURI__;
const invoke = T ? T.core.invoke : async (cmd, a) => {
  if (cmd === "status") return { applied: null, parts: [], canUndo: false, supported: true, platform: "preview" };
  if (cmd === "apply") { for (const p of [20, 60, 100]) { progress({ text: "Preview", pct: p }); await new Promise(r => setTimeout(r, 250)); } return { done: a.parts, skipped: [], applied: a.id }; }
  if (cmd === "undo") return { done: ["undo"], skipped: [] };
};
const listen = T ? T.event.listen : () => {};

const GROUPS = [["all", "All 50"], ["udaya", "Originals"], ["place", "Places"], ["classic", "Classics"], ["field", "For your work"]];
const GROUP_NAME = { udaya: "Original", place: "Place", classic: "Classic", field: "For your work" };
const PARTS = [
  ["wallpaper", "Wallpaper"], ["mode", "Dark or light mode"], ["accent", "Accent colour"], ["titlebars", "Title bars"],
  ["cursor", "Mouse cursor"], ["lockscreen", "Lock screen"], ["terminal", "Windows Terminal"], ["vscode", "VS Code"],
];
const NAMES = Object.fromEntries(PARTS);

const $ = id => document.getElementById(id);
const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const mix = (a, b, t) => { const x = hex(a), y = hex(b); return "#" + x.map((v, i) => Math.round(v * t + y[i] * (1 - t)).toString(16).padStart(2, "0")).join(""); };
const lum = h => { const [r, g, b] = hex(h); return (0.299 * r + 0.587 * g + 0.114 * b) / 255; };

let themes = [], sel = "udaya", group = "all", query = "", busy = false;
let state = { applied: null, canUndo: false, supported: true };
let on = Object.fromEntries(PARTS.map(([k]) => [k, true]));
let rotate = false;
try { const s = JSON.parse(localStorage.getItem("themora") || "{}"); if (s.on) on = { ...on, ...s.on }; if (s.sel) sel = s.sel; rotate = !!s.rotate; } catch (e) {}
const remember = () => { try { localStorage.setItem("themora", JSON.stringify({ on, sel, rotate })); } catch (e) {} };

function card(t) {
  const b = document.createElement("button");
  b.type = "button"; b.className = "card"; b.setAttribute("role", "option"); b.dataset.id = t.id;
  b.style.background = t.colors.background; b.style.color = t.colors.text; b.style.setProperty("--ring", t.colors.accent);
  b.innerHTML = `<div class="pic" style="background-image:url(data/cards/${t.id}.jpg)"><div class="dots">${[t.colors.accent, t.terminal.red, t.terminal.green, t.terminal.blue].map(c => `<i style="background:${c}"></i>`).join("")}</div></div><div class="lbl"><b></b><span>${t.mode === "light" ? "Light" : "Dark"}</span></div>`;
  b.querySelector("b").textContent = t.name;
  b.onclick = () => { sel = t.id; remember(); render(); };
  return b;
}

function renderGrid() {
  const g = $("grid"); g.textContent = "";
  const q = query.trim().toLowerCase();
  for (const t of themes) {
    if (group !== "all" && t.group !== group) continue;
    if (q && !t.name.toLowerCase().includes(q)) continue;
    const c = card(t);
    c.setAttribute("aria-selected", t.id === sel);
    if (state.applied === t.id) {
      const u = document.createElement("span"); u.className = "use"; u.textContent = "In use";
      u.style.background = t.colors.accent; u.style.color = lum(t.colors.accent) > .6 ? "#111" : "#fff";
      c.querySelector(".pic").appendChild(u);
    }
    g.appendChild(c);
  }
  $("tabs").querySelectorAll("button").forEach(b => b.setAttribute("aria-pressed", b.dataset.g === group));
}

function renderPreview(t) {
  const c = t.colors, r = document.documentElement.style;
  const accent = on.accent ? c.accent : "#0078d4";
  r.setProperty("--a", accent);
  r.setProperty("--on-a", lum(accent) > .6 ? "#111" : "#fff");
  r.setProperty("--chipline", mix(c.accent, "#16161e", .55));
  const p = $("preview"), win = $("pwin");
  const dark = on.mode ? t.mode !== "light" : true;
  const wbg = on.mode ? c.background : "#202020";
  p.style.backgroundImage = on.wallpaper ? `url(data/cards/${t.id}.jpg)` : "linear-gradient(135deg,#1f4e8c,#3a7bd5)";
  $("bg").style.backgroundImage = `url(data/cards/${t.id}.jpg)`;
  win.style.setProperty("--bg", wbg);
  win.style.setProperty("--text", on.mode ? c.text : "#fff");
  win.style.setProperty("--titlebar", on.titlebars ? (on.accent ? mix(c.accent, wbg, .35) : "#0078d4") : (on.mode ? c.surface : "#1c1c1c"));
  win.style.setProperty("--side", on.mode ? mix(c.surface, c.background, .5) : "#202020");
  win.style.setProperty("--sel", mix(accent, wbg, .3));
  win.style.setProperty("--line2", mix(accent, wbg, .35));
  $("files").innerHTML = ["Photos", "Notes", "Music", "Work", "Trips", "Games"].map((n, i) => `<div><i style="background:${i === 1 ? accent : mix(c.muted, wbg, .35)}"></i>${n}</div>`).join("");
  const term = $("pterm"), tt = t.terminal;
  term.style.background = on.terminal ? tt.background : "#0c0c0c";
  term.style.color = on.terminal ? tt.foreground : "#cccccc";
  const cmd = { red: "#c50f1f", green: "#13a10e", yellow: "#c19c00", blue: "#0037da", purple: "#881798", cyan: "#3a96dd" };
  term.querySelectorAll("[data-t]").forEach(e => e.style.color = on.terminal ? tt[e.dataset.t] : cmd[e.dataset.t]);
  const bar = $("pbar");
  bar.style.background = dark ? (on.accent ? mix(c.accent, c.background, .12) + "dd" : "rgba(28,28,28,.85)") : "rgba(243,243,243,.85)";
  bar.innerHTML = [0, 1, 2, 3, 4, 5].map(i => `<i style="background:${i === 0 ? accent : dark ? "rgba(255,255,255,.35)" : "rgba(0,0,0,.25)"}"></i>`).join("");
}

function render() {
  const t = themes.find(x => x.id === sel) || themes[0];
  sel = t.id;
  renderGrid();
  renderPreview(t);
  $("name").textContent = t.name;
  $("sub").textContent = `${t.mode === "light" ? "Light" : "Dark"} · ${GROUP_NAME[t.group] || ""} · ${t.wallpapers.length} wallpapers`;
  $("chips").querySelectorAll("button").forEach(b => { b.setAttribute("aria-pressed", on[b.dataset.k]); b.textContent = (on[b.dataset.k] ? "✓ " : "+ ") + NAMES[b.dataset.k]; });
  $("rotate").setAttribute("aria-checked", rotate);
  const applied = state.applied === t.id;
  $("apply").textContent = applied ? "Apply again" : "Apply " + t.name;
  $("apply").disabled = busy || !state.supported || !Object.values(on).some(Boolean);
  $("undo").disabled = busy || !state.canUndo;
  if (!busy && !$("status").dataset.keep) {
    $("status").textContent = !state.supported ? "This version changes Windows. The Mac version is coming."
      : state.applied ? `In use: ${(themes.find(x => x.id === state.applied) || {}).name || state.applied}. Undo puts your own look back.`
      : "Nothing changes until you press Apply.";
  }
}

function progress(p) {
  $("progress").hidden = false;
  $("progress-bar").style.width = p.pct + "%";
  $("status").textContent = p.text;
}

function say(text) { const s = $("status"); s.textContent = text; s.dataset.keep = "1"; setTimeout(() => { delete s.dataset.keep; }, 6000); }

function explain(rep) {
  const skipped = (rep.skipped || []).map(([k, why]) => `${NAMES[k] || k}: ${why}`);
  return skipped.length ? "Done, except " + skipped.join("; ") : "";
}

async function apply() {
  const t = themes.find(x => x.id === sel);
  busy = true; render();
  try {
    const parts = PARTS.map(([k]) => k).filter(k => on[k]);
    const rep = await invoke("apply", { id: t.id, parts, rotate });
    state = await invoke("status");
    say(explain(rep) || `${t.name} is on. Undo puts your own look back.`);
  } catch (e) { say("Couldn't apply: " + e); }
  busy = false; $("progress").hidden = true; render();
}

async function undo() {
  busy = true; render();
  try {
    const rep = await invoke("undo");
    state = await invoke("status");
    say(explain(rep) || "Your own look is back.");
  } catch (e) { say("Couldn't undo: " + e); }
  busy = false; $("progress").hidden = true; render();
}

async function start() {
  themes = await (await fetch("data/themes.json")).json();
  $("count").textContent = themes.length + " themes";
  for (const [g, n] of GROUPS) {
    const b = document.createElement("button"); b.type = "button"; b.dataset.g = g; b.textContent = n;
    b.onclick = () => { group = g; render(); }; $("tabs").appendChild(b);
  }
  for (const [k] of PARTS) {
    const b = document.createElement("button"); b.type = "button"; b.dataset.k = k;
    b.onclick = () => { on[k] = !on[k]; remember(); render(); }; $("chips").appendChild(b);
  }
  $("search").oninput = e => { query = e.target.value; renderGrid(); };
  $("rotate").onclick = () => { rotate = !rotate; remember(); render(); };
  $("apply").onclick = apply;
  $("undo").onclick = undo;
  listen("progress", e => progress(e.payload));
  try { state = await invoke("status"); } catch (e) {}
  if (state.applied) sel = state.applied;
  render();
}
start();
