#!/usr/bin/env python3
"""Render data-backed tables and figures into the decoder stage pages, and check sync.

    python3 docs/scripts/render_stages.py           # update docs/site/stages/*.md & Rust lines in place
    python3 docs/scripts/render_stages.py --write   # explicit write mode (same as default)
    python3 docs/scripts/render_stages.py --check   # fail with exit 1 if pages/data disagree or a symbol disappears

Data sources (all under research/cost-map/results/):
- i9-stage-counters.json  (verified against research/explorations/stage-counters-i9/readback/summary-smt.tsv)
- analysis-summary.json   (233-block regression fits and i9 m3 settled-walk fits)
- i9-floors.json          (PR #3759 i9 cost-planner floor prices and stage headroom)
- block-costs.tsv         (233 Open Wikidata blocks' Lean abstract counts & conservation checks)
- lineage-233.tsv         (A, B, V6, Z elimination lineage audit & timings)
- block.json              (the film's Wikidata block: the chase page's lane figure)
- stage-pages-data.json   (sub-stage splits, Lean symbols, Rust functions, levers, atlas roles)

Every generated region in docs/site/stages/*.md is bounded by:
    <!-- stages:begin BLOCK_ID -->
    ...
    <!-- stages:end BLOCK_ID -->

Running with --check validates every linked Lean declaration at its cited line and resolves
every linked Rust function by name in its source file, so shifting lines in src/ does not
break unrelated PRs while deleting or renaming a cited function still fails. Write mode
regenerates the Rust line numbers in stage-pages-data.json and docs/site/stages/*.md.
"""

from __future__ import annotations

import argparse
import csv
import difflib
import json
import re
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RESULTS_DIR = ROOT / "research" / "cost-map" / "results"
STAGES_DIR = ROOT / "docs" / "site" / "stages"
I9_TSV = ROOT / "research" / "explorations" / "stage-counters-i9" / "readback" / "summary-smt.tsv"

FILM_BLOCK = ROOT / "research" / "explainer-film" / "fixtures" / "block.json"

BLOCK_RE = re.compile(
    r"(<!-- stages:begin ([a-z0-9_-]+) -->\n)(.*?)(<!-- stages:end \2 -->)",
    re.S,
)


def fmt_int(n: float | int) -> str:
    """Format a number as a comma-separated rounded integer."""
    return f"{int(round(n)):,}"


def fmt_pct(v: float, digits: int = 1) -> str:
    """Format a percentage value with fixed decimal places."""
    return f"{v:.{digits}f}%"


def fmt_gcyc(cycles: float) -> str:
    """Format a cycle count in gigacycles."""
    return f"{cycles / 1e9:.3f}"


def fmt_mcyc(cycles: float) -> str:
    """Format a cycle count in megacycles."""
    return f"{cycles / 1e6:.1f}"


def fmt_ns(us_per_unit: float) -> str:
    """Convert microseconds per unit to a formatted nanosecond string."""
    ns = us_per_unit * 1000.0
    if abs(ns) >= 10.0:
        return f"{ns:.1f}"
    return f"{ns:.2f}"


def load_block_costs() -> tuple[list[dict[str, float]], dict[str, dict[str, float]]]:
    """Load the 233 Open Wikidata blocks from block-costs.tsv and summarise each column."""
    path = RESULTS_DIR / "block-costs.tsv"
    rows: list[dict[str, float]] = []
    with path.open() as fh:
        for raw in csv.DictReader(fh, delimiter="\t"):
            if int(raw["is_open"]) != 1:
                continue
            row = {k: float(v) for k, v in raw.items()}
            row["n_over_m"] = row["n"] / row["m"]
            row["removed_mean"] = row["removed_sum"] / row["steps"]
            rows.append(row)

    stats: dict[str, dict[str, float]] = {}
    keys = [
        "n",
        "out_bytes",
        "m",
        "n_over_m",
        "steps",
        "self_close",
        "bot_wins",
        "top_wins",
        "equal",
        "removed_mean",
        "zorich_batches",
        "init_nodes",
        "final_nodes",
        "puts",
        "put_bytes",
        "strips",
        "bands",
        "bands_long",
        "long_spells",
        "evac_codes",
        "huff_syms",
        "mtf_runs",
        "rle1_runs",
    ]
    for k in keys:
        vals = [r[k] for r in rows]
        mean = statistics.fmean(vals)
        sd = statistics.stdev(vals) if len(vals) > 1 else 0.0
        stats[k] = {
            "sum": sum(vals),
            "mean": mean,
            "med": statistics.median(vals),
            "min": min(vals),
            "max": max(vals),
            "cv": (sd / mean) if mean else 0.0,
        }
    return rows, stats


def load_lineage() -> dict[str, dict[str, float]]:
    """Load per-arm elimination lineage totals and slopes from lineage-233.tsv."""
    path = RESULTS_DIR / "lineage-233.tsv"
    with path.open() as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    arms = {
        "A": ("a_med_us", "A (verbatim)"),
        "B": ("b_med_us", "B (unchecked)"),
        "V6": ("v6_med_us", "V6 (reg-hoist 16-bit)"),
        "Z": ("z_med_us", "Z (Zorich batch)"),
    }
    steps = sum(int(r["steps"]) for r in rows)
    puts = sum(int(r["puts"]) for r in rows)
    z_batches = sum(int(r["z_batches"]) for r in rows)
    z_splices = sum(int(r["z_splices"]) for r in rows)
    out: dict[str, dict[str, float]] = {}
    base_ms = sum(float(r["a_med_us"]) for r in rows) / 1000.0
    for code, (col, label) in arms.items():
        tot_ms = sum(float(r[col]) for r in rows) / 1000.0
        out[code] = {
            "label": label,
            "total_ms": tot_ms,
            "vs_a": tot_ms / base_ms,
            "ns_per_step": (tot_ms * 1e6) / steps,
            "steps": steps,
            "puts": puts,
            "z_batches": z_batches,
            "z_splices": z_splices,
        }
    return out


def verify_i9_json(i9: dict, errors: list[str]) -> None:
    """Check that i9-stage-counters.json agrees with the SMT-corrected readback TSV."""
    if not I9_TSV.exists():
        errors.append(f"missing source TSV: {I9_TSV.relative_to(ROOT)}")
        return
    with I9_TSV.open() as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    grouped: dict[tuple[str, str, str], list[dict[str, str]]] = {}
    for r in rows:
        grouped.setdefault((r["build"], r["mode"], r["role_group"]), []).append(r)

    for (build, mode, role), srows in grouped.items():
        node = i9["builds"].get(build, {}).get(mode, {}).get("roles", {}).get(role)
        if node is None:
            errors.append(f"i9-stage-counters.json missing {build}/{mode}/{role}")
            continue
        tot_cyc = sum(float(r["cycles_med"]) for r in srows)
        if abs(node["total_cycles"] - round(tot_cyc)) > 2:
            errors.append(
                f"i9-stage-counters.json total_cycles mismatch for {build}/{mode}/{role}: "
                f"{node['total_cycles']} vs {round(tot_cyc)}"
            )
        for r in srows:
            st = node["stages"].get(r["stage"])
            if st is None:
                errors.append(f"i9-stage-counters.json missing stage {build}/{mode}/{role}/{r['stage']}")
                continue
            expected_cyc = int(round(float(r["cycles_med"])))
            if abs(st["cycles_med"] - expected_cyc) > 1:
                errors.append(
                    f"i9-stage-counters.json cycles mismatch {build}/{mode}/{role}/{r['stage']}: "
                    f"{st['cycles_med']} vs {expected_cyc}"
                )
            expected_share = round(100.0 * float(r["cycles_med"]) / tot_cyc, 3)
            if abs(st["cycle_share_pct"] - expected_share) > 0.002:
                errors.append(
                    f"i9-stage-counters.json share mismatch {build}/{mode}/{role}/{r['stage']}: "
                    f"{st['cycle_share_pct']} vs {expected_share}"
                )


IMPL_HEADER_RE = re.compile(
    r"^\s*(?:unsafe\s+)?impl(?:\s*<[^>]*>)?\s+"
    r"(?:(?:[\w:]+(?:<[^>]*>)?\s+for\s+))?"
    r"([\w:]+)"
)


def _strip_rust_strings_and_comments(line: str) -> str:
    """Remove line comments and string/char literals before counting braces."""
    no_comment = re.sub(r"//.*", "", line)
    no_str = re.sub(r'"(?:\\.|[^"\\])*"', "", no_comment)
    return re.sub(r"'(?:\\.|[^'\\])'", "", no_str)


