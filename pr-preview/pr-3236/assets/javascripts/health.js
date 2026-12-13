/* "Swarm health" (health/index.md): the swarm health observatory, read at view time from the
   data-only branch observatory/health (written by .github/workflows/swarm-health.yml from
   frontier/tools/health.py). One API call pins the branch's newest commit; the snapshot is
   then read from raw.githubusercontent.com at that commit. If the API refuses (60 requests an
   hour per address), the snapshot is read at the branch name instead: it is one file, so it
   is still one observation.

   Freshness is judged here, at viewing time: age = now - observed_at, and past the snapshot's
   own freshness.stale_after_minutes the page says the reading is STALE, whatever it says.
   A failed refresh is shown as such over the last reading; a previous healthy state is never
   kept silently. Every string from the snapshot is set as text, never as HTML. */
(function () {
  const API = "https://api.github.com";
  const RAW = "https://raw.githubusercontent.com";
  const LABEL = {
    healthy: "Healthy", regulating: "Regulating", obstructed: "Obstructed",
    unknown: "Unknown", stale: "Stale",
  };
  const GLYPH = { healthy: "●", regulating: "◆", obstructed: "■", unknown: "?", stale: "◷" };
  const ORDER = { obstructed: 0, unknown: 1, stale: 1, regulating: 2, healthy: 3 };

  function el(tag, attrs, children) {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v === null || v === undefined) continue;
      if (k === "text") e.textContent = String(v).replace(/`/g, "");
      else e.setAttribute(k, v);
    }
    for (const c of children || []) if (c) e.appendChild(typeof c === "string" ? document.createTextNode(c.replace(/`/g, "")) : c);
    return e;
  }
  function plain(x) { return String(x).replace(/`/g, ""); }
  function a(href, text) {
    /* Only absolute http(s) links from the data; anything else is shown as text. */
    if (!/^https?:\/\//.test(href || "")) return el("span", { text });
    return el("a", { href, rel: "noopener", text });
  }
  function pill(state, text) {
    return el("span", { class: `hl-pill hl-${state}` }, [
      el("span", { class: "hl-glyph", "aria-hidden": "true", text: GLYPH[state] || "?" }),
      text || LABEL[state] || state,
    ]);
  }
  function getJSON(url) {
    return fetch(url, { cache: "no-store" }).then((r) => {
      if (!r.ok) throw new Error(`${r.status} from ${new URL(url).host}`);
      return r.json();
    });
  }
  function ageText(hours) {
    if (hours < 1) return `${Math.max(0, Math.round(hours * 60))} min`;
    if (hours < 48) return `${hours.toFixed(1)} h`;
    return `${(hours / 24).toFixed(1)} days`;
  }
  function when(iso) {
    if (!iso) return "unknown";
    const d = new Date(iso);
    return `${d.toISOString().slice(0, 10)} ${d.toISOString().slice(11, 16)} UTC`;
  }

  /* The reading as of now: the snapshot's own state, unless it is too old to say anything. */
  function current(snap) {
    const age = (Date.now() - new Date(snap.observed_at).getTime()) / 3600000;
    const limit = (snap.freshness && snap.freshness.stale_after_minutes) || 120;
    const stale = !(age * 60 <= limit);
    return { age, stale, limit, state: stale ? "stale" : snap.overall.state };
  }

  function banner(root, snap, ctx) {
    const now = current(snap);
    const box = el("div", { class: `hl-banner hl-${now.state}`, role: "status" });
    const head = el("p", { class: "hl-banner__state" }, [
      pill(now.state, now.stale ? "Stale" : LABEL[snap.overall.state]),
      el("span", { class: "hl-banner__text", text: now.stale
        ? ` The last observation is ${ageText(now.age)} old, past the ${now.limit}-minute freshness limit, so it does not establish current health. It said: ${snap.overall.summary}`
        : ` ${snap.overall.summary}` }),
    ]);
    box.appendChild(head);
    const src = snap.source || {};
    const meta = el("p", { class: "hl-banner__meta" }, [
      `Observed ${when(snap.observed_at)} (${ageText(now.age)} ago) at master `,
      a(`https://github.com/lmmx/mibz2/commit/${src.master || ""}`, (src.master || "unknown").slice(0, 12)),
      " · ",
      a(ctx.rawBase + "current/health.json", "snapshot JSON"),
      " · ",
      a(ctx.blobBase + "current/summary.md", "plain summary"),
      " · ",
      ctx.sha ? a(`https://github.com/lmmx/mibz2/commit/${ctx.sha}`, `observation ${ctx.sha.slice(0, 8)}`) : el("span", { text: "commit not pinned (API unavailable)" }),
      src.workflow_run ? " · " : null,
      src.workflow_run ? a(src.workflow_run, "the run that observed it") : null,
    ]);
    box.appendChild(meta);
    if (ctx.refreshError) {
      box.appendChild(el("p", { class: "hl-banner__warn", text:
        `The page could not refresh at ${ctx.refreshAt || "?"} UTC (${ctx.refreshError}); this is the last reading it obtained, aged above.` }));
    }
    if (snap.notes && snap.notes.length) {
      box.appendChild(el("p", { class: "hl-banner__warn", text: "Observation notes: " + snap.notes.join("; ") }));
    }
    return box;
  }

  function overview(snap, stale) {
    const grid = el("div", { class: "hl-grid" });
    for (const m of snap.mechanisms) {
      const state = stale ? "stale" : m.state;
      const tile = el("a", { class: `hl-tile hl-${state}`, href: `#hl-${m.id}` }, [
        el("span", { class: "hl-tile__name", text: m.name }),
        pill(state, stale ? `Stale (was ${LABEL[m.state]})` : null),
        el("span", { class: "hl-tile__sum", text: m.summary }),
        m.completeness !== "complete" ? el("span", { class: "hl-tile__partial", text: `Observation ${m.completeness}` }) : null,
      ]);
      grid.appendChild(tile);
    }
    return grid;
  }

  function conditionItem(c) {
    const ep = c.episode || {};
    const bits = [];
    if (c.since) bits.push(`since ${when(c.since)} (${c.since_basis})`);
    if (ep.observed_hours !== undefined && ep.observed_hours !== null) bits.push(`observed for ${ageText(ep.observed_hours)}`);
    if (ep.recurrence) bits.push(`recurrence ${ep.recurrence}`);
    const r = c.remedy || {};
    const take = r.takeable === true ? "independently takeable" : r.takeable === false ? "not independently takeable" : "takeability unknown";
    const li = el("li", { class: `hl-cond hl-${c.state}` }, [
      pill(c.state),
      el("span", { class: "hl-cond__sum", text: " " + c.summary }),
    ]);
    if (ep.persistent_despite_activity) {
      li.appendChild(el("p", { class: "hl-cond__sterile", text:
        `Persists despite activity: ${ep.records_added} administrative records (incidents, flags, deltas, claims) were added while it lasted, and it has not cleared.` }));
    }
    const detail = el("p", { class: "hl-cond__meta" });
    if (bits.length) detail.append(bits.join(" · "), el("br"));
    detail.append(plain(`Remedy: ${take}${r.action ? ": " + r.action : ""}${r.how ? " (" + r.how + ")" : ""}`));
    if (c.relief) detail.append(el("br"), plain(`Relief: ${c.relief}`));
    if (c.evidence && c.evidence.length) {
      detail.append(el("br"), "Evidence: ");
      c.evidence.forEach((e, i) => { if (i) detail.append(", "); detail.append(a(e.url, e.label)); });
    }
    li.appendChild(detail);
    return li;
  }

  function mechanismSection(m, stale) {
    const state = stale ? "stale" : m.state;
    const conds = (m.conditions || []).slice().sort((x, y) => ORDER[x.state] - ORDER[y.state]);
    const body = el("div", { class: "hl-mech__body" }, [
      el("p", { class: "hl-mech__meaning", text: m.meaning + "." }),
      el("p", {}, [el("strong", { text: "Now: " }), m.summary]),
      el("p", {}, [el("strong", { text: "What would constitute relief: " }), m.relief || "the conditions below clear."]),
    ]);
    if (m.completeness !== "complete") {
      body.appendChild(el("p", { class: "hl-banner__warn", text:
        `Observation ${m.completeness}: ${(m.issues || []).join("; ")}. Absent warnings here do not mean health.` }));
    }
    if (conds.length) {
      const shown = conds.slice(0, 25);
      const ul = el("ul", { class: "hl-conds" }, shown.map(conditionItem));
      body.appendChild(ul);
      if (conds.length > shown.length) {
        const rest = el("ul", { class: "hl-conds" }, conds.slice(25).map(conditionItem));
        body.appendChild(el("details", { class: "hl-more" }, [el("summary", { text: `${conds.length - 25} more conditions` }), rest]));
      }
    }
    const metrics = Object.entries(m.metrics || {}).filter(([, v]) => v !== null && v !== "" && !(Array.isArray(v) && !v.length));
    if (metrics.length) {
      const dl = el("dl", { class: "hl-metrics" });
      for (const [k, v] of metrics) {
        dl.append(el("dt", { text: k.replace(/_/g, " ") }),
          el("dd", { text: typeof v === "object" ? (Array.isArray(v) ? v.map((x) => typeof x === "object" ? JSON.stringify(x) : x).join("; ") : Object.entries(v).map(([a1, b]) => `${a1} ${b}`).join(", ")) : String(v) }));
      }
      body.appendChild(el("details", { class: "hl-more" }, [el("summary", { text: "Measurements" }), dl]));
    }
    if (m.sources && m.sources.length) {
      const p = el("p", { class: "hl-sources" }, ["Mechanism: "]);
      m.sources.forEach((s, i) => { if (i) p.append(" · "); p.append(a(s.url, s.label)); });
      body.appendChild(p);
    }
    const d = el("details", { class: `hl-mech hl-${state}`, id: `hl-${m.id}` }, [
      el("summary", {}, [el("span", { class: "hl-mech__name", text: m.name }), pill(state)]),
      body,
    ]);
    return d;
  }

  /* ---- trends: only recorded measurements, each with its source ---- */
  function bars(rows, key, label, opts) {
    const o = opts || {};
    const w = 560, h = 120, pad = 22;
    const max = Math.max(1, ...rows.map((r) => (r[key] || 0) + (o.stack ? r[o.stack] || 0 : 0)));
    const bw = (w - pad) / Math.max(rows.length, 1);
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", `0 0 ${w} ${h + 18}`);
    svg.setAttribute("class", "hl-chart");
    svg.setAttribute("role", "img");
    svg.setAttribute("aria-label", label);
    const mk = (tag, at) => { const e = document.createElementNS(ns, tag); for (const [k, v] of Object.entries(at)) e.setAttribute(k, v); svg.appendChild(e); return e; };
    rows.forEach((r, i) => {
      const v = r[key] || 0, s = o.stack ? r[o.stack] || 0 : 0;
      const x = pad + i * bw + 1, bwid = Math.max(1, bw - 2);
      const hv = (v / max) * h, hs = (s / max) * h;
      const b1 = mk("rect", { x, y: h - hv, width: bwid, height: hv, class: "hl-bar" });
      const t = document.createElementNS(ns, "title"); t.textContent = `${r[o.x]}: ${v}${o.stack ? `, ${o.stackLabel} ${s}` : ""}`; b1.appendChild(t);
      if (o.stack) mk("rect", { x, y: h - hv - hs, width: bwid, height: hs, class: "hl-bar hl-bar--2" });
      if (i === 0 || i === rows.length - 1) {
        const tx = mk("text", { x: x + bwid / 2, y: h + 13, "text-anchor": "middle", class: "hl-axis" });
        tx.textContent = String(r[o.x]).slice(5);
      }
    });
    const tm = mk("text", { x: 0, y: 10, class: "hl-axis" }); tm.textContent = String(max);
    mk("line", { x1: pad, x2: w, y1: h, y2: h, class: "hl-rule" });
    return svg;
  }

  function table(head, rows) {
    return el("div", { class: "md-typeset__scrollwrap" }, [el("div", { class: "md-typeset__table" }, [
      el("table", {}, [
        el("thead", {}, [el("tr", {}, head.map((h) => el("th", { text: h })))]),
        el("tbody", {}, rows.map((r) => el("tr", {}, r.map((c) => el("td", { text: c === null || c === undefined ? "–" : String(c) }))))),
      ]),
    ])]);
  }

  function trends(snap) {
    const box = el("div", { class: "hl-trends" });
    const t = snap.trends || {};
    const hist = snap.history || {};
    // the observatory's own record
    box.appendChild(el("h3", { text: "What the observatory has itself observed" }));
    if (!hist.since) {
      box.appendChild(el("p", { text: "No observations recorded yet." }));
    } else {
      box.appendChild(el("p", { class: "hl-note", text:
        `Since ${when(hist.since)}: ${hist.samples} observations. Durations below are measured from the first observation of each condition, so none can be older than the observatory itself.` }));
      const tl = hist.timeline || [];
      if (tl.length > 1) {
        const strip = el("div", { class: "hl-strips" });
        for (const m of snap.mechanisms) {
          const row = el("div", { class: "hl-strip" }, [el("span", { class: "hl-strip__name", text: m.name })]);
          const cells = el("span", { class: "hl-strip__cells" });
          for (const s of tl) {
            const st = s[m.id] || "unknown";
            cells.appendChild(el("span", { class: `hl-cell hl-${st}`, title: `${when(s.t)}: ${LABEL[st] || st}` }));
          }
          row.appendChild(cells);
          strip.appendChild(row);
        }
        box.appendChild(strip);
        box.appendChild(el("p", { class: "hl-note", text: `Each cell is one observation, oldest left (${tl.length} shown). Grey is unknown; a gap in time between cells is a missed run.` }));
      }
      const share = hist.state_share_7d || {};
      const rows = snap.mechanisms.map((m) => {
        const s = share[m.id] || {};
        return [m.name, ...["obstructed", "regulating", "unknown", "healthy"].map((k) => s[k] !== undefined ? `${Math.round(s[k] * 100)}%` : "–")];
      });
      box.appendChild(el("h4", { text: "Share of observations in each state, last 7 days" }));
      box.appendChild(table(["Mechanism", "Obstructed", "Regulating", "Unknown", "Healthy"], rows));
      box.appendChild(el("p", { text: `Verified reliefs of obstructions: ${hist.verified_reliefs || 0}. Endings not verified (partial observation or a classifier change): ${hist.unverified_endings || 0}.` }));
      const longest = hist.longest_open_obstructions || [];
      if (longest.length) {
        box.appendChild(el("h4", { text: "Longest-observed open obstructions" }));
        box.appendChild(table(["Condition", "First observed", "Observed for", "Recurrence"],
          longest.map((e) => [e.key, when(e.first_observed), ageText(e.observed_hours || 0), e.recurrence])));
      }
      if ((hist.recurring || []).length) {
        box.appendChild(el("p", { text: "Recurring after verified relief: " + hist.recurring.join(", ") }));
      }
    }
    // reconstructed from dated repository records
    box.appendChild(el("h3", { text: "Reconstructed from the repository's dated records" }));
    const ceil = (t.admission_ceiling || {}).changes || [];
    if (ceil.length) {
      box.appendChild(el("h4", { text: "The open-claim admission ceiling" }));
      box.appendChild(table(["Date", "max_open_claims"], ceil.map((c) => [c.date, c.max_open_claims])));
      box.appendChild(el("p", { class: "hl-note", text: `Source: ${t.admission_ceiling.source}. Each raise after the first was an owner intervention to release stranded work.` }));
    }
    const inc = t.incidents || {};
    if ((inc.reports_per_day_30d || []).length) {
      box.appendChild(el("h4", { text: "Incident reports per day, last 30 days" }));
      box.appendChild(bars(inc.reports_per_day_30d, "reports", "Incident reports per day", { x: "date" }));
      box.appendChild(el("h4", { text: "Time from incident report to review receipt" }));
      box.appendChild(table(["Week of", "Reviewed", "Median hours", "90th percentile hours"],
        (inc.review_latency_hours_by_week || []).map((w) => [w.week, w.reviewed, w.median, w.p90])));
      box.appendChild(el("p", { class: "hl-note", text: `Source: ${inc.source}.` }));
    }
    const comp = (t.completion || {}).daily_14d || [];
    if (comp.length) {
      box.appendChild(el("h4", { text: "Merged pull requests per day: frontier bookkeeping and everything else" }));
      box.appendChild(bars(comp, "other", "Merged pull requests per day", { x: "date", stack: "administrative", stackLabel: "frontier bookkeeping" }));
      box.appendChild(table(["Date", "Merged", "Frontier bookkeeping", "Other", "Median open-to-merge h (all)", "Median open-to-merge h (other)"],
        comp.map((d) => [d.date, d.merged, d.administrative, d.other, d.median_open_to_merge_hours, d.median_open_to_merge_hours_other])));
      box.appendChild(el("p", { class: "hl-note", text: `Source: ${t.completion.source}. Bookkeeping is a PR titled frontier:, feat(frontier):, fix(frontier): or chore(frontier): (admissions, consolidations, records). Volume of either kind is activity, not relief.` }));
    }
    return box;
  }

  function render(root, snap, ctx) {
    const now = current(snap);
    const parts = [
      banner(root, snap, ctx),
      overview(snap, now.stale),
      el("h2", { id: "hl-mechanisms", text: "The six mechanisms" }),
      el("p", { class: "hl-note", text: "Open each for what it senses, why it reads as it does now, the evidence, and what would relieve it." }),
      ...snap.mechanisms.map((m) => mechanismSection(m, now.stale)),
      el("h2", { id: "hl-trends", text: "Trends" }),
      trends(snap),
    ];
    /* Keep what the reader has opened across the minute-by-minute re-render. */
    const open = new Set([...root.querySelectorAll("details[open]")].map((d) => d.id || d.dataset.key));
    root.textContent = "";
    for (const p of parts) root.appendChild(p);
    root.querySelectorAll("details").forEach((d, i) => {
      if (!d.id) d.dataset.key = `d${i}`;
      if (open.has(d.id || d.dataset.key)) d.open = true;
    });
    root.dataset.observed = snap.observed_at;
    root.dataset.stale = now.stale ? "1" : "0";
  }

  /* The minute tick: while the reading's freshness verdict is unchanged, only the banner (its
     age) is rebuilt, so the reader keeps scroll, focus and selection; when the reading goes
     stale, everything is redrawn as stale. */
  function tick(root, snap, ctx) {
    const now = current(snap);
    const first = root.firstElementChild;
    if (root.dataset.stale !== (now.stale ? "1" : "0") || !first || !first.classList.contains("hl-banner")) {
      render(root, snap, ctx);
      return;
    }
    root.replaceChild(banner(root, snap, ctx), first);
  }

  function failure(root, why) {
    root.textContent = "";
    root.appendChild(el("div", { class: "hl-banner hl-unknown", role: "status" }, [
      el("p", { class: "hl-banner__state" }, [pill("unknown", "Unavailable"),
        ` The health observations could not be read here (${why}). Nothing on this page should be taken as a reading. Read them `,
        a("https://github.com/lmmx/mibz2/tree/observatory/health/current", "on GitHub"), ", or try again later."]),
    ]));
  }

  function load(root) {
    const repo = root.dataset.repo, branch = root.dataset.branch;
    const enc = encodeURIComponent(branch);
    /* The API pins the observation's commit. A 404 means the branch holds no observation
       yet: say so, rather than read an absent file. Any other failure (a rate limit, say)
       falls back to the branch tip on raw.githubusercontent.com. */
    return fetch(`${API}/repos/${repo}/commits?sha=${enc}&per_page=1`, { cache: "no-store" })
      .then((r) => {
        if (r.status === 404) throw new Error(`no observation has been published on ${branch} yet`);
        return r.ok ? r.json().then((c) => c[0].sha, () => null) : null;
      }, () => null)
      .then((sha) => {
        const ref = sha || branch;
        const ctx = { sha, rawBase: `${RAW}/${repo}/${ref}/`, blobBase: `https://github.com/${repo}/blob/${ref}/` };
        return getJSON(`${ctx.rawBase}current/health.json${sha ? "" : `?t=${Date.now()}`}`).then((snap) => {
          if (!snap || snap.schema !== "mibz2.swarm-health/1") throw new Error("unrecognised snapshot schema");
          return { snap, ctx };
        });
      });
  }

  let timer = null;
  function init() {
    const root = document.getElementById("health-root");
    if (!root || root.dataset.started) return;
    root.dataset.started = "1";
    let last = null;
    const refresh = () => load(root).then(({ snap, ctx }) => {
        /* The same observation again: only the age changes, so do not redraw under the reader. */
        const same = last && !last.ctx.refreshError && last.snap.observed_at === snap.observed_at && last.ctx.sha === ctx.sha;
        last = { snap, ctx };
        if (same) tick(root, snap, ctx); else render(root, snap, ctx);
      })
      .catch((e) => {
        if (last) {
          last = { snap: last.snap, ctx: { ...last.ctx, refreshError: e.message, refreshAt: new Date().toISOString().slice(11, 16) } };
          render(root, last.snap, last.ctx);
        } else failure(root, e.message);
      });
    refresh();
    clearInterval(timer);
    /* Look again every five minutes while open; every minute bring the age, and a reading
       going stale, up to date even when nothing new arrives. */
    let ticks = 0;
    timer = setInterval(() => {
      if (!document.body.contains(root)) { clearInterval(timer); return; }
      ticks += 1;
      if (ticks % 5 === 0 && !document.hidden) refresh();
      else if (last) tick(root, last.snap, last.ctx);
    }, 60000);
  }
  if (window.document$ && typeof window.document$.subscribe === "function") window.document$.subscribe(init);
  else if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
