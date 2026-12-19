#!/usr/bin/env python3
"""Scorer and report builder for bench-stage-counters-i9.

Reads a completed run directory:
  - pmu_plan.json
  - stage_counters/<build>-<mode>-<pass>.jsonl
  - perf_stat/<build>-<mode>-<pass>-r<rep>.csv and .json

Computes minimum and median across repetitions for every (build, mode, pmu, stage),
plus per-role (scanner vs worker) tables, core-type attribution (cpu_core vs cpu_atom
vs cpu), Top-Down Level-1 and Level-2 slots where offered by the PMU, instructions and
branch misses per output byte, stage shares, whole-process `perf stat` accounting
checks, and an explicit record of any unavailable counters.
"""

from __future__ import annotations

import json
import math
from pathlib import Path
import statistics
import sys

STAGE_ORDER = [
    "magic_scan",
    "huffman_scan",
    "mtf_rle2",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "fallback_bwt",
    "spelling",
    "spell_settle",
    "rle1",
    "crc",
    "other_overhead",
]


def parse_perf_csv(path: Path) -> dict[str, tuple[float | None, float, str]]:
    """Parse `perf stat -x,` CSV into {event_name: (value, enabled_pct, raw)}."""
    parsed: dict[str, tuple[float | None, float, str]] = {}
    if not path.exists():
        return parsed
    for line in path.read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        f = line.split(",")
        if len(f) > 2 and "/" in f[2] and not f[2].endswith("/"):
            end = next((i for i in range(3, len(f)) if f[i].endswith("/")), None)
            if end is not None:
                f = f[:2] + [",".join(f[2 : end + 1])] + f[end + 1 :]
        if len(f) < 5:
            continue
        raw_v, ev, pct_s = f[0].strip(), f[2].strip(), f[4].strip()
        try:
            pct = float(pct_s) if pct_s else 100.0
        except ValueError:
            pct = 0.0
        try:
            val: float | None = float(raw_v)
            if not math.isfinite(val):
                val = None
        except ValueError:
            val = None
        parsed[ev] = (val, pct, raw_v)
    return parsed


def agg_min_med(vals: list[float]) -> tuple[float | None, float | None]:
    """Return (min, median) over finite values, or (None, None) when empty."""
    clean = [v for v in vals if v is not None and math.isfinite(v)]
    if not clean:
        return None, None
    return min(clean), statistics.median(clean)


def fmt_num(v: float | None, digits: int = 3) -> str:
    """Format a finite float with fixed precision, or 'n/a'."""
    if v is None or not math.isfinite(v):
        return "n/a"
    return f"{v:.{digits}f}"


def fmt_int(v: float | None) -> str:
    """Format a finite number as a comma-separated integer, or 'n/a'."""
    if v is None or not math.isfinite(v):
        return "n/a"
    return f"{v:,.0f}"


def load_stage_jsonl(path: Path) -> list[dict]:
    """Load newline-delimited JSON records from a stage_counters output file."""
    if not path.exists():
        return []
    recs = []
    for line in path.read_text().splitlines():
        line = line.strip()
        if line:
            recs.append(json.loads(line))
    return recs