def resolve_rust_function_line(
    lines: list[str],
    name: str,
    hint_line: int | None = None,
) -> int | None:
    """Resolve a Rust function or method declaration to its 1-indexed line number by name."""
    parts = name.split("::")
    short = parts[-1]
    qualifier = parts[-2] if len(parts) >= 2 else None
    fn_pat = re.compile(
        rf"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?"
        rf"(?:unsafe\s+)?(?:extern\s+(?:\"[^\"]*\"\s+)?)?fn\s+{re.escape(short)}\b"
    )

    hits: list[tuple[int, str | None]] = []
    brace_depth = 0
    current_impl: str | None = None
    in_block_comment = False

    for idx, raw_line in enumerate(lines, start=1):
        line = raw_line
        if in_block_comment:
            end_idx = line.find("*/")
            if end_idx == -1:
                continue
            line = line[end_idx + 2 :]
            in_block_comment = False
        while "/*" in line:
            start_idx = line.find("/*")
            end_idx = line.find("*/", start_idx + 2)
            if end_idx == -1:
                line = line[:start_idx]
                in_block_comment = True
                break
            line = line[:start_idx] + line[end_idx + 2 :]

        if brace_depth == 0:
            m_impl = IMPL_HEADER_RE.match(line)
            if m_impl:
                current_impl = m_impl.group(1).split("::")[-1]

        if fn_pat.search(line):
            hits.append((idx, current_impl if brace_depth > 0 else None))

        cleaned = _strip_rust_strings_and_comments(line)
        brace_depth = max(0, brace_depth + cleaned.count("{") - cleaned.count("}"))
        if brace_depth == 0:
            current_impl = None

    if not hits:
        return None
    if len(hits) == 1:
        return hits[0][0]

    if qualifier is not None:
        exact = [h for h in hits if h[1] == qualifier]
        if exact:
            hits = exact
        else:
            prefix = [h for h in hits if h[1] is not None and h[1].startswith(qualifier)]
            if prefix:
                hits = prefix

    if len(hits) == 1:
        return hits[0][0]
    if hint_line is not None:
        return min(hits, key=lambda h: abs(h[0] - hint_line))[0]
    return hits[0][0]


def verify_source_lines(meta: dict, errors: list[str]) -> dict[tuple[str, str], int]:
    """Verify Lean declarations at cited lines and resolve Rust functions by name.

    Returns a mapping ``(file, name) -> resolved_line`` for every Rust function found.
    """
    resolved_rust: dict[tuple[str, str], int] = {}
    file_cache: dict[str, list[str]] = {}

    for st in meta["stages"]:
        for sym in st["lean_symbols"]:
            p = ROOT / sym["file"]
            if not p.exists():
                errors.append(f"{st['id']}: missing Lean file {sym['file']}")
                continue
            lines = file_cache.setdefault(sym["file"], p.read_text().splitlines())
            ln = sym["line"]
            if ln < 1 or ln > len(lines):
                errors.append(f"{st['id']}: Lean line out of range {sym['file']}:{ln}")
                continue
            short = sym["name"].split(".")[-1]
            kind = sym["kind"]
            if not re.search(rf"\b{re.escape(kind)}\s+{re.escape(short)}\b", lines[ln - 1]):
                errors.append(
                    f"{st['id']}: Lean {kind} {sym['name']} not found at {sym['file']}:{ln} "
                    f"(line is: {lines[ln - 1].strip()!r})"
                )
            else:
                stack: list[str] = []
                for idx in range(ln - 1):
                    m_ns = re.match(r"^\s*namespace\s+([\w.]+)", lines[idx])
                    m_end = re.match(r"^\s*end\s+([\w.]+)", lines[idx])
                    if m_ns:
                        stack.extend(m_ns.group(1).split("."))
                    elif m_end:
                        parts = m_end.group(1).split(".")
                        if stack[-len(parts) :] == parts:
                            del stack[-len(parts) :]
                expected_fqn = ".".join([*stack, short])
                if expected_fqn != sym["name"]:
                    errors.append(
                        f"{st['id']}: Lean namespace mismatch at {sym['file']}:{ln}: "
                        f"stage-pages-data.json has {sym['name']!r}, actual is {expected_fqn!r}"
                    )
        for fn in st["rust_functions"]:
            p = ROOT / fn["file"]
            if not p.exists():
                errors.append(f"{st['id']}: missing Rust file {fn['file']}")
                continue
            lines = file_cache.setdefault(fn["file"], p.read_text().splitlines())
            resolved_ln = resolve_rust_function_line(lines, fn["name"], fn.get("line"))
            if resolved_ln is None:
                errors.append(
                    f"{st['id']}: Rust fn {fn['name']} not found in {fn['file']}"
                )
            else:
                resolved_rust[(fn["file"], fn["name"])] = resolved_ln

    return resolved_rust


def stage_i9_entry(i9: dict, build: str, mode: str, i9_stage: str) -> dict[str, float]:
    """Return one stage row from i9-stage-counters.json, combining rle1+crc when requested."""
    stages = i9["builds"][build][mode]["roles"]["all"]["stages"]
    if i9_stage == "rle1+crc":
        r = stages["rle1"]
        c = stages["crc"]
        tot_cyc = i9["builds"][build][mode]["roles"]["all"]["total_cycles"]
        cyc = r["cycles_med"] + c["cycles_med"]
        insns = r["insns_med"] + c["insns_med"]
        return {
            "cycles_med": cyc,
            "cycle_share_pct": 100.0 * cyc / tot_cyc,
            "cycles_per_byte": r["cycles_per_byte"] + c["cycles_per_byte"],
            "insns_per_byte": r["insns_per_byte"] + c["insns_per_byte"],
            "ipc": insns / cyc if cyc else 0.0,
            "br_misses_per_kb": r["br_misses_per_kb"] + c["br_misses_per_kb"],
            "retiring_pct": (r["retiring_pct"] * r["cycles_med"] + c["retiring_pct"] * c["cycles_med"]) / cyc if cyc else 0.0,
            "bad_spec_pct": (r["bad_spec_pct"] * r["cycles_med"] + c["bad_spec_pct"] * c["cycles_med"]) / cyc if cyc else 0.0,
            "fe_bound_pct": (r["fe_bound_pct"] * r["cycles_med"] + c["fe_bound_pct"] * c["cycles_med"]) / cyc if cyc else 0.0,
            "be_bound_pct": (r["be_bound_pct"] * r["cycles_med"] + c["be_bound_pct"] * c["cycles_med"]) / cyc if cyc else 0.0,
        }
    return stages[i9_stage]


