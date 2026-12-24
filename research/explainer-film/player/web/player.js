import init, { create_wasm_bridge } from "./pkg/mibz2_film_player.js";
import words from "./words.js";

const $ = id => document.getElementById(id);
const [film, stage, play, seek, time, full, said] = ["film", "stage", "play", "seek", "time", "full", "said"].map($);
const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

await init(globalThis.filmModule && { module_or_path: await globalThis.filmModule() });
const bridge = create_wasm_bridge();

// The fonts are inside the module: the module measures text with them, the browser draws it
bridge.populate_static_fonts_db_with_static_fonts();
for (let i = 0, f; (f = bridge.get_static_font_data_by_index(i)); i++) {
  const { name, weight, style } = f.info;
  document.fonts.add(await new FontFace(name, f.data, { weight: String(weight), style: String(style).toLowerCase() }).load());
}
const { durationInFrames: frames, fps } = await bridge.prepare(undefined);

const chapters = words.chapters.map(c => {
  const button = document.createElement("button");
  button.type = "button";
  button.innerHTML = `<span>${clock(c.start)}</span>`;
  button.append(c.name);
  button.onclick = () => { go(Math.round(c.start * fps)); start(); };
  const item = document.createElement("li");
  item.append(button);
  $("chapters").append(item);
  return { ...c, button };
});
const cues = words.chapters.flatMap(c => c.cues);

let shown = -1, spoken = "";
function draw(n) {
  n = Math.max(0, Math.min(frames - 1, n));
  if (n === shown) return;
  shown = n;
  stage.innerHTML = bridge.render_frame(BigInt(n));
  seek.value = n;
  const t = n / fps;
  time.value = `${clock(t)} / ${clock(frames / fps)}`;
  seek.setAttribute("aria-valuetext", clock(t));
  for (const c of chapters) c.button.toggleAttribute("aria-current", t >= c.start && t < c.end);
  const now = cues.find(q => t >= q.from && t < q.to)?.text ?? "";
  if (now && now !== spoken) said.textContent = spoken = now;
}

// The clock is the time since Play. A slow machine shows fewer frames, never a slower film
let from = 0, started = null;
const position = () => (started === null ? from : from + (performance.now() - started) / 1000);
function tick() {
  if (started === null) return;
  const n = Math.floor(position() * fps);
  draw(n);
  if (n >= frames - 1) stop();
  else requestAnimationFrame(tick);
}
function start() {
  if (started !== null) return;
  if (shown >= frames - 1) from = 0;
  started = performance.now();
  play.textContent = "Pause";
  requestAnimationFrame(tick);
}
function stop() { from = Math.min(position(), (frames - 1) / fps); started = null; play.textContent = "Play"; }
function go(n) { from = n / fps; if (started !== null) started = performance.now(); draw(n); }

play.onclick = () => (started === null ? start() : stop());
seek.oninput = () => go(+seek.value);
full.onclick = () => (document.fullscreenElement ? document.exitFullscreen() : film.requestFullscreen());
addEventListener("keydown", e => {
  if (e.target.closest?.("button, input") || e.ctrlKey || e.metaKey || e.altKey) return;
  const by = { ArrowLeft: -5, ArrowRight: 5, ",": -1 / fps, ".": 1 / fps }[e.key];
  if (e.key === " ") play.onclick();
  else if (by) go(Math.round(position() * fps + by * fps));
  else return;
  e.preventDefault();
});

seek.max = frames - 1;
draw(0);
play.disabled = seek.disabled = false;
full.disabled = !document.fullscreenEnabled;
globalThis.filmPlayer = { frames, fps, draw, go, start, stop, shown: () => shown };