def extract_stage_rep_metrics(
    rec: dict,
    role_filter: set[str] | None = None,
) -> tuple[
    dict[str, dict[str, dict[str, float]]],
    dict[str, dict[str, float]],
    dict[str, int],
    dict[str, float],
]:
    """Extract per-PMU stage counts, core-type wall ns, mux counts, and overhead from one rep.

    Returns (stage_pmu_vals, stage_core_ns, mux_counts, empty_overhead).
    """
    perf = rec["perf"]
    pmu_meta = {p["name"]: p["events"] for p in perf.get("pmus", [])}
    stage_pmu_vals: dict[str, dict[str, dict[str, float]]] = {}
    stage_core_ns: dict[str, dict[str, float]] = {}
    mux_counts: dict[str, int] = {}
    empty_est: dict[str, float] = {}

    for pmu_name in pmu_meta:
        stage_pmu_vals[pmu_name] = {}
        mux_counts[pmu_name] = 0

    for role_name, rdata in perf.get("roles", {}).items():
        if role_filter is not None and role_name not in role_filter:
            continue
        empty_reads = rdata.get("empty_reads", 0)
        empty_pmus = rdata.get("empty_pmus", {})
        role_windows: dict[str, int] = {p: 0 for p in pmu_meta}

        for sname, sdata in rdata.get("stages", {}).items():
            ct_map = stage_core_ns.setdefault(sname, {})
            for ct, ns in sdata.get("core_type_ns", {}).items():
                ct_map[ct] = ct_map.get(ct, 0.0) + float(ns)

            for pmu_name, ev_list in pmu_meta.items():
                b = sdata.get("pmus", {}).get(pmu_name)
                if not b:
                    continue
                vals = b.get("v", [])
                mux_counts[pmu_name] += int(b.get("mux", 0))
                role_windows[pmu_name] += int(b.get("w", 0))
                smap = stage_pmu_vals[pmu_name].setdefault(sname, {})
                for idx, ev in enumerate(ev_list):
                    if idx < len(vals):
                        scaled = float(vals[idx]) * float(ev.get("scale", 1.0))
                        smap[ev["label"]] = smap.get(ev["label"], 0.0) + scaled

        if empty_reads > 0:
            for pmu_name, ev_list in pmu_meta.items():
                eb = empty_pmus.get(pmu_name)
                if not eb:
                    continue
                evals = eb.get("v", [])
                w = role_windows[pmu_name]
                for idx, ev in enumerate(ev_list):
                    if idx < len(evals):
                        per_read = (float(evals[idx]) * float(ev.get("scale", 1.0))) / float(
                            empty_reads
                        )
                        key = f"{pmu_name}:{ev['label']}"
                        empty_est[key] = empty_est.get(key, 0.0) + per_read * w

    return stage_pmu_vals, stage_core_ns, mux_counts, empty_est


def compute_topdown_l1(td_mode: str, evs: dict[str, float]) -> dict[str, float | None]:
    """Compute Top-Down Level 1 percentages from aggregated stage counters."""
    res: dict[str, float | None] = {
        "retiring_pct": None,
        "bad_spec_pct": None,
        "fe_bound_pct": None,
        "be_bound_pct": None,
    }
    if td_mode == "perf_metrics":
        slots = evs.get("slots", 0.0)
        if slots > 0:
            res["retiring_pct"] = 100.0 * evs.get("topdown_retiring", 0.0) / slots
            res["bad_spec_pct"] = 100.0 * evs.get("topdown_bad_spec", 0.0) / slots
            res["fe_bound_pct"] = 100.0 * evs.get("topdown_fe_bound", 0.0) / slots
            res["be_bound_pct"] = 100.0 * evs.get("topdown_be_bound", 0.0) / slots
    elif td_mode == "sysfs_skl":
        # Two passes (td_l1a and td_l1b) each have their own topdown_total_slots.
        slots_a = evs.get("td_l1a:topdown_total_slots", 0.0)
        slots_b = evs.get("td_l1b:topdown_total_slots", 0.0)
        retired = evs.get("td_l1a:topdown_slots_retired", 0.0)
        fetch = evs.get("td_l1a:topdown_fetch_bubbles", 0.0)
        issued = evs.get("td_l1b:topdown_slots_issued", 0.0)
        recov = evs.get("td_l1b:topdown_recovery_bubbles", 0.0)
        if slots_a > 0 and slots_b > 0:
            ret = retired / slots_a
            fe = fetch / slots_a
            # Normalize retired/slots_a against slots_b ratio so cross-pass slight cycle drift cancels.
            iss = issued / slots_b
            rec = recov / slots_b
            bs = max(0.0, iss - ret + rec)
            be = max(0.0, 1.0 - ret - fe - bs)
            res["retiring_pct"] = 100.0 * ret
            res["fe_bound_pct"] = 100.0 * fe
            res["bad_spec_pct"] = 100.0 * bs
            res["be_bound_pct"] = 100.0 * be
    elif td_mode == "direct_slots":
        cyc_a = evs.get("td_l1a:cycles", 0.0)
        cyc_b = evs.get("td_l1b:cycles", 0.0)
        ret_v = evs.get("td_l1a:topdown_retiring")
        fe_v = evs.get("td_l1a:topdown_fe_bound")
        bs_v = evs.get("td_l1b:topdown_bad_spec")
        be_v = evs.get("td_l1b:topdown_be_bound")
        if cyc_a > 0 and cyc_b > 0 and None not in (ret_v, fe_v, bs_v, be_v):
            total = (ret_v + fe_v) + (bs_v + be_v) * (cyc_a / cyc_b)
            if total > 0:
                res["retiring_pct"] = 100.0 * ret_v / total
                res["fe_bound_pct"] = 100.0 * fe_v / total
                res["bad_spec_pct"] = 100.0 * (bs_v * cyc_a / cyc_b) / total
                res["be_bound_pct"] = 100.0 * (be_v * cyc_a / cyc_b) / total
    return res