def render_overview_stacked_svg(i9: dict) -> str:
    """Render a stacked horizontal bar chart of i9 cycle shares (1T, 10T stream, 10T direct)."""
    d = i9["builds"]["default"]

    def segs_for(mode: str) -> list[tuple[str, str, float, str, str]]:
        st = d[mode]["roles"]["all"]["stages"]
        other_pct = (
            st.get("fallback_bwt", {}).get("cycle_share_pct", 0.0)
            + st.get("magic_scan", {}).get("cycle_share_pct", 0.0)
            + st.get("other_overhead", {}).get("cycle_share_pct", 0.0)
        )
        if mode == "10t_stream":
            spell_settle_pct = (
                st["spell_settle"]["cycle_share_pct"]
                + st["rle1"]["cycle_share_pct"]
                + st["crc"]["cycle_share_pct"]
            )
            return [
                ("huffman", "Huffman", st["huffman_scan"]["cycle_share_pct"], "var(--bf-vz-f2)", "var(--bf-vz-f2-ink)"),
                ("mtf", "MTF", st["mtf_rle2"]["cycle_share_pct"], "var(--bf-vz-f3)", "var(--bf-vz-f3-ink)"),
                ("pass1", "Pass 1", st["pass1"]["cycle_share_pct"], "var(--bf-steel)", "#ffffff"),
                ("induction", "Induction", st["induction"]["cycle_share_pct"], "var(--bf-green)", "#ffffff"),
                ("wiring", "Wiring", st["wiring"]["cycle_share_pct"], "var(--bf-vz-q3)", "var(--bf-vz-q3-ink)"),
                ("chase", "Chase", st["chase_or_walk"]["cycle_share_pct"], "var(--bf-ultra)", "var(--bf-vz-4-ink)"),
                ("spell_settle", "Spell + settle (fused)", spell_settle_pct, "var(--bf-amber)", "var(--bf-vz-2-ink)"),
                ("other", "Other", other_pct, "var(--bf-track)", "var(--bf-ink)"),
            ]
        settle_pct = st["rle1"]["cycle_share_pct"] + st["crc"]["cycle_share_pct"]
        return [
            ("huffman", "Huffman", st["huffman_scan"]["cycle_share_pct"], "var(--bf-vz-f2)", "var(--bf-vz-f2-ink)"),
            ("mtf", "MTF", st["mtf_rle2"]["cycle_share_pct"], "var(--bf-vz-f3)", "var(--bf-vz-f3-ink)"),
            ("pass1", "Pass 1", st["pass1"]["cycle_share_pct"], "var(--bf-steel)", "#ffffff"),
            ("induction", "Induction", st["induction"]["cycle_share_pct"], "var(--bf-green)", "#ffffff"),
            ("wiring", "Wiring", st["wiring"]["cycle_share_pct"], "var(--bf-vz-q3)", "var(--bf-vz-q3-ink)"),
            ("chase", "Chase", st["chase_or_walk"]["cycle_share_pct"], "var(--bf-ultra)", "var(--bf-vz-4-ink)"),
            ("spelling", "Spelling", st["spelling"]["cycle_share_pct"], "var(--bf-claude)", "#ffffff"),
            ("settle", "RLE1 + CRC", settle_pct, "var(--bf-vz-s4)", "var(--bf-vz-s4-ink)"),
            ("other", "Other", other_pct, "var(--bf-track)", "var(--bf-ink)"),
        ]

    modes = [
        ("1t", "1T (decode)", f"{d['1t']['roles']['all']['total_cycles']/1e9:.2f} G cyc · {d['1t']['overall']['wall_ms_med']:.0f} ms · {d['1t']['overall']['gb_s_med']:.2f} GB/s"),
        ("10t_stream", "10T stream", f"{d['10t_stream']['roles']['all']['total_cycles']/1e9:.2f} G cyc · {d['10t_stream']['overall']['wall_ms_med']:.0f} ms · {d['10t_stream']['overall']['gb_s_med']:.2f} GB/s"),
        ("10t_direct", "10T direct", f"{d['10t_direct']['roles']['all']['total_cycles']/1e9:.2f} G cyc · {d['10t_direct']['overall']['wall_ms_med']:.0f} ms · {d['10t_direct']['overall']['gb_s_med']:.2f} GB/s"),
    ]

    bar_x = 12
    bar_w = 696.0
    bar_h = 34
    parts = [
        '<figure class="bf-fig">',
        '<p class="bf-title">Full-decode cycle decomposition on Intel Core i9-10900K (Wikidata x4, 838.8 MB, v0.5.33 default build)</p>',
        '<svg viewBox="0 0 720 318" role="img" aria-label="Stacked horizontal bar chart comparing full-decode CPU cycle shares across the eight pipeline stages on Intel Core i9-10900K at 1 thread, 10 threads streaming, and 10 threads direct.">',
    ]

    y = 22
    for mode, label, sub in modes:
        parts.append(f'<text x="{bar_x}" y="{y}" class="bf-ts">{label}</text>')
        parts.append(f'<text x="{bar_x + bar_w:.0f}" y="{y}" text-anchor="end" class="bf-tm">{sub}</text>')
        by = y + 8
        cur_x = float(bar_x)
        segs = segs_for(mode)
        total_pct = sum(s[2] for s in segs)
        for idx, (_key, _name, pct, fill, ink) in enumerate(segs):
            w = (pct / total_pct) * bar_w
            if idx == len(segs) - 1:
                w = (bar_x + bar_w) - cur_x
            rx = 3 if idx in (0, len(segs) - 1) else 0
            parts.append(
                f'<rect x="{cur_x:.1f}" y="{by}" width="{max(w, 0.5):.1f}" height="{bar_h}" '
                f'rx="{rx}" fill="{fill}" stroke="var(--bf-surface)" stroke-width="1"/>'
            )
            if w >= 36:
                cx = cur_x + w / 2.0
                parts.append(
                    f'<text x="{cx:.1f}" y="{by + 21}" text-anchor="middle" '
                    f'fill="{ink}" font-size="11" font-weight="600">{pct:.0f}%</text>'
                )
            cur_x += w
        y += 74

    # Legend (two compact rows inside viewBox)
    legend = [
        ("Huffman", "var(--bf-vz-f2)"),
        ("MTF & runs", "var(--bf-vz-f3)"),
        ("Pass 1", "var(--bf-steel)"),
        ("Induction", "var(--bf-green)"),
        ("Wiring", "var(--bf-vz-q3)"),
        ("Chase", "var(--bf-ultra)"),
        ("Spelling", "var(--bf-claude)"),
        ("Settle (RLE1+CRC)", "var(--bf-vz-s4)"),
        ("Fused spell+settle", "var(--bf-amber)"),
        ("Other / overhead", "var(--bf-track)"),
    ]
    ly = 258
    col_w = 140
    for i, (lname, lfill) in enumerate(legend):
        row = i // 5
        col = i % 5
        lx = 12 + col * col_w
        cy = ly + row * 22
        parts.append(
            f'<rect x="{lx}" y="{cy - 10}" width="11" height="11" rx="2" fill="{lfill}" '
            f'stroke="var(--bf-frame)" stroke-width="0.6"/>'
        )
        parts.append(f'<text x="{lx + 16}" y="{cy}" class="bf-tm">{lname}</text>')

    sep_cyc = (
        d["1t"]["roles"]["all"]["stages"]["spelling"]["cycles_med"]
        + d["1t"]["roles"]["all"]["stages"]["rle1"]["cycles_med"]
        + d["1t"]["roles"]["all"]["stages"]["crc"]["cycles_med"]
    )
    fused_cyc = d["10t_stream"]["roles"]["all"]["stages"]["spell_settle"]["cycles_med"]
    pct_drop = round(100.0 * (1.0 - fused_cyc / sep_cyc))
    parts.append("</svg>")
    parts.append(
        "<figcaption>Cycle shares summed across all threads from <code>bench-stage-counters-i9</code> "
        "(PR #3718, SMT-corrected Top-Down L1, median of 7 runs on <code>wikidata-x4.bz2</code>). "
        "At 10T streaming, L1-tiled fused <code>spell_settle</code> drops spelling + RLE1 + CRC "
        f"from {fmt_gcyc(sep_cyc)} G cycles to {fmt_gcyc(fused_cyc)} G cycles (−{pct_drop}%).</figcaption>"
    )
    parts.append("</figure>")
    return "\n".join(parts)


def render_overview_stage_table(i9: dict, summary: dict, meta: dict) -> str:
    """Render the master eight-stage overview table from i9 counters and cost-map fits."""
    d = i9["builds"]["default"]
    lines = [
        "| # | Stage | Abstract count | Fitted price (VM / i9) | i9 1T share | i9 10T stream | i9 10T direct | Dominant bound (1T) | Atlas role |",
        "|---:|---|---|---|---:|---:|---:|---|---|",
    ]
    for st in meta["stages"]:
        s1 = stage_i9_entry(i9, "default", "1t", st["i9_stage"])
        if st["id"] == "spelling":
            s10s_str = f"*{fmt_pct(d['10t_stream']['roles']['all']['stages']['spell_settle']['cycle_share_pct'])} fused*"
            s10d = d["10t_direct"]["roles"]["all"]["stages"]["spelling"]
            s10d_str = fmt_pct(s10d["cycle_share_pct"])
        elif st["id"] == "settle":
            s10s_str = f"*{fmt_pct(d['10t_stream']['roles']['all']['stages']['rle1']['cycle_share_pct'] + d['10t_stream']['roles']['all']['stages']['crc']['cycle_share_pct'])} sep (+fused)*"
            s10d = stage_i9_entry(i9, "default", "10t_direct", "rle1+crc")
            s10d_str = fmt_pct(s10d["cycle_share_pct"])
        else:
            s10s = stage_i9_entry(i9, "default", "10t_stream", st["i9_stage"])
            s10d = stage_i9_entry(i9, "default", "10t_direct", st["i9_stage"])
            s10s_str = fmt_pct(s10s["cycle_share_pct"])
            s10d_str = fmt_pct(s10d["cycle_share_pct"])

        price = format_primary_price(st, summary)
        bound = dominant_bound(s1)
        lines.append(
            f"| {st['order']} | [{st['short_title']}]({st['slug']}.md) | `{st['primary_count']}` | {price} | "
            f"{fmt_pct(s1['cycle_share_pct'])} | {s10s_str} | {s10d_str} | {bound} | {st['atlas']['role']} |"
        )

    # Overhead row
    o1 = (
        d["1t"]["roles"]["all"]["stages"]["fallback_bwt"]["cycle_share_pct"]
        + d["1t"]["roles"]["all"]["stages"].get("magic_scan", {}).get("cycle_share_pct", 0.0)
        + d["1t"]["roles"]["all"]["stages"]["other_overhead"]["cycle_share_pct"]
    )
    o10s = (
        d["10t_stream"]["roles"]["all"]["stages"]["fallback_bwt"]["cycle_share_pct"]
        + d["10t_stream"]["roles"]["all"]["stages"].get("magic_scan", {}).get("cycle_share_pct", 0.0)
        + d["10t_stream"]["roles"]["all"]["stages"]["other_overhead"]["cycle_share_pct"]
    )
    o10d = (
        d["10t_direct"]["roles"]["all"]["stages"]["fallback_bwt"]["cycle_share_pct"]
        + d["10t_direct"]["roles"]["all"]["stages"].get("magic_scan", {}).get("cycle_share_pct", 0.0)
        + d["10t_direct"]["roles"]["all"]["stages"]["other_overhead"]["cycle_share_pct"]
    )
    lines.append(
        f"| — | Fallback BWT, magic scan & overhead | — | — | "
        f"{fmt_pct(o1)} | {fmt_pct(o10s)} | {fmt_pct(o10d)} | BE-bound | None |"
    )
    lines.append(
        f"| **Total** | **Full Wikidata x4 decode (838.8 MB)** | **`n` = 838.8M B** | — | "
        f"**{fmt_gcyc(d['1t']['roles']['all']['total_cycles'])} G cyc** | "
        f"**{fmt_gcyc(d['10t_stream']['roles']['all']['total_cycles'])} G cyc** | "
        f"**{fmt_gcyc(d['10t_direct']['roles']['all']['total_cycles'])} G cyc** | "
        f"**{d['1t']['overall']['gb_s_med']:.2f} / {d['10t_stream']['overall']['gb_s_med']:.2f} / {d['10t_direct']['overall']['gb_s_med']:.2f} GB/s** | — |"
    )
    return "\n".join(lines)


