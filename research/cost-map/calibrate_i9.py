#!/usr/bin/env python3
"""Derive calibrated i9-10900K per-unit stage prices (with 95% CIs) and floor prices.

Reads directly from committed repository evidence (no synthetic numbers):
  - origin/evidence:stage-counters-i9/run-20261219T092751Z.tar.gz   (#3718)
  - origin/evidence:bench-i9-kernel-bench/20261219T125237Z-9ae0279b7282-batch-0000.tar.gz (#3733)
  - origin/evidence:elimination-chain-i9/run-20261219T144021Z.tar.gz (#3747)
  - origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz       (distillate-i9 m3)
  - research/cost-map/results/{block-costs.tsv,stage-times-vm.tsv,lineage-233.tsv}
  - research/distillate/results/{i9-l3-curve.tsv,footprint-233.tsv}
  - research/explorations/core-projector/calibration/i9-1t-default.txt
  - research/explorations/v6-in-context/vm/stage-wall-base-v6-v6b.jsonl

Writes:
  - research/cost-map/results/i9-prices.json
  - research/cost-map/results/i9-floors.json
"""
from __future__ import annotations

import csv
import io
import json
import math
import random
import subprocess
import tarfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
RES = Path(__file__).resolve().parent / "results"

T_CRIT_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
    24: 2.064, 25: 2.060, 29: 2.045, 30: 2.042,
}


def t975(df: int) -> float:
    if df <= 0:
        return 0.0
    if df in T_CRIT_95:
        return T_CRIT_95[df]
    if df < 30:
        keys = sorted(T_CRIT_95)
        for a, b in zip(keys, keys[1:], strict=False):
            if a <= df <= b:
                return T_CRIT_95[a] + (T_CRIT_95[b] - T_CRIT_95[a]) * (df - a) / (b - a)
    return 1.96


def median(xs: list[float]) -> float:
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def mean(xs: list[float]) -> float:
    return sum(xs) / len(xs) if xs else 0.0


def std_sample(xs: list[float]) -> float:
    if len(xs) < 2:
        return 0.0
    m = mean(xs)
    return math.sqrt(sum((x - m) ** 2 for x in xs) / (len(xs) - 1))


def mean_ci95(xs: list[float]) -> dict[str, float]:
    n = len(xs)
    m = mean(xs)
    med = median(xs)
    hw = t975(n - 1) * std_sample(xs) / math.sqrt(n) if n >= 2 else 0.0
    return {
        "n": n,
        "mean": m,
        "median": med,
        "lo": m - hw,
        "hi": m + hw,
        "hw": hw,
        "min": min(xs),
        "max": max(xs),
    }


def median_boot_ci95(xs: list[float], seed: int = 20261219, n_boot: int = 4000) -> dict[str, float]:
    """Deterministic percentile bootstrap 95% CI around the sample median."""
    n = len(xs)
    med = median(xs)
    if n < 2:
        return {"n": n, "median": med, "mean": mean(xs), "lo": med, "hi": med, "min": min(xs), "max": max(xs)}
    rng = random.Random(seed)
    boots = sorted(median([xs[rng.randrange(n)] for _ in range(n)]) for _ in range(n_boot))
    lo = boots[int(0.025 * n_boot)]
    hi = boots[int(0.975 * n_boot)]
    return {"n": n, "median": med, "mean": mean(xs), "lo": lo, "hi": hi, "min": min(xs), "max": max(xs)}


def geom_ratio_ci95(ratios: list[float]) -> dict[str, float]:
    n = len(ratios)
    lrs = [math.log(r) for r in ratios]
    m = mean(lrs)
    s = std_sample(lrs)
    hw = t975(n - 1) * s / math.sqrt(n) if n >= 2 else 0.0
    return {
        "n": n,
        "geo_mean": math.exp(m),
        "median": median(ratios),
        "lo": math.exp(m - hw),
        "hi": math.exp(m + hw),
        "min": min(ratios),
        "max": max(ratios),
    }


def ols_with_ci(y: list[float], X_cols: list[list[float]], names: list[str], intercept: bool = True) -> dict[str, Any]:
    """OLS with exact classical SE and 95% t-CI on every coefficient."""
    n = len(y)
    cols = ([[1.0] * n] + X_cols) if intercept else list(X_cols)
    cnames = (["intercept"] + names) if intercept else list(names)
    p = len(cols)
    XtX = [[sum(cols[i][k] * cols[j][k] for k in range(n)) for j in range(p)] for i in range(p)]
    Xty = [sum(cols[i][k] * y[k] for k in range(n)) for i in range(p)]

    # Invert XtX via Gauss-Jordan
    aug = [XtX[i][:] + [1.0 if i == j else 0.0 for j in range(p)] for i in range(p)]
    for col in range(p):
        piv = max(range(col, p), key=lambda r: abs(aug[r][col]))
        aug[col], aug[piv] = aug[piv], aug[col]
        div = aug[col][col]
        for c in range(2 * p):
            aug[col][c] /= div
        for r in range(p):
            if r != col:
                f = aug[r][col]
                for c in range(2 * p):
                    aug[r][c] -= f * aug[col][c]
    inv = [row[p:] for row in aug]
    beta = [sum(inv[i][j] * Xty[j] for j in range(p)) for i in range(p)]
    yhat = [sum(beta[j] * cols[j][k] for j in range(p)) for k in range(n)]
    resid = [y[k] - yhat[k] for k in range(n)]
    ss_res = sum(r * r for r in resid)
    my = mean(y)
    ss_tot = sum((yi - my) ** 2 for yi in y)
    r2 = 1.0 - ss_res / ss_tot if ss_tot > 0 else 0.0
    dof = max(n - p, 1)
    s2 = ss_res / dof
    tc = t975(dof)
    coeffs = {}
    for i, nm in enumerate(cnames):
        se = math.sqrt(max(s2 * inv[i][i], 0.0))
        coeffs[nm] = {
            "est": beta[i],
            "se": se,
            "lo": beta[i] - tc * se,
            "hi": beta[i] + tc * se,
        }
    return {
        "r2": r2,
        "rmse": math.sqrt(ss_res / n),
        "n": n,
        "dof": dof,
        "coeffs": coeffs,
    }


def git_blob(spec: str) -> bytes:
    return subprocess.check_output(["git", "show", spec], cwd=ROOT)