def compute_topdown_l2(td_mode: str, evs: dict[str, float]) -> dict[str, float | None]:
    """Compute Top-Down Level 2 metrics where available."""
    out: dict[str, float | None] = {}
    if td_mode == "perf_metrics":
        slots = evs.get("td_l2:slots", 0.0)
        if slots > 0:
            for k in (
                "topdown_heavy_ops",
                "topdown_br_mispredict",
                "topdown_fetch_lat",
                "topdown_mem_bound",
            ):
                v = evs.get(f"td_l2:{k}")
                if v is not None:
                    out[f"{k}_pct"] = 100.0 * v / slots
    # Programmable L2 stall breakdown (cycle_activity.* advertised by PMU)
    cyc_be = evs.get("td_l2_be:cycles", 0.0)
    if cyc_be > 0:
        for k in ("stalls_total", "stalls_mem_any", "stalls_l3_miss"):
            v = evs.get(f"td_l2_be:{k}")
            if v is not None:
                out[f"{k}_pct_cyc"] = 100.0 * v / cyc_be
    cyc_fe = evs.get("td_l2_fe_bs:cycles", 0.0)
    if cyc_fe > 0:
        fe0 = evs.get("td_l2_fe_bs:fe_lat_zero_uops")
        if fe0 is not None:
            out["fe_lat_zero_uops_pct_cyc"] = 100.0 * fe0 / cyc_fe
        for k in ("br_misp_all", "machine_clears"):
            v = evs.get(f"td_l2_fe_bs:{k}")
            if v is not None:
                out[k] = v
    return out


def load_whole_perf_stat(
    run_dir: Path,
    plan: dict,
    build: str,
    mode: str,
    pass_name: str,
    reps: int,
) -> dict[str, dict[str, list[float]]]:
    """Load whole-process `perf stat` CSVs: result[pmu_name][label] = [val_r0, val_r1, ...]."""
    pdef = next((p for p in plan["passes"] if p["name"] == pass_name), None)
    if not pdef:
        return {}
    out: dict[str, dict[str, list[float]]] = {pmu: {} for pmu in pdef["per_pmu"]}
    ps_dir = run_dir / "perf_stat"
    for r in range(reps):
        csv_path = ps_dir / f"{build}-{mode}-{pass_name}-r{r}.csv"
        parsed = parse_perf_csv(csv_path)
        if not parsed:
            continue
        for pmu_name, evs in pdef["per_pmu"].items():
            for ev in evs:
                label = ev["label"]
                scale = float(ev.get("scale", 1.0))
                # Match by exact perf_event, by label, or by pmu/name/
                candidates = [
                    ev["perf_event"],
                    label,
                    ev["perf_event"].rstrip("/"),
                ]
                inner = ev["perf_event"].split("/")[1] if "/" in ev["perf_event"] else ""
                if inner:
                    candidates.append(f"{pmu_name}/{inner}/")
                    candidates.append(f"{pmu_name}/{inner}")
                    if len(pdef["per_pmu"]) == 1:
                        candidates.append(inner)
                val = None
                for cand in candidates:
                    if cand in parsed and parsed[cand][0] is not None:
                        val = parsed[cand][0]
                        break
                if val is None:
                    for k, (v, _pct, _raw) in parsed.items():
                        if v is None:
                            continue
                        if (
                            k == f"{pmu_name}/{label}/"
                            or k == f"{pmu_name}/{label}"
                            or (
                                len(pdef["per_pmu"]) == 1
                                and (k.endswith(f"/{label}/") or k == label)
                            )
                        ):
                            val = v
                            break
                if val is not None:
                    out[pmu_name].setdefault(label, []).append(val * scale)
    return out