def dominant_bound(s: dict[str, float]) -> str:
    """Label the dominant Top-Down Level 1 bottleneck for a stage."""
    pairs = [
        ("Ret", s["retiring_pct"]),
        ("BadSpec", s["bad_spec_pct"]),
        ("FE", s["fe_bound_pct"]),
        ("BE", s["be_bound_pct"]),
    ]
    # Highlight primary non-retiring bottleneck unless retiring >= 65%
    if s["retiring_pct"] >= 65.0:
        return f"Retiring ({s['retiring_pct']:.0f}%)"
    non_ret = [p for p in pairs if p[0] != "Ret"]
    top_name, top_val = max(non_ret, key=lambda x: x[1])
    if top_name == "BE":
        return f"Backend ({top_val:.0f}%)"
    if top_name == "BadSpec":
        return f"BadSpec ({top_val:.0f}%)"
    return f"Frontend ({top_val:.0f}%)"


def format_primary_price(st: dict, summary: dict) -> str:
    """Format a stage primary abstract-count slope and R-squared string."""
    cm = summary["stages"][st["cost_map_stage"]]
    sid = st["id"]
    if sid == "huffman":
        m = cm["models"]["huff_syms"]
        return f"{fmt_ns(m['beta']['huff_syms'])} ns/sym ($R^2={m['r2']:.3f}$)"
    if sid == "mtf-and-runs":
        m = cm["models"]["mtf_runs"]
        return f"{fmt_ns(m['beta']['mtf_runs'])} ns/run ($R^2={m['r2']:.3f}$)"
    if sid == "pass-1":
        m = cm["models"]["mtf_runs + m + strips"]
        return f"{fmt_ns(m['beta']['mtf_runs'])} ns/run + {fmt_ns(m['beta']['strips'])} ns/strip ($R^2={m['r2']:.3f}$)"
    if sid == "induction":
        m = cm["models"]["steps"]
        elim = summary["stages"]["elimination (VM 1T in-ctx)"]["models"]["steps"]
        return (
            f"{fmt_ns(m['beta']['steps'])} ns/step total; "
            f"{fmt_ns(elim['beta']['steps'])} elim ($R^2={m['r2']:.3f}$)"
        )
    if sid == "wiring":
        m = cm["models"]["m + bands"]
        return f"{fmt_ns(m['beta']['m'])} ns/row + {fmt_ns(m['beta']['bands'])} ns/band ($R^2={m['r2']:.3f}$)"
    if sid == "chase":
        i9_1t = summary["stages"]["settled_walk (i9 1T min, #m3)"]["models"]["m (tour_len)"]
        i9_10t = summary["stages"]["settled_walk (i9 10T min, #m3)"]["models"]["m (tour_len)"]
        return f"i9 {fmt_ns(i9_1t['beta']['m'])} (1T) / {fmt_ns(i9_10t['beta']['m'])} (10T) ns/row ($R^2={i9_1t['r2']:.3f}$)"
    if sid == "spelling":
        m = cm["models"]["m + long_spells"]
        i9_1t = summary["stages"]["settled_walk (i9 1T min, #m3)"]["models"]["m + long_spells"]
        return f"VM {fmt_ns(m['beta']['m'])}/row + {fmt_ns(m['beta']['long_spells'])}/long; i9 +{fmt_ns(i9_1t['beta']['long_spells'])}/long ($R^2={m['r2']:.3f}$)"
    if sid == "settle":
        rle_mean = summary["stages"]["rle1 (VM 1T direct)"]["mean_us"] / 900.0
        crc_mean = summary["stages"]["crc (VM 1T direct)"]["mean_us"] / 900.0
        return f"VM {rle_mean:.2f} RLE1 + {crc_mean:.2f} CRC ns/B (constant $n$)"
    return "—"


def render_overview_counts_table(rows: list[dict[str, float]], stats: dict[str, dict[str, float]]) -> str:
    """Render the 233-block abstract counts summary table and check Lean conservation laws."""
    spec = [
        ("`n` (`spelled_len`)", "n", "Lean `Cost`", False),
        ("`out_bytes` (post-RLE1)", "out_bytes", "bzip2 outer", False),
        ("`m` (`tour_len`, retained rows)", "m", "Lean `Cost`", False),
        ("`n / m` (mean word length, B)", "n_over_m", "derived", True),
        ("`steps` (elimination steps)", "steps", "Lean `Cost`", False),
        ("`self_close` (`x = y`)", "self_close", "Lean `Cost`", False),
        ("`bot_wins` (`aw < bw`, Type 0)", "bot_wins", "Lean `Cost`", False),
        ("`top_wins` (`bw < aw`, Type 1)", "top_wins", "Lean `Cost`", False),
        ("`equal` (`aw = bw`)", "equal", "Lean `Cost`", False),
        ("`zorich_batches`", "zorich_batches", "Lean `Cost`", False),
        ("`strips` (thick runs > 16)", "strips", "Pass 1 / aux", False),
        ("`bands` (`bands_long` > 16 B)", "bands", "Seal / wiring", False),
        ("`long_spells` (> 16 B words)", "long_spells", "Spelling", False),
        ("`huff_syms` (Huffman symbols)", "huff_syms", "Front-end", False),
        ("`mtf_runs` (MTF run records)", "mtf_runs", "Front-end", False),
        ("`rle1_runs` (RLE1 quartets)", "rle1_runs", "Settle", False),
    ]
    lines = [
        "| Quantity | Origin | Sum (233 blocks) | Mean | Median | Min – Max | CV |",
        "|---|---|---:|---:|---:|---:|---:|",
    ]
    for label, key, origin, is_ratio in spec:
        s = stats[key]
        if is_ratio:
            lines.append(
                f"| {label} | {origin} | — | {s['mean']:.2f} | {s['med']:.2f} | "
                f"{s['min']:.2f} – {s['max']:.2f} | {s['cv']:.3f} |"
            )
        else:
            lines.append(
                f"| {label} | {origin} | {fmt_int(s['sum'])} | {fmt_int(s['mean'])} | "
                f"{fmt_int(s['med'])} | {fmt_int(s['min'])} – {fmt_int(s['max'])} | {s['cv']:.3f} |"
            )

    # Verify Lean exact conservation identities on all 233 blocks
    max_step_err = max(
        abs(r["steps"] - (r["self_close"] + r["bot_wins"] + r["top_wins"] + r["equal"])) for r in rows
    )
    max_rem_err = max(abs(r["removed_sum"] - r["n"]) for r in rows)
    max_node_err = max(abs((r["self_close"] + r["equal"]) - (r["init_nodes"] - r["final_nodes"])) for r in rows)
    max_tour_err = max(abs(r["tour_len"] - r["m"]) for r in rows)
    max_spell_err = max(abs(r["spelled_len"] - r["n"]) for r in rows)
    assert max(max_step_err, max_rem_err, max_node_err, max_tour_err, max_spell_err) == 0.0

    lines.append("")
    lines.append(
        f"Across all {len(rows)} Open Wikidata blocks, every proved conservation identity holds with "
        f"maximum absolute residual **0**: `steps = self_close + bot_wins + top_wins + equal`, "
        f"`removed_sum = n` ({fmt_int(stats['n']['sum'])}), "
        f"`self_close + equal = init_nodes - final_nodes` ({fmt_int(stats['equal']['sum'])}), "
        f"`tour_len = m` ({fmt_int(stats['m']['sum'])}), and `spelled_len = n`."
    )
    return "\n".join(lines)


