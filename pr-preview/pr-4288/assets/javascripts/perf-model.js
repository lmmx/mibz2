/* Performance model readout (docs/site/benchmarks/performance-model.md).
   Renders the build-generated perf-model-readout/v1 JSON (assets/performance-model.json)
   with strict scope separation, labelled and visual marks.
   Every string from JSON is placed with textContent; zero network dependencies. */
(() => {
  "use strict";

  const SVG_NS = "http://www.w3.org/2000/svg";

  function el(tag, attrs, children) {
    const node = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined) continue;
        if (k === "text") node.textContent = String(v);
        else if (k === "class") node.className = String(v);
        else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
        else node.setAttribute(k, String(v));
      }
    }
    if (children) {
      for (const child of children) {
        if (child === null || child === undefined || child === false) continue;
        node.appendChild(typeof child === "string" ? document.createTextNode(child) : child);
      }
    }
    return node;
  }

  function svgEl(tag, attrs, parent) {
    const node = document.createElementNS(SVG_NS, tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined) continue;
        if (k === "text") node.textContent = String(v);
        else node.setAttribute(k, String(v));
      }
    }
    if (parent) parent.appendChild(node);
    return node;
  }

  function pill(kind, label) {
    return el("span", { class: `pm-pill pm-pill--${kind}`, text: label });
  }

  function fmtPctDelta(ratio) {
    const pct = (ratio - 1.0) * 100.0;
    const sign = pct > 0 ? "+" : pct < 0 ? "−" : "";
    return `${sign}${Math.abs(pct).toFixed(1)}%`;
  }

  function fmtSigned(val, decimals, suffix) {
    const sign = val > 0 ? "+" : val < 0 ? "−" : "";
    return `${sign}${Math.abs(val).toFixed(decimals)}${suffix || ""}`;
  }

  function validationLabel(cls) {
    const labels = {
      frozen_prediction: "Frozen prediction",
      held_out_evaluation: "Held-out",
      retrospective_replay: "Retrospective",
      post_hoc_variant: "Post-hoc",
      calibration_fit: "Calibration fit",
      oracle_characterisation: "Oracle room",
      measured_reference: "Measured ref",
    };
    return labels[cls] || cls;
  }

  function segSwitch(options, active, onSelect, small) {
    const wrap = el("div", { class: small ? "pm-seg pm-seg--sm" : "pm-seg", role: "group" });
    for (const opt of options) {
      const btn = el("button", {
        type: "button",
        "aria-pressed": opt.id === active ? "true" : "false",
        class: opt.id === active ? "is-active" : "",
        text: opt.label,
        onclick: () => onSelect(opt.id),
      });
      wrap.appendChild(btn);
    }
    return wrap;
  }

  function makeTable(headers, rows) {
    const thead = el("thead", null, [
      el("tr", null, headers.map((h) => el("th", { class: h.num ? "pm-num" : "", text: h.label }))),
    ]);
    const tbody = el("tbody", null, rows.map((r) =>
      el("tr", null, r.map((cell, i) => {
        const cls = headers[i] && headers[i].num ? "pm-num" : "";
        if (cell instanceof Node) return el("td", { class: cls }, [cell]);
        return el("td", { class: cls, text: cell === null || cell === undefined ? "—" : String(cell) });
      }))
    ));
    return el("div", { class: "pm-table-wrap" }, [el("table", { class: "pm-table" }, [thead, tbody])]);
  }

  /* Dumbbell / dot-range chart for Card A1 (Step 5 matched i9 cells) */
  function renderDumbbellSvg(evaluation, selectedIdx, onSelect) {
    const W = 500;
    const rowH = 34;
    const topPad = 14;
    const bottomPad = 28;
    const leftPad = 94;
    const rightPad = 22;
    const cells = evaluation.cells || [];
    const H = topPad + cells.length * rowH + bottomPad;

    // Axis range: -55% to +42% covers both CPU ratios (-47.6% to +36.2% CI) and wall ratios
    const minPct = -55;
    const maxPct = 42;
    const xOf = (ratio) => {
      const pct = (ratio - 1.0) * 100.0;
      const clamped = Math.max(minPct, Math.min(maxPct, pct));
      return leftPad + ((clamped - minPct) / (maxPct - minPct)) * (W - leftPad - rightPad);
    };
    const xOfPct = (pct) => leftPad + ((pct - minPct) / (maxPct - minPct)) * (W - leftPad - rightPad);

    const svg = svgEl("svg", {
      viewBox: `0 0 ${W} ${H}`,
      role: "img",
      "aria-label": `${evaluation.title}: Old R4, Distillate Projector, and Measured values with 95% intervals`,
    });

    // Vertical gridlines
    const ticks = [-50, -25, 0, 25, 40];
    for (const t of ticks) {
      const x = xOfPct(t);
      svgEl("line", {
        x1: x, x2: x, y1: topPad - 4, y2: H - bottomPad + 2,
        stroke: t === 0 ? "var(--pm-border-strong)" : "var(--pm-border)",
        "stroke-width": t === 0 ? 1.5 : 1,
        "stroke-dasharray": t === 0 ? null : "2 3",
      }, svg);
      svgEl("text", {
        x: t === 40 ? x - 2 : x,
        y: H - 8,
        "text-anchor": t === 40 ? "end" : "middle",
        fill: "var(--pm-ink-faint)",
        "font-size": "11",
        text: t === 0 ? "+0%" : t > 0 ? `+${t}%` : `−${Math.abs(t)}%`,
      }, svg);
    }

    cells.forEach((cell, idx) => {
      const cy = topPad + idx * rowH + rowH / 2;
      const xR4 = xOf(cell.predictions.r4);
      const xProj = xOf(cell.predictions.distillate_projector);
      const xMeas = xOf(cell.measured);
      const xLo = xOf(cell.ci95[0]);
      const xHi = xOf(cell.ci95[1]);

      const g = svgEl("g", { style: "cursor:pointer" }, svg);
      g.addEventListener("click", () => onSelect(idx));

      if (idx === selectedIdx) {
        svgEl("rect", {
          x: 2, y: cy - rowH / 2 + 2, width: W - 4, height: rowH - 4,
          rx: 5, fill: "var(--pm-surface)",
        }, g);
      }

      // Row label
      svgEl("text", {
        x: 6, y: cy + 4,
        fill: "var(--pm-ink)",
        "font-size": "12",
        "font-weight": "700",
        text: cell.label,
      }, g);

      // Connecting span from R4 to Measured (muted) and Projector to Measured (teal)
      svgEl("line", {
        x1: xR4, x2: xMeas, y1: cy, y2: cy,
        stroke: "var(--pm-slate-soft)", "stroke-width": 2,
      }, g);
      svgEl("line", {
        x1: xProj, x2: xMeas, y1: cy, y2: cy,
        stroke: "var(--pm-teal-mid)", "stroke-width": 2.4,
      }, g);

      // Measured 95% CI whisker
      svgEl("line", {
        x1: xLo, x2: xHi, y1: cy, y2: cy,
        stroke: "var(--pm-amber)", "stroke-width": 3, "stroke-linecap": "round",
      }, g);

      // R4 diamond (shape distinguishes from circle even without hue)
      svgEl("path", {
        d: `M${xR4},${cy - 4.8}L${xR4 + 4.8},${cy}L${xR4},${cy + 4.8}L${xR4 - 4.8},${cy}Z`,
        fill: "var(--pm-grey)",
      }, g);

      // Projector circle
      svgEl("circle", {
        cx: xProj, cy, r: 4.8,
        fill: "var(--pm-teal)",
      }, g);

      // Measured amber circle with crisp dark stroke
      svgEl("circle", {
        cx: xMeas, cy, r: 5.5,
        fill: "var(--pm-amber-bright)",
        stroke: "var(--pm-amber-ink)",
        "stroke-width": 1.3,
      }, g);

      // Native SVG tooltip
      const title = svgEl("title", {
        text: `${cell.label} (${cell.workers}): measured ${cell.measured.toFixed(4)} [${cell.ci95[0].toFixed(4)}, ${cell.ci95[1].toFixed(4)}], Projector ${cell.predictions.distillate_projector.toFixed(4)} (${fmtSigned(cell.error_pp.distillate_projector, 1, " pp")}), Old R4 ${cell.predictions.r4.toFixed(4)} (${fmtSigned(cell.error_pp.r4, 1, " pp")})`,
      }, g);
      void title;
    });

    return el("div", { class: "pm-svg-box" }, [svg]);
  }

  const fmtCount = (range, decimals) => {
    if (!range) return "—";
    const [a, b] = range.map((v) => v.toFixed(decimals));
    return a === b ? a : `${a}–${b}`;
  };

  /* One release, measured or only counted (data.releases; research/cost-map/calibrations/) */
  function renderReleases(root, data, state, rerender) {
    const releases = data.releases;
    const item = releases.items.find((i) => i.version === state.release) || releases.items[0];
    const route = item.routes[state.route] || Object.values(item.routes)[0];
    const timed = route.wall_ms !== undefined;
    const statusText = {
      measured: "Measured",
      provisional: "Provisional stage split",
      not_measured: "Not measured yet",
    };
    const says = {
      measured:
        `Measured ${item.measured_on} on an i9-10900K. The release's own build was sampled. The same sampling of ` +
        `v${item.reference && item.reference.release} agreed with the counters read inside that release.`,
      provisional:
        `Measured ${item.measured_on} on an i9-10900K. The whole-call times stand, but the split into stages is not confirmed: the same sampling of ` +
        `v${item.reference && item.reference.release} was not shown to agree with the counters read inside that release (${item.reference && item.reference.verdict}).`,
      not_measured: "Its work has been counted, but no time or price has been measured. Earlier releases' prices are not carried over to it.",
    };
    const newer = releases.current_version !== item.version && !releases.current_measured;
    root.appendChild(el("div", { class: `pm-banner pm-banner--${item.status}`, role: "status" }, [
      el("span", { class: "pm-banner__badge", text: `v${item.version} · ${statusText[item.status]}` }),
      el("span", {
        class: "pm-banner__text",
        text: says[item.status] + (newer ? ` The current release, v${releases.current_version}, is not measured.` : ""),
      }),
    ]));

    root.appendChild(el("div", { class: "pm-filters" }, [
      releases.items.length > 1
        ? segSwitch(
            releases.items.map((i) => ({ id: i.version, label: `v${i.version}` })), item.version,
            (id) => { state.release = id; rerender(); }, true)
        : null,
      segSwitch(
        Object.entries(item.routes).map(([id, r]) => ({ id, label: r.label })), state.route,
        (id) => { state.route = id; rerender(); }, true),
    ]));

    const kpi = (label, value, sub) => el("div", { class: "pm-kpi" }, [
      el("p", { class: "pm-kpi__eyebrow", text: label }),
      el("p", { class: "pm-kpi__value", text: value }),
      el("p", { class: "pm-kpi__sub", text: sub }),
    ]);
    if (timed) {
      const h = item.held_out;
      root.appendChild(el("div", { class: "pm-kpis" }, [
        kpi("Speed", `${route.gb_per_s.toFixed(2)} GB/s`,
          `${route.wall_ms.toFixed(1)} ms for ${(route.output_bytes / 1e6).toFixed(0)} MB (95% interval ${route.wall_ms_interval.map((v) => v.toFixed(1)).join("–")} ms)`),
        kpi("Processors busy", route.processors.toFixed(2), "average over the call"),
        kpi("Held-out error", `${h.mean_abs_error_pct.toFixed(1)}%`,
          `mean absolute, all routes; ${h.worst_abs_error_pct.toFixed(1)}% at worst. Bias ${fmtSigned(h.bias_pct, 1, "%")}` +
          `${h.bias_pct < 0 ? ", so predictions were too fast" : ""}. By file size alone, a mean of ${h.by_bytes_mean_abs_error_pct.toFixed(1)}%`),
      ]));
    }

    const measure = timed ? (s) => s.cpu_ms || 0 : (s) => (s.instructions_per_byte ? s.instructions_per_byte[1] : 0);
    const shown = route.stages.filter((s) => measure(s) >= 0.0005);
    const top = Math.max(...shown.map(measure));
    const bars = shown.map((s) => {
      const code = timed ? measure(s) - s.kernel_ms : measure(s);
      const kernel = timed ? s.kernel_ms : 0;
      const tip = timed
        ? `${s.label}: ${s.cpu_ms.toFixed(1)} ms of processor time (95% interval ${s.cpu_ms_interval.map((v) => v.toFixed(1)).join("–")}), ` +
          `${s.share_pct.toFixed(1)}% of the route, ${kernel.toFixed(1)} ms of it in the kernel`
        : `${s.label}: ${fmtCount(s.instructions_per_byte, 3)} instructions an output byte`;
      const fill = (v, color) => (v / top < 0.002 ? null : el("div", { class: "pm-stack__fill", style: `width:${((v / top) * 100).toFixed(2)}%;background:var(${color})` }));
      return el("div", { class: "pm-bar-row pm-bar-row--stage", title: tip }, [
        el("span", { class: "pm-bar-row__label", text: s.label }),
        el("div", { class: "pm-stack" }, [fill(code, "--pm-code"), fill(kernel, "--pm-kernel")]),
        el("span", { class: "pm-bar-row__val", text: timed ? `${s.cpu_ms.toFixed(1)} ms` : fmtCount(s.instructions_per_byte, 2) }),
      ]);
    });
    root.appendChild(el("section", { class: "pm-card pm-card--full", "aria-labelledby": "pm-r1-title" }, [
      el("div", null, [
        el("p", { class: "pm-card__eyebrow", text: `v${item.version} · ${route.label}` }),
        el("h2", { id: "pm-r1-title", class: "pm-card__title", text: timed ? "Where the processor time goes" : "Where the instructions go" }),
      ]),
      el("p", {
        class: "pm-card__sub",
        text: timed
          ? state.route === "one" ? "One thread, so the stages add up to the elapsed time." : "Summed over all threads, so the stages add up to more than the elapsed time."
          : "Instructions an output byte, counted under Callgrind. This is work, not time.",
      }),
      timed ? el("ul", { class: "pm-legend" }, [
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-code)" }), "The decoder's own code"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-kernel)" }), "The kernel on its behalf, mostly giving out fresh memory"]),
      ]) : null,
      el("div", { class: "pm-bars" }, bars),
    ]));

    const headers = [{ label: "Stage" }];
    if (timed) headers.push({ label: "Share", num: true }, { label: "Price of its own code" }, { label: "Instructions a cycle", num: true }, { label: "Branch misses", num: true });
    headers.push({ label: "Instructions a byte", num: true }, { label: "L1 misses a kB (simulated)", num: true });
    root.appendChild(el("section", { class: "pm-card pm-card--full", "aria-labelledby": "pm-r2-title" }, [
      el("div", null, [
        el("p", { class: "pm-card__eyebrow", text: `v${item.version} · ${route.label}` }),
        el("h2", { id: "pm-r2-title", class: "pm-card__title", text: timed ? "Prices and counted work" : "Counted work" }),
      ]),
      makeTable(headers, route.stages.filter((s) => s.cpu_ms || (s.instructions_per_byte && s.instructions_per_byte[1] >= 0.0005)).map((s) => {
        const row = [s.label];
        if (timed) {
          const c = s.counters;
          row.push(
            s.cpu_ms === undefined ? "—" : `${s.share_pct.toFixed(1)}%`,
            s.ns_per_unit === undefined ? "—" : `${s.ns_per_unit.toPrecision(3)} ns per ${s.unit}`,
            c && c.ipc !== undefined ? c.ipc.toFixed(2) : "—",
            c && c.branch_miss_pct !== undefined ? `${c.branch_miss_pct.toFixed(1)}%` : "—");
        }
        row.push(fmtCount(s.instructions_per_byte, 3), fmtCount(s.l1_misses_per_kb, 2));
        return row;
      })),
      el("p", {
        class: "pm-footnote",
        text:
          (timed ? "Prices are averages over the calibration file and reproduce its time by construction, which says nothing of their accuracy. " : "") +
          (route.counts_exact
            ? "The counts repeat exactly."
            : "At ten threads the blocks are shared out as threads come free, so counts are the range of two runs."),
      }),
    ]));

    if (timed) {
      root.appendChild(el("section", { class: "pm-card pm-card--full", "aria-labelledby": "pm-r3-title" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: "Held-out validation" }),
          el("h2", { id: "pm-r3-title", class: "pm-card__title", text: "Files the prices had not seen" }),
        ]),
        el("p", {
          class: "pm-card__sub",
          text: "Two pieces of another Wikidata dump. Each time was predicted, and the prediction written down, before the file was timed. Same machine, day and release.",
        }),
        makeTable(
          [{ label: "File" }, { label: "Predicted", num: true }, { label: "Measured", num: true }, { label: "Error", num: true }, { label: "Error by file size alone", num: true }],
          route.held_out.map((c) => [c.file, `${c.wall_ms.toFixed(1)} ms`, `${c.measured_ms.toFixed(1)} ms`, fmtSigned(c.error_pct, 1, "%"), fmtSigned(c.by_bytes_error_pct, 1, "%")])),
      ]));
      const ref = item.reference.modes[state.route];
      if (!ref) {
        root.appendChild(el("p", {
          class: "pm-footnote",
          text: `v${item.reference.release} has no counters for this route, so its split into stages rests on the other routes' agreement.`,
        }));
      } else {
        root.appendChild(el("section", { class: "pm-card pm-card--full", "aria-labelledby": "pm-r4-title" }, [
          el("div", null, [
            el("p", { class: "pm-card__eyebrow", text: `Check of the method · v${item.reference.release}` }),
            el("h2", { id: "pm-r4-title", class: "pm-card__title", text: "Sampling against counters inside the decoder" }),
          ]),
          el("p", {
            class: "pm-card__sub",
            text: `Share of v${item.reference.release}'s cycles in each group of stages. Time in the C library counts for the stage that called it, on both sides. The limit is ${item.reference.points} points, which tests the large groups and says little of the small ones.`,
          }),
          makeTable(
            [{ label: "Group" }, { label: "Sampled", num: true }, { label: "Counters, December 2026", num: true }, { label: "Difference", num: true }],
            Object.entries(ref.groups).map(([k, g]) => [k, `${g.sampled_pct.toFixed(1)}%`, `${g.bracketed_pct.toFixed(1)}%`, fmtSigned(g.sampled_pct - g.bracketed_pct, 1, " points")])),
          ref.apart.length ? el("p", {
            class: "pm-footnote",
            text: `Apart by more than ${item.reference.points} points: ${ref.apart.join(", ")}.`,
          }) : null,
        ]));
      }
    }
    if (item.scheduling) renderScheduling(root, item.scheduling, state.route, route.label.replace(/, \d+ threads?$/, ""));
    else if (timed && releases.scheduling_release) {
      const at = releases.scheduling_release;
      root.appendChild(pmCard("pm-s6-title", `Tested at v${at}`, "Who works, who waits, and what the model misses",
        `These tests and the audit of earlier prices were made at v${at}. They have not been run at v${item.version}.`,
        el("div", { class: "pm-filters" }, [segSwitch([{ id: at, label: `See them at v${at}` }], null, (id) => {
          state.release = id;
          rerender();
          const first = root.querySelector("#pm-s2-title, #pm-s1-title, #pm-s3-title");
          if (first) first.scrollIntoView({ block: "center" });
        }, true)])));
    }
    const audited = data.provenance.price_entries.find((e) => e.migration);
    if (timed && audited && audited.migration.release === `v${item.version}`) {
      renderOldPrices(root, data.provenance, Object.fromEntries(Object.values(item.routes).flatMap((r) => r.stages.map((s) => [s.id, s.label]))));
    }
    root.appendChild(el("p", {
      class: "pm-footer",
      text: `Source: ${item.source} at commit ${item.commit.slice(0, 8)}.${item.evidence ? ` Raw run: ${item.evidence}.` : ""}`,
    }));
  }

  const pmCard = (id, eyebrow, title, sub, ...body) =>
    el("section", { class: "pm-card pm-card--full", "aria-labelledby": id }, [
      el("div", null, [
        el("p", { class: "pm-card__eyebrow", text: eyebrow }),
        el("h2", { id, class: "pm-card__title", text: title }),
      ]),
      el("p", { class: "pm-card__sub", text: sub }),
      ...body,
    ]);
  const fmtRange = (r) => `${r[0].toFixed(1)}–${r[1].toFixed(1)}`;

  /* The model that replays each route's scheduling: frozen predictions, and the i9 run's times once scored */
  function renderScheduling(root, sched, routeId, label) {
    const route = sched.routes[routeId];
    const score = sched.score;
    if (route) {
      const headers = [{ label: "File" }, { label: "Threads", num: true }, { label: "Predicted (ms)", num: true }, { label: "90% interval", num: true }];
      if (score) headers.push({ label: "Measured (ms)", num: true }, { label: "Error", num: true });
      headers.push({ label: "By dividing processor time (ms)", num: true });
        const sum = score && score.held_out;
      const wrong = score ? score.interventions.filter((i) => !i.agrees).length : 0;
      const over = score ? [["bias_pct", "bias"], ["mean_abs_pct", "mean error"], ["worst_pct", "worst error"]].filter(([k]) => Math.abs(sum[k]) > score.limits[k]) : [];
      const missed = [
        ...over.map(([k, name]) => `its ${name} is over the limit of ${score.limits[k]}%`),
        ...(wrong ? [`${wrong} of ${score.interventions.length} tests of cause disagreed`] : []),
      ];
      root.appendChild(pmCard("pm-s1-title", `Replayed scheduling · ${label}`, score ? "Three more files, predicted and then timed" : "Three more files, predicted and not yet timed",
        "This model plays out which thread takes which block and when it has to wait, instead of dividing processor time by a fixed number. " +
        (score
          ? `On all routes at 2 to 20 threads its bias was ${fmtSigned(sum.bias_pct, 1, "%")}, its mean absolute error ${sum.mean_abs_pct.toFixed(1)}% and its worst ${sum.worst_pct.toFixed(1)}%. ` +
            `${score.coverage.covered} of ${score.coverage.of} times fell inside the predicted interval. At ten threads its mean error was ${score.held_out_ten.mean_abs_pct.toFixed(1)}%, ` +
            `where dividing processor time gave ${score.old_rule_ten.mean_abs_pct.toFixed(1)}%. Verdict under the rule written before the run: ${score.verdict}` +
            ({ PASS: ".", PARTIAL: `. It beat the division at ten threads, but ${missed.join(" and ")}.`, FAIL: ". It did not beat the division at ten threads." }[score.verdict])
          : "The predictions were frozen before the run that will check them, so there is no error to show yet."),
        makeTable(headers, route.cells.map((c) => [
          c.file, c.threads + (c.borrowed_price ? " *" : ""), c.wall_ms.toFixed(1), fmtRange(c.interval_90),
          ...(score ? [`${c.measured_ms.toFixed(1)} (${fmtRange(c.measured_interval)})`, fmtSigned(c.error_pct, 1, "%")] : []),
          c.divided_ms ? c.divided_ms.toFixed(1) : "—",
        ])),
        el("p", { class: "pm-footnote", text: "* One worker runs an older kernel, and its price comes from an earlier release's run. These rows are left out of the verdict. The division was only ever defined at ten threads. Earlier studies had timed c00, so it is also scored apart from the other two." })));
      const a = route.account;
      if (a) {
        const why = { "no block scanned": "for a block to be scanned", window: "held back from running further ahead", "unread output": "for output to be read", "next block": "for the next block in order", "no block left": "with no block left", finished: "after their last block, before the call ended" };
        root.appendChild(pmCard("pm-s2-title", `Replayed scheduling · ${label}`, "Who works and who waits",
          `One call at ten requested threads on the calibration file, as the model replays it: ${a.wall_ms.toFixed(1)} ms, ${a.edge_ms.toFixed(1)} ms of it the unexplained start and end. Times are summed over the threads in a role. They are calculated, not measured.`,
          makeTable([{ label: "Role" }, { label: "Working (ms)", num: true }, { label: "Waiting" }],
            Object.entries(a.roles).map(([role, r]) => [
              { scanner: "Scanner", worker: "Workers", consumer: "Calling thread" }[role], r.busy_ms.toFixed(1),
              Object.entries(r.waits).filter(([, ms]) => ms >= 0.05).map(([k, ms]) => `${ms.toFixed(1)} ms ${why[k]}`).join("; ") || "—",
            ]))));
      }
    }
    if (score) {
      const does = { "refuse-29": "Let more blocks use the fast kernel", "scan+100us": "0.1 ms more a block in the scanner", "work+200us": "0.2 ms more a block in the workers", "consume+100us": "0.1 ms more a block in the calling thread" };
      const mine = score.interventions.filter((i) => i.contract === routeId);
      if (mine.length) {
        root.appendChild(pmCard("pm-s5-title", `Replayed scheduling · ${label}`, "Changing one cause at a time",
          "One part of the decoder was slowed or changed by a known amount, and the effect on the whole call compared with the prediction.",
          makeTable([{ label: "Change" }, { label: "File" }, { label: "Threads", num: true }, { label: "Work added (ms)", num: true }, { label: "Predicted (ms)", num: true }, { label: "Measured (ms)", num: true }, { label: "Agrees" }],
            mine.map((i) => [does[i.id] || i.id, i.file, i.threads, i.added_ms ? i.added_ms.toFixed(1) : "—", fmtSigned(i.delta_ms, 1, ""),
              `${fmtSigned(i.measured_ms, 1, "")} (${i.measured_interval.map((v) => fmtSigned(v, 1, "")).join(" to ")})`,
              !i.agrees ? "No" : i.tests.seen || i.tests.not_shared ? "Yes" : "Yes, but a weak test"])),
          el("p", { class: "pm-footnote", text: "A weak test is one that noise alone could have passed, because no effect was predicted or its interval reached zero." })));
      }
    }
    root.appendChild(pmCard("pm-s3-title", "Coverage", "Costs the model does not price well",
      "Each of these can make a prediction wrong in a way its interval may not show.",
      makeTable([{ label: "Cost" }, { label: "State" }], sched.uncovered.map((u) => [u.cost, u.state]))));
  }

  /* What became of the hand-registered prices at this release */
  function renderOldPrices(root, prov, stages) {
    const entries = prov.price_entries.filter((e) => e.migration);
    if (!entries.length) return;
    const now = { split: "Split between measured stages", aggregate: "Measured together", replace: "Replaced by a measured stage", retire: "Retired", unpriced: "No current price" };
    const lapsed = entries.filter((e) => e.effective_status === "invalidated").length;
    root.appendChild(pmCard("pm-s4-title", "Price provenance", `What became of the ${entries.length} earlier prices`,
      `${lapsed === entries.length ? "All of them" : `${lapsed} of ${entries.length}`} have lapsed, because the code they priced has changed since. None is used in the predictions above, which take this release's own measured stages.`,
      makeTable([{ label: "Earlier price" }, { label: "Measured at" }, { label: "Now" }, { label: "Measured stages that hold its cost" }],
        entries.map((e) => {
          const ids = new Set(Object.values(e.migration.cells).flatMap((c) => Object.keys(c.stages)));
          return [e.price, e.measured_at.slice(0, 8), now[e.migration.disposition] || e.migration.disposition, [...ids].map((i) => stages[i] || i).join(", ") || "—"];
        }))));
  }

  function renderReadout(root, data, state, rerender) {
    const evals = Object.fromEntries(data.evaluations.map((e) => [e.id, e]));
    const prov = data.provenance;
    const eff = prov.summary_counts.effective_on_target;
    const reg = prov.summary_counts.registered;

    // Top provenance status banner
    const banner = el("div", { class: "pm-banner", role: "status" }, [
      el("span", {
        class: "pm-banner__badge",
        text: eff.invalidated > 0 ? "Archived example" : eff.unknown > 0 ? "Unverified receipts" : "Current receipts",
      }),
      el("span", {
        class: "pm-banner__text",
        text:
          `18–19 Dec & v${prov.cost_map_profile_release} receipts · v${data.project.current_version} ` +
          `(${data.project.current_commit.slice(0, 8)}): ` +
          `${eff.invalidated}/${prov.summary_counts.total_prices} registered prices invalidated on ${prov.target_ref}` +
          `${eff.unknown > 0 ? `, ${eff.unknown} could not be checked` : ""} (` +
          `v0.5.24 oracle receipt ${prov.oracle_receipt.live_state}).`,
      }),
      el("a", { class: "pm-banner__link", href: "#pm-provenance", text: "Provenance ↓" }),
    ]);
    root.appendChild(banner);

    // 3-up KPI strip
    const kCpu = data.kpis.forecast_error_i9_cpu_ratio;
    const kCov = data.kpis.trace_coverage;
    const kUtil = data.kpis.worker_utilisation_i9;
    const kpiRow = el("div", { class: "pm-kpis" }, [
      el("div", { class: "pm-kpi" }, [
        el("p", { class: "pm-kpi__eyebrow", text: kCpu.label }),
        el("p", {
          class: "pm-kpi__value",
          text: `${kCpu.old_mae_pp.toFixed(1)} → ${kCpu.new_mae_pp.toFixed(1)} pp`,
        }),
        el("p", { class: "pm-kpi__sub", text: kCpu.sublabel }),
      ]),
      el("div", { class: "pm-kpi" }, [
        el("p", { class: "pm-kpi__eyebrow", text: kCov.label }),
        el("p", { class: "pm-kpi__value", text: `${kCov.covered} / ${kCov.total}` }),
        el("p", { class: "pm-kpi__sub", text: kCov.sublabel }),
      ]),
      el("div", { class: "pm-kpi" }, [
        el("p", { class: "pm-kpi__eyebrow", text: kUtil.label }),
        el("p", { class: "pm-kpi__value", text: `${Math.round(kUtil.timed_pct)}%` }),
        el("p", { class: "pm-kpi__sub", text: kUtil.sublabel }),
      ]),
    ]);
    root.appendChild(kpiRow);
    root.appendChild(el("h2", { id: "pm-overview", class: "pm-sr-only", text: "Model overview" }));

    // ROW 1: Card A1 (Validation) + Card B1 (Work, wait and overlap)
    const activeStep5 = state.step5Metric === "wall" ? evals.step5_i9_wall_ratio : evals.step5_i9_cpu_ratio;
    const selCell = activeStep5.cells[state.step5Selected] || activeStep5.cells[0];

    const cardA1 = el("section", { class: "pm-card", "aria-labelledby": "pm-a1-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: "Validation · Frozen predictions" }),
          el("h3", { id: "pm-a1-title", class: "pm-card__title", text: "How much closer did we get?" }),
        ]),
        segSwitch(
          [{ id: "cpu", label: "CPU ratio" }, { id: "wall", label: "Wall ratio" }],
          state.step5Metric,
          (id) => { state.step5Metric = id; state.step5Selected = 0; rerender(); },
          true
        ),
      ]),
      el("p", {
        class: "pm-card__sub",
        text:
          state.step5Metric === "cpu"
            ? "CPU-time change · i9 · same five historical cells (MAE in percentage points; 95% CIs shown)."
            : "Wall-time change · i9 · same five historical cells (separate metric, never averaged with CPU ratios).",
      }),
      el("p", { class: "pm-footnote", text: activeStep5.hindsight_note }),
      el("ul", { class: "pm-legend" }, [
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-grey);border-radius:1px;transform:rotate(45deg)" }), "Old R4"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-teal)" }), "Projector"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-amber-bright);border:1px solid var(--pm-amber-ink)" }), "Measured (95% CI)"]),
      ]),
      renderDumbbellSvg(activeStep5, state.step5Selected, (idx) => {
        state.step5Selected = idx;
        rerender();
      }),
      el("div", { class: "pm-stage-inspector" }, [
        el("strong", { text: `${selCell.label} (${selCell.workers}): ` }),
        `measured ${selCell.measured.toFixed(4)} (${fmtPctDelta(selCell.measured)}, 95% CI ${selCell.ci95[0].toFixed(4)}–${selCell.ci95[1].toFixed(4)}) · ` +
        `Projector ${selCell.predictions.distillate_projector.toFixed(4)} (${fmtSigned(selCell.error_pp.distillate_projector, 2, " pp")}) · ` +
        `Old R4 ${selCell.predictions.r4.toFixed(4)} (${fmtSigned(selCell.error_pp.r4, 2, " pp")}) · ` +
        `direction: ${selCell.direction_ok.distillate_projector ? "match" : "wrong sign (missed CPU rise)"}.`,
      ]),
      el("div", { class: "pm-callout" }, [
        state.step5Metric === "cpu"
          ? `${activeStep5.summary.mae_reduction_pct.toFixed(0)}% lower MAE (${activeStep5.summary.mae_pp.r4.toFixed(3)} → ${activeStep5.summary.mae_pp.distillate_projector.toFixed(3)} pp). Still the wrong sign for 0.5.1 CPU cost.`
          : `${activeStep5.summary.mae_reduction_pct.toFixed(0)}% lower MAE (${activeStep5.summary.mae_pp.r4.toFixed(3)} → ${activeStep5.summary.mae_pp.distillate_projector.toFixed(3)} pp). All 5 wall-ratio directions match, though gains are over-predicted 2.2–3.5×.`,
      ]),
    ]);

    // Card B1: Work, wait and overlap (VM 233-block archive OR Block 85 combined projector)
    const vmWalk = data.projections.vm_settled_walk;
    const b85 = data.projections.block85_combine;
    const b85Model = b85.models[state.b85Arch] || b85.models.skylake;
    const b85All = b85Model.all;
    const b85Obs = b85.observed_reference;

    const cardB1Children = [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", {
            class: "pm-card__eyebrow",
            text: state.b1Mode === "vm" ? "Static projection · VM archive" : "Retrospective replay · Combined projector · Block 85",
          }),
          el("h3", { id: "pm-b1-title", class: "pm-card__title", text: "Work, wait and overlap" }),
        ]),
        segSwitch(
          [{ id: "vm", label: "VM 233 blocks" }, { id: "b85", label: "Block 85 combine" }],
          state.b1Mode,
          (id) => { state.b1Mode = id; rerender(); },
          true
        ),
      ]),
    ];

    if (state.b1Mode === "vm") {
      const maxScale = vmWalk.no_overlap_upper_us;
      const barItem = (label, val, color, sep) =>
        el("div", { class: sep ? "pm-bar-row pm-bar-row--sep" : "pm-bar-row" }, [
          el("span", { class: "pm-bar-row__label", text: label }),
          el("div", { class: "pm-bar-row__track" }, [
            el("div", {
              class: "pm-bar-row__fill",
              style: `width:${Math.min(100, (val / maxScale) * 100).toFixed(1)}%;background:${color}`,
            }),
          ]),
          el("span", { class: "pm-bar-row__val", text: `${val.toFixed(1)} µs` }),
        ]);

      cardB1Children.push(
        el("p", {
          class: "pm-card__sub",
          text: `Settled walk · warm · 1T · mean across ${vmWalk.blocks} blocks. Independent bounds, not additive.`,
        }),
        el("div", { class: "pm-bars" }, [
          barItem("Core issue floor", vmWalk.core_issue_floor_us, "var(--pm-teal)", false),
          barItem("Memory replay", vmWalk.memory_replay_us, "var(--pm-slate)", false),
          barItem("Dependent span", vmWalk.dependent_span_us, "var(--pm-slate-soft)", false),
          barItem("Measured minimum", vmWalk.measured_min_us, "var(--pm-amber-bright)", true),
        ]),
        el("div", { class: "pm-scale-note", text: `0–${vmWalk.no_overlap_upper_us.toFixed(0)} µs · no-overlap bound` }),
        el("div", { class: "pm-mini-tiles" }, [
          el("div", { class: "pm-mini-tile" }, [
            el("div", { class: "pm-mini-tile__val", text: `${vmWalk.full_overlap_us.toFixed(1)} µs` }),
            el("div", { class: "pm-mini-tile__lbl", text: "Full-overlap estimate · max(core, mem)" }),
          ]),
          el("div", { class: "pm-mini-tile" }, [
            el("div", { class: "pm-mini-tile__val", text: `${vmWalk.mae_vs_min_us.toFixed(1)} µs` }),
            el("div", { class: "pm-mini-tile__lbl", text: "MAE vs measured blocks (time unit)" }),
          ]),
        ]),
        el("p", { class: "pm-footnote" }, [
          el("strong", { text: "Phase-aware replay: " }),
          `${vmWalk.mean_measured_over_predicted.toFixed(2)}× → ${vmWalk.phase_aware_measured_over_predicted.toFixed(3)}× (same archive). ${vmWalk.phase_aware_note}`,
        ])
      );
    } else {
      const maxScale = Math.max(b85All.serial_us, b85Obs.median_us) * 1.05;
      const barItem = (label, val, color, sep) =>
        el("div", { class: sep ? "pm-bar-row pm-bar-row--sep" : "pm-bar-row" }, [
          el("span", { class: "pm-bar-row__label", text: label }),
          el("div", { class: "pm-bar-row__track" }, [
            el("div", {
              class: "pm-bar-row__fill",
              style: `width:${Math.min(100, (val / maxScale) * 100).toFixed(1)}%;background:${color}`,
            }),
          ]),
          el("span", { class: "pm-bar-row__val", text: `${val.toFixed(1)} µs` }),
        ]);

      cardB1Children.push(
        el("div", { style: "display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:0.4rem" }, [
          el("p", {
            class: "pm-card__sub",
            text: `Block 85 (m=101,980) @ ${b85Model.clock_ghz} GHz · Named projections, not additive wall shares or confidence bounds.`,
          }),
          segSwitch(
            [{ id: "skylake", label: "Skylake (d=4)" }, { id: "emeraldrapids", label: "Emerald Rapids (d=6)" }],
            state.b85Arch,
            (id) => { state.b85Arch = id; rerender(); },
            true
          ),
        ]),
        el("div", { class: "pm-bars" }, [
          barItem("Core issue time", b85All.core_us, "var(--pm-teal)", false),
          barItem("Memory replay", b85All.mem_us, "var(--pm-slate)", false),
          barItem("Miss penalty (replay − L1)", b85All.miss_penalty_us, "var(--pm-teal-mid)", false),
          barItem("Overlap · max(core, mem)", b85All.overlap_us, "var(--pm-teal-pale)", true),
          barItem("Core + miss penalty", b85All.serial_us, "var(--pm-ink-muted)", false),
        ]),
        el("p", { class: "pm-footnote", text: b85.validation_note }),
        el("div", { class: "pm-callout pm-callout--warn" }, [
          el("strong", { text: `Dominance (${state.b85Arch}): ` }),
          `${b85All.dominant}. `,
          el("strong", { text: "Separate observed VM block 85: " }),
          `min ${b85Obs.min_us.toFixed(1)} µs · p25 ${b85Obs.p25_us.toFixed(1)} µs · median ${b85Obs.median_us.toFixed(1)} µs.`,
        ])
      );
    }

    const cardB1 = el("section", { class: "pm-card", "aria-labelledby": "pm-b1-title" }, cardB1Children);
    root.appendChild(el("div", { class: "pm-grid" }, [cardA1, cardB1]));

    // ROW 2: Card C1 (PMU top-down slots) + Card C2 (Station accounting residual)
    const tdRoot = data.machine_observations.topdown_slots;
    const tdMode = tdRoot.modes[state.tdMode] || tdRoot.modes["10t_stream"];
    const selStage = tdMode.stages[state.tdStageIdx] || tdMode.stages[0];

    const stackList = el("div", { class: "pm-stack-list" }, tdMode.stages.map((st, idx) => {
      const row = el("div", {
        class: idx === state.tdStageIdx ? "pm-stack-row is-selected" : "pm-stack-row",
        tabindex: "0",
        role: "button",
        onclick: () => { state.tdStageIdx = idx; rerender(); },
        onkeydown: (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); state.tdStageIdx = idx; rerender(); } },
      }, [
        el("span", { class: "pm-stack-row__name", text: st.label }),
        el("div", {
          class: "pm-stack-bar",
          title: `${st.label}: Retiring ${st.retiring_pct}%, Front end ${st.fe_bound_pct}%, Back end ${st.be_bound_pct}%, Bad spec ${st.bad_spec_pct}%`,
        }, [
          el("div", { class: "pm-stack-seg pm-stack-seg--ret", style: `width:${Math.max(0, st.retiring_pct)}%` }),
          el("div", { class: "pm-stack-seg pm-stack-seg--fe", style: `width:${Math.max(0, st.fe_bound_pct)}%` }),
          el("div", { class: "pm-stack-seg pm-stack-seg--be", style: `width:${Math.max(0, st.be_bound_pct)}%` }),
          el("div", { class: "pm-stack-seg pm-stack-seg--bs", style: `width:${Math.max(0, st.bad_spec_pct)}%` }),
        ]),
        el("span", { class: "pm-stack-row__be", text: `${Math.round(st.be_bound_pct)}%` }),
      ]);
      return row;
    }));

    const modeEyebrows = {
      "10t_stream": "Physical reference · v0.5.33 / i9 / ×4 / 10T stream",
      "10t_direct": "Physical reference · v0.5.33 / i9 / ×4 / 10T direct",
      "1t": "Physical reference · v0.5.33 / i9 / ×4 / 1T",
    };

    const cardC1 = el("section", { class: "pm-card", "aria-labelledby": "pm-c1-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: modeEyebrows[state.tdMode] || modeEyebrows["10t_stream"] }),
          el("h3", { id: "pm-c1-title", class: "pm-card__title", text: "What is each CPU stage doing?" }),
        ]),
        segSwitch(
          [{ id: "10t_stream", label: "10T stream" }, { id: "10t_direct", label: "10T direct" }, { id: "1t", label: "1T" }],
          state.tdMode,
          (id) => { state.tdMode = id; state.tdStageIdx = 0; rerender(); },
          true
        ),
      ]),
      el("p", { class: "pm-card__sub", text: tdMode.note }),
      el("ul", { class: "pm-legend" }, [
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-teal)" }), "Retiring"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-teal-pale)" }), "Front end"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-slate)" }), "Back end"]),
        el("li", null, [el("span", { class: "pm-dot", style: "background:var(--pm-amber-bright)" }), "Bad spec"]),
      ]),
      el("div", { class: "pm-stack-head" }, [
        el("span", { text: "Stage" }),
        el("span", { text: "Top-down CPU slots (100%)" }),
        el("span", { text: "BE %" }),
      ]),
      stackList,
      el("div", { class: "pm-stage-inspector" }, [
        el("strong", { text: `${selStage.label}: ` }),
        `Retiring ${selStage.retiring_pct.toFixed(1)}% · FE ${selStage.fe_bound_pct.toFixed(1)}% · BE ${selStage.be_bound_pct.toFixed(1)}% · Bad spec ${selStage.bad_spec_pct.toFixed(1)}% · ` +
        `IPC ${selStage.ipc.toFixed(2)} · Br-miss ${selStage.br_miss_rate_pct.toFixed(2)}% · stage time summed over threads ${selStage.wall_ms_med.toFixed(1)} ms.`,
      ]),
    ]);

    const sa = data.machine_observations.station_accounting;
    const busyPct = sa.worker_timed_share_pct;
    const waitPct = +(100.0 - busyPct).toFixed(1);

    const cardC2 = el("section", { class: "pm-card", "aria-labelledby": "pm-c2-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: "Physical reference · Same streaming scope" }),
          el("h3", { id: "pm-c2-title", class: "pm-card__title", text: "Why are workers waiting?" }),
        ]),
      ]),
      el("p", { class: "pm-card__sub", text: "Per-worker station accounting, not CPU stall slots or projected dependency stalls." }),
      el("div", { class: "pm-util-hero" }, [
        el("span", { class: "pm-util-hero__pct", text: `${Math.round(busyPct)}%` }),
        el("span", { class: "pm-util-hero__lbl", text: "in timed stages" }),
      ]),
      el("div", { class: "pm-util-bar", role: "img", "aria-label": `${sa.worker_timed_stages_ms} ms timed stages (${busyPct}%), ${sa.worker_other_overhead_residual_ms} ms accounting residual (${waitPct}%)` }, [
        el("div", { class: "pm-util-bar__busy", style: `width:${busyPct}%`, text: `${sa.worker_timed_stages_ms.toFixed(1)} ms` }),
        el("div", { class: "pm-util-bar__wait", style: `width:${waitPct}%`, text: `${sa.worker_other_overhead_residual_ms.toFixed(2)} ms` }),
      ]),
      el("div", { class: "pm-util-ends" }, [
        el("span", { text: "Timed worker stages" }),
        el("span", { text: "Accounting residual (other_overhead)" }),
      ]),
      el("ul", { class: "pm-kv" }, [
        el("li", null, [
          el("span", { class: "pm-kv__k", text: "Scanner service (1 thread)" }),
          el("span", { class: "pm-kv__v", text: `${sa.scanner_service_ms.toFixed(1)} ms` }),
        ]),
        el("li", null, [
          el("span", { class: "pm-kv__k", text: `Mean worker span (${sa.workers_count} workers)` }),
          el("span", { class: "pm-kv__v", text: `${sa.worker_mean_span_ms.toFixed(1)} ms` }),
        ]),
        el("li", null, [
          el("span", { class: "pm-kv__k", text: "Delivery / reader thread" }),
          el("span", { class: "pm-kv__v", text: `${sa.reader_delivery_ms.toFixed(1)} ms` }),
        ]),
        el("li", null, [
          el("span", { class: "pm-kv__k", text: "Binding station" }),
          el("span", { class: "pm-kv__v", text: sa.binding_station }),
        ]),
      ]),
      el("div", { class: "pm-callout pm-callout--warn" }, [
        el("strong", { text: "Accounting residual, not a measured stall: " }),
        sa.explanation,
      ]),
    ]);

    root.appendChild(el("div", { class: "pm-grid pm-grid--asym" }, [cardC1, cardC2]));

    // SECTION D: Provenance, Currency & Historical Snapshots
    const snaps = prov.historical_snapshots || [];
    const activeSnap = snaps.find((s) => s.id === state.snapId) || snaps[0];

    const provCardBody = [];
    if (state.provTab === "prices") {
      provCardBody.push(
        makeTable(
          [
            { label: "Price entry" },
            { label: "Registered (v0.5.35)" },
            { label: `Check on ${prov.target_ref}` },
            { label: "Measured / Valid pins" },
            { label: "Source & invalidation detail" },
          ],
          prov.price_entries.map((e) => [
            e.price,
            pill(e.registered_status, e.registered_status),
            pill(e.effective_status, e.live_state),
            `${e.measured_at.slice(0, 8)} / ${e.valid_at.slice(0, 8)}`,
            e.changed && e.changed.length
              ? `${e.source} — changed: ${e.changed.slice(0, 3).join(", ")}${e.changed.length > 3 ? ` (+${e.changed.length - 3} more)` : ""}`
              : e.source,
          ])
        )
      );
    } else {
      provCardBody.push(
        makeTable(
          [
            { label: "Status" },
            { label: "Scope" },
            { label: "Missing / unmeasured coverage" },
            { label: "Reason (never represented as zero)" },
          ],
          prov.missing_coverage.map((g) => [
            pill(g.status, g.status.replace("_", " ")),
            g.scope,
            g.missing_item,
            g.reason,
          ])
        )
      );
    }

    const cardD = el("section", { id: "pm-provenance", class: "pm-card pm-card--full", "aria-labelledby": "pm-d-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: `Provenance & currency · ${prov.target_ref} (v${prov.target_version}, ${prov.target_commit.slice(0, 8)})` }),
          el("h2", { id: "pm-d-title", class: "pm-card__title", text: "How current is our understanding?" }),
        ]),
        segSwitch(
          [
            { id: "prices", label: `Price matrix (${prov.price_entries.length})` },
            { id: "missing", label: `Missing coverage (${prov.missing_coverage.length})` },
          ],
          state.provTab,
          (id) => { state.provTab = id; rerender(); },
          true
        ),
      ]),
      el("p", { class: "pm-card__sub", text: prov.rebuild_notice }),
      el("div", { style: "display:flex;flex-wrap:wrap;gap:0.4rem;align-items:center" }, [
        pill("current", `v${prov.cost_map_profile_release} registered: ${reg.current} current`),
        pill("stale", `${reg.stale} stale`),
        pill("provisional", `${reg.provisional} provisional`),
        pill(eff.invalidated > 0 ? "invalidated" : eff.unknown > 0 ? "unknown" : "current", `On ${prov.target_ref}: ${eff.invalidated} invalidated, ${eff.unknown} unknown`),
        pill(prov.oracle_receipt.live_state, `Oracle receipt (v${prov.oracle_receipt.baseline_version}): ${prov.oracle_receipt.live_state}`),
      ]),
      el("div", { class: "pm-snapshots", role: "group", "aria-label": "Historical snapshots" }, snaps.map((s) =>
        el("button", {
          type: "button",
          class: "pm-snap-btn",
          "aria-pressed": s.id === activeSnap.id ? "true" : "false",
          onclick: () => { state.snapId = s.id; rerender(); },
        }, [s.label])
      )),
      el("div", { class: "pm-snap-detail" }, [
        el("div", { class: "pm-snap-detail__head" }, [
          el("strong", { text: activeSnap.label }),
          el("span", { class: "pm-code-inline", text: `${activeSnap.date} · ${activeSnap.commit}` }),
          pill(activeSnap.status === "invalidated_on_head" ? "invalidated" : activeSnap.status, activeSnap.status.replace(/_/g, " ")),
        ]),
        el("div", { text: `${activeSnap.scope} — ${activeSnap.summary}` }),
        el("div", { style: "margin-top:0.3rem;color:var(--pm-ink-faint);font-size:0.72rem", text: `Artifacts: ${activeSnap.artifacts.join(" · ")}` }),
      ]),
      ...provCardBody,
    ]);
    root.appendChild(cardD);

    // SECTION E: Deep-Dive Accuracy (Chronology, Held-out calibration, Retrospective/OOS, Oracle separation)
    const chrono = evals.chronological_five_cell_cpu_ratio;
    const i9Walk = evals.i9_settled_walk_absolute_us;
    const ccEval = evals.count_calibration_disjoint_holdout;
    const retro = evals.cost_map_retrospective_validation;
    const oracle = data.extensions.oracle_contrasts;
    const oos = data.projections.core_projector_details.oos_ranking;

    let accBody;
    if (state.accTab === "chrono") {
      accBody = makeTable(
        [
          { label: "Model revision" },
          { label: "Date" },
          { label: "Validation class" },
          { label: "5-cell MAE (pp)", num: true },
          { label: "0.5.1 sign" },
          { label: "W10 walk (µs)", num: true },
          { label: "Key finding" },
        ],
        chrono.series.map((s) => [
          s.label,
          s.date,
          pill(s.validation_class, validationLabel(s.validation_class)),
          `${s.mae_pp.toFixed(3)} pp`,
          pill(s.lazy_051_right_sign ? "ok" : "wrong", s.lazy_051_right_sign ? "right sign" : "wrong sign"),
          s.walk_w10_us !== null ? `${s.walk_w10_us.toFixed(1)} µs` : "—",
          s.note,
        ])
      );
    } else if (state.accTab === "holdout") {
      const audit = data.resource_counts.count_calibration_audit;
      const lv = audit.long_visits || {};
      const ev = audit.evac_store_records || {};
      accBody = el("div", { style: "display:flex;flex-direction:column;gap:0.75rem" }, [
        el("div", { class: "pm-callout" }, [
          `Absolute-time accuracy (in µs, separate from pp ratios): VM 233-block walk MAE = ${vmWalk.mae_vs_min_exact_us.toFixed(1)} µs · ` +
          `i9 walk 1W gap = ${i9Walk.summary.w1_gap_us} µs (${i9Walk.summary.w1_predicted_us} vs ${i9Walk.summary.w1_measured_us} µs) · ` +
          `10W gap = ${i9Walk.summary.w10_gap_us} µs (${i9Walk.summary.w10_predicted_us} vs ${i9Walk.summary.w10_measured_us} µs). ` +
          `Count audit: ${lv.missed_by_old_probe} missed long visits (${lv.historical_probe} → ${lv.sealed_original} sealed / ${lv.post_edit_kernel} post-edit); ${ev.lost_if_merged} EVAC records already in recorded trace.`,
        ]),
        makeTable(
          [
            { label: "Target (disjoint w00–05 → w06–11, n=115)" },
            { label: "Old RMSE (µs)", num: true },
            { label: "Corrected, frozen (µs)", num: true },
            { label: "Corrected, refit (µs)", num: true },
            { label: "ΔRMSE refit−old (ns)", num: true },
            { label: "ΔMAE (ns)", num: true },
          ],
          ccEval.cells.map((c) => [
            c.model,
            c.rmse_old_us.toFixed(4),
            c.rmse_frozen_us.toFixed(4),
            c.rmse_refit_us.toFixed(4),
            fmtSigned(c.delta_rmse_ns, 2, " ns"),
            fmtSigned(c.delta_mae_ns, 2, " ns"),
          ])
        ),
      ]);
    } else if (state.accTab === "retro") {
      accBody = el("div", { style: "display:flex;flex-direction:column;gap:0.75rem" }, [
        el("div", { class: "pm-callout pm-callout--warn" }, [
          el("strong", { text: "Regime & OOS honesty: " }),
          `${retro.summary.recombined_regime_note} ${retro.summary.fitted_note} Frozen core-projector OOS on Emerald Rapids (${oos.freeze_commit}): ${oos.verdict}`,
        ]),
        makeTable(
          [
            { label: "Candidate / case" },
            { label: "Scope" },
            { label: "Class" },
            { label: "Ratio of" },
            { label: "Pred ratio", num: true },
            { label: "Measured ratio", num: true },
            { label: "Verdict" },
          ],
          retro.cells.map((c) => {
            const p = c.actual_wall_ratio !== null ? c.pred_wall_ratio : (c.pred_stage_ratio ?? c.pred_wall_ratio);
            const a = c.actual_wall_ratio !== null ? c.actual_wall_ratio : c.actual_stage_ratio;
            return [
              c.name,
              c.scope,
              pill(c.validation_class, validationLabel(c.validation_class)),
              c.ratio_of,
              p !== null && p !== undefined ? p.toFixed(4) : "—",
              a !== null && a !== undefined ? a.toFixed(4) : "—",
              c.verdict,
            ];
          })
        ),
      ]);
    } else {
      accBody = el("div", { style: "display:flex;flex-direction:column;gap:0.75rem" }, [
        el("div", { class: "pm-callout pm-callout--warn" }, [
          el("strong", { text: "Oracle opportunity ≠ predicted implementation cost: " }),
          oracle.distinction_note,
        ]),
        makeTable(
          [
            { label: "Factor / pair (v0.5.24, 12 rounds)" },
            { label: "Kind" },
            { label: "Log-wall saving / I", num: true },
            { label: "95% paired CI", num: true },
            { label: "Approx % room", num: true },
          ],
          [
            ...oracle.singles.map((s) => [
              s.part,
              pill("oracle_characterisation", s.supported_direct ? "Direct room" : "No direct room"),
              fmtSigned(s.log_saving, 4),
              `[${fmtSigned(s.ci95_log[0], 4)}, ${fmtSigned(s.ci95_log[1], 4)}]`,
              fmtSigned(s.approx_pct_saving, 1, "%"),
            ]),
            ...oracle.complementary_pairs.map((p) => [
              p.pair,
              pill("held_out_evaluation", "Complementary pair"),
              `I = ${fmtSigned(p.interaction_log, 4)}`,
              `[${fmtSigned(p.interaction_ci95[0], 4)}, ${fmtSigned(p.interaction_ci95[1], 4)}]`,
              `joint ${fmtSigned(p.joint_approx_pct, 1, "%")}`,
            ]),
          ]
        ),
      ]);
    }

    const cardE = el("section", { id: "pm-accuracy-detail", class: "pm-card pm-card--full", "aria-labelledby": "pm-e-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: "Model accuracy · Separate scopes & validation classes" }),
          el("h2", { id: "pm-e-title", class: "pm-card__title", text: "Chronology, held-out calibration and oracle room" }),
        ]),
        segSwitch(
          [
            { id: "chrono", label: "5-cell chronology" },
            { id: "holdout", label: "Held-out (µs)" },
            { id: "retro", label: "Retrospective & OOS" },
            { id: "oracle", label: "Oracle vs forecast" },
          ],
          state.accTab,
          (id) => { state.accTab = id; rerender(); },
          true
        ),
      ]),
      accBody,
    ]);
    root.appendChild(cardE);

    // SECTION F: Computation Cost, Footprint, Cache Validation & Stage Core Bottlenecks
    const rc = data.resource_counts;
    const coreCal = data.projections.core_projector_details.calibration_1t;
    const hazards = data.projections.core_projector_details.static_hazards;

    let compBody;
    if (state.compTab === "combine") {
      const sklRows = [b85.models.skylake.all, ...b85.models.skylake.stages];
      const emrRows = [b85.models.emeraldrapids.all, ...b85.models.emeraldrapids.stages];
      const rows = (state.b85Arch === "emeraldrapids" ? emrRows : sklRows).map((r) => [
        r.stage,
        r.core_us.toFixed(1),
        r.mem_us.toFixed(1),
        r.miss_penalty_us.toFixed(1),
        r.overlap_us.toFixed(1),
        r.serial_us.toFixed(1),
        r.dominant,
      ]);
      compBody = el("div", { style: "display:flex;flex-direction:column;gap:0.65rem" }, [
        el("div", { style: "display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:0.5rem" }, [
          el("span", { class: "pm-card__sub", text: "Block 85 combined projector, retrospective replay (walk-block85.txt @ 3.5 GHz). Miss penalty = memory replay − all-L1 replay." }),
          segSwitch(
            [{ id: "skylake", label: "Skylake (d=4)" }, { id: "emeraldrapids", label: "Emerald Rapids (d=6)" }],
            state.b85Arch,
            (id) => { state.b85Arch = id; rerender(); },
            true
          ),
        ]),
        makeTable(
          [
            { label: "Stage" },
            { label: "Core (µs)", num: true },
            { label: "Mem replay (µs)", num: true },
            { label: "Miss penalty (µs)", num: true },
            { label: "Overlap max (µs)", num: true },
            { label: "Core + miss (µs)", num: true },
            { label: "Dominance" },
          ],
          rows
        ),
      ]);
    } else if (state.compTab === "cache") {
      compBody = el("div", { style: "display:flex;flex-direction:column;gap:0.75rem" }, [
        el("div", { class: "pm-callout" }, [
          `Machine-independent Open walk footprint (233 blocks): mean ${rc.trace_coverage.whole_walk_footprint_kib_mean} KiB ` +
          `(range ${rc.trace_coverage.whole_walk_footprint_kib_range[0]}–${rc.trace_coverage.whole_walk_footprint_kib_range[1]} KiB). ` +
          `Cachegrind 3.22 check on block 85: D1 misses +0.014%, LL data misses −0.41%. ` +
          `Hardware i9 m1 spill confirmation (default build): 0.98–1.25× LRU prediction across 0.5.9/0.5.10 at 6–7 workers.`,
        ]),
        makeTable(
          [
            { label: "i9 m1 cell (default)" },
            { label: "Workers", num: true },
            { label: "Measured LLC spill", num: true },
            { label: "Predicted DRAM fills", num: true },
            { label: "Spill / pred", num: true },
            { label: "Decode (µs)", num: true },
            { label: "IPC", num: true },
          ],
          rc.i9_spill_confirmation.map((r) => [
            r.tag === "059" ? "v0.5.9 Open" : "v0.5.10 Open",
            r.workers,
            r.spill_measured.toLocaleString("en-US"),
            r.spill_predicted.toLocaleString("en-US"),
            r.spill_over_pred === null ? "— (n=1)" : `${r.spill_over_pred.toFixed(2)}×`,
            r.us_decode.toFixed(1),
            r.ipc.toFixed(2),
          ])
        ),
      ]);
    } else {
      compBody = el("div", { style: "display:flex;flex-direction:column;gap:0.75rem" }, [
        el("div", { class: "pm-callout pm-callout--warn" }, [
          el("strong", { text: "Modelled hazards ≠ measured PMU slots: " }),
          `${coreCal.note} ${hazards.note}`,
        ]),
        makeTable(
          [
            { label: "Stage (1T default)" },
            { label: "i9 cyc/B", num: true },
            { label: "Core cyc/B", num: true },
            { label: "Coverage", num: true },
            { label: "i9 BE % (PMU)", num: true },
            { label: "Modelled loop bottleneck (core projector)" },
          ],
          coreCal.stages.map((s) => [
            s.label,
            s.i9_cyc_per_b.toFixed(3),
            s.core_cyc_per_b.toFixed(3),
            `${Math.round(s.insn_coverage * 100)}%`,
            `${s.i9_backend_pct.toFixed(1)}%`,
            s.modelled_primary_bottleneck || "—",
          ])
        ),
        makeTable(
          [
            { label: "Static hazard audit (47b4dd2d)" },
            { label: "Loop spills (ld / st)", num: true },
            { label: "Loop calls", num: true },
            { label: "Partial fwd", num: true },
            { label: "Cross-iter reload", num: true },
            { label: "Possible partial", num: true },
          ],
          hazards.rows.map((h) => [
            `${h.stage} · ${h.function.split("::").slice(-1)[0]}`,
            `${h.loop_rsp_ld} / ${h.loop_rsp_st}`,
            h.loop_calls,
            h.partial_fwd,
            h.reload_cross,
            h.possible_partial,
          ])
        ),
      ]);
    }

    const cardF = el("section", { id: "pm-computation-detail", class: "pm-card pm-card--full", "aria-labelledby": "pm-f-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: "Computation cost · Projectors, traffic & core hazards" }),
          el("h2", { id: "pm-f-title", class: "pm-card__title", text: "Combined stages, cache validation and loop bottlenecks" }),
        ]),
        segSwitch(
          [
            { id: "combine", label: "Block 85 stages" },
            { id: "cache", label: "Footprint & i9 spill" },
            { id: "core", label: "Core bottlenecks & hazards" },
          ],
          state.compTab,
          (id) => { state.compTab = id; rerender(); },
          true
        ),
      ]),
      compBody,
    ]);
    root.appendChild(cardF);

    // SECTION G: Source Lineage
    const cardG = el("section", { id: "pm-lineage", class: "pm-card pm-card--full", "aria-labelledby": "pm-g-title" }, [
      el("div", { class: "pm-card__top" }, [
        el("div", null, [
          el("p", { class: "pm-card__eyebrow", text: `Generated, not curated · ${data.schema}` }),
          el("h2", { id: "pm-g-title", class: "pm-card__title", text: "Exact source-to-field lineage" }),
        ]),
        el("div", { style: "display:flex;gap:0.5rem;flex-wrap:wrap;font-size:0.75rem" }, [
          el("a", { class: "pm-banner__link", href: "../../assets/performance-model.json", text: "Readout JSON ↗" }),
          el("a", { class: "pm-banner__link", href: "../../assets/data/performance-model-schema.json", text: "Readout schema ↗" }),
        ]),
      ]),
      makeTable(
        [
          { label: "Section" },
          { label: "Rendered fields" },
          { label: "Versioned artifact(s)" },
          { label: "Producing command" },
        ],
        data.source_lineage.map((r) => [r.section, r.field, r.source_path, r.command])
      ),
    ]);
    root.appendChild(cardG);

    // Footer line
    root.appendChild(
      el("p", {
        class: "pm-footer",
        text:
          `Sources: distillate receipts · CFAR-derived projectors · i9 stage counters · cost planner · count-calibration holdout · ` +
          `ideal-parts oracle receipt. Archive scopes are kept separate. Inputs digest: ${data.project.inputs_digest.slice(0, 16)}.`,
      })
    );
  }

  function mount(root, data) {
    const releases = data.releases;
    const state = {
      view: releases.default ? "release" : "records", // a release that was only counted never takes the default
      release: releases.default || (releases.items[0] || {}).version,
      route: "whole",
      step5Metric: "cpu",
      step5Selected: 3, // Highlight 0.5.1 · 10T by default to show sign miss immediately on inspection
      b1Mode: "vm",
      b85Arch: "skylake",
      tdMode: "10t_stream",
      tdStageIdx: 5, // Walk / chase (56% BE)
      provTab: "prices",
      snapId: (data.provenance.historical_snapshots[0] || {}).id || "head_current",
      accTab: "chrono",
      compTab: "combine",
    };

    function rerender() {
      root.textContent = "";
      root.classList.add("pm-root");

      root.appendChild(el("div", { class: "pm-header" }, [
        el("p", { class: "pm-subtitle", text: "How well can we price the decoder?" }),
      ]));
      if (releases.items.length) {
        root.appendChild(el("div", { class: "pm-filters" }, [segSwitch(
          [
            { id: "release", label: releases.default ? `Latest measured release · v${releases.default}` : `v${releases.items[0].version} · work counted` },
            { id: "records", label: "Earlier model records" },
          ],
          state.view,
          (id) => { state.view = id; rerender(); })]));
      }
      if (state.view === "release") renderReleases(root, data, state, rerender);
      else renderReadout(root, data, state, rerender);
    }

    rerender();
  }

  function init() {
    const root = document.getElementById("perf-model-root");
    if (!root || root.dataset.pmMounted === "1") return;
    root.dataset.pmMounted = "1";
    const src = root.dataset.src;
    if (!src) return;
    fetch(src)
      .then((r) => {
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
        return r.json();
      })
      .then((data) => mount(root, data))
      .catch((err) => {
        root.textContent = "";
        root.appendChild(
          el("p", {
            class: "pm-callout pm-callout--warn",
            text: `Interactive readout could not load (${err.message}); the generated evidence summary below gives the full static figures.`,
          })
        );
      });
  }

  if (window.document$ && typeof window.document$.subscribe === "function") {
    window.document$.subscribe(init);
  } else if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