def score_run(run_dir: Path) -> tuple[str, list[str], str]:
    """Score a run directory and return (report_md, tsv_lines, outcome_line)."""
    plan_path = run_dir / "pmu_plan.json"
    if not plan_path.exists():
        raise SystemExit(f"missing {plan_path}")
    plan = json.loads(plan_path.read_text())

    sc_dir = run_dir / "stage_counters"
    files = sorted(sc_dir.glob("*.jsonl")) if sc_dir.is_dir() else []

    # Group files by (build, mode) -> {pass_name: [rep_records]}
    by_cell: dict[tuple[str, str], dict[str, list[dict]]] = {}
    builds_seen: list[str] = []
    modes_seen: list[str] = []
    for f in files:
        # Filename: <build>-<mode>-<pass>.jsonl
        stem = f.stem
        parts = stem.split("-", 2)
        if len(parts) != 3:
            continue
        build, mode, pass_name = parts
        if build not in builds_seen:
            builds_seen.append(build)
        if mode not in modes_seen:
            modes_seen.append(mode)
        recs = load_stage_jsonl(f)
        if recs:
            by_cell.setdefault((build, mode), {})[pass_name] = recs

    pmu_td_modes = {p["name"]: p.get("topdown_mode", "unavailable") for p in plan.get("pmus", [])}
    pmu_names = [p["name"] for p in plan.get("pmus", [])]

    md: list[str] = []
    md.append("# `bench-stage-counters-i9` Readback Report\n")
    md.append(f"- `perf_event_paranoid`: `{plan.get('perf_event_paranoid')}`")
    md.append(f"- `perf` version: `{plan.get('perf_version')}`")
    md.append(f"- Hybrid PMUs (`cpu_core`/`cpu_atom`): `{plan.get('hybrid_pmus')}`")
    md.append(
        "- Discovered PMUs: "
        + (
            ", ".join(
                f"`{p['name']}` (type={p['type']}, {len(p['cpus'])} CPUs, topdown={p['topdown_mode']})"
                for p in plan.get("pmus", [])
            )
            or "none"
        )
    )
    md.append(
        "- Probed passes: "
        + (", ".join(f"`{p['name']}`" for p in plan.get("passes", [])) or "none (timing-only)")
    )
    md.append("")

    if plan.get("unavailable"):
        md.append("## Unavailable Counters / Probes (Recorded, Never Ignored)\n")
        md.append("| Scope | PMU | Events / Item | Reason |")
        md.append("|---|---|---|---|")
        for u in plan["unavailable"]:
            evs = ", ".join(u.get("events", [])) if "events" in u else u.get("name", "")
            md.append(
                f"| `{u.get('scope', '')}` | `{u.get('pmu', '-')}` | `{evs}` | {u.get('reason', '')} |"
            )
        md.append("")

    tsv_header = [
        "build",
        "mode",
        "role_group",
        "pmu",
        "stage",
        "out_bytes",
        "reps",
        "wall_ms_min",
        "wall_ms_med",
        "insns_min",
        "insns_med",
        "insns_per_byte_med",
        "insns_share_pct",
        "cycles_min",
        "cycles_med",
        "cycles_per_byte_med",
        "ipc_med",
        "br_misses_min",
        "br_misses_med",
        "br_misses_per_byte_med",
        "br_miss_rate_pct",
        "retiring_pct",
        "bad_spec_pct",
        "fe_bound_pct",
        "be_bound_pct",
        "l2_summary",
        "core_type_share",
    ]
    tsv_lines: list[str] = ["\t".join(tsv_header)]

    any_errors: list[str] = []
    cells_scored = 0

    for build in builds_seen:
        for mode in modes_seen:
            pass_map = by_cell.get((build, mode), {})
            if not pass_map:
                continue
            cells_scored += 1
            first_recs = next(iter(pass_map.values()))
            out_bytes = int(first_recs[0].get("out_bytes", 0))
            reps = len(first_recs)
            wall_min, wall_med = agg_min_med([float(r["wall_s"]) * 1000.0 for r in first_recs])

            md.append(f"## Build `{build}` — Mode `{mode}` (reps={reps}, out={out_bytes:,} B)\n")
            md.append(
                f"- Decode wall time (from first pass): min **{fmt_num(wall_min, 2)} ms**, "
                f"median **{fmt_num(wall_med, 2)} ms**"
                + (
                    f" ({out_bytes / (wall_med / 1000.0) / 1e9:.2f} GB/s median)"
                    if wall_med and wall_med > 0 and out_bytes > 0
                    else ""
                )
            )

            # Collect runtime errors from stage_perf if any
            cell_errs: set[str] = set()
            for recs in pass_map.values():
                for rec in recs:
                    for e in rec.get("perf", {}).get("errors", []):
                        cell_errs.add(e)
            if cell_errs:
                any_errors.extend(sorted(cell_errs))
                md.append(
                    "- Runtime counter errors: " + "; ".join(f"`{e}`" for e in sorted(cell_errs))
                )
            md.append("")

            role_groups: list[tuple[str, set[str] | None]] = [("all", None)]
            if mode == "10t_stream":
                role_groups.extend([("scanner", {"scanner"}), ("workers", {"worker"})])
            elif mode == "10t_direct":
                role_groups.extend([("main", {"main"}), ("workers", {"worker"})])

            active_pmus = pmu_names if pmu_names else ["none"]

            for rg_name, role_filter in role_groups:
                for pmu_name in active_pmus:
                    # Aggregate per-rep metrics across all passes for this (role_group, pmu)
                    # per_stage_series[stage][key] = [rep_0, rep_1, ...]
                    per_stage_series: dict[str, dict[str, list[float]]] = {
                        s: {} for s in STAGE_ORDER
                    }
                    per_stage_ct_ns: dict[str, dict[str, list[float]]] = {
                        s: {} for s in STAGE_ORDER
                    }
                    mux_by_pass: dict[str, int] = {}
                    empty_by_key: dict[str, list[float]] = {}

                    for pass_name, recs in pass_map.items():
                        for rec in recs:
                            spv, sct, mux, empty_est = extract_stage_rep_metrics(rec, role_filter)
                            if pmu_name in mux:
                                mux_by_pass[pass_name] = (
                                    mux_by_pass.get(pass_name, 0) + mux[pmu_name]
                                )
                            for ek, ev in empty_est.items():
                                if ek.startswith(f"{pmu_name}:"):
                                    empty_by_key.setdefault(
                                        f"{pass_name}:{ek.split(':', 1)[1]}", []
                                    ).append(ev)
                            for sname in STAGE_ORDER:
                                # Wall ns from core_type_ns (only once, from core or first pass)
                                if pass_name == (
                                    "core" if "core" in pass_map else next(iter(pass_map))
                                ):
                                    ct_map = sct.get(sname, {})
                                    tot_ns = sum(ct_map.values())
                                    per_stage_series[sname].setdefault("stage_ms", []).append(
                                        tot_ns / 1e6
                                    )
                                    for ct, ns in ct_map.items():
                                        per_stage_ct_ns[sname].setdefault(ct, []).append(ns)
                                if pmu_name in spv:
                                    for ev_label, val in spv[pmu_name].get(sname, {}).items():
                                        per_stage_series[sname].setdefault(
                                            f"{pass_name}:{ev_label}", []
                                        ).append(val)

                    # Compute totals for shares
                    tot_insns_med = 0.0
                    tot_cycles_med = 0.0
                    stage_meds: dict[str, dict[str, float]] = {}
                    stage_mins: dict[str, dict[str, float]] = {}
                    for sname in STAGE_ORDER:
                        stage_meds[sname] = {}
                        stage_mins[sname] = {}
                        for k, vals in per_stage_series[sname].items():
                            mn, mdv = agg_min_med(vals)
                            if mn is not None and mdv is not None:
                                stage_mins[sname][k] = mn
                                stage_meds[sname][k] = mdv
                        tot_insns_med += stage_meds[sname].get("core:instructions", 0.0)
                        tot_cycles_med += stage_meds[sname].get("core:cycles", 0.0)

                    td_mode = pmu_td_modes.get(pmu_name, "unavailable")
                    md.append(f"### Role `{rg_name}` — PMU `{pmu_name}` (topdown=`{td_mode}`)\n")
                    if any(v > 0 for v in mux_by_pass.values()):
                        md.append(
                            "- **WARNING: multiplexed windows observed:** "
                            + ", ".join(f"`{k}={v}`" for k, v in mux_by_pass.items() if v > 0)
                        )

                    md.append(
                        "| Stage | Wall ms (min/med) | Insns (med) | Insns/B | Share% | Cycles (med) | IPC | BrMiss/B | BrMiss% | Ret% | BadSpec% | FE% | BE% | L2 | Core type |"
                    )
                    md.append(
                        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|"
                    )

                    for sname in STAGE_ORDER:
                        sm = stage_meds[sname]
                        sn = stage_mins[sname]
                        # Skip completely inactive stages (0 ns and 0 instructions)
                        if (
                            sm.get("stage_ms", 0.0) == 0.0
                            and sm.get("core:instructions", 0.0) == 0.0
                        ):
                            continue
                        insns_med = sm.get("core:instructions")
                        insns_min = sn.get("core:instructions")
                        cyc_med = sm.get("core:cycles")
                        cyc_min = sn.get("core:cycles")
                        br_med = sm.get("core:branches")
                        bm_med = sm.get("core:branch_misses")
                        bm_min = sn.get("core:branch_misses")
                        insns_b = (
                            (insns_med / out_bytes)
                            if (insns_med is not None and out_bytes > 0)
                            else None
                        )
                        cyc_b = (
                            (cyc_med / out_bytes)
                            if (cyc_med is not None and out_bytes > 0)
                            else None
                        )
                        bm_b = (
                            (bm_med / out_bytes) if (bm_med is not None and out_bytes > 0) else None
                        )
                        share = (
                            (100.0 * insns_med / tot_insns_med)
                            if (insns_med is not None and tot_insns_med > 0)
                            else None
                        )
                        ipc = (
                            (insns_med / cyc_med)
                            if (insns_med is not None and cyc_med and cyc_med > 0)
                            else None
                        )
                        bm_rate = (
                            (100.0 * bm_med / br_med)
                            if (bm_med is not None and br_med and br_med > 0)
                            else None
                        )

                        # Pass topdown keys (both unqualified for perf_metrics and pass-prefixed)
                        td_evs = dict(sm)
                        for k, v in sm.items():
                            if k.startswith("td_l1:"):
                                td_evs[k.split(":", 1)[1]] = v
                        td1 = compute_topdown_l1(td_mode, td_evs)
                        td2 = compute_topdown_l2(td_mode, sm)
                        l2_str = (
                            ", ".join(
                                f"{k}={v:.1f}%"
                                if k.endswith(("_pct", "_pct_cyc"))
                                else f"{k}={v:,.0f}"
                                for k, v in td2.items()
                                if v is not None
                            )
                            or "-"
                        )

                        # Core type attribution
                        ct_totals = {
                            ct: statistics.median(v)
                            for ct, v in per_stage_ct_ns[sname].items()
                            if v
                        }
                        ct_sum = sum(ct_totals.values())
                        ct_str = (
                            ", ".join(
                                f"{ct}:{100.0 * v / ct_sum:.0f}%"
                                for ct, v in sorted(ct_totals.items())
                                if v > 0
                            )
                            if ct_sum > 0
                            else "-"
                        )

                        md.append(
                            f"| `{sname}` | {fmt_num(sn.get('stage_ms'), 2)}/{fmt_num(sm.get('stage_ms'), 2)} "
                            f"| {fmt_int(insns_med)} | {fmt_num(insns_b, 3)} | {fmt_num(share, 1)} "
                            f"| {fmt_int(cyc_med)} | {fmt_num(ipc, 2)} | {fmt_num(bm_b, 5)} | {fmt_num(bm_rate, 2)} "
                            f"| {fmt_num(td1['retiring_pct'], 1)} | {fmt_num(td1['bad_spec_pct'], 1)} "
                            f"| {fmt_num(td1['fe_bound_pct'], 1)} | {fmt_num(td1['be_bound_pct'], 1)} "
                            f"| {l2_str} | {ct_str} |"
                        )

                        tsv_lines.append(
                            "\t".join(
                                [
                                    build,
                                    mode,
                                    rg_name,
                                    pmu_name,
                                    sname,
                                    str(out_bytes),
                                    str(reps),
                                    fmt_num(sn.get("stage_ms"), 4),
                                    fmt_num(sm.get("stage_ms"), 4),
                                    fmt_num(insns_min, 1),
                                    fmt_num(insns_med, 1),
                                    fmt_num(insns_b, 5),
                                    fmt_num(share, 3),
                                    fmt_num(cyc_min, 1),
                                    fmt_num(cyc_med, 1),
                                    fmt_num(cyc_b, 5),
                                    fmt_num(ipc, 4),
                                    fmt_num(bm_min, 1),
                                    fmt_num(bm_med, 1),
                                    fmt_num(bm_b, 7),
                                    fmt_num(bm_rate, 4),
                                    fmt_num(td1["retiring_pct"], 3),
                                    fmt_num(td1["bad_spec_pct"], 3),
                                    fmt_num(td1["fe_bound_pct"], 3),
                                    fmt_num(td1["be_bound_pct"], 3),
                                    l2_str,
                                    ct_str,
                                ]
                            )
                        )

                    # Whole-process `perf stat` accounting check (for role_group == "all")
                    if rg_name == "all" and pmu_name != "none" and "core" in pass_map:
                        whole_core = load_whole_perf_stat(
                            run_dir, plan, build, mode, "core", reps
                        ).get(pmu_name, {})
                        ro_core = load_whole_perf_stat(
                            run_dir, plan, build, "read_only", "core", reps
                        ).get(pmu_name, {})
                        md.append("")
                        md.append(
                            f"#### Whole-process `perf stat` accounting check (`{build}`, `{mode}`, `{pmu_name}`)\n"
                        )
                        md.append(
                            "| Metric | Stage sum (med) | Unmodified whole `perf stat` (med) | `read_only` (med) | Decode-only (`whole - ro`) | Stage sum / Decode-only | Est. bracket overhead |"
                        )
                        md.append("|---|---:|---:|---:|---:|---:|---:|")
                        for ev_label in ("instructions", "cycles", "branches", "branch_misses"):
                            ss = sum(
                                stage_meds[s].get(f"core:{ev_label}", 0.0) for s in STAGE_ORDER
                            )
                            _, wh = agg_min_med(whole_core.get(ev_label, []))
                            _, ro = agg_min_med(ro_core.get(ev_label, []))
                            dec_only = (wh - ro) if (wh is not None and ro is not None) else wh
                            ratio = (ss / dec_only) if (dec_only and dec_only > 0) else None
                            _, ov = agg_min_med(empty_by_key.get(f"core:{ev_label}", []))
                            ov_pct = (
                                f"{100.0 * ov / ss:.2f}%" if (ov is not None and ss > 0) else "n/a"
                            )
                            md.append(
                                f"| `{ev_label}` | {fmt_int(ss)} | {fmt_int(wh)} | {fmt_int(ro)} "
                                f"| {fmt_int(dec_only)} | {fmt_num(ratio, 4)}x | {ov_pct} |"
                            )
                    md.append("")

    has_hw = bool(plan.get("passes"))
    status = (
        "RECORDED"
        if (cells_scored > 0 and has_hw)
        else ("RECORDED_NO_HW_COUNTERS" if cells_scored > 0 else "VOID")
    )
    outcome = (
        f"OUTCOME {status}: cells={cells_scored} passes={len(plan.get('passes', []))} "
        f"pmus={','.join(pmu_names) or 'none'} hybrid={plan.get('hybrid_pmus')} "
        f"unavailable={len(plan.get('unavailable', []))} errors={len(any_errors)}"
    )
    md.append("## Outcome\n")
    md.append(f"`{outcome}`\n")
    return "\n".join(md) + "\n", tsv_lines, outcome


def main(argv: list[str] | None = None) -> int:
    """Score a bench-stage-counters-i9 run directory from the command line."""
    if argv is None:
        argv = sys.argv[1:]
    if len(argv) != 1:
        raise SystemExit("usage: score.py RUN_DIR")
    run_dir = Path(argv[0])
    report_md, tsv_lines, outcome = score_run(run_dir)
    (run_dir / "report.md").write_text(report_md)
    (run_dir / "summary.tsv").write_text("\n".join(tsv_lines) + "\n")
    print(report_md)
    print(outcome)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