def render_overview_headroom_table(floors: dict) -> str:
    """Render the #3759 i9 cost-planner headroom table from i9-floors.json."""
    base = floors["baseline_x4"]
    tot = floors["totals"]
    labels = {
        "spell_settle_bundle": "[Spelling](spelling.md) + [Settle](settle.md)",
        "elimination": "[Induction](induction.md): `elimination`",
        "pass1": "[Pass 1](pass-1.md)",
        "huffman_scan": "[Huffman](huffman.md)",
        "chase_or_walk": "[Chase](chase.md)",
        "mtf_rle2": "[MTF & runs](mtf-and-runs.md)",
        "wiring": "[Wiring](wiring.md)",
        "elim_seal": "[Induction](induction.md): `elim_seal`",
        "elim_construct": "[Induction](induction.md): `elim_construct`",
    }
    rows = sorted(floors["headroom"], key=lambda r: r["headroom_10t_cpu_ms"], reverse=True)
    lines = [
        "| Stage | Unit | 1T price / floor | 1T headroom | 10T price / floor | 10T CPU headroom |",
        "|---|---|---:|---:|---:|---:|",
    ]
    for r in rows:
        name = labels.get(r["stage"], f"`{r['stage']}`")
        lines.append(
            f"| {name} | `{r['unit']}` | "
            f"{r['price_1t_ns']:.2f} / {r['floor_1t_ns']:.2f} ns | "
            f"**{r['headroom_1t_ms']:.1f} ms** ({r['headroom_1t_share']*100:.1f}%) | "
            f"{r['price_10t_ns']:.2f} / {r['floor_10t_ns']:.2f} ns | "
            f"**{r['headroom_10t_cpu_ms']:.1f} ms** ({r['headroom_10t_cpu_share']*100:.1f}%) |"
        )
    lines.append(
        f"| **Total (fixed counts)** | — | "
        f"Floor: **{tot['1t_floor_ms']:.1f} ms** ({tot['1t_floor_gb_s']:.2f} GB/s) | "
        f"**{tot['1t_headroom_ms']:.1f} ms** ({tot['1t_headroom_share']*100:.1f}%) | "
        f"Floor: **{tot['10t_floor_cpu_ms_with_magic']:.1f} ms** CPU ({tot['10t_floor_gb_s_ideal']:.2f} GB/s ideal) | "
        f"**{tot['10t_headroom_cpu_ms']:.1f} ms** ({tot['10t_headroom_cpu_share']*100:.1f}%) |"
    )
    lines.append("")
    lines.append(
        f"Calibrated to `i9-floors.json` (PR #3759, Wikidata x4 = {base['out_bytes']/1e6:.2f} MB; "
        f"10 GB/s target = {base['10gbs_target_wall_ms']:.2f} ms wall). "
        f"In shipped `10t_stream` ({base['10t_stream_wall_ms']:.1f} ms, {base['10t_stream_gb_s']:.2f} GB/s), "
        f"the single scanner takes {base['10t_stream_scanner_ms']:.1f} ms wall; composing parallel scanning "
        f"with fused `spell_settle` (`10t_par_fused`) drops base active CPU to "
        f"{base['10t_parallel_fused_base_cpu_ms']:.1f} ms ({base['10t_parallel_fused_base_wall_ideal_ms']:.1f} ms "
        f"ideal / {base['10t_parallel_fused_base_gb_s_ideal']:.2f} GB/s) before any new per-stage kernels, "
        f"leaving {base['cpu_cut_needed_ideal_ms']:.0f}–{base['cpu_cut_needed_realistic_ms']:.0f} ms of CPU to cut."
    )
    return "\n".join(lines)


def format_stage_headroom(st: dict, floors: dict) -> str:
    """Format the #3759 i9 cost-planner headroom summary line for a single stage page."""
    by_stage = {r["stage"]: r for r in floors["headroom"]}
    sid = st["id"]
    if sid == "induction":
        parts = [by_stage["elim_construct"], by_stage["elimination"], by_stage["elim_seal"]]
        h1 = sum(p["headroom_1t_ms"] for p in parts)
        h10 = sum(p["headroom_10t_cpu_ms"] for p in parts)
        el = by_stage["elimination"]
        return (
            f"**{h1:.1f} ms** 1T / **{h10:.1f} ms** 10T CPU total "
            f"(`elimination`: {el['price_10t_ns']:.2f} → {el['floor_10t_ns']:.2f} ns/step, "
            f"{el['headroom_10t_cpu_ms']:.1f} ms 10T; [#3759](https://github.com/lmmx/mibz2/pull/3759))"
        )
    if sid in ("spelling", "settle"):
        r = by_stage["spell_settle_bundle"]
        return (
            f"**{r['headroom_1t_ms']:.1f} ms** 1T / **{r['headroom_10t_cpu_ms']:.1f} ms** 10T CPU "
            f"(combined `spell_settle_bundle`: {r['price_1t_ns']:.2f}→{r['floor_1t_ns']:.2f} ns/row 1T, "
            f"{r['price_10t_ns']:.2f}→{r['floor_10t_ns']:.2f} ns/row 10T; [#3759](https://github.com/lmmx/mibz2/pull/3759))"
        )
    key_map = {
        "huffman": "huffman_scan",
        "mtf-and-runs": "mtf_rle2",
        "pass-1": "pass1",
        "wiring": "wiring",
        "chase": "chase_or_walk",
    }
    r = by_stage[key_map[sid]]
    return (
        f"**{r['headroom_1t_ms']:.1f} ms** 1T ({r['price_1t_ns']:.2f}→{r['floor_1t_ns']:.2f} ns/{r['unit']}) / "
        f"**{r['headroom_10t_cpu_ms']:.1f} ms** 10T CPU ({r['price_10t_ns']:.2f}→{r['floor_10t_ns']:.2f} ns/{r['unit']}; "
        f"[#3759](https://github.com/lmmx/mibz2/pull/3759))"
    )


def render_stage_summary(
    st: dict,
    i9: dict,
    summary: dict,
    stats: dict[str, dict[str, float]],
    floors: dict,
) -> str:
    """Render a stage page top summary table."""
    d = i9["builds"]["default"]
    s1 = stage_i9_entry(i9, "default", "1t", st["i9_stage"])
    c_key = st["primary_count"]
    c_stat = stats[c_key]
    if st["id"] == "spelling":
        share_10s = f"{fmt_pct(d['10t_stream']['roles']['all']['stages']['spell_settle']['cycle_share_pct'])} (fused `spell_settle`)"
        share_10d = fmt_pct(d["10t_direct"]["roles"]["all"]["stages"]["spelling"]["cycle_share_pct"])
    elif st["id"] == "settle":
        sep = (
            d["10t_stream"]["roles"]["all"]["stages"]["rle1"]["cycle_share_pct"]
            + d["10t_stream"]["roles"]["all"]["stages"]["crc"]["cycle_share_pct"]
        )
        fused = d["10t_stream"]["roles"]["all"]["stages"]["spell_settle"]["cycle_share_pct"]
        share_10s = f"{fmt_pct(sep)} separate + inside {fmt_pct(fused)} fused `spell_settle`"
        share_10d = fmt_pct(stage_i9_entry(i9, "default", "10t_direct", "rle1+crc")["cycle_share_pct"])
    else:
        share_10s = fmt_pct(stage_i9_entry(i9, "default", "10t_stream", st["i9_stage"])["cycle_share_pct"])
        share_10d = fmt_pct(stage_i9_entry(i9, "default", "10t_direct", st["i9_stage"])["cycle_share_pct"])

    lines = [
        "| Dimension | Measured value (Wikidata x4 / 233 Open blocks) |",
        "|---|---|",
        f"| **Abstract count** | `{c_key}` — {fmt_int(c_stat['sum'])} total (mean {fmt_int(c_stat['mean'])}/block, CV {c_stat['cv']:.3f}) |",
        f"| **Fitted unit price** | {format_primary_price(st, summary)} |",
        f"| **i9 cycle share (1T)** | **{fmt_pct(s1['cycle_share_pct'])}** ({fmt_mcyc(s1['cycles_med'])} M cycles, {s1['cycles_per_byte']:.3f} cyc/B, IPC {s1['ipc']:.2f}) |",
        f"| **i9 cycle share (10T stream / direct)** | **{share_10s}** / **{share_10d}** |",
        f"| **i9 Top-Down L1 (1T default)** | Ret {s1['retiring_pct']:.1f}% · BadSpec {s1['bad_spec_pct']:.1f}% · FE {s1['fe_bound_pct']:.1f}% · BE {s1['be_bound_pct']:.1f}% |",
        f"| **i9 planner headroom** | {format_stage_headroom(st, floors)} |",
        f"| **Atlas role** | **{st['atlas']['role']}** |",
    ]
    return "\n".join(lines)


