/* The Competitor comparison page's i9 results (docs/site/benchmarks/alternatives.md), from
   assets/competitors.json (docs/scripts/bench_competitors.py):

   - #i9-scaling, the scaling chart: a panel per corpus, decoded GB/s against requested workers,
     1 to 20. One pixels-per-unit scale for the whole figure, so a panel's height is its own
     maximum. Each area is an opaque tint, the slower decoders' in front, so fills never blend
     into another colour. A dot is a measured count; the line only joins dots;
   - #i9-bars, the ranked bars and the table for one worker count.

   The matrix is static (docs/generated/competitors.md); its links choose what the bars show.
   docs/scripts/check_competitors.py checks both in a browser. */
(() => {
  "use strict";
  const NS = "http://www.w3.org/2000/svg";
  const MAX_WORKERS = 20;
  const METRICS = {
    gbps: { label: "Throughput", unit: "GB/s", fmt: (v) => v.toFixed(v < 1 ? 3 : 2) },
    cpu: { label: "CPU time", unit: "s", fmt: (v) => v.toFixed(3) },
    wall: { label: "Wall time", unit: "s", fmt: (v) => v.toFixed(3) },
    rss: { label: "Peak RSS", unit: "MiB", fmt: (v) => v.toFixed(0) },
  };

  // ---- geometry ----

  /* Each panel's height, from one scale: the tallest `tall` px, raised (to `most` at most) if
     the smallest would otherwise be under `least`. */
  function scales(tops, { tall, most, least }) {
    const max = Math.max(...tops), min = Math.min(...tops);
    const perUnit = Math.min(Math.max(tall / max, least / min), most / max);
    return { perUnit, heights: tops.map((t) => t * perUnit) };
  }

  /* One cell's decoders, quickest first. */
  const ranked = (cell) => Object.keys(cell).sort((a, b) => cell[b].gbps[0] - cell[a].gbps[0]);

  const niceStep = (perUnit, gap) => {
    const raw = gap / perUnit, p = 10 ** Math.floor(Math.log10(raw));
    return [1, 2, 5, 10].map((m) => m * p).find((s) => s >= raw);
  };

  // ---- drawing ----

  const make = (ns) => (tag, attrs, parent) => {
    const n = ns ? document.createElementNS(ns, tag) : document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v === null || v === undefined || v === false) continue;
      if (k === "text") n.textContent = v; else n.setAttribute(k, v === true ? "" : v);
    }
    if (parent) parent.appendChild(n);
    return n;
  };
  const el = make(null), svg = make(NS);
  const signed = (over) => {
    const p = (over - 1) * 100;
    const t = Math.abs(p) < 1 ? p.toFixed(1) : Math.round(p).toLocaleString("en");
    return `${p >= 0 ? "+" : ""}${t}`.replace("-", "\u2212") + "%";
  };
  const verdict = (o) => (o[1] > 1 ? "pos" : o[2] < 1 ? "neg" : "close");
  const plural = (n, s) => `${n} ${s}${n === 1 ? "" : "s"}`;

  function mount(data, chartHost, barsHost, logo) {
    const us = data.us, single = new Set(data.single);
    const version = Object.fromEntries(data.decoders.map((d) => [d.id, d.version]));
    const name = (d) => (version[d] ? `${d} ${version[d]}` : d);
    const cellsOf = (contract, corpus) => data.cells[contract]?.[corpus] || {};
    const measured = (contract) => [...new Set(Object.values(data.cells[contract] || {}).flatMap((f) => Object.keys(f).map(Number)))].sort((a, b) => a - b);
    const rivalOf = (cell) => ranked(cell).find((d) => d !== us && cell[d].over);
    const contracts = Object.keys(data.contracts);
    const first = contracts.find((c) => measured(c).length);
    const state = { contract: first, metric: "gbps", scale: "same", workers: 10, pin: null, hover: null, target: null };
    if (!measured(first).includes(10)) state.workers = measured(first).at(-1);

    const segment = (host, label, options, key) => {
      const g = el("div", { class: "cp-seg", role: "group", "aria-label": label }, host);
      for (const [v, text] of options) {
        const b = el("button", { type: "button", "aria-pressed": String(state[key] === v), text }, g);
        b.addEventListener("click", () => {
          state[key] = v; state.target = null; draw();
          [...document.querySelectorAll(".cp-seg button[aria-pressed=true]")].find((x) => host.className === x.closest(".cp-controls").className && x.textContent === text)?.focus({ preventScroll: true });
        });
      }
    };

    // ---- the scaling chart ----
    function chart() {
      chartHost.textContent = "";
      const controls = el("div", { class: "cp-controls cp-controls-chart" }, chartHost);
      segment(controls, "Output", contracts.map((c) => [c, data.contracts[c]]), "contract");
      segment(controls, "Figure", Object.entries(METRICS).map(([k, m]) => [k, m.label]), "metric");
      segment(controls, "Scale", [["same", "One scale"], ["fit", "Fit each file"]], "scale");
      const corpora = data.corpora.filter((c) => Object.keys(cellsOf(state.contract, c.id)).length);
      const missing = data.corpora.filter((c) => !corpora.includes(c));
      if (!corpora.length) {
        el("p", { class: "cp-empty", text: `${data.contracts[state.contract]} has not been run on this machine yet.` }, chartHost);
        return;
      }
      const m = METRICS[state.metric];
      const present = data.decoders.map((d) => d.id).filter((d) => corpora.some((c) => Object.values(cellsOf(state.contract, c.id)).some((cell) => cell[d])));

      const legend = el("div", { class: "cp-legend", role: "group", "aria-label": "Highlight a decoder" }, chartHost);
      for (const d of present) {
        const b = el("button", { type: "button", class: `cp-${d}`, "data-decoder": d, "aria-pressed": String(state.pin === d) }, legend);
        el("i", { class: d === us ? "cp-logo" : single.has(d) ? "cp-dash" : "cp-dot" }, b);
        b.append(d);
        b.addEventListener("click", () => { state.pin = state.pin === d ? null : d; highlight(); });
        b.addEventListener("pointerenter", (e) => { if (e.pointerType === "mouse") { state.hover = d; highlight(); } });
        b.addEventListener("pointerleave", () => { state.hover = null; highlight(); });
      }

      const wrap = el("div", { class: "cp-plot" }, chartHost);
      const W = Math.max(280, Math.floor(wrap.clientWidth)), narrow = W < 600;
      // (wide: each panel's name and headline stand to its left, and the panels nearly touch;
      // narrow: they are a line above it)
      const M = narrow ? { l: 42, r: 12, title: 26, gap: 10, b: 40 } : { l: 262, r: 120, title: 10, gap: 6, b: 40 };
      const head = measured(state.contract).includes(10) ? 10 : measured(state.contract).at(-1);
      const series = corpora.map((c) => {
        const cells = cellsOf(state.contract, c.id), points = {};
        for (const [t, cell] of Object.entries(cells)) for (const d in cell) if (cell[d][state.metric]) (points[d] ||= []).push([Number(t), ...cell[d][state.metric]]);
        for (const p of Object.values(points)) p.sort((a, b) => a[0] - b[0]);
        return points;
      });
      const tops = series.map((s) => 1.04 * Math.max(...Object.values(s).flat().map((p) => p[3])));
      const fit = state.scale === "fit";
      const shared = scales(tops, narrow ? { tall: 210, most: 340, least: 40 } : { tall: 300, most: 520, least: 56 });
      const heights = fit ? tops.map(() => (narrow ? 150 : 190)) : shared.heights;
      const units = tops.map((top, i) => (fit ? heights[i] / top : shared.perUnit));
      // (wide: a panel shorter than the two lines beside it still leaves them room)
      const pitch = heights.map((h, i) => M.title + Math.max(h, narrow || i === heights.length - 1 ? 0 : 50) + M.gap);
      const H = pitch.reduce((a, h) => a + h, 0) + M.b;
      const x = (t) => M.l + ((t - 1) * (W - M.l - M.r)) / (MAX_WORKERS - 1);
      const s = svg("svg", { viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: "group", "aria-label": `${m.label} by requested workers, ${data.contracts[state.contract].toLowerCase()}` }, wrap);
      const tip = el("div", { class: "cp-tip", role: "status", hidden: true }, wrap);
      let y0 = 0;

      /* A corpus's name, size, and mibz2's figure and lead at `head` workers. */
      function headline(g, c, cell, top, base) {
        const ours = cell?.[us]?.[state.metric], rival = cell && rivalOf(cell);
        const over = state.metric === "gbps" && rival ? cell[rival].over : null;
        const text = (x, y, anchor, parts) => {
          const t = svg("text", { x, y, "text-anchor": anchor, class: "cp-head" }, g);
          parts.filter(Boolean).forEach(([cls, words]) => svg("tspan", { class: cls, text: words }, t));
        };
        const value = ours && ["cp-hvalue", m.fmt(ours[0])], unit = ours && ["cp-hsize", ` ${m.unit}`];
        const lead = over && [`cp-hlead cp-${verdict(over)}`, signed(over[0])];
        const where = ours && ["cp-hsize", ` at ${plural(head, "worker")}`];
        if (narrow) {
          text(0, top - 9, "start", [["cp-hname", c.label], ["cp-hsize", ` ${c.size}`]]);
          text(W, top - 9, "end", [value, unit, lead && ["cp-hsize", " "], lead]);
        } else if (base - top >= 104) {
          text(0, top + 20, "start", [["cp-hname", c.label]]);
          text(0, top + 38, "start", [["cp-hsize", c.size]]);
          text(0, top + 74, "start", [["cp-hbig", ours ? m.fmt(ours[0]) : ""], unit]);
          text(0, top + 94, "start", [lead, where]);
        } else {
          text(0, top + 16, "start", [["cp-hname", c.label], ["cp-hsize", `  ${c.size}`]]);
          text(0, top + 42, "start", [value, unit, lead && ["cp-hsize", "  "], lead, where]);
        }
      }

      corpora.forEach((c, i) => {
        const points = series[i], top = y0 + M.title, base = top + heights[i], perUnit = units[i], step = niceStep(perUnit, 40);
        const y = (v) => base - v * perUnit;
        const path = (ps) => ps.map((p, j) => `${j ? "L" : "M"}${x(p[0]).toFixed(2)},${y(p[1]).toFixed(2)}`).join("");
        const g = svg("g", { class: "cp-facet", tabindex: 0, role: "img", "data-corpus": c.id, "data-base": base, "data-unit": perUnit, "aria-label": `${c.label}, ${c.size}: arrow keys read the measured points` }, s);
        headline(g, c, cellsOf(state.contract, c.id)[head], top, base);
        // (a decoder with one worker is a level, not a curve)
        const curves = Object.fromEntries(Object.entries(points).filter(([d]) => !single.has(d)));
        const last = (d) => points[d].at(-1)[1];
        const mean = (d) => curves[d].reduce((sum, p) => sum + p[1], 0) / curves[d].length;
        const order = Object.keys(curves).sort((a, b) => mean(b) - mean(a));
        for (const t of [1, 5, 10, 15, 20]) svg("line", { x1: x(t), x2: x(t), y1: top - (narrow ? 0 : M.title), y2: base, class: "cp-gridline" }, g);
        // (a panel too short for the shared step's first tick takes a smaller one)
        const own = [step, step / 2, step / 4].find((v) => heights[i] - v * perUnit > 4) || step;
        for (let v = 0; v <= tops[i]; v += own) {
          svg("line", { x1: M.l - (narrow ? 0 : 5), x2: x(MAX_WORKERS), y1: y(v), y2: y(v), class: v ? "cp-gridline" : "cp-baseline" }, g);
          if (y(v) > top + 4 || !v) svg("text", { x: M.l - (narrow ? 9 : 14), y: y(v) + 3.5, class: "cp-ftick", "text-anchor": "end", text: String(Number(v.toFixed(6))) }, g);
        }
        for (const d of order) {
          const ps = curves[d];
          svg("path", { class: `cp-area cp-${d}`, "data-d": d, d: `${path(ps)}L${x(ps.at(-1)[0])},${base}L${x(ps[0][0])},${base}Z` }, g);
        }
        const levels = Object.keys(points).filter((d) => single.has(d));
        for (const d of levels) svg("line", { class: `cp-level cp-${d}`, "data-d": d, x1: x(1), x2: x(MAX_WORKERS), y1: y(points[d][0][1]), y2: y(points[d][0][1]) }, g);
        // (every halo is under every line, so close curves don't cut into each other)
        for (const d of order) svg("path", { class: "cp-halo", d: path(curves[d]) }, g);
        for (const d of [...order].sort((a, b) => (a === us) - (b === us))) {
          const ps = curves[d], arm = svg("g", { class: `cp-curve cp-${d}`, "data-d": d }, g);
          svg("path", { class: "cp-ci", d: `${path(ps.map((p) => [p[0], p[3]]))}${path(ps.map((p) => [p[0], p[2]]).reverse()).replace("M", "L")}Z` }, arm);
          svg("path", { class: "cp-line", d: path(ps) }, arm);
          for (const p of ps) {
            const r = narrow ? 6 : 10;
            if (d === us) svg("image", { href: logo, x: x(p[0]) - r, y: y(p[1]) - r, width: 2 * r, height: 2 * r, "data-t": p[0], "data-v": p[1] }, arm);
            else svg("circle", { cx: x(p[0]), cy: y(p[1]), r: narrow ? 2.4 : 3.6, "data-t": p[0], "data-v": p[1] }, arm);
          }
        }
        if (!narrow) {
          // (quickest first; one without room beside its own line is named by the legend,
          // and when it is picked there)
          let above = -Infinity;
          for (const d of Object.keys(points).sort((a, b) => last(b) - last(a))) {
            const yy = Math.max(y(last(d)) + 4, above + 12), fits = yy - y(last(d)) < 9;
            if (fits) above = yy;
            svg("text", { class: `cp-end${d === us ? " cp-us" : ""}${fits ? "" : " cp-tight"}`, "data-d": d, x: x(single.has(d) ? MAX_WORKERS : points[d].at(-1)[0]) + 13, y: fits ? yy : y(last(d)) + 4, text: single.has(d) ? `${d}, 1 thread` : d }, g);
          }
        }
        const ring = svg("circle", { class: "cp-ring", r: narrow ? 8 : 12, visibility: "hidden" }, g);
        const hit = svg("rect", { x: M.l - 12, y: top - 4, width: x(MAX_WORKERS) - M.l + 24, height: heights[i] + 8, class: "cp-hit" }, g);

        const flat = Object.entries(points).flatMap(([d, ps]) => ps.map((p) => ({ d, t: p[0], v: p })));
        let on = null;
        const show = (p) => {
          s.querySelectorAll(".cp-ring").forEach((r) => r.setAttribute("visibility", "hidden"));
          on = p;
          ring.setAttribute("cx", x(p.t)); ring.setAttribute("cy", y(p.v[1])); ring.setAttribute("visibility", "visible");
          const cell = cellsOf(state.contract, c.id)[p.t], rival = rivalOf(cell);
          tip.textContent = "";
          el("b", { text: name(p.d) }, tip);
          el("span", { text: `${c.label} · ${plural(p.t, "worker")}${single.has(p.d) ? ", its only count" : ""}` }, tip);
          el("strong", { text: `${m.fmt(p.v[1])} ${m.unit}` }, tip);
          el("span", { text: `95% interval ${m.fmt(p.v[2])} to ${m.fmt(p.v[3])}, ${cell[p.d].rounds} rounds` }, tip);
          const against = p.d === us ? rival : p.d;
          if (against) {
            const o = cell[against].over;
            el("span", { class: `cp-${verdict(o)}`, text: `mibz2 ${signed(o[0])} throughput against ${against}${against === rival ? ", the fastest alternative here" : ""}` }, tip);
            if (p.d !== us && p.d !== rival) el("span", { text: `${signed(cell[p.d].gbps[0] / cell[rival].gbps[0])} against ${rival}, the fastest alternative` }, tip);
          }
          tip.hidden = false;
          const left = x(p.t) + 14 + tip.offsetWidth > W ? x(p.t) - 14 - tip.offsetWidth : x(p.t) + 14;
          tip.style.left = `${Math.max(0, Math.min(left, W - tip.offsetWidth))}px`;
          tip.style.top = `${Math.max(0, y(p.v[1]) - tip.offsetHeight - 12)}px`;
        };
        const hide = () => { on = null; ring.setAttribute("visibility", "hidden"); tip.hidden = true; };
        const point = (e) => {
          const box = s.getBoundingClientRect(), px = e.clientX - box.left, py = e.clientY - box.top;
          const pool = state.pin && points[state.pin] ? flat.filter((p) => p.d === state.pin) : flat;
          const near = Math.min(...pool.map((p) => Math.abs(x(p.t) - px)));
          show(pool.filter((p) => Math.abs(x(p.t) - px) <= near + 0.5).reduce((a, b) => (Math.abs(y(b.v[1]) - py) < Math.abs(y(a.v[1]) - py) ? b : a)));
        };
        hit.addEventListener("pointermove", point);
        hit.addEventListener("pointerdown", point);
        hit.addEventListener("pointerleave", (e) => { if (e.pointerType === "mouse") hide(); });
        g.addEventListener("blur", hide);
        g.addEventListener("keydown", (e) => {
          if (e.key === "Escape") { hide(); return; }
          const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
          if (!dir) return;
          e.preventDefault();
          if (!on) { show(flat.find((p) => p.d === (state.pin || us)) || flat[0]); return; }
          const line = (dir[0] ? flat.filter((p) => p.d === on.d) : flat.filter((p) => p.t === on.t)).sort((a, b) => (dir[0] ? a.t - b.t : a.v[1] - b.v[1]));
          show(line[Math.max(0, Math.min(line.length - 1, line.findIndex((p) => p.d === on.d && p.t === on.t) + (dir[0] || dir[1])))]);
        });
        y0 += pitch[i];
      });
      for (let t = 1; t <= MAX_WORKERS; t++) {
        if (narrow && t % 5 && t !== 1) continue;
        svg("text", { x: x(t), y: y0 + 8, class: "cp-ftick", "text-anchor": "middle", text: t }, s);
      }
      svg("text", { x: (M.l + x(MAX_WORKERS)) / 2, y: y0 + 27, class: "cp-axis", "text-anchor": "middle", text: "Requested workers" }, s);
      const counts = measured(state.contract);
      const every = corpora.every((c) => Object.keys(cellsOf(state.contract, c.id)).length === counts.length);
      const said = !every ? null : counts.length === MAX_WORKERS ? "every count from 1 to 20" : `${counts.slice(0, -1).join(", ")} and ${counts.at(-1)} workers`;
      el("p", { class: "cp-caption", text: `Measured ${said ? `at ${said}, ` : "only "}where the markers are; the lines just join them. ${narrow ? `Headline figures are at ${plural(head, "worker")}. ` : ""}${fit ? "Each panel has a scale of its own, so don't compare heights between files." : `Every panel has the same ${m.unit} scale, so its height is its own maximum.`} Areas overlap from zero and are never added.${state.contract === "whole" && counts.some((t) => t > data.cores) ? ` Wikidata's step above ${data.cores} workers is the setup, not scaling: up to ${data.cores}, each worker is held to a core of its own, and mibz2's fastest route needs the whole machine.` : ""}${missing.length ? ` Not run yet: ${missing.map((c) => c.label).join(", ")}.` : ""}` }, chartHost);
      highlight();
    }

    function highlight() {
      const d = state.hover || state.pin;
      chartHost.classList.toggle("cp-picking", Boolean(d));
      chartHost.querySelectorAll("[data-d]").forEach((n) => n.classList.toggle("cp-picked", n.dataset.d === d));
      chartHost.querySelectorAll(".cp-legend button").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.decoder === state.pin)));
    }

    // ---- the ranked bars, and the table ----
    function bars() {
      barsHost.textContent = "";
      const counts = measured(state.contract), t = state.workers;
      const controls = el("div", { class: "cp-controls cp-controls-bars" }, barsHost);
      segment(controls, "Output", contracts.map((c) => [c, data.contracts[c]]), "contract");
      const pills = el("div", { class: "cp-pills", role: "group", "aria-label": "Requested workers" }, controls);
      for (let n = 1; n <= MAX_WORKERS; n++) {
        const b = el("button", { type: "button", text: n, "aria-pressed": String(n === t), "aria-label": `${plural(n, "worker")}${counts.includes(n) ? "" : ", not run"}`, class: counts.includes(n) ? null : "cp-unrun" }, pills);
        b.addEventListener("click", () => { state.workers = n; state.target = null; bars(); barsHost.querySelectorAll(".cp-pills button")[n - 1].focus({ preventScroll: true }); });
      }
      const corpora = data.corpora.map((c) => [c, cellsOf(state.contract, c.id)[t]]);
      const have = corpora.filter(([, cell]) => cell);
      const compared = have.map(([, cell]) => cell).filter(rivalOf);
      const leads = compared.filter((cell) => { const o = cell[rivalOf(cell)].over; return o[1] > 1 && o[0] >= data.clear; }).length;
      const h = el("h3", { class: "cp-sheet", text: `${plural(t, "requested worker")} ` }, barsHost);
      if (compared.length) el("span", { text: `mibz2 clearly leads ${leads} of ${compared.length}` }, h);
      const top = Math.max(0, ...have.flatMap(([, cell]) => Object.values(cell).map((v) => v.gbps[0])));
      const grid = el("div", { class: "cp-grid" }, barsHost);
      for (const [c, cell] of have) {
        const p = el("section", { class: `cp-panel${state.target === c.id ? " cp-held" : ""}`, id: `i9-${t}-${state.contract}-${c.id}` }, grid);
        el("h4", { text: `${c.label} ${c.size}` }, p);
        const ol = el("ol", {}, p), rival = rivalOf(cell);
        ranked(cell).forEach((d, i) => {
          const v = cell[d];
          const li = el("li", { class: `cp-${d}${i ? "" : " cp-first"}${d === us ? " cp-us" : ""}`, style: `--w:${((100 * v.gbps[0]) / top).toFixed(1)}%`, title: `${name(d)}: ${v.gbps[0].toFixed(3)} GB/s, 95% interval ${v.gbps[1].toFixed(3)} to ${v.gbps[2].toFixed(3)}. ${(v.cpu[0] / v.wall[0]).toFixed(1)} CPUs, ${v.rss[0].toFixed(0)} MiB` }, ol);
          el("span", { text: d }, li);
          const value = el("span", { text: v.gbps[0].toFixed(2) }, li);
          if (d === us) {
            el("i", { class: "cp-logo" }, value);
            if (rival) el("b", { class: `cp-pc cp-${verdict(cell[rival].over)}`, text: signed(cell[rival].over[0]) }, value);
          }
        });
      }
      const without = corpora.filter(([, cell]) => !cell).map(([c]) => c.label);
      if (without.length) el("p", { class: "cp-empty", text: `Not run at ${plural(t, "worker")}: ${without.join(", ")}.` }, barsHost);

      const all = el("details", { class: "cp-all" }, barsHost);
      el("summary", { text: `Every figure, interval and verdict: ${data.contracts[state.contract].toLowerCase()}` }, all);
      all.addEventListener("toggle", () => { if (all.open && all.children.length === 1) table(all); });
    }

    function table(host) {
      const t = el("table", { class: "cp-table" }, el("div", { class: "cp-scroll" }, host));
      const row = (tag, xs) => { const r = el("tr", {}, t); xs.forEach((x) => el(tag, { text: x }, r)); };
      row("th", ["File", "Workers", "Decoder", "GB/s [95%]", "CPUs", "Peak MiB", "mibz2 over it [95%]", "Verdict on mibz2"]);
      for (const c of data.corpora) for (const [n, cell] of Object.entries(cellsOf(state.contract, c.id))) for (const d of ranked(cell)) {
        const v = cell[d], f = (a) => `${a[0].toFixed(3)} [${a[1].toFixed(3)}, ${a[2].toFixed(3)}]`;
        row("td", [c.label, n, name(d), f(v.gbps), (v.cpu[0] / v.wall[0]).toFixed(2), v.rss[0].toFixed(0), v.over ? f(v.over) : "", v.over ? { pos: "ahead", neg: "behind", close: "too close to call" }[verdict(v.over)] : ""]);
      }
    }

    function draw() { chart(); bars(); }

    /* #i9-10-stream-wikidata, or #i9-10 for a whole count: as the matrix's links set it. */
    function follow() {
      const m = location.hash.match(/^#i9-(\d+)(?:-([a-z]+)-([a-z]+))?$/);
      if (!m || (m[2] && !data.contracts[m[2]])) return;
      state.workers = Math.min(MAX_WORKERS, Math.max(1, Number(m[1])));
      if (m[2]) state.contract = m[2];
      state.target = m[3] || null;
      draw();
      (barsHost.querySelector(".cp-held") || barsHost).scrollIntoView({ block: m[3] ? "center" : "start" });
    }
    for (const a of document.querySelectorAll(".cp-matrix a[data-workers]")) {
      a.addEventListener("click", (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey) return;
        e.preventDefault();
        e.stopPropagation();
        const { workers, contract, corpus } = a.dataset;
        history.pushState(null, "", `#i9-${workers}${contract ? `-${contract}-${corpus}` : ""}`);
        follow();
      });
    }
    draw();
    follow();
    let width = chartHost.clientWidth;
    new ResizeObserver(() => {
      if (!chartHost.isConnected || chartHost.clientWidth === width) return;
      width = chartHost.clientWidth;
      chart();
    }).observe(chartHost);
    return follow;
  }

  let follow = null;
  addEventListener("popstate", () => { if (document.getElementById("i9-scaling")) follow?.(); });
  function init() {
    const chartHost = document.getElementById("i9-scaling"), barsHost = document.getElementById("i9-bars");
    if (!chartHost || !barsHost || chartHost.dataset.mounted) return;
    chartHost.dataset.mounted = "1";
    const src = new URL(chartHost.dataset.src, location.href);
    fetch(src)
      .then((r) => { if (!r.ok) throw new Error(`HTTP ${r.status}`); return r.json(); })
      .then((d) => { follow = mount(d, chartHost, barsHost, new URL("favicon.png", src).href); })
      .catch((e) => { chartHost.textContent = `The chart could not load (${e.message}).`; barsHost.textContent = ""; });
  }
  if (window.document$?.subscribe) window.document$.subscribe(init);
  else if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