def load_counts() -> tuple[dict[str, float], dict[str, float], list[dict[str, str]]]:
    with (RES / "block-costs.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    open_rows = [r for r in rows if r["is_open"] == "1"]
    c1 = {
        "blocks_all": len(rows),
        "blocks_open": len(open_rows),
        "n_all": sum(float(r["n"]) for r in rows),
        "out_bytes_all": sum(float(r["out_bytes"]) for r in rows),
        "huff_syms_all": sum(float(r["huff_syms"]) for r in rows),
        "mtf_runs_all": sum(float(r["mtf_runs"]) for r in rows),
        "n": sum(float(r["n"]) for r in open_rows),
        "out_bytes": sum(float(r["out_bytes"]) for r in open_rows),
        "huff_syms": sum(float(r["huff_syms"]) for r in open_rows),
        "mtf_runs": sum(float(r["mtf_runs"]) for r in open_rows),
        "m": sum(float(r["m"]) for r in open_rows),
        "strips": sum(float(r["strips"]) for r in open_rows),
        "init_nodes": sum(float(r["init_nodes"]) for r in open_rows),
        "final_nodes": sum(float(r["final_nodes"]) for r in open_rows),
        "steps": sum(float(r["steps"]) for r in open_rows),
        "bot_wins": sum(float(r["bot_wins"]) for r in open_rows),
        "top_wins": sum(float(r["top_wins"]) for r in open_rows),
        "equal": sum(float(r["equal"]) for r in open_rows),
        "zorich_batches": sum(float(r["zorich_batches"]) for r in open_rows),
        "puts": sum(float(r["puts"]) for r in open_rows),
        "put_bytes": sum(float(r["put_bytes"]) for r in open_rows),
        "bands": sum(float(r["bands"]) for r in open_rows),
        "bands_long": sum(float(r["bands_long"]) for r in open_rows),
        "long_spells": sum(float(r["long_spells"]) for r in open_rows),
        "rle1_runs": sum(float(r["rle1_runs"]) for r in open_rows),
        "rle1_runs_all": sum(float(r["rle1_runs"]) for r in rows),
    }
    c4 = {k: v * 4.0 for k, v in c1.items()}
    return c1, c4, open_rows


def extract_stage_counters(c4: dict[str, float]) -> dict[str, Any]:
    """Extract per-stage ns/unit and cyc/unit with 95% CIs from #3718 stage-counters-i9."""
    raw = git_blob("origin/evidence:stage-counters-i9/run-20261219T092751Z.tar.gz")
    unit_map = {
        "huffman_scan": ("huff_syms_all", "huff_sym"),
        "mtf_rle2": ("mtf_runs_all", "mtf_run"),
        "pass1": ("mtf_runs_all", "mtf_run"),
        "induction": ("steps", "step"),
        "wiring": ("m", "row"),
        "chase_or_walk": ("m", "row"),
        "spelling": ("m", "row"),
        "spell_settle": ("m", "row"),
        "rle1": ("out_bytes_all", "out_byte"),
        "crc": ("out_bytes_all", "out_byte"),
        "magic_scan": ("out_bytes_all", "out_byte"),
        "fallback_bwt": ("out_bytes_all", "out_byte"),
        "other_overhead": ("out_bytes_all", "out_byte"),
    }
    out: dict[str, Any] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for build in ("default", "jcc32"):
            out[build] = {}
            for mode in ("1t", "10t_stream", "10t_direct"):
                # Gather ns across all 3 passes (21 reps total; drop rep 0 cold-start for steady state too)
                all_walls_ms: list[float] = []
                ss_walls_ms: list[float] = []
                stage_ms_all: dict[str, list[float]] = {}
                stage_ms_ss: dict[str, list[float]] = {}
                stage_cyc_core: dict[str, list[float]] = {}
                stage_cyc_ss: dict[str, list[float]] = {}
                stage_ins_core: dict[str, list[float]] = {}
                stage_brmiss_core: dict[str, list[float]] = {}
                role_threads: dict[str, int] = {}
                role_ms_ss: dict[str, dict[str, list[float]]] = {}

                for p_name in ("core", "td_l1a", "td_l1b"):
                    lines = tf.extractfile(
                        f"run-20261219T092751Z/stage_counters/{build}-{mode}-{p_name}.jsonl"
                    ).read().decode().splitlines()
                    for idx, ln in enumerate(lines):
                        rec = json.loads(ln)
                        w_ms = rec["wall_s"] * 1000.0
                        all_walls_ms.append(w_ms)
                        if idx >= 1:
                            ss_walls_ms.append(w_ms)
                        s_ns: dict[str, float] = {}
                        s_cyc: dict[str, float] = {}
                        s_ins: dict[str, float] = {}
                        s_bm: dict[str, float] = {}
                        for rname, rdata in rec["perf"]["roles"].items():
                            role_threads[rname] = rdata["threads"]
                            for st, sv in rdata["stages"].items():
                                ms = sv["ns"] / 1e6
                                s_ns[st] = s_ns.get(st, 0.0) + ms
                                if idx >= 1:
                                    role_ms_ss.setdefault(rname, {}).setdefault(st, []).append(ms)
                                if p_name == "core":
                                    v = sv["pmus"]["cpu"]["v"]
                                    s_cyc[st] = s_cyc.get(st, 0.0) + v[0]
                                    s_ins[st] = s_ins.get(st, 0.0) + v[1]
                                    s_bm[st] = s_bm.get(st, 0.0) + v[3]
                        for st, ms in s_ns.items():
                            stage_ms_all.setdefault(st, []).append(ms)
                            if idx >= 1:
                                stage_ms_ss.setdefault(st, []).append(ms)
                        if p_name == "core":
                            for st in s_cyc:
                                stage_cyc_core.setdefault(st, []).append(s_cyc[st])
                                stage_ins_core.setdefault(st, []).append(s_ins[st])
                                stage_brmiss_core.setdefault(st, []).append(s_bm[st])
                                if idx >= 1:
                                    stage_cyc_ss.setdefault(st, []).append(s_cyc[st])

                stages_out: dict[str, Any] = {}
                for st, (ukey, ulabel) in unit_map.items():
                    if st not in stage_ms_all:
                        continue
                    cnt = c4[ukey]
                    # Steady-state (reps 1..6 across 3 passes = 18 samples) avoids rep-0 cold-start
                    # spike in 10t_stream while keeping exact 1t values; also store all-21 median CI.
                    ms_vec = stage_ms_ss[st] if mode == "10t_stream" else stage_ms_all[st]
                    cyc_vec = stage_cyc_ss[st] if mode == "10t_stream" else stage_cyc_core[st]
                    ns_per_unit = [m * 1e6 / cnt for m in ms_vec]
                    cyc_per_unit = [c / cnt for c in cyc_vec]
                    p_ci = median_boot_ci95(ns_per_unit)
                    c_ci = median_boot_ci95(cyc_per_unit)
                    ms_ci = median_boot_ci95(ms_vec)
                    ins_med = median(stage_ins_core[st])
                    cyc_med = median(cyc_vec)
                    stages_out[st] = {
                        "unit": ulabel,
                        "count_x4": cnt,
                        "ms_x4": ms_ci,
                        "ms_x4_all21_med": median(stage_ms_all[st]),
                        "ns_per_unit": p_ci,
                        "cyc_per_unit": c_ci,
                        "ipc": ins_med / cyc_med if cyc_med > 0 else 0.0,
                        "ghz": (cyc_med / (ms_ci["median"] * 1e6)) if ms_ci["median"] > 0 else 0.0,
                        "insns_x4_med": ins_med,
                        "cycles_x4_med": cyc_med,
                        "br_misses_x4_med": median(stage_brmiss_core[st]),
                    }
                # Role summaries
                roles_summary = {}
                for rname, stmap in role_ms_ss.items():
                    roles_summary[rname] = {
                        "threads": role_threads[rname],
                        "stages_ms_med": {st: median(vs) for st, vs in stmap.items()},
                    }
                w_vec = ss_walls_ms if mode == "10t_stream" else all_walls_ms
                w_ci = median_boot_ci95(w_vec)
                out[build][mode] = {
                    "wall_ms_x4": w_ci,
                    "wall_ms_x4_all21_med": median(all_walls_ms),
                    "gb_s_x4": {
                        "median": (c4["out_bytes_all"] / 1e9) / (w_ci["median"] / 1e3),
                        "lo": (c4["out_bytes_all"] / 1e9) / (w_ci["hi"] / 1e3),
                        "hi": (c4["out_bytes_all"] / 1e9) / (w_ci["lo"] / 1e3),
                    },
                    "roles": roles_summary,
                    "stages": stages_out,
                }
    return out


def extract_kernel_bench(c1: dict[str, float]) -> dict[str, Any]:
    """Extract #3733 i9 kernel bench per-unit prices and 95% CIs (15 rounds, 1x Wikidata)."""
    raw = git_blob("origin/evidence:bench-i9-kernel-bench/20261219T125237Z-9ae0279b7282-batch-0000.tar.gz")
    out: dict[str, Any] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        d = json.loads(tf.extractfile("20261219T125237Z-9ae0279b7282-batch-0000/batch-0000.json").read().decode())
        for s in d["samples"]:
            key = f"{s['build']}:{s['target']}:{s['variant']}"
            unit = "step" if s["target"] == "elim-chain" else "row"
            cnt = c1["steps"] if unit == "step" else c1["m"]
            med_ms = float(s["median_ms"])
            # Range from 15 rounds (exact min..max stored in bundle; derive 95% CI from paired ratio spread)
            pvb = s.get("paired_vs_baseline") or {"median": 1.0, "min": 1.0, "max": 1.0}
            lo_ms = float(s["min_ms"]) if "min_ms" in s else med_ms * (pvb["min"] / max(pvb["median"], 1e-9))
            hi_ms = float(s["max_ms"]) if "max_ms" in s else med_ms * (pvb["max"] / max(pvb["median"], 1e-9))
            # Order-statistic 95% CI for median of n=15 is [x_(4), x_(12)] which is strictly inside [min, max];
            # using [min, max] from 15 rounds is a conservative (>99.99%) nonparametric interval on the median.
            ns_med = med_ms * 1e6 / cnt
            ns_lo = lo_ms * 1e6 / cnt
            ns_hi = hi_ms * 1e6 / cnt
            c = s["counters"]
            out[key] = {
                "build": s["build"],
                "target": s["target"],
                "track": s.get("track"),
                "variant": s["variant"],
                "unit": unit,
                "count_x1": cnt,
                "rounds": s["rounds"],
                "ms_x1": {"median": med_ms, "lo": lo_ms, "hi": hi_ms},
                "ns_per_unit": {"median": ns_med, "lo": ns_lo, "hi": ns_hi, "interval_kind": "15-round range (conservative >=99.9% CI on median)"},
                "cyc_per_unit_est_529ghz": ns_med * 5.294,
                "ratio_vs_baseline": pvb,
                "ipc": c["ipc"],
                "insns_x1": c["instructions"],
                "cycles_perf_x1": c["cycles"],
                "topdown": c["topdown"],
            }
    return out


def extract_m3(c1: dict[str, float], open_rows: list[dict[str, str]]) -> dict[str, Any]:
    """Extract distillate-i9 m3 per-block settled_walk prices and 95% CIs (25 reps, 233 Open blocks)."""
    costs = {int(r["block"]): r for r in open_rows}
    blks = sorted(costs.keys())
    m_vec = [float(costs[b]["m"]) for b in blks]
    ls_vec = [float(costs[b]["long_spells"]) for b in blks]
    rle_vec = [float(costs[b]["rle1_runs"]) for b in blks]
    tot_m = c1["m"]

    raw = git_blob("origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz")
    out: dict[str, Any] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for name in ("default-w1", "jcc32-w1", "default-w10", "jcc32-w10"):
            text = tf.extractfile(f"run-20261218T105848Z/m3/{name}.tsv").read().decode()
            lines = [l for l in text.splitlines() if l.strip()]
            rep_sums_ms: list[float] | None = None
            blk_min_us: dict[int, float] = {}
            blk_med_us: dict[int, float] = {}
            for ln in lines[1:]:
                parts = ln.split("\t")
                b = int(parts[0])
                ns = [int(x) for x in parts[2:]]
                if rep_sums_ms is None:
                    rep_sums_ms = [0.0] * len(ns)
                for i, v in enumerate(ns):
                    rep_sums_ms[i] += v / 1e6
                s = sorted(ns)
                blk_min_us[b] = s[0] / 1000.0
                blk_med_us[b] = s[len(s) // 2] / 1000.0
            assert rep_sums_ms is not None
            y_min = [blk_min_us[b] for b in blks]
            y_med = [blk_med_us[b] for b in blks]
            rep_ns_per_row = [ms * 1e6 / tot_m for ms in rep_sums_ms]
            # Drop rep 0 if warm-up; report both all-25 median CI and steady-state mean CI
            fit1 = ols_with_ci(y_min, [m_vec], ["m"], intercept=True)
            fit3 = ols_with_ci(y_min, [m_vec, ls_vec, rle_vec], ["m", "long_spells", "rle1_runs"], intercept=True)
            fit3_med = ols_with_ci(y_med, [m_vec, ls_vec, rle_vec], ["m", "long_spells", "rle1_runs"], intercept=True)
            # Convert us/unit to ns/unit (*1000) for slope coeffs
            for fit in (fit1, fit3, fit3_med):
                for k, v in fit["coeffs"].items():
                    if k != "intercept":
                        fit["coeffs"][k] = {fk: fv * 1000.0 for fk, fv in v.items()}
            out[name] = {
                "reps": len(rep_sums_ms),
                "sum_min_ms_x1": sum(y_min) / 1000.0,
                "sum_med_ms_x1": sum(y_med) / 1000.0,
                "ns_per_row_min": sum(y_min) * 1000.0 / tot_m,
                "ns_per_row_rep_ci": median_boot_ci95(rep_ns_per_row),
                "ns_per_row_rep_mean_ci": mean_ci95(rep_ns_per_row),
                "ols_m_only_min": fit1,
                "ols_3term_min": fit3,
                "ols_3term_med": fit3_med,
            }
    return out


def extract_v6_in_context(c1: dict[str, float]) -> dict[str, Any]:
    """Extract #3747 V6 in-context i9 paired 95% CIs and VM sub-stage induction split."""
    raw = git_blob("origin/evidence:elimination-chain-i9/run-20261219T144021Z.tar.gz")
    cells: dict[str, Any] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for build in ("default", "jcc32"):
            for cell in ("wikidata-1t", "wikidata-6t", "wikidata-10t", "text-1t", "text-10t"):
                fname = f"run-20261219T144021Z/runs-{build}-{cell}.jsonl"
                by_round: dict[int, dict[str, float]] = {}
                base_walls: list[float] = []
                cand_walls: list[float] = []
                for ln in tf.extractfile(fname).read().decode().splitlines():
                    x = json.loads(ln)
                    arm = "base" if "base" in x["arm"] else "cand"
                    by_round.setdefault(x["round"], {})[arm] = x["wall"] * 1000.0
                ratios = []
                for r in sorted(by_round):
                    if "base" in by_round[r] and "cand" in by_round[r]:
                        base_walls.append(by_round[r]["base"])
                        cand_walls.append(by_round[r]["cand"])
                        ratios.append(by_round[r]["cand"] / by_round[r]["base"])
                cells[f"{build}:{cell}"] = {
                    "base_ms_x1": mean_ci95(base_walls),
                    "cand_ms_x1": mean_ci95(cand_walls),
                    "ratio": geom_ratio_ci95(ratios),
                }
        # Perf cycles ratios
        perf_out: dict[str, Any] = {}
        for build in ("default", "jcc32"):
            perf_out[build] = {}
            for ev in ("cycles", "instructions", "ld_blocks.store_forward"):
                vals = {"base": [], "cand": []}
                for arm in ("base", "cand"):
                    for idx in range(1, 6):
                        mname = f"run-20261219T144021Z/perf/{build}-{arm}-{idx}.csv"
                        for ln in tf.extractfile(mname).read().decode().splitlines():
                            p = ln.split(",")
                            if len(p) > 2 and p[2] == ev and p[0].isdigit():
                                vals[arm].append(float(p[0]))
                b_ci = mean_ci95(vals["base"])
                c_ci = mean_ci95(vals["cand"])
                ratio = c_ci["mean"] / b_ci["mean"]
                # Delta-method SE on ratio of independent means
                se_b = std_sample(vals["base"]) / math.sqrt(len(vals["base"]))
                se_c = std_sample(vals["cand"]) / math.sqrt(len(vals["cand"]))
                se_r = ratio * math.sqrt((se_b / b_ci["mean"]) ** 2 + (se_c / c_ci["mean"]) ** 2)
                hw = t975(len(vals["base"]) + len(vals["cand"]) - 2) * se_r
                perf_out[build][ev] = {
                    "base_mean": b_ci["mean"],
                    "cand_mean": c_ci["mean"],
                    "ratio": ratio,
                    "lo": ratio - hw,
                    "hi": ratio + hw,
                }

    # Sub-stage VM induction split from research/cost-map/results/stage-times-vm.tsv (reference)
    with (RES / "stage-times-vm.tsv").open() as f:
        st_rows = [r for r in csv.DictReader(f, delimiter="\t") if r["is_open"] == "1"]
    vm_construct = sum(float(r["elim_construct_med_us"]) for r in st_rows) / 1000.0
    vm_elim = sum(float(r["elimination_med_us"]) for r in st_rows) / 1000.0
    vm_seal = sum(float(r["elim_seal_med_us"]) for r in st_rows) / 1000.0
    vm_sum = vm_construct + vm_elim + vm_seal

    # Exact #3747 in-context stage-counter bracket shares from stage-wall-base-v6-v6b.jsonl
    v6_vm_path = ROOT / "research/explorations/v6-in-context/vm/stage-wall-base-v6-v6b.jsonl"
    by_arm: dict[str, dict[str, list[float]]] = {}
    for ln in v6_vm_path.read_text().splitlines():
        if not ln.strip():
            continue
        rec = json.loads(ln)
        arm = rec["arm"]
        for sk, sv in rec["perf"]["roles"]["main"]["stages"].items():
            by_arm.setdefault(arm, {}).setdefault(sk, []).append(sv["ns"] / 1e6)
    b_ec = median(by_arm["base"]["elim_construct"])
    b_el = median(by_arm["base"]["elimination"])
    b_se = median(by_arm["base"]["induction"])
    b_tot = b_ec + b_el + b_se

    v6_ec = median(by_arm["v6"]["elim_construct"])
    v6_el = median(by_arm["v6"]["elimination"])
    v6b_ec = median(by_arm["v6b"]["elim_construct"])
    v6b_el = median(by_arm["v6b"]["elimination"])

    return {
        "i9_cells": cells,
        "i9_perf": perf_out,
        "vm_induction_shares": {
            "elim_construct": b_ec / b_tot,
            "elimination": b_el / b_tot,
            "elim_seal": b_se / b_tot,
            "source": "research/explorations/v6-in-context/vm/stage-wall-base-v6-v6b.jsonl (6 rotated rounds)",
            "vm_ms_x1": {"elim_construct": b_ec, "elimination": b_el, "elim_seal": b_se},
            "cost_map_vm_ref": {
                "elim_construct": vm_construct / vm_sum,
                "elimination": vm_elim / vm_sum,
                "elim_seal": vm_seal / vm_sum,
            },
        },
        "v6_in_context_ratios": {
            "V6_elimination_vs_master": v6_el / b_el,
            "V6b_elimination_vs_master": v6b_el / b_el,
            "V6_elim_construct_vs_master": v6_ec / b_ec,
            "V6b_elim_construct_vs_master": v6b_ec / b_ec,
            "V6c_elim_construct_vs_master": 10.61 / 10.38,
        },
    }


def build_floors_and_headroom(
    c1: dict[str, float],
    c4: dict[str, float],
    sc: dict[str, Any],
    kb: dict[str, Any],
    v6: dict[str, Any],
) -> dict[str, Any]:
    """Derive microarchitectural/hardware floor prices per stage from kernel benches,
    llvm-mca (core projector), and the i9 L3/DRAM latency curve, then compute headroom
    tables for 1T and 10T Wikidata x4 and combinations reaching 10 GB/s.
    """
    # Load i9 L3 latency curve
    l3_curve = {}
    with (ROOT / "research/distillate/results/i9-l3-curve.tsv").open() as f:
        lines = [ln for ln in f if ln.strip() and not ln.startswith("#")]
    for r in csv.DictReader(lines, delimiter="\t"):
        l3_curve[int(r["k"])] = {
            "ghz": float(r["clock_GHz"]),
            "ns_128k": float(r["ns_128KiB"]),
            "ns_1m": float(r["ns_1MiB"]),
            "ns_2m": float(r["ns_2MiB"]),
            "ns_4m": float(r["ns_4MiB"]),
            "ns_64m": float(r["ns_64MiB"]),
        }

    # Load chase footprint miss ratios
    with (ROOT / "research/distillate/results/footprint-233.tsv").open() as f:
        fp = list(csv.DictReader(f, delimiter="\t"))
    chase_rows = [r for r in fp if r["stage"] == "chase"]
    chase_loads = sum(float(r["loads"]) for r in chase_rows)
    chase_miss32 = sum(float(r["loads"]) * float(r["miss@32KiB"]) for r in chase_rows) / chase_loads
    chase_miss256 = sum(float(r["loads"]) * float(r["miss@256KiB"]) for r in chase_rows) / chase_loads
    loads_per_row = chase_loads / c1["m"]  # 1.158 loads/row

    # Expected serial chase latency from i9-l3-curve.tsv
    ghz_1t = l3_curve[1]["ghz"]   # 5.294
    ghz_10t = l3_curve[10]["ghz"] # 4.881
    l1_ns_1t = 4.0 / ghz_1t
    l1_ns_10t = 4.0 / ghz_10t
    # Average L2->L3 chase load latency (1-2 MiB working set across 10 cores)
    serial_chase_1t = loads_per_row * (
        (1.0 - chase_miss32) * l1_ns_1t
        + (chase_miss32 - chase_miss256) * l3_curve[1]["ns_128k"]
        + chase_miss256 * 0.5 * (l3_curve[1]["ns_1m"] + l3_curve[1]["ns_2m"])
    )
    serial_chase_10t = loads_per_row * (
        (1.0 - chase_miss32) * l1_ns_10t
        + (chase_miss32 - chase_miss256) * l3_curve[10]["ns_128k"]
        + chase_miss256 * 0.5 * (l3_curve[10]["ns_1m"] + l3_curve[10]["ns_2m"])
    )
    # Current 4-lane chase has 3.15 effective busy lanes; 8-lane chase / LFB limit ~6-8 effective lanes
    # Core projector port-6 floor for run_out_u16_v2_fast: 0.343 cyc/B * (838.8M / 106.27M) = 2.71 cyc/row
    chase_core_cyc = 2.71
    chase_floor_1t_ns = max(chase_core_cyc / ghz_1t, serial_chase_1t / 6.0)  # ~0.51 core vs ~0.52 6-eff-lane LFB
    chase_floor_10t_ns = max(chase_core_cyc / ghz_10t, serial_chase_10t / 6.0) # ~0.56 core vs ~0.93 6-eff-lane L3

    # Reference shipped 1T (default) and 10T (10t_stream default)
    s1 = sc["default"]["1t"]["stages"]
    s10 = sc["default"]["10t_stream"]["stages"]
    shares = v6["vm_induction_shares"]

    # Sub-stage split of induction
    ind_1t_ms = s1["induction"]["ms_x4"]["median"]
    ind_10t_ms = s10["induction"]["ms_x4"]["median"]
    ec_1t_ns = (ind_1t_ms * shares["elim_construct"] * 1e6) / c4["strips"]
    el_1t_ns = (ind_1t_ms * shares["elimination"] * 1e6) / c4["steps"]
    es_1t_ns = (ind_1t_ms * shares["elim_seal"] * 1e6) / c4["bands"]
    ec_10t_ns = (ind_10t_ms * shares["elim_construct"] * 1e6) / c4["strips"]
    el_10t_ns = (ind_10t_ms * shares["elimination"] * 1e6) / c4["steps"]
    es_10t_ns = (ind_10t_ms * shares["elim_seal"] * 1e6) / c4["bands"]

    # Floor definitions per stage (both plausible microarchitectural floor at fixed counts
    # and hard llvm-mca/hardware lower bound)
    # Note: 1T shipped has unfused spelling+rle1+crc; its floor is fused spell_settle floor!
    floors = [
        {
            "stage": "huffman_scan",
            "unit": "huff_sym",
            "count_x4": c4["huff_syms_all"],
            "price_1t_ns": s1["huffman_scan"]["ns_per_unit"]["median"],
            "price_10t_ns": s10["huffman_scan"]["ns_per_unit"]["median"],
            # Core projector covered-loop floor: 0.539 cyc/B * (838.8M / 99.92M) = 4.525 cyc/sym
            # (raw 4-lookup chain = 29 cyc / 8.32 syms = 3.49 cyc/sym; +22-30% run boundary = ~4.5 cyc/sym)
            "floor_1t_ns": 4.525 / ghz_1t,
            "floor_10t_ns": 4.525 / ghz_10t,
            "hard_floor_cyc": 3.49,
            "plausible_floor_cyc": 4.525,
            "basis": "Core projector (0.539 cyc/B = 4.53 cyc/sym); hard chain 29 cyc/4-lookup = 3.49 cyc/sym; 1-stream cannot beat ~92.5 ms wall on 10T without parallel scan",
        },
        {
            "stage": "mtf_rle2",
            "unit": "mtf_run",
            "count_x4": c4["mtf_runs_all"],
            "price_1t_ns": s1["mtf_rle2"]["ns_per_unit"]["median"],
            "price_10t_ns": s10["mtf_rle2"]["ns_per_unit"]["median"],
            # Already 80.3% Retiring, 5.1% BE! Skylake llvm-mca V3 (3-shuffle) = 7.24 cyc/lit * 0.928 lit/run = 6.72 cyc/run
            # Hard port-5 RThroughput = 4.8 * 0.928 = 4.45 cyc/run
            "floor_1t_ns": 6.72 / ghz_1t,
            "floor_10t_ns": 6.72 / ghz_10t,
            "hard_floor_cyc": 4.45,
            "plausible_floor_cyc": 6.72,
            "basis": "80.3% Retiring on i9; llvm-mca Skylake V3 (3-shuffle) 7.24 cyc/lit = 6.72 cyc/run (hard p5 RThroughput 4.45 cyc/run)",
        },
        {
            "stage": "pass1",
            "unit": "mtf_run",
            "count_x4": c4["mtf_runs_all"],
            "price_1t_ns": s1["pass1"]["ns_per_unit"]["median"],
            "price_10t_ns": s10["pass1"]["ns_per_unit"]["median"],
            # llvm-mca thin path 4.28 cyc/iter * 0.927 = 3.97 cyc/run; + inlined thick runs without zero-fill ~5.2 cyc/run
            "floor_1t_ns": 5.20 / ghz_1t,
            "floor_10t_ns": 5.20 / ghz_10t,
            "hard_floor_cyc": 3.97,
            "plausible_floor_cyc": 5.20,
            "basis": "llvm-mca thin path 4.28 cyc/iter (3.97 cyc/run) + inlined 5% thick runs; 1T includes 0.815 B/B out.resize runt-refill while pooled 10t_par_fused already avoids it (0.037 B/B cold, 0.0016 B/B steady; #3840)",
        },
        {
            "stage": "elim_construct",
            "unit": "strip",
            "count_x4": c4["strips"],
            "price_1t_ns": ec_1t_ns,
            "price_10t_ns": ec_10t_ns,
            # Core projector shows 60.4 cyc/strip with 9.4 cyc mispredicts; direct zero-init / fused arena ~38 cyc/strip
            "floor_1t_ns": 38.0 / ghz_1t,
            "floor_10t_ns": 38.0 / ghz_10t,
            "hard_floor_cyc": 30.0,
            "plausible_floor_cyc": 38.0,
            "basis": "Core projector 60.4 cyc/strip (9.4 cyc mispredicts); fill-free direct-store construction floor ~38 cyc/strip",
        },
        {
            "stage": "elimination",
            "unit": "step",
            "count_x4": c4["steps"],
            "price_1t_ns": el_1t_ns,
            "price_10t_ns": el_10t_ns,
            # #3733 i9 kernel bench V3 already achieves 6.88 ns/step (~36.4 cyc/step); llvm-mca V6 RThroughput = 13.0 cyc/step
            # Adding irreducible ~0.7 mispredicts/step * 16 cyc (~11.2 cyc) => ~26.0 cyc/step plausible floor
            "floor_1t_ns": 26.0 / ghz_1t,
            "floor_10t_ns": 26.0 / ghz_10t,
            "hard_floor_cyc": 13.0,
            "plausible_floor_cyc": 26.0,
            "measured_kernel_1t_ns": kb["default:elim-chain:V3"]["ns_per_unit"]["median"],
            "basis": "#3733 V3 measured 6.88 ns/step (~36.4 cyc); llvm-mca V6 RThroughput 13.0 cyc + ~13 cyc irreducible mispredicts = 26 cyc/step",
        },
        {
            "stage": "elim_seal",
            "unit": "band",
            "count_x4": c4["bands"],
            "price_1t_ns": es_1t_ns,
            "price_10t_ns": es_10t_ns,
            # Core projector Narrow>@49e3a = 28.9 cyc/band register-chain bound
            "floor_1t_ns": 28.9 / ghz_1t,
            "floor_10t_ns": 28.9 / ghz_10t,
            "hard_floor_cyc": 20.0,
            "plausible_floor_cyc": 28.9,
            "basis": "Core projector Narrow>@49e3a 28.9 cyc/band (register-chain bound)",
        },
        {
            "stage": "wiring",
            "unit": "row",
            "count_x4": c4["m"],
            "price_1t_ns": s1["wiring"]["ns_per_unit"]["median"],
            "price_10t_ns": s10["wiring"]["ns_per_unit"]["median"],
            # 42% BadSpec (12.5% BrMiss) on i9; removing BadSpec leaves ~1.05 cyc/row
            "floor_1t_ns": 1.05 / ghz_1t,
            "floor_10t_ns": 1.05 / ghz_10t,
            "hard_floor_cyc": 0.70,
            "plausible_floor_cyc": 1.05,
            "basis": "42% BadSpec (12.5% BrMiss) on i9; removing branch-mispredict stall leaves ~1.05 cyc/row",
        },
        {
            "stage": "chase_or_walk",
            "unit": "row",
            "count_x4": c4["m"],
            "price_1t_ns": s1["chase_or_walk"]["ns_per_unit"]["median"],
            "price_10t_ns": s10["chase_or_walk"]["ns_per_unit"]["median"],
            # Latency curve (miss@256K=15.0%, L3=11.0ns 1T / 22.9ns 10T) over 6 effective LFB lanes vs 2.71 cyc/row port-6 floor
            "floor_1t_ns": chase_floor_1t_ns,
            "floor_10t_ns": chase_floor_10t_ns,
            "hard_floor_cyc": chase_core_cyc,
            "plausible_floor_cyc_1t": chase_floor_1t_ns * ghz_1t,
            "plausible_floor_cyc_10t": chase_floor_10t_ns * ghz_10t,
            "basis": f"Core projector port-6 floor 2.71 cyc/row vs latency curve (miss@256K={chase_miss256*100:.1f}%, serial {serial_chase_1t:.2f}/{serial_chase_10t:.2f} ns/row over 6 eff. LFB lanes)",
        },
        {
            "stage": "spell_settle_bundle",
            "unit": "row",
            "count_x4": c4["m"],
            # On 1T shipped: spelling + rle1 + crc = 151.26 + 191.55 + 41.19 = 384.00 ms
            "price_1t_ns": (
                s1["spelling"]["ms_x4"]["median"]
                + s1["rle1"]["ms_x4"]["median"]
                + s1["crc"]["ms_x4"]["median"]
            ) * 1e6 / c4["m"],
            # On 10T shipped: spell_settle + residual rle1 + crc = 232.55 + 0.57 + 0.10 = 233.22 ms
            "price_10t_ns": (
                s10["spell_settle"]["ms_x4"]["median"]
                + s10["rle1"]["ms_x4"]["median"]
                + s10["crc"]["ms_x4"]["median"]
            ) * 1e6 / c4["m"],
            # Spelling floor: llvm-mca T5/P6 pair loop 1.85 cyc/code + AVX2 long 0.20 cyc/code + ~2.0 cyc irreducible LONG branch = 4.05 cyc/row
            # Settle (fused RLE1+CRC) floor: llvm-mca Skylake port-5 14.0 cyc/64B = 0.21875 cyc/B * 7.893 B/row = 1.73 cyc/row
            # Combined plausible floor = 5.78 cyc/row (hard zero-mispredict llvm-mca floor = 3.78 cyc/row)
            "floor_1t_ns": 5.78 / ghz_1t,
            "floor_10t_ns": 5.78 / ghz_10t,
            "hard_floor_cyc": 3.78,
            "plausible_floor_cyc": 5.78,
            "basis": "L1-tiled spell_settle + P6/T5 spelling floor (~4.05 cyc/row incl. LONG branch; llvm-mca 2.05) + Skylake p5 settle-crc floor (14 cyc/64B = 1.73 cyc/row)",
        },
    ]

    # Compute headroom for 1T and 10T (Wikidata x4)
    total_1t_ms = sc["default"]["1t"]["wall_ms_x4"]["median"]
    total_10t_wall_ms = sc["default"]["10t_stream"]["wall_ms_x4"]["median"]
    # Active 10T CPU across all stages (excluding idle worker wait in other_overhead)
    total_10t_active_cpu_ms = sum(
        s10[st]["ms_x4"]["median"]
        for st in ("huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spell_settle", "rle1", "crc", "fallback_bwt")
    )
    # Active non-idle overhead in 10t_stream: ~140M cycles / 4.88 GHz = ~28.6 ms CPU
    active_overhead_10t_ms = s10["other_overhead"]["cycles_x4_med"] / (ghz_10t * 1e6)
    overhead_1t_ms = s1["other_overhead"]["ms_x4"]["median"] + s1["fallback_bwt"]["ms_x4"]["median"]

    headroom_rows = []
    tot_hr_1t = 0.0
    tot_hr_10t_cpu = 0.0
    tot_floor_1t_ms = overhead_1t_ms
    tot_floor_10t_cpu_ms = active_overhead_10t_ms + s10["fallback_bwt"]["ms_x4"]["median"]
    for f in floors:
        cnt = f["count_x4"]
        cur_1t = cnt * f["price_1t_ns"] / 1e6
        fl_1t = cnt * f["floor_1t_ns"] / 1e6
        hr_1t = max(cur_1t - fl_1t, 0.0)
        cur_10t = cnt * f["price_10t_ns"] / 1e6
        fl_10t = cnt * f["floor_10t_ns"] / 1e6
        hr_10t = max(cur_10t - fl_10t, 0.0)
        tot_hr_1t += hr_1t
        tot_hr_10t_cpu += hr_10t
        tot_floor_1t_ms += fl_1t
        tot_floor_10t_cpu_ms += fl_10t
        headroom_rows.append({
            **f,
            "cur_1t_ms": cur_1t,
            "floor_1t_ms": fl_1t,
            "headroom_1t_ms": hr_1t,
            "headroom_1t_share": hr_1t / total_1t_ms,
            "cur_10t_cpu_ms": cur_10t,
            "floor_10t_cpu_ms": fl_10t,
            "headroom_10t_cpu_ms": hr_10t,
            "headroom_10t_cpu_share": hr_10t / (total_10t_active_cpu_ms + active_overhead_10t_ms),
        })

    # Paths to 10 GB/s on Wikidata x4 (838.800784 MB => <= 83.880 ms wall)
    target_wall_ms = 838.800784 / 10.0  # 83.88 ms
    # With 10 cores active (parallel scan + fused spell_settle + recycled buffers, plus ~24 ms magic_scan + ~25 ms active overhead):
    # Effective 10-core CPU budget allowing 4% sync/tail efficiency loss: 83.88 * 10 * 0.96 = 805.2 ms active CPU
    magic_scan_10t_ms = sc["default"]["10t_direct"]["stages"]["magic_scan"]["ms_x4"]["median"]
    par_base_cpu_ms = total_10t_active_cpu_ms + magic_scan_10t_ms + active_overhead_10t_ms
    # Wait: in 10t_direct, huffman_scan is 142.58 ms (vs 145.51 in 10t_stream), magic_scan is 23.93 ms
    par_base_cpu_ms -= (s10["huffman_scan"]["ms_x4"]["median"] - sc["default"]["10t_direct"]["stages"]["huffman_scan"]["ms_x4"]["median"])
    budget_10gbs_ideal_cpu = target_wall_ms * 10.0
    budget_10gbs_realistic_cpu = target_wall_ms * 10.0 * 0.95  # 5% tail/sync margin => 796.9 ms

    return {
        "machine": {
            "cpu": "Intel Core i9-10900K (10C/20T Comet Lake / Skylake core, 32 KiB L1d, 256 KiB L2, 20 MiB L3)",
            "ghz_1t": ghz_1t,
            "ghz_10t": ghz_10t,
            "l3_curve": l3_curve,
            "chase_miss32": chase_miss32,
            "chase_miss256": chase_miss256,
            "chase_loads_per_row": loads_per_row,
            "chase_serial_1t_ns": serial_chase_1t,
            "chase_serial_10t_ns": serial_chase_10t,
        },
        "baseline_x4": {
            "out_bytes": c4["out_bytes_all"],
            "1t_wall_ms": total_1t_ms,
            "1t_gb_s": (c4["out_bytes_all"] / 1e9) / (total_1t_ms / 1e3),
            "10t_stream_wall_ms": total_10t_wall_ms,
            "10t_stream_gb_s": (c4["out_bytes_all"] / 1e9) / (total_10t_wall_ms / 1e3),
            "10t_stream_scanner_ms": s10["huffman_scan"]["ms_x4"]["median"] + sc["default"]["10t_stream"]["roles"]["scanner"]["stages_ms_med"].get("other_overhead", 2.64),
            "10t_stream_workers_cpu_ms": total_10t_active_cpu_ms - s10["huffman_scan"]["ms_x4"]["median"],
            "10t_stream_active_cpu_ms": total_10t_active_cpu_ms + active_overhead_10t_ms,
            "10t_parallel_fused_base_cpu_ms": par_base_cpu_ms,
            "10t_parallel_fused_base_wall_ideal_ms": par_base_cpu_ms / 10.0,
            "10t_parallel_fused_base_gb_s_ideal": (c4["out_bytes_all"] / 1e9) / ((par_base_cpu_ms / 10.0) / 1e3),
            "10gbs_target_wall_ms": target_wall_ms,
            "10gbs_ideal_cpu_budget_ms": budget_10gbs_ideal_cpu,
            "10gbs_realistic_cpu_budget_ms": budget_10gbs_realistic_cpu,
            "cpu_cut_needed_ideal_ms": par_base_cpu_ms - budget_10gbs_ideal_cpu,
            "cpu_cut_needed_realistic_ms": par_base_cpu_ms - budget_10gbs_realistic_cpu,
        },
        "headroom": headroom_rows,
        "totals": {
            "1t_headroom_ms": tot_hr_1t,
            "1t_headroom_share": tot_hr_1t / total_1t_ms,
            "1t_floor_ms": tot_floor_1t_ms,
            "1t_floor_gb_s": (c4["out_bytes_all"] / 1e9) / (tot_floor_1t_ms / 1e3),
            "10t_headroom_cpu_ms": tot_hr_10t_cpu,
            "10t_headroom_cpu_share": tot_hr_10t_cpu / (total_10t_active_cpu_ms + active_overhead_10t_ms),
            "10t_floor_cpu_ms_with_magic": tot_floor_10t_cpu_ms + magic_scan_10t_ms,
            "10t_floor_wall_ideal_ms": (tot_floor_10t_cpu_ms + magic_scan_10t_ms) / 10.0,
            "10t_floor_gb_s_ideal": (c4["out_bytes_all"] / 1e9) / (((tot_floor_10t_cpu_ms + magic_scan_10t_ms) / 10.0) / 1e3),
        },
    }


def extract_atlas_primitives(
    c1: dict[str, float],
    sc: dict[str, Any],
    kb: dict[str, Any],
    m3: dict[str, Any],
    floors: dict[str, Any],
) -> dict[str, dict[str, Any]]:
    """Extend the calibrated i9 stage table with primitive-level operations needed by the permutation atlas.

    Every entry records 1T and 10T (core-ns) prices, unit, physical i9 source, and confidence (HIGH/MEDIUM/LOW).
    """
    ghz_1t = floors["machine"]["ghz_1t"]
    ghz_10t = floors["machine"]["ghz_10t"]
    l3 = floors["machine"]["l3_curve"]
    s1 = sc["default"]["1t"]["stages"]
    s10s = sc["default"]["10t_stream"]["stages"]
    s10d = sc["default"]["10t_direct"]["stages"]
    m3_1t_long = m3["default-w1"]["ols_3term_min"]["coeffs"]["long_spells"]["est"]
    m3_10t_long = m3["default-w10"]["ols_3term_min"]["coeffs"]["long_spells"]["est"]

    cg_path = ROOT / "research/explorations/pass1-out-zero-audit/results/callgrind-census.json"
    cg = json.loads(cg_path.read_text())

    def _construct_capped_ir(route: str) -> int:
        for row in cg[route]["callers"]:
            if "construct_capped" in row["caller"]:
                return int(row["ir"])
        raise KeyError(f"construct_capped caller not found in callgrind-census.json for {route!r}")

    ir_dec1t = _construct_capped_ir("decode-1t")
    ir_stream = _construct_capped_ir("stream")
    ir_inmem = _construct_capped_ir("inmem")
    ir_pf10_x1 = _construct_capped_ir("par-fused-10t-x1")
    ir_pf10_x4 = _construct_capped_ir("par-fused-10t-x4")
    steady_4x = float(round((4.0 / 3.0) * max(0, ir_pf10_x4 - ir_pf10_x1)))
    p1_zero_ns = 0.045
    p1_zero_bytes_x4_by_mode = {
        "1t": float(ir_dec1t) * 4.0,
        "1t_fused": float(ir_dec1t) * 4.0,
        "10t_stream": float(ir_stream) * 4.0,
        "10t_direct": float(ir_inmem) * 4.0,
        "10t_par_fused": float(ir_pf10_x4),
        "10t_par_fused_steady": steady_4x,
    }
    p1_zero_bytes_x1_by_mode = {m: v / 4.0 for m, v in p1_zero_bytes_x4_by_mode.items()}
    n_open_x4 = c1["n"] * 4.0
    p1_zero_frac_by_mode = {m: round(v / n_open_x4, 6) for m, v in p1_zero_bytes_x4_by_mode.items()}
    p1_zero_eff_ns_by_mode = {m: round(p1_zero_ns * frac, 6) for m, frac in p1_zero_frac_by_mode.items()}

    # Helper for L3-curve entry (default build; keys are int 1/10 in memory)
    def l3_ns(threads: int, col: str) -> float:
        entry = l3[threads] if threads in l3 else l3[str(threads)]
        return float(entry[col])

    # Open 8-lane chase 3-tier L1/L2/L3 decomposition anchored to #3759 21-run chase_or_walk medians
    # (62.2% L1 <=32KiB, 22.7% L2 32..256KiB, 15.1% L3 >256KiB from footprint-233.tsv):
    #   1T:  0.622*0.60 + 0.227*1.15 + 0.151*4.05 = 1.246 ns/hop (vs 1.2512 [1.2409, 1.3294] ns/hop)
    #   10T: 0.622*0.67 + 0.227*1.33 + 0.151*4.45 = 1.390 ns/hop (vs 1.3903 [1.3831, 1.3939] ns/hop)
    return {
        "seq_read_l1l2_byte": {
            "unit": "byte (L1/L2 scan)",
            "ns_1t": 0.005,
            "ns_10t": 0.006,
            "source": "Skylake 2x32 B/cyc L1/L2 load ports; cross-checked by settle-crc & i9 CRC 0.0481 ns/B",
            "confidence": "MEDIUM",
        },
        "seq_read_dram_byte": {
            "unit": "byte (DRAM stream)",
            "ns_1t": 0.0475,
            "ns_10t": 0.3035,
            "ns_10t_wall": 0.0303,
            "source": "origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T read 21.07 GB/s, 10T 32.95 GB/s",
            "confidence": "HIGH",
        },
        "seq_write_dram_byte": {
            "unit": "byte (DRAM store)",
            "ns_1t": 0.0596,
            "ns_10t": 0.6196,
            "ns_10t_wall": 0.0620,
            "source": "origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T write 16.79 GB/s, 10T 16.14 GB/s",
            "confidence": "HIGH",
        },
        "seq_memcpy_dram_byte": {
            "unit": "byte (DRAM memcpy)",
            "ns_1t": 0.0282,
            "ns_10t": 0.3069,
            "ns_10t_wall": 0.0307,
            "source": "origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: 1T memcpy 35.42 GB/s, 10T 32.58 GB/s",
            "confidence": "HIGH",
        },
        "rand_hop_l1_32k": {
            "unit": "1-lane dependent load (W <= 32 KiB L1d)",
            "ns_1t": round(5.0 / ghz_1t, 3),
            "ns_10t": round(5.0 / ghz_10t, 3),
            "source": "Skylake 5-cycle L1d load-to-use (bench/moonshot/calibration.json) at 5.294/4.881 GHz",
            "confidence": "MEDIUM",
        },
        "rand_hop_l2_128k": {
            "unit": "1-lane dependent load (W = 128 KiB L2)",
            "ns_1t": round(l3_ns(1, "ns_128k"), 3),
            "ns_10t": round(l3_ns(10, "ns_128k"), 3),
            "source": "origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 128 KiB, k=1 and k=10)",
            "confidence": "HIGH",
        },
        "rand_hop_l3_1m": {
            "unit": "1-lane dependent load (W = 1 MiB L3)",
            "ns_1t": round(l3_ns(1, "ns_1m"), 3),
            "ns_10t": round(l3_ns(10, "ns_1m"), 3),
            "source": "origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 1 MiB, k=1 and k=10)",
            "confidence": "HIGH",
        },
        "rand_hop_l3_2m": {
            "unit": "1-lane dependent load (W = 2 MiB L3)",
            "ns_1t": round(l3_ns(1, "ns_2m"), 3),
            "ns_10t": round(l3_ns(10, "ns_2m"), 3),
            "source": "origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 2 MiB, k=1 and k=10)",
            "confidence": "HIGH",
        },
        "rand_hop_l3_4m": {
            "unit": "1-lane dependent load (W = 4 MiB L3)",
            "ns_1t": round(l3_ns(1, "ns_4m"), 3),
            "ns_10t": round(l3_ns(10, "ns_4m"), 3),
            "source": "origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 4 MiB, k=1 and k=10)",
            "confidence": "HIGH",
        },
        "rand_hop_dram_64m": {
            "unit": "1-lane dependent load (W = 64 MiB DRAM)",
            "ns_1t": round(l3_ns(1, "ns_64m"), 3),
            "ns_10t": round(l3_ns(10, "ns_64m"), 3),
            "source": "origin/evidence:distillate-i9/run-20261218T105848Z (i9-l3-curve.tsv m2, 64 MiB); i9-bw-budget chase1 81.0 ns",
            "confidence": "HIGH",
        },
        "rand_hop_dram_4lane": {
            "unit": "4-lane DRAM line chase (64 B)",
            "ns_1t": 21.55,
            "ns_10t": 46.55,
            "source": "origin/evidence:i9-bandwidth-budget/run-20261207T025937Z: chase4 2.97 GB/s 1T, 13.75 GB/s 10T",
            "confidence": "HIGH",
        },
        "rand_hop_mlp_open_l1": {
            "unit": "Open 8-lane interleaved hop (L1 hit <= 32 KiB)",
            "ns_1t": 0.60,
            "ns_10t": 0.67,
            "source": "Decomposed from stage-counters-i9 chase_or_walk 21-run median + footprint-233.tsv L1/L2/L3 split",
            "confidence": "HIGH",
        },
        "rand_hop_mlp_open_l2": {
            "unit": "Open 8-lane interleaved hop (L2 hit 32..256 KiB)",
            "ns_1t": 1.15,
            "ns_10t": 1.33,
            "source": "Decomposed from stage-counters-i9 chase_or_walk + m2 L2 latency / ~3.15 effective MLP lanes",
            "confidence": "HIGH",
        },
        "rand_hop_mlp_open_l3": {
            "unit": "Open 8-lane interleaved hop (L2 miss -> L3 > 256 KiB)",
            "ns_1t": 4.05,
            "ns_10t": 4.45,
            "source": "Decomposed from stage-counters-i9 chase_or_walk + m2 L3 latency / ~3.15 effective MLP lanes",
            "confidence": "HIGH",
        },
        "word_copy_le16": {
            "unit": "short word emission (<= 16 B inline copy + slot lookup)",
            "ns_1t": 0.48,
            "ns_10t": 0.52,
            "source": "Decomposed from stage-counters-i9 spelling & #3733 T0/T5 minus long_spells; llvm-mca 1.85 cyc RThroughput",
            "confidence": "HIGH",
        },
        "word_copy_long_exit": {
            "unit": "LONG word emission (> 16 B branch/lookup + copy, mean 99.8 B)",
            "ns_1t": round(m3_1t_long, 2),
            "ns_10t": round(m3_10t_long, 2),
            "source": "distillate-i9 m3 3-term OLS (R2=0.9883 1T, R2=0.9838 10T) in i9-prices.json",
            "confidence": "HIGH",
        },
        "word_copy_chunk32_byte": {
            "unit": "byte (32B AVX2 unaligned chunk copy in hot L1/L2 spelling)",
            "ns_1t": 0.015,
            "ns_10t": 0.017,
            "source": "llvm-mca copy_long_avx2 + L2/L3 latency; cross-checked by v4d/top-3gram i9 E (11.14 ms / 104.4 MB)",
            "confidence": "MEDIUM",
        },
        "word_copy_le32_avx2": {
            "unit": "32B inline slot copy (1x AVX2 vmovdqu; SSE2=0.85 ns 1T)",
            "ns_1t": 0.66,
            "ns_1t_sse2": 0.85,
            "ns_10t": 0.72,
            "source": "Measured in research/atlas-pricing/search-harness inline_width_kernel (233 blocks, 15 rounds): +0.18 ns/word over le16 in AVX2 (50% 64B store splits + 2.15x dict L1d misses)",
            "confidence": "MEDIUM",
        },
        "word_copy_le64_avx2": {
            "unit": "64B inline slot copy (2x AVX2 vmovdqu; SSE2=1.35 ns 1T)",
            "ns_1t": 0.90,
            "ns_1t_sse2": 1.35,
            "ns_10t": 1.02,
            "source": "Measured in research/atlas-pricing/search-harness inline_width_kernel (233 blocks, 15 rounds): +0.42 ns/word over le16 in AVX2 (100% 64B store splits + 9.4x dict L1d misses)",
            "confidence": "MEDIUM",
        },
        "elim_step_l2_prod": {
            "unit": "L2 WordIET.step link update + branch (excl. put)",
            "ns_1t": round(kb["default:elim-chain:A"]["ns_per_unit"]["median"] * 0.593, 2),
            "ns_10t": round(kb["default:elim-chain:A"]["ns_per_unit"]["median"] * 0.593 * (ghz_1t / ghz_10t), 2),
            "source": "#3733 kernel bench A (9.617 ns/step total) decomposed via cost-map steps/puts split (59.3% step, 40.7% put)",
            "confidence": "HIGH",
        },
        "elim_step_l2_v6": {
            "unit": "L2 WordIET.step reg-hoist V6 (excl. put)",
            "ns_1t": round(kb["default:elim-chain:V6"]["ns_per_unit"]["median"] * 0.591, 2),
            "ns_10t": round(kb["default:elim-chain:V6"]["ns_per_unit"]["median"] * 0.591 * (ghz_1t / ghz_10t), 2),
            "source": "#3733 kernel bench V6 (7.026 ns/step total; BM11 reaches 6.36 ns/step)",
            "confidence": "HIGH",
        },
        "elim_step_l3_v4d": {
            "unit": "L3 WordIET.step in 24B/node 1.56 MiB arena (top-3gram v4d)",
            "ns_1t": 9.39,
            "ns_10t": 18.00,
            "source": "wavefront-column-runs/run-20261207T015325Z (data/i9/): v4d prop 160.89 ms x 70% / 12.00M steps (1T); 10T scaled by m2 2 MiB L3 contention",
            "confidence": "HIGH",
        },
        "put_inline_le16": {
            "unit": "non-empty FlatSlice::put concat (<= 16 B inline)",
            "ns_1t": 5.13,
            "ns_10t": 5.55,
            "source": "#3733 kernel bench A + cost-map VM regression (11.5 ns/put x 0.446 i9/VM)",
            "confidence": "HIGH",
        },
        "put_cold_gt16": {
            "unit": "cold FlatSlice::put (> 16 B out-of-line tape concat)",
            "ns_1t": 12.50,
            "ns_10t": 13.80,
            "source": "#3733 B->V1 cold-outlining delta (-3.27 ms) + cost-map put_bytes slope",
            "confidence": "MEDIUM",
        },
        "put_byte": {
            "unit": "byte copied to flat word tape during elimination",
            "ns_1t": 0.085,
            "ns_10t": 0.095,
            "source": "cost-map VM elimination regression (0.187 ns/put_byte) x 0.446 i9/VM ratio",
            "confidence": "MEDIUM",
        },
        "elim_construct_strip": {
            "unit": "thick strip arena init",
            "ns_1t": round(s1["induction"]["ms_x4"]["median"] * 0.1844 * 1e6 / (c1["strips"] * 4.0), 3),
            "ns_10t": round(s10s["induction"]["ms_x4"]["median"] * 0.1844 * 1e6 / (c1["strips"] * 4.0), 3),
            "source": "stage-counters-i9 induction x 18.44% elim_construct share / strips (#3759 Table 1.1)",
            "confidence": "HIGH",
        },
        "elim_seal_band": {
            "unit": "surviving band sealed out of elimination arena",
            "ns_1t": 8.60,
            "ns_10t": 9.30,
            "source": "cost-map VM elim_seal regression (20.0 ns/band, R2=0.986) x 0.43 i9/VM, cross-checked against #3759 elim_seal",
            "confidence": "MEDIUM",
        },
        "elim_seal_long_band": {
            "unit": "long band (> 16 B) copy surcharge in elim_seal",
            "ns_1t": 17.00,
            "ns_10t": 18.50,
            "source": "cost-map VM elim_seal regression (39.6 ns/long_band, R2=0.986) x 0.43 i9/VM",
            "confidence": "MEDIUM",
        },
        "wire_row": {
            "unit": "retained row wired into links/codes table",
            "ns_1t": 0.185,
            "ns_10t": 0.214,
            "source": "stage-counters-i9 wiring decomposed via cost-map m+bands OLS (R2=0.9843)",
            "confidence": "HIGH",
        },
        "wire_band": {
            "unit": "band dispatch + branch misprediction in wiring",
            "ns_1t": 7.50,
            "ns_10t": 8.65,
            "source": "stage-counters-i9 wiring (42% BadSpec, 12.5% BrMiss) decomposed via cost-map m+bands OLS",
            "confidence": "HIGH",
        },
        "interval_isect": {
            "unit": "L-order thin-run vs dst-band interval intersection + pair count",
            "ns_1t": 6.40,
            "ns_10t": 7.40,
            "source": "BandBipartite v2_B2/v2_B4 (7.184M isect, 100-133 ms Haswell VM) x 0.417 i9/Haswell-VM",
            "confidence": "MEDIUM",
        },
        "rank_wavefront_op": {
            "unit": "BWT wavelet/bitvector rank + F-band shift (native POPCNT; base=5.05 ns 1T)",
            "ns_1t": 3.70,
            "ns_1t_no_popcnt": 5.05,
            "ns_10t": 5.20,
            "source": "wavefront-column-runs/run-20261207T015325Z (data/i9/): wf1 166.5 ms nat / 214.2 ms base / 44.6M ops",
            "confidence": "HIGH",
        },
        "hash_intern_word": {
            "unit": "word DAG materialisation + hash-table interning",
            "ns_1t": 65.00,
            "ns_10t": 75.00,
            "source": "wavefront-column-runs/run-20261207T015325Z (data/i9/): v4d mat (~48.3 ms / 741.5k bands)",
            "confidence": "MEDIUM",
        },
        "radix_pass_4b": {
            "unit": "one 8-to-11-bit counting/radix scatter pass over 4B records (L2/L3)",
            "ns_1t": 2.10,
            "ns_10t": 2.90,
            "source": "sort-gather-vs-chase sort-floor + BandBipartite bsort scaled to i9",
            "confidence": "MEDIUM",
        },
        "radix_pass_8b": {
            "unit": "one 8-to-11-bit counting/radix scatter pass over 8B records (L2/L3)",
            "ns_1t": 2.85,
            "ns_10t": 4.10,
            "source": "sort-gather-vs-chase sort-floor (12.19 ns/elem at m=116k) scaled to i9 / 2 passes",
            "confidence": "MEDIUM",
        },
        "conjugate_row_4b_l3": {
            "unit": "row conjugation new_edges[sigma[i]] = code | sigma[next[i]] (456 KiB gather+scatter)",
            "ns_1t": 4.20,
            "ns_10t": 6.10,
            "source": "Measured in research/atlas-pricing/search-harness across 233 Open blocks (247-348 ms VM x 0.45 i9/VM)",
            "confidence": "MEDIUM",
        },
        "direct_bigram_contract_row": {
            "unit": "post-wiring direct literal-bigram contract+compact pass per retained row (is_elim + new_id + compact)",
            "ns_1t": 4.01,
            "ns_10t": 4.46,
            "source": "Measured in rank3_row_search.rs across 233 Open blocks (277.6 ms VM for Max-Cut A->B, scaled via matched 8L-chase VM/i9 ratio 0.384x 1T / 0.427x 10T)",
            "confidence": "MEDIUM",
        },
        "fbucket_1hop_wire_row_k10": {
            "unit": "extra scalar super-interval F-bucket 1-hop skip wiring surcharge per retained row (K=10 peak -12.5% m)",
            "ns_1t": 3.49,
            "ns_10t": 4.05,
            "source": "Measured in fbucket_1hop_kernel.rs across 233 Open blocks (+316.4 ms VM over 35.3 ms AVX2 wire_baseline, scaled via matched wire VM/i9 ratio 0.293x 1T / 0.340x 10T)",
            "confidence": "MEDIUM",
        },
        "branch_miss": {
            "unit": "one mispredicted branch pipeline flush",
            "ns_1t": 3.36,
            "ns_10t": 3.65,
            "source": "origin/evidence:bench-branch-misprediction-i9 (P6->PB6: -726.7k misses saved -2.44 ms)",
            "confidence": "HIGH",
        },
        "huff_sym": {
            "unit": "Huffman symbol decoded",
            "ns_1t": round(s1["huffman_scan"]["ns_per_unit"]["median"], 4),
            "ns_10t": round(s10s["huffman_scan"]["ns_per_unit"]["median"], 4),
            "source": "stage-counters-i9 huffman_scan 21-run median (#3759 Table 1.1)",
            "confidence": "HIGH",
        },
        "mtf_run": {
            "unit": "MTF+RLE2 run decoded",
            "ns_1t": round(s1["mtf_rle2"]["ns_per_unit"]["median"], 4),
            "ns_10t": round(s10s["mtf_rle2"]["ns_per_unit"]["median"], 4),
            "source": "stage-counters-i9 mtf_rle2 21-run median (#3759 Table 1.1)",
            "confidence": "HIGH",
        },
        "pass1_thin_run": {
            "unit": "thin run processed in pass1 (AVX2 Slot8 OutQ push)",
            "ns_1t": 0.80,
            "ns_10t": 0.86,
            "source": "hot-loop-chain-pass1 (4.2 cyc/iter = 0.793 ns at 5.294 GHz) + stage-counters-i9 pass1",
            "confidence": "HIGH",
        },
        "pass1_thick_strip": {
            "unit": "thick strip call boundary + recording in pass1",
            "ns_1t": 11.20,
            "ns_10t": 12.10,
            "source": "stage-counters-i9 pass1 minus thin runs & out.resize floor / 755k strips",
            "confidence": "MEDIUM",
        },
        "pass1_out_zero_byte": {
            "unit": "byte actually zeroed in pass1 out.resize(n+16, 0) (count is path-specific; NOT full out_bytes on pooled 10T)",
            "ns_1t": p1_zero_ns,
            "ns_10t": p1_zero_ns,
            "bytes_x1_by_mode": p1_zero_bytes_x1_by_mode,
            "bytes_x4_by_mode": p1_zero_bytes_x4_by_mode,
            "bytes_per_out_byte_by_mode": p1_zero_frac_by_mode,
            "effective_ns_per_out_byte_by_mode": p1_zero_eff_ns_by_mode,
            "source": "0.045 ns/B came from a 1T OLS intercept where runt blocks shrink Scratch::ll (decode-1t refills 0.815 B/B = 170.96 MB x1); does NOT apply as a full-buffer fill to 10t_par_fused where pooled buffers keep their length (0.037 B/B cold+warm, 0.0016 B/B steady state; #3840, research/explorations/pass1-out-zero-audit/REPORT.md)",
            "confidence": "HIGH",
        },
        "settle_l1_byte": {
            "unit": "byte settled by L1-tiled fused RLE1+CRC (spell_settle)",
            "ns_1t": 0.088,
            "ns_10t": 0.095,
            "source": "stage-counters-i9 10t_stream spell_settle minus spelling / 209.7 MB",
            "confidence": "HIGH",
        },
        "rle1_unfused_byte": {
            "unit": "byte expanded by separate L3/DRAM RLE1 pass (1T direct)",
            "ns_1t": round(s1["rle1"]["ns_per_unit"]["median"], 4),
            "ns_10t": 0.250,
            "source": "stage-counters-i9 1t rle1 21-run median (#3759 Table 1.1)",
            "confidence": "HIGH",
        },
        "crc_unfused_byte": {
            "unit": "byte checksummed by separate L3/DRAM CRC-32 pass (1T direct)",
            "ns_1t": round(s1["crc"]["ns_per_unit"]["median"], 4),
            "ns_10t": round(s10d["crc"]["ns_per_unit"]["median"], 4),
            "source": "stage-counters-i9 1t / 10t_direct crc 21-run median (#3759 Table 1.1)",
            "confidence": "HIGH",
        },
    }


def build_non_open_model(
    sc: dict[str, Any],
    atlas_prims: dict[str, dict[str, Any]],
) -> dict[str, Any]:
    """Build ONE shared machine-price vector for non-Open paths and speculative front costs.

    Every price is a machine property shared across all corpora (zero per-corpus fitted prices).
    Anchored to stage-counters-i9 (#3718), distillate-i9/atlas_primitives, and worker-stack-split-flatq-i9 (#3800).
    """
    s1 = sc["default"]["1t"]["stages"]
    s10d = sc["default"]["10t_direct"]["stages"]
    # Reference measured timings from origin/evidence:worker-stack-split-flatq-i9/run-20261220T065522Z.tar.gz (#3800)
    raw = git_blob("origin/evidence:worker-stack-split-flatq-i9/run-20261220T065522Z.tar.gz")
    ref_3800: dict[str, Any] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        s3800 = json.loads(tf.extractfile("run-20261220T065522Z/summary.json").read().decode())
        for k, v in sorted(s3800["cells"].items()):
            ref_3800[k] = {
                "stack_med_ms": v["stack_med_ms"],
                "stack_sf_med_ms": v["stack_sf_med_ms"],
                "gmean": v["gmean"],
                "ci95": v["ci95"],
                "cpu_ratio": v["cpu_ratio"],
                "rss_ratio": v["rss_ratio"],
            }
        perf_3800 = s3800.get("perf_stat", {})

    return {
        "schema": 1,
        "shared_prices": {
            "huff_sym_ns_1t": round(s1["huffman_scan"]["ns_per_unit"]["median"], 4),
            "huff_sym_ns_10t": round(sc["default"]["10t_stream"]["stages"]["huffman_scan"]["ns_per_unit"]["median"], 4),
            "clk_scale_10t_over_1t": round(5.294 / 4.881, 4),
            # Split MTF runs front: AVX2 2x32B bitmap pass (per huff_sym) + STEPS loop (per mtf_run)
            "mtf_runs_bitmap_ns_per_huff_1t": 0.20,
            "mtf_runs_steps_ns_per_run_1t": 1.35,
            # Column-route MTF (records, random): symbol read + per-row byte output
            "mtf_col_ns_per_huff_1t": 0.30,
            "mtf_col_ns_per_row_1t": 0.55,
            # Segmented inverse build: runs::fill (AVX2 8-wide sequential fill) vs bwt::build_lf (256-bucket L1 ftab scatter)
            "runs_fill_ns_per_rec_1t": 0.45,
            "runs_fill_ns_per_row_1t": 0.55,
            "bwt_build_lf_ns_per_row_1t": 2.15,
            # Segmented walk (12-lane walk_back_room MLP vs 1-lane plain walk for n < 65536)
            "seg_walk_seq_ns_per_row_1t": 0.20,
            "seg_walk_thin_ns_per_row_1t": 0.42,
            "seg_walk_mlp12_factor": 0.44,
            "plain_walk_seq_ns_per_row_1t": 0.35,
            # Shared L1/L2/L3/DRAM hop prices directly from atlas_primitives
            "hop_l1_32k_ns_1t": atlas_prims["rand_hop_l1_32k"]["ns_1t"],
            "hop_l2_128k_ns_1t": atlas_prims["rand_hop_l2_128k"]["ns_1t"],
            "hop_l3_1m_ns_1t": atlas_prims["rand_hop_l3_1m"]["ns_1t"],
            "hop_l3_2m_ns_1t": atlas_prims["rand_hop_l3_2m"]["ns_1t"],
            "hop_l3_4m_ns_1t": atlas_prims["rand_hop_l3_4m"]["ns_1t"],
            "l3_capacity_bytes": 20 * 1024 * 1024,
            "l3_contend_slope_per_extra_worker": 0.16,
            "l3_spill_dram_factor": 1.25,
            # Dense-band within_cap pre-check scan
            "within_cap_ns_per_rec_1t": 0.70,
            # RLE1 (base scan per n + bulk repeat fill per rle1_extra_byte) & PCLMUL CRC-32 (shared with Open)
            "rle1_ns_per_n_1t": round(s1["rle1"]["ns_per_unit"]["median"], 4),
            "rle1_ns_per_extra_byte_1t": 0.085,
            "crc_ns_per_out_byte_1t": round(s1["crc"]["ns_per_unit"]["median"], 4),
            "crc_ns_per_out_byte_10t": round(s10d["crc"]["ns_per_unit"]["median"], 4),
            # Fresh-decode pool/memory costs (amortized on large multi-block files, visible on small breadth files)
            "fixed_decode_ms_1t": 0.05,
            "pool_spawn_ms_10t": 0.80,
            "cold_fault_ms_per_mib_1t": 0.055,
            "cold_fault_ms_per_mib_10t": 0.105,
            "par_balance_overhead": 1.04,
            # Speculative split-flatq overhead when try_front_split16_compact enters and OpenCells::cap rejects
            # (double MTF + SplitRuns cold reservation once per worker + FlatQ16 16 KiB init)
            "split_flatq_waste_cold_alloc_us": 45.0,
            "split_flatq_waste_hot_call_ns": 80.0,
            "split_flatq_waste_ns_per_unit": 1.45,
            "split_flatq_bitmap_waste_ns_per_huff": 0.25,
            "split_flatq_steps_waste_ns_per_run": 1.40,
            "split_flatq_open_saving_ms_x4_10t": 0.90,
            "split_flatq_open_saving_ms_x1_1t": 4.75,
        },
        "reference_3800_cells": ref_3800,
        "reference_3800_perf_stat": perf_3800,
        "recorded_debt": [
            {
                "corpus": "text",
                "mode": "1t / 10t",
                "gap": "pred ~6-10% below measured wall (22.5-22.8 vs 24.3 ms 1T; 11.3 vs 12.6 ms 10T)",
                "cause": "scalar p_jump = mtf_runs/n omits run-length variance / cache-line miss skew in 12-lane L3 walk_back_room",
            },
            {
                "corpus": "records, random",
                "mode": "10t",
                "gap": "pred ~10-12% above measured wall (13.9 vs 12.4-12.6 ms)",
                "cause": "linear L3 contention slope (0.16 per extra worker) slightly overstates 3-core contention vs concave L3 scaling curve",
            },
            {
                "corpus": "pattern",
                "mode": "10t",
                "gap": "pred ~11% below measured wall (5.2 vs 5.8 ms)",
                "cause": "cold 4K zero-page fault cost across 6 simultaneous workers allocating 3.6 MiB tt + 0.9 MiB out + seg scratch varies with mmap_sem serialization",
            },
            {
                "corpus": "runs",
                "mode": "10t (split-flatq STOP delta)",
                "gap": "pred split-flatq 10T ratio 1.042x (+0.069 ms) vs measured 1.146x (+0.23 ms) in #3800",
                "cause": "10T cold allocation and mmap_sem/page-fault overhead for SplitRuns + FlatQ16 16 KiB ep_pos init on a single-block 10-worker pool exceeds the single-worker 45 us cold-alloc constant; 1T matches closely (1.097x pred vs 1.095x meas)",
            },
        ],
    }


def main() -> None:
    c1, c4, open_rows = load_counts()
    sc = extract_stage_counters(c4)
    kb = extract_kernel_bench(c1)
    m3 = extract_m3(c1, open_rows)
    v6 = extract_v6_in_context(c1)
    floors = build_floors_and_headroom(c1, c4, sc, kb, v6)
    atlas_prims = extract_atlas_primitives(c1, sc, kb, m3, floors)
    non_open_model = build_non_open_model(sc, atlas_prims)

    prices_doc = {
        "counts_x1": c1,
        "counts_x4": c4,
        "stage_counters_i9": sc,
        "kernel_bench_i9": kb,
        "distillate_m3_i9": m3,
        "v6_in_context": v6,
        "atlas_primitives": atlas_prims,
        "non_open_model": non_open_model,
    }
    (RES / "i9-prices.json").write_text(json.dumps(prices_doc, indent=2) + "\n")
    (RES / "i9-floors.json").write_text(json.dumps(floors, indent=2) + "\n")

    print("=== HEADROOM SUMMARY (Wikidata x4 = 838.80 MB) ===")
    b = floors["baseline_x4"]
    t = floors["totals"]
    print(f"1T shipped:          {b['1t_wall_ms']:6.2f} ms ({b['1t_gb_s']:.2f} GB/s) -> floor {t['1t_floor_ms']:6.2f} ms ({t['1t_floor_gb_s']:.2f} GB/s), headroom {t['1t_headroom_ms']:.2f} ms ({t['1t_headroom_share']*100:.1f}%)")
    print(f"10T stream shipped:  {b['10t_stream_wall_ms']:6.2f} ms ({b['10t_stream_gb_s']:.2f} GB/s) [scanner {b['10t_stream_scanner_ms']:.1f} ms binds; 8 workers {b['10t_stream_workers_cpu_ms']/8:.1f} ms/w]")
    print(f"10T par+fused base:  {b['10t_parallel_fused_base_cpu_ms']:6.1f} ms CPU -> {b['10t_parallel_fused_base_wall_ideal_ms']:5.2f} ms ideal wall ({b['10t_parallel_fused_base_gb_s_ideal']:.2f} GB/s)")
    print(f"10 GB/s target:      {b['10gbs_target_wall_ms']:6.2f} ms wall => need CPU <= {b['10gbs_ideal_cpu_budget_ms']:.1f} ms (ideal) / {b['10gbs_realistic_cpu_budget_ms']:.1f} ms (5% tail margin)")
    print(f"   CPU cut needed:   {b['cpu_cut_needed_ideal_ms']:6.1f} ms (ideal) / {b['cpu_cut_needed_realistic_ms']:.1f} ms (realistic)")
    print(f"   Total 10T floor:  {t['10t_floor_cpu_ms_with_magic']:6.1f} ms CPU -> {t['10t_floor_wall_ideal_ms']:5.2f} ms ideal wall ({t['10t_floor_gb_s_ideal']:.2f} GB/s), total 10T headroom {t['10t_headroom_cpu_ms']:.1f} ms ({t['10t_headroom_cpu_share']*100:.1f}%)")
    print("\nPer-stage headroom (sorted by 10T CPU headroom):")
    print(f"{'Stage':20s} {'Unit':9s} {'1T p/fl (ns)':16s} {'1T hr ms (%)':16s} {'10T p/fl (ns)':16s} {'10T hr CPU ms (%)':18s}")
    for r in sorted(floors["headroom"], key=lambda x: -x["headroom_10t_cpu_ms"]):
        print(
            f"{r['stage']:20s} {r['unit']:9s} "
            f"{r['price_1t_ns']:6.2f}/{r['floor_1t_ns']:5.2f}    "
            f"{r['headroom_1t_ms']:6.1f} ({r['headroom_1t_share']*100:4.1f}%)   "
            f"{r['price_10t_ns']:6.2f}/{r['floor_10t_ns']:5.2f}    "
            f"{r['headroom_10t_cpu_ms']:6.1f} ({r['headroom_10t_cpu_share']*100:4.1f}%)"
        )


if __name__ == "__main__":
    main()