def render_stage_cost_table(
    st: dict,
    i9: dict,
    summary: dict,
    lineage: dict[str, dict[str, float]],
) -> str:
    """Render a stage page i9 hardware counters, cost-map fits, and optional lineage table."""
    lines: list[str] = []
    # Part A: i9 hardware stage counters across modes (6 compact columns fit desktop cleanly)
    lines.append("### Hardware counters on Intel Core i9-10900K")
    lines.append("")
    lines.append(
        "| Mode (build) | Cycles (share) | Insns/B | IPC | BrMiss/kB | TD-L1 Ret / BS / FE / BE |"
    )
    lines.append("|---|---:|---:|---:|---:|---|")

    def row_for(label: str, build: str, mode: str, key: str) -> str:
        s = stage_i9_entry(i9, build, mode, key)
        td = (
            f"{s['retiring_pct']:.1f} / {s['bad_spec_pct']:.1f} / "
            f"{s['fe_bound_pct']:.1f} / {s['be_bound_pct']:.1f}%"
        )
        return (
            f"| {label} | {fmt_mcyc(s['cycles_med'])} M ({fmt_pct(s['cycle_share_pct'])}) | "
            f"{s['insns_per_byte']:.2f} | {s['ipc']:.2f} | "
            f"{s['br_misses_per_kb']:.2f} | {td} |"
        )

    if st["id"] == "spelling":
        lines.append(row_for("1T `decode` (default)", "default", "1t", "spelling"))
        lines.append(row_for("1T `decode` (`jcc32`)", "jcc32", "1t", "spelling"))
        lines.append(row_for("10T stream (fused `spell_settle`)", "default", "10t_stream", "spell_settle"))
        lines.append(row_for("10T direct (`spelling`)", "default", "10t_direct", "spelling"))
    elif st["id"] == "settle":
        lines.append(row_for("1T `decode`: `rle1`", "default", "1t", "rle1"))
        lines.append(row_for("1T `decode`: `crc`", "default", "1t", "crc"))
        lines.append(row_for("1T `decode`: `rle1 + crc`", "default", "1t", "rle1+crc"))
        lines.append(row_for("10T stream (fused `spell_settle`)", "default", "10t_stream", "spell_settle"))
        lines.append(row_for("10T direct (`rle1 + crc`)", "default", "10t_direct", "rle1+crc"))
    else:
        key = st["i9_stage"]
        lines.append(row_for("1T `decode` (default)", "default", "1t", key))
        lines.append(row_for("1T `decode` (`jcc32`)", "jcc32", "1t", key))
        lines.append(row_for("10T stream (default)", "default", "10t_stream", key))
        lines.append(row_for("10T direct (default)", "default", "10t_direct", key))

    # Part B: Per-block cost-map regression fits (5 compact columns)
    lines.append("")
    lines.append("### Cost-map regression fits (233 Open Wikidata blocks)")
    lines.append("")
    lines.append("| Timing (mean) | Predictors | $R^2$ | RMSE / Int | Fitted slopes |")
    lines.append("|---|---|---:|---|---|")

    stage_fit_specs: dict[str, list[tuple[str, str]]] = {
        "huffman": [
            ("huffman_scan (VM 1T)", "huff_syms"),
            ("huffman_scan (VM 1T)", "huff_syms + mtf_runs"),
        ],
        "mtf-and-runs": [
            ("mtf_rle2 (VM 1T)", "mtf_runs"),
            ("mtf_rle2 (VM 1T)", "huff_syms + mtf_runs"),
        ],
        "pass-1": [
            ("pass1 (VM 1T)", "mtf_runs"),
            ("pass1 (VM 1T)", "mtf_runs + m + strips"),
        ],
        "induction": [
            ("elim_construct (VM 1T)", "strips"),
            ("elimination (VM 1T in-ctx)", "steps"),
            ("elimination (VM 1T in-ctx)", "3 cases (bw, tw, eq)"),
            ("elimination (VM 1T in-ctx)", "steps + puts + put_bytes"),
            ("elim_seal (VM 1T)", "bands + bands_long"),
            ("induction total (VM 1T)", "steps"),
            ("induction total (VM 1T)", "3 cases (bw, tw, eq)"),
        ],
        "wiring": [
            ("wiring (VM 1T)", "m (tour_len)"),
            ("wiring (VM 1T)", "m + bands"),
        ],
        "chase": [
            ("chase_or_walk (VM 1T direct)", "m (tour_len)"),
            ("settled_walk (i9 1T min, #m3)", "m (tour_len)"),
            ("settled_walk (i9 1T jcc32 min)", "m (tour_len)"),
            ("settled_walk (i9 10T min, #m3)", "m (tour_len)"),
        ],
        "spelling": [
            ("spelling (VM 1T direct)", "m (tour_len)"),
            ("spelling (VM 1T direct)", "m + long_spells"),
            ("settled_walk (i9 1T min, #m3)", "m + long_spells"),
            ("settled_walk (i9 1T min, #m3)", "m + long_spells + rle1_runs"),
            ("settled_walk (i9 10T min, #m3)", "m + long_spells + rle1_runs"),
        ],
        "settle": [
            ("rle1 (VM 1T direct)", "out_bytes"),
            ("crc (VM 1T direct)", "out_bytes"),
            ("settled_walk (i9 1T min, #m3)", "m + long_spells + rle1_runs"),
            ("settled_walk (i9 10T min, #m3)", "m + long_spells + rle1_runs"),
        ],
    }

    for cm_key, model_name in stage_fit_specs[st["id"]]:
        cm = summary["stages"][cm_key]
        m = cm["models"][model_name]
        slopes = ", ".join(
            f"`{k}` {fmt_ns(v)} ns" for k, v in m["beta"].items() if k != "intercept"
        )
        lines.append(
            f"| {cm_key} ({cm['mean_us']:.1f} µs) | `{model_name}` | **{m['r2']:.4f}** | "
            f"{m['rmse_us']:.1f} µs ({m['cv_rmse']*100:.1f}%) · {m['intercept_share']*100:+.1f}% | {slopes} |"
        )

    # Part C: For induction, add the A / B / V6 / Z lineage table from lineage-233.tsv
    if st["id"] == "induction":
        lines.append("")
        lines.append("### Elimination lineage: fixed algorithm (`A`, `B`, `V6`) vs algorithmic batching (`Z`)")
        lines.append("")
        lines.append("| Arm | Abstract steps / batches | VM 233-block total | VM vs `A` | VM ns/step | Mechanism |")
        lines.append("|---|---|---:|---:|---:|---|")
        mechs = {
            "A": "Bounds-checked slices, 32-bit link loads, inlined `put`.",
            "B": "Unchecked indexing; exact same 2,668,970-step trace; exposes 16b/32b STLF on i9.",
            "V6": "16-bit link loads + register-hoisted tails/widths + outlined `put_slow`; identical trace.",
            "Z": "Zorich batching: −38.4% batches/splices (`1,644,702`), same `1,647,746` puts, +24.6% slower vs `B`.",
        }
        for code in ("A", "B", "V6", "Z"):
            arm = lineage[code]
            cnt = (
                f"{fmt_int(arm['z_batches'])} batches ({fmt_int(arm['steps'])} inner)"
                if code == "Z"
                else f"{fmt_int(arm['steps'])} steps (exact match)"
            )
            lines.append(
                f"| **{arm['label']}** | {cnt} | {arm['total_ms']:.2f} ms | "
                f"{arm['vs_a']:.3f}× | {arm['ns_per_step']:.2f} | {mechs[code]} |"
            )

    return "\n".join(lines)


def render_substage_table(st: dict) -> str:
    """Render a stage page sub-stage decomposition table."""
    lines = [
        st["substage_note"],
        "",
        "| Sub-stage / component | Count or share | Measured cost / mechanism |",
        "|---|---|---|",
    ]
    for r in st["substage_rows"]:
        lines.append(f"| {r['part']} | {r['share_or_count']} | {r['price_or_metric']} |")
    return "\n".join(lines)


def lean_doc_url(sym: dict, lean_docs_base: str) -> str:
    """Return the doc-gen4 HTML entry URL for a Lean declaration in research/lean-bwt/."""
    rel = Path(sym["file"].removeprefix("research/lean-bwt/")).with_suffix(".html").as_posix()
    return f"{lean_docs_base.rstrip('/')}/{rel}#{sym['name']}"


def render_lean_table(st: dict, blob_base: str, lean_docs_base: str) -> str:
    """Render a stage page Lean declarations table with doc-gen4 and GitHub line links."""
    lines = [
        "| Declaration | Kind | Source | Role |",
        "|---|---|---|---|",
    ]
    for sym in st["lean_symbols"]:
        doc_url = lean_doc_url(sym, lean_docs_base)
        src_url = f"{blob_base}/{sym['file']}#L{sym['line']}"
        short_file = Path(sym["file"]).name
        lines.append(
            f"| [`{sym['name']}`]({doc_url}) | `{sym['kind']}` | "
            f"[{short_file}:{sym['line']}]({src_url}) | {sym['role']} |"
        )
    return "\n".join(lines)


def render_rust_table(
    st: dict,
    blob_base: str,
    resolved_rust: dict[tuple[str, str], int] | None = None,
) -> str:
    """Render a stage page Rust functions table with GitHub line links."""
    lines = [
        "| Function | Source | Role |",
        "|---|---|---|",
    ]
    for fn in st["rust_functions"]:
        key = (fn["file"], fn["name"])
        if resolved_rust is not None and key in resolved_rust:
            ln = resolved_rust[key]
        else:
            ln = fn.get("line", 0)
        url = f"{blob_base}/{fn['file']}#L{ln}"
        rel = fn["file"]
        lines.append(
            f"| [`{fn['name']}`]({url}) | [{rel}:{ln}]({url}) | {fn['role']} |"
        )
    return "\n".join(lines)


def render_levers_table(st: dict) -> str:
    """Render a stage page levers tried (kept/killed/candidate) table."""
    lines = [
        "| Lever | Status | Change | Measured outcome | Record |",
        "|---|---|---|---|---|",
    ]
    for lv in st["levers"]:
        lines.append(
            f"| {lv['lever']} | **{lv['status']}** | {lv['change']} | {lv['outcome']} | "
            f"[{lv['record_label']}]({lv['record_url']}) |"
        )
    return "\n".join(lines)


def sync_rust_lines(meta: dict, resolved_rust: dict[tuple[str, str], int]) -> int:
    """Update cached Rust line numbers in stage-pages-data metadata from resolved lines."""
    updated = 0
    for st in meta["stages"]:
        for fn in st["rust_functions"]:
            key = (fn["file"], fn["name"])
            if key in resolved_rust and fn.get("line") != resolved_rust[key]:
                fn["line"] = resolved_rust[key]
                updated += 1
    return updated


def load_primitive_catalogue(results_dir: Path = RESULTS_DIR) -> dict | None:
    """Load the priced external primitive catalogue JSON, or None if not yet produced."""
    path = results_dir / "primitive-catalogue.json"
    if not path.exists():
        return None
    return json.loads(path.read_text())


def _catalogue_source_link(entry: dict, blob_base: str) -> str:
    """Format compact source links for a catalogue primitive entry."""
    spec_path = "research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py"
    isa = str(entry.get("isa", ""))
    if "scalar" in isa or "portable" in isa:
        rust_path = "research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/reference.rs"
        rust_label = "ref"
    else:
        rust_path = "research/explorations/primitive-catalogue-synthesis/catalogue-kernels/src/simd.rs"
        rust_label = "simd"
    lean_path = "research/lean-bwt/LeanBwt/Primitives/Catalogue.lean"
    return (
        f"[spec]({blob_base}/{spec_path}) · "
        f"[{rust_label}]({blob_base}/{rust_path}) · "
        f"[lean]({blob_base}/{lean_path})"
    )


def _fmt_cat_num(val: object, digits: int = 3) -> str:
    if isinstance(val, (int, float)):
        return f"{float(val):.{digits}f}"
    return "—"


def _fmt_cat_ratio(val: object, baseline: object = None) -> str:
    if isinstance(val, dict):
        val = val.get("median")
    if isinstance(val, (int, float)):
        base = f" (`{baseline}`)" if baseline else ""
        return f"{float(val):.3f}×{base}"
    return "—"


def render_stage_catalogue_table(slug: str, catalogue: dict, blob_base: str) -> str:
    """Render external primitive catalogue rows serving one stage page."""
    entries = [e for e in catalogue.get("entries", []) if slug in (e.get("stages") or [])]
    if not entries:
        return "_No external catalogue arms mapped to this stage._"
    sha_short = str(catalogue.get("evidence_sha256", "unknown"))[:12]
    lines = [
        f"Measured on physical i9-10900K (233 Open Wikidata blocks; bundle `{sha_short}`). "
        f"Full catalogue: [`primitive-catalogue.json`]({blob_base}/research/cost-map/results/primitive-catalogue.json).",
        "",
        "| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |",
        "|---|---|---|---:|---:|---:|---|",
    ]
    for e in entries:
        prov = e.get("provenance") or {}
        prov_str = f"{prov.get('project', '—')} ({prov.get('licence', '—')})" if prov else "—"
        def_cell = f"{_fmt_cat_num(e.get('ns_per_unit_default'))} ({_fmt_cat_num(e.get('ms_233_default'), 2)})"
        jcc_cell = f"{_fmt_cat_num(e.get('ns_per_unit_jcc32'))} ({_fmt_cat_num(e.get('ms_233_jcc32'), 2)})"
        ratio_cell = _fmt_cat_ratio(e.get("paired_default"), e.get("baseline_arm"))
        lines.append(
            f"| `{e['arm']}` (`{e.get('primitive_id', e['arm'])}`) | `{e.get('isa', '—')}` | "
            f"{prov_str} | {def_cell} | {jcc_cell} | {ratio_cell} | {_catalogue_source_link(e, blob_base)} |"
        )
    return "\n".join(lines)


def render_overview_catalogue_table(catalogue: dict, blob_base: str) -> str:
    """Render an overview summary across all 8 stages plus fallback-BWT-only primitives."""
    stage_slugs = (
        "huffman",
        "mtf-and-runs",
        "pass-1",
        "induction",
        "wiring",
        "chase",
        "spelling",
        "settle",
    )
    entries = catalogue.get("entries", [])
    sha_short = str(catalogue.get("evidence_sha256", "unknown"))[:12]
    lines = [
        f"External primitive catalogue ({len(entries)} measured i9 arms, bundle `{sha_short}`). "
        f"Data: [`primitive-catalogue.json`]({blob_base}/research/cost-map/results/primitive-catalogue.json) · "
        f"Journal: [`2026-12-21-primitive-catalogue.md`]({blob_base}/docs/journal/2026-12-21-primitive-catalogue.md).",
        "",
        "| Stage | Mapped arms | Link |",
        "|---|---:|---|",
    ]
    stage_set = set(stage_slugs)
    for slug in stage_slugs:
        cnt = sum(1 for e in entries if slug in (e.get("stages") or []))
        lines.append(f"| `{slug}` | {cnt} | [{slug}.md]({slug}.md) |")

    fallback_only = [
        e for e in entries if "fallback-bwt" in (e.get("stages") or []) and not (set(e.get("stages") or []) & stage_set)
    ]
    if fallback_only:
        lines.append("")
        lines.append("### Fallback-BWT-only catalogue primitives")
        lines.append("")
        lines.append("| Arm (`primitive_id`) | ISA | Provenance (licence) | Default ns/unit (ms) | `jcc32` ns/unit (ms) | vs track base | Source |")
        lines.append("|---|---|---|---:|---:|---:|---|")
        for e in fallback_only:
            prov = e.get("provenance") or {}
            prov_str = f"{prov.get('project', '—')} ({prov.get('licence', '—')})" if prov else "—"
            def_cell = f"{_fmt_cat_num(e.get('ns_per_unit_default'))} ({_fmt_cat_num(e.get('ms_233_default'), 2)})"
            jcc_cell = f"{_fmt_cat_num(e.get('ns_per_unit_jcc32'))} ({_fmt_cat_num(e.get('ms_233_jcc32'), 2)})"
            ratio_cell = _fmt_cat_ratio(e.get("paired_default"), e.get("baseline_arm"))
            lines.append(
                f"| `{e['arm']}` (`{e.get('primitive_id', e['arm'])}`) | `{e.get('isa', '—')}` | "
                f"{prov_str} | {def_cell} | {jcc_cell} | {ratio_cell} | {_catalogue_source_link(e, blob_base)} |"
            )
    return "\n".join(lines)


def chase_schedule(hops: list[int], lanes: int, quantum: int = 32) -> tuple[list[tuple[int, int, int]], int]:
    """Replay the chase's lane assignment (``run_out_u16_*`` in src/open/out_tail_tour.rs).

    Every lane takes ``quantum`` hops a round. A lane whose segment ended takes the next unwalked
    one when the round is over. Returns ``(lane, first round, rounds)`` per segment, and the rounds.
    """
    placed: list[tuple[int, int, int]] = [(0, 0, 0)] * len(hops)
    free_at = [0] * lanes
    for seg, count in enumerate(hops):
        lane = min(range(lanes), key=lambda k: (free_at[k], k))
        rounds = -(-count // quantum)
        placed[seg] = (lane, free_at[lane], rounds)
        free_at[lane] += rounds
    return placed, max(free_at)


def render_chase_lanes_svg(block: dict) -> str:
    """Draw the film block's 96 segments as twelve lanes walk them, and in the text's order."""
    hops, order = block["parts"]["hops"], block["parts"]["order"]
    m = block["open"]["m"]
    if sum(hops) != m or sorted(order) != list(range(len(hops))):
        raise ValueError("block.json: the tour's parts do not cover the retained rows once")
    lanes = 12
    placed, rounds = chase_schedule(hops, lanes)
    marked = sorted(sorted(range(len(hops)), key=lambda s: -hops[s])[:4])
    fill = {s: f"var(--bf-vz-{i})" for i, s in enumerate(marked, 1)}
    left, width, pitch, bar = 60, 648, 17, 13

    def segment(seg: int, x: float, y: float, w: float, h: int, tip: str) -> list[str]:
        out = [
            f'<rect x="{x:.1f}" y="{y}" width="{max(w - 1, 0.6):.1f}" height="{h}" '
            f'fill="{fill.get(seg, "var(--bf-vz-axis)")}"><title>{tip}</title></rect>'
        ]
        if seg in fill:
            ink = fill[seg].replace(")", "-ink)")
            out.append(
                f'<text x="{x + w / 2:.1f}" y="{y + h / 2 + 4:.1f}" text-anchor="middle" fill="{ink}" '
                f'font-size="11" font-weight="600" pointer-events="none">{seg}</text>'
            )
        return out

    top = 28
    joined = top + lanes * pitch + 62
    parts = [
        '<figure class="bf-fig">',
        f'<p class="bf-title">Twelve lanes walk the film\'s block: {fmt_int(m)} hops in {len(hops)} segments</p>',
        f'<svg viewBox="0 0 720 {joined + 48}" role="img" aria-label="Above, twelve lanes over {rounds} rounds, each '
        f'walking one segment after another. Below, the same {len(hops)} segments joined in the order of the text. '
        f'The four longest segments, {", ".join(map(str, marked))}, are marked in both.">',
        f'<text x="{left}" y="16" class="bf-ts">As walked: {rounds} rounds of 32 hops a lane</text>',
    ]
    for k in range(lanes):
        parts.append(f'<text x="{left - 8}" y="{top + k * pitch + 11}" text-anchor="end" class="bf-tm">lane {k}</text>')
    for seg, (lane, start, took) in enumerate(placed):
        parts += segment(
            seg, left + width * start / rounds, top + lane * pitch, width * took / rounds, bar,
            f"segment {seg}: {fmt_int(hops[seg])} hops, lane {lane}, rounds {start + 1} to {start + took}",
        )
    axis = top + lanes * pitch + 12
    parts.append(f'<text x="{left}" y="{axis}" class="bf-tm">round 1</text>')
    parts.append(f'<text x="{left + width}" y="{axis}" text-anchor="end" class="bf-tm">round {rounds}</text>')
    parts.append(f'<text x="{left}" y="{joined - 10}" class="bf-ts">As joined: the order of the text</text>')
    at = 0
    for place, seg in enumerate(order):
        parts += segment(
            seg, left + width * at / m, joined, width * hops[seg] / m, 22,
            f"segment {seg}: number {place + 1} in the text, {fmt_int(hops[seg])} hops",
        )
        at += hops[seg]
    parts.append(f'<text x="{left}" y="{joined + 38}" class="bf-tm">first hop</text>')
    parts.append(f'<text x="{left + width}" y="{joined + 38}" text-anchor="end" class="bf-tm">hop {fmt_int(m)}</text>')
    parts += [
        "</svg>",
        "<figcaption>Every bar is one segment, and the four longest are numbered in both pictures. The hop counts "
        "and the order are the block's own (<code>research/explainer-film/fixtures/block.json</code>). The lanes and "
        "rounds are replayed from the kernel's assignment rule, and are not a timing.</figcaption>",
        "</figure>",
    ]
    return "\n".join(parts)


def build_blocks(
    resolve_rust_lines: bool = False,
    meta: dict | None = None,
) -> tuple[dict[str, str], list[str]]:
    """Build all rendered Markdown/SVG blocks and collect any data or source-line errors.

    When ``resolve_rust_lines`` is True (write mode), Rust function links use the line
    numbers freshly resolved by function name in the working tree. When False (check mode),
    Rust functions are still verified to exist by name, while links keep the recorded line
    numbers from ``stage-pages-data.json`` so unrelated line shifts in ``src/`` do not fail.
    """
    errors: list[str] = []
    i9 = json.loads((RESULTS_DIR / "i9-stage-counters.json").read_text())
    summary = json.loads((RESULTS_DIR / "analysis-summary.json").read_text())
    floors = json.loads((RESULTS_DIR / "i9-floors.json").read_text())
    catalogue = load_primitive_catalogue(RESULTS_DIR)
    if meta is None:
        meta = json.loads((RESULTS_DIR / "stage-pages-data.json").read_text())
    rows, stats = load_block_costs()
    lineage = load_lineage()

    verify_i9_json(i9, errors)
    resolved_rust = verify_source_lines(meta, errors)
    if resolve_rust_lines:
        sync_rust_lines(meta, resolved_rust)

    blob_base = meta["repo_blob_base"]
    lean_docs_base = meta["lean_docs_base"]
    blocks: dict[str, str] = {
        "overview-stacked-svg": render_overview_stacked_svg(i9),
        "overview-stage-table": render_overview_stage_table(i9, summary, meta),
        "overview-headroom-table": render_overview_headroom_table(floors),
        "overview-counts-table": render_overview_counts_table(rows, stats),
        "chase-lanes-svg": render_chase_lanes_svg(json.loads(FILM_BLOCK.read_text())),
    }
    if catalogue is not None:
        blocks["overview-catalogue-table"] = render_overview_catalogue_table(catalogue, blob_base)

    rust_line_map = resolved_rust if resolve_rust_lines else None
    for st in meta["stages"]:
        slug = st["slug"]
        blocks[f"{slug}-summary"] = render_stage_summary(st, i9, summary, stats, floors)
        blocks[f"{slug}-cost-table"] = render_stage_cost_table(st, i9, summary, lineage)
        blocks[f"{slug}-substage-table"] = render_substage_table(st)
        blocks[f"{slug}-lean-table"] = render_lean_table(st, blob_base, lean_docs_base)
        blocks[f"{slug}-rust-table"] = render_rust_table(st, blob_base, rust_line_map)
        blocks[f"{slug}-levers-table"] = render_levers_table(st)
        if catalogue is not None:
            blocks[f"{slug}-catalogue-table"] = render_stage_catalogue_table(slug, catalogue, blob_base)

    return blocks, errors


def apply_blocks(text: str, blocks: dict[str, str], page_name: str, errors: list[str]) -> str:
    """Replace every stages:begin/end marker block in text with its freshly rendered content."""
    def repl(match: re.Match[str]) -> str:
        prefix, block_id, _old, suffix = match.groups()
        if block_id not in blocks:
            errors.append(f"{page_name}: unknown block id {block_id!r}")
            return match.group(0)
        return f"{prefix}{blocks[block_id]}\n{suffix}"

    return BLOCK_RE.sub(repl, text)


def main() -> int:
    """CLI entry point: render stage pages or fail if any page disagrees with data."""
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--check",
        action="store_true",
        help="Exit non-zero if any stage page/data disagrees or a named function disappears.",
    )
    mode.add_argument(
        "--write",
        action="store_true",
        help="Regenerate Rust source line links and stage pages in place (default).",
    )
    args = parser.parse_args()

    meta_path = RESULTS_DIR / "stage-pages-data.json"
    meta_before = meta_path.read_text()
    meta = json.loads(meta_before)

    blocks, errors = build_blocks(resolve_rust_lines=not args.check, meta=meta)
    pages = sorted(STAGES_DIR.glob("*.md"))
    if not pages:
        errors.append(f"no stage pages found under {STAGES_DIR.relative_to(ROOT)}")

    changed: list[Path] = []
    pending_writes: list[tuple[Path, str]] = []
    for page in pages:
        old = page.read_text()
        if not BLOCK_RE.search(old):
            errors.append(f"{page.relative_to(ROOT)}: contains no <!-- stages:begin ... --> markers")
            continue
        new = apply_blocks(old, blocks, str(page.relative_to(ROOT)), errors)
        if new != old:
            changed.append(page)
            if args.check:
                diff = "".join(
                    difflib.unified_diff(
                        old.splitlines(keepends=True),
                        new.splitlines(keepends=True),
                        fromfile=str(page.relative_to(ROOT)),
                        tofile=f"{page.relative_to(ROOT)} (expected)",
                        n=2,
                    )
                )
                sys.stderr.write(diff)
            else:
                pending_writes.append((page, new))

    if errors:
        for e in errors:
            sys.stderr.write(f"error: {e}\n")
        return 1

    if args.check and changed:
        sys.stderr.write(
            f"\n{len(changed)} stage page(s) disagree with research/cost-map/results/. "
            "Run: python3 docs/scripts/render_stages.py\n"
        )
        return 1

    if not args.check:
        meta_after = json.dumps(meta, indent=2, ensure_ascii=False) + "\n"
        meta_updated = meta_after != meta_before
        if meta_updated:
            meta_path.write_text(meta_after)
        for page, new in pending_writes:
            page.write_text(new)
        suffix = " and updated stage-pages-data.json" if meta_updated else ""
        print(f"Rendered {len(pages)} stage pages ({len(changed)} updated){suffix}.")
        return 0

    print(f"OK: {len(pages)} stage pages match research/cost-map/results/ and named Rust functions resolve.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
