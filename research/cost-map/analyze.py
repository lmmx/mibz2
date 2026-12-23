#!/usr/bin/env python3
"""Join LeanBwt/Cost.lean abstract costs with i9 and VM per-block timings and stage counters.

Outputs comprehensive regression, residual, and lineage analysis tables to stdout and
`research/cost-map/results/analysis-summary.json`.
"""
from __future__ import annotations

import csv
import json
import math
import subprocess
import tarfile
import io
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RES = Path(__file__).resolve().parent / "results"


def mean(a: list[float]) -> float:
    return sum(a) / len(a) if a else 0.0


def std(a: list[float]) -> float:
    m = mean(a)
    return math.sqrt(sum((x - m) ** 2 for x in a) / len(a)) if a else 0.0


def median(a: list[float]) -> float:
    s = sorted(a)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def percentile(a: list[float], p: float) -> float:
    s = sorted(a)
    k = (len(s) - 1) * p / 100.0
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return s[int(k)]
    return s[f] * (c - k) + s[c] * (k - f)


def solve_linear(A: list[list[float]], b: list[float]) -> list[float]:
    """Gaussian elimination with partial pivoting."""
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(M[r][col]))
        M[col], M[piv] = M[piv], M[col]
        if abs(M[col][col]) < 1e-18:
            M[col][col] = 1e-18
        for r in range(col + 1, n):
            factor = M[r][col] / M[col][col]
            for c in range(col, n + 1):
                M[r][c] -= factor * M[col][c]
    x = [0.0] * n
    for r in range(n - 1, -1, -1):
        s = M[r][n] - sum(M[r][c] * x[c] for c in range(r + 1, n))
        x[r] = s / M[r][r]
    return x


def read_tsv(path: Path) -> list[dict[str, str]]:
    with path.open() as f:
        lines = [ln for ln in f if ln.strip() and not ln.startswith("#")]
    return list(csv.DictReader(lines, delimiter="\t"))


def load_i9_m3() -> dict[str, dict[int, tuple[float, float]]]:
    """Load per-block i9 settled walk times (us) from origin/evidence distillate-i9 bundle."""
    raw = subprocess.check_output(
        ["git", "show", "origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz"],
        cwd=ROOT,
    )
    out: dict[str, dict[int, tuple[float, float]]] = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for name in ["default-w1", "jcc32-w1", "default-w10", "jcc32-w10"]:
            member = tf.getmember(f"run-20261218T105848Z/m3/{name}.tsv")
            text = tf.extractfile(member).read().decode()
            d: dict[int, tuple[float, float]] = {}
            for i, ln in enumerate(text.splitlines()):
                if i == 0 or not ln.strip():
                    continue
                parts = ln.split("\t")
                blk = int(parts[0])
                ns = sorted(int(x) for x in parts[2:])
                d[blk] = (ns[0] / 1000.0, ns[len(ns) // 2] / 1000.0)
            out[name] = d
    return out


def ols_fit(y: list[float], X_cols: list[list[float]], names: list[str], intercept: bool = True):
    n = len(y)
    cols = ([[1.0] * n] + X_cols) if intercept else list(X_cols)
    col_names = (["intercept"] + names) if intercept else list(names)
    p = len(cols)
    # Normal equations X^T X beta = X^T y
    XtX = [[sum(cols[i][k] * cols[j][k] for k in range(n)) for j in range(p)] for i in range(p)]
    Xty = [sum(cols[i][k] * y[k] for k in range(n)) for i in range(p)]
    beta = solve_linear(XtX, Xty)
    yhat = [sum(beta[j] * cols[j][k] for j in range(p)) for k in range(n)]
    resid = [y[k] - yhat[k] for k in range(n)]
    mean_y = mean(y)
    ss_res = sum(r * r for r in resid)
    ss_tot = sum((yi - mean_y) ** 2 for yi in y)
    r2 = 1.0 - ss_res / ss_tot if ss_tot > 0 else float("nan")
    df = p - (1 if intercept else 0)
    adj_r2 = 1.0 - (1.0 - r2) * (n - 1) / max(n - df - 1, 1) if ss_tot > 0 else float("nan")
    rmse = math.sqrt(ss_res / n)
    cv_rmse = rmse / mean_y if mean_y != 0 else float("nan")
    slope_mean = mean([yh - (beta[0] if intercept else 0.0) for yh in yhat])
    return {
        "names": col_names,
        "beta": beta,
        "r2": r2,
        "adj_r2": adj_r2,
        "rmse_us": rmse,
        "mean_us": mean_y,
        "cv_rmse": cv_rmse,
        "intercept_share": beta[0] / mean_y if intercept and mean_y != 0 else 0.0,
        "slope_share": slope_mean / mean_y if mean_y != 0 else 0.0,
        "resid": resid,
        "yhat": yhat,
    }


def corr(a: list[float], b: list[float]) -> float:
    sa, sb = std(a), std(b)
    if sa == 0 or sb == 0:
        return 0.0
    ma, mb = mean(a), mean(b)
    return sum((x - ma) * (y - mb) for x, y in zip(a, b)) / (len(a) * sa * sb)


def main() -> None:
    costs_all = read_tsv(RES / "block-costs.tsv")
    times_all = read_tsv(RES / "stage-times-vm.tsv")
    lineage_all = read_tsv(RES / "lineage-233.tsv")
    fp_all = read_tsv(ROOT / "research/distillate/results/footprint-233.tsv")
    i9_m3 = load_i9_m3()

    costs = {int(r["block"]): r for r in costs_all if r["is_open"] == "1"}
    times = {int(r["block"]): r for r in times_all if r["is_open"] == "1"}
    lineage = {int(r["block"]): r for r in lineage_all}
    fp_chase = {int(r["block"]): r for r in fp_all if r["stage"] == "chase"}
    fp_spell = {int(r["block"]): r for r in fp_all if r["stage"] == "spell"}
    fp_long = {int(r["block"]): r for r in fp_all if r["stage"] == "long"}

    blks = sorted(costs.keys())
    assert len(blks) == 233
    assert set(blks) == set(times.keys()) == set(lineage.keys()) == set(i9_m3["default-w1"].keys())

    def col(src, key) -> list[float]:
        return [float(src[b][key]) for b in blks]

    def vadd(*vecs) -> list[float]:
        return [sum(xs) for xs in zip(*vecs)]

    def vsub(a: list[float], b: list[float]) -> list[float]:
        return [x - y for x, y in zip(a, b)]

    def vmul(a: list[float], b: list[float]) -> list[float]:
        return [x * y for x, y in zip(a, b)]

    def vdiv(a: list[float], b: list[float]) -> list[float]:
        return [x / y for x, y in zip(a, b)]

    def vscale(c: float, a: list[float]) -> list[float]:
        return [c * x for x in a]

    # Abstract cost arrays
    n = col(costs, "n")
    out_bytes = col(costs, "out_bytes")
    huff_syms = col(costs, "huff_syms")
    mtf_runs = col(costs, "mtf_runs")
    m = col(costs, "m")
    strips = col(costs, "strips")
    init_nodes = col(costs, "init_nodes")
    final_nodes = col(costs, "final_nodes")
    steps = col(costs, "steps")
    self_close = col(costs, "self_close")
    bot_wins = col(costs, "bot_wins")
    top_wins = col(costs, "top_wins")
    equal = col(costs, "equal")
    removed_sum = col(costs, "removed_sum")
    removed_mean = col(costs, "removed_mean")
    zb = col(costs, "zorich_batches")
    puts = col(costs, "puts")
    put_bytes = col(costs, "put_bytes")
    bands = col(costs, "bands")
    bands_short = col(costs, "bands_short")
    bands_long = col(costs, "bands_long")
    tour_len = col(costs, "tour_len")
    spelled_len = col(costs, "spelled_len")
    long_spells = col(costs, "long_spells")
    num_pages = col(costs, "num_pages")
    evac_codes = col(costs, "evac_codes")
    rle1_runs = col(costs, "rle1_runs")
    rle1_extra = col(costs, "rle1_extra_bytes")

    # Footprint / cache arrays
    chase_kib = col(fp_chase, "KiB")
    chase_miss256 = col(fp_chase, "miss@256KiB")
    chase_miss32 = col(fp_chase, "miss@32KiB")
    chase_p90 = col(fp_chase, "p90_reuse")
    spell_miss256 = col(fp_spell, "miss@256KiB")
    long_kib = [float(fp_long[b]["KiB"]) if b in fp_long else 0.0 for b in blks]

    print("=" * 80)
    print("1. SUMMARY OF LEAN ABSTRACT COSTS ACROSS 233 OPEN WIKIDATA BLOCKS")
    print("=" * 80)
    for label, arr in [
        ("n (spelled_len)", n),
        ("out_bytes (post-RLE1)", out_bytes),
        ("m (tour_len = retained)", m),
        ("n/m (mean word len)", vdiv(n, m)),
        ("steps", steps),
        ("  self_close (x==y)", self_close),
        ("  bot_wins (aw<bw, T0)", bot_wins),
        ("  top_wins (bw<aw, T1)", top_wins),
        ("  equal (aw==bw)", equal),
        ("removed_mean (n/steps)", removed_mean),
        ("zorich_batches", zb),
        ("init_nodes", init_nodes),
        ("final_nodes", final_nodes),
        ("puts (non-empty concats)", puts),
        ("put_bytes", put_bytes),
        ("bands", bands),
        ("bands_long", bands_long),
        ("long_spells", long_spells),
        ("evac_codes", evac_codes),
        ("huff_syms", huff_syms),
        ("mtf_runs", mtf_runs),
        ("strips", strips),
        ("rle1_runs", rle1_runs),
    ]:
        print(
            f"  {label:26s} sum={sum(arr):13,.0f}  mean={mean(arr):10.2f}  "
            f"med={median(arr):10.2f}  min={min(arr):9.2f}  max={max(arr):10.2f}  cv={std(arr)/max(mean(arr),1e-9):.3f}"
        )

    # Check exact identities across all 233 blocks
    print("\nEXACT IDENTITY CHECKS (233/233 Open blocks):")
    print("  max |steps - (sc+bw+tw+eq)|:", max(abs(x) for x in vsub(steps, vadd(self_close, bot_wins, top_wins, equal))))
    print("  max |removed_sum - n|:      ", max(abs(x) for x in vsub(removed_sum, n)))
    print("  max |(sc+eq) - (init-fin)|: ", max(abs(x) for x in vsub(vadd(self_close, equal), vsub(init_nodes, final_nodes))))
    print("  max |tour_len - m|:         ", max(abs(x) for x in vsub(tour_len, m)))
    print("  max |spelled_len - n|:      ", max(abs(x) for x in vsub(spelled_len, n)))

    # Residual candidate correlates
    diag_feats = {
        "n": n,
        "m": m,
        "steps": steps,
        "puts": puts,
        "put_bytes": put_bytes,
        "bands": bands,
        "bands_long": bands_long,
        "long_spells": long_spells,
        "evac_codes": evac_codes,
        "rle1_runs": rle1_runs,
        "rle1_extra": rle1_extra,
        "huff_syms": huff_syms,
        "mtf_runs": mtf_runs,
        "strips": strips,
        "removed_mean": removed_mean,
        "chase_miss256": chase_miss256,
        "chase_miss32": chase_miss32,
        "chase_p90": chase_p90,
        "spell_miss256": spell_miss256,
        "long_kib": long_kib,
        "init_nodes": init_nodes,
        "chase_kib": chase_kib,
    }

    def top_resid_corrs(resid: list[float], exclude: set[str], k: int = 4):
        pairs = []
        for nm, arr in diag_feats.items():
            if nm in exclude:
                continue
            r = corr(resid, arr)
            pairs.append((abs(r), r, nm))
        pairs.sort(reverse=True)
        return [(nm, r) for _, r, nm in pairs[:k]]

    print("\n" + "=" * 80)
    print("2. STAGE-BY-STAGE FITS: ABSTRACT COSTS vs MEASURED PER-BLOCK TIME (233 OPEN BLOCKS)")
    print("=" * 80)

    i9_w1_min = [i9_m3["default-w1"][b][0] for b in blks]
    i9_w1_med = [i9_m3["default-w1"][b][1] for b in blks]
    i9_w1_jcc_min = [i9_m3["jcc32-w1"][b][0] for b in blks]
    i9_w10_min = [i9_m3["default-w10"][b][0] for b in blks]
    m_miss256 = vmul(m, chase_miss256)

    wt_vm_all = read_tsv(ROOT / "research/distillate/results/walktime-vm.tsv")
    wt_vm = {int(r["block"]): r for r in wt_vm_all}
    vm_walk = col(wt_vm, "median_us")
    vm_walk_min = col(wt_vm, "min_us")

    stage_specs = [
        (
            "huffman_scan (VM 1T)",
            col(times, "huffman_scan_med_us"),
            [("huff_syms", [huff_syms], ["huff_syms"]),
             ("huff_syms + mtf_runs", [huff_syms, mtf_runs], ["huff_syms", "mtf_runs"]),
             ("Lean core (m, steps, n)", [m, steps, n], ["m", "steps", "n"])],
        ),
        (
            "mtf_rle2 (VM 1T)",
            col(times, "mtf_rle2_med_us"),
            [("mtf_runs", [mtf_runs], ["mtf_runs"]),
             ("huff_syms", [huff_syms], ["huff_syms"]),
             ("huff_syms + mtf_runs", [huff_syms, mtf_runs], ["huff_syms", "mtf_runs"]),
             ("Lean core (m, steps, n)", [m, steps, n], ["m", "steps", "n"])],
        ),
        (
            "pass1 (VM 1T)",
            col(times, "pass1_med_us"),
            [("mtf_runs", [mtf_runs], ["mtf_runs"]),
             ("m (retained rows)", [m], ["m"]),
             ("mtf_runs + m + strips", [mtf_runs, m, strips], ["mtf_runs", "m", "strips"]),
             ("Lean core (m, steps, n)", [m, steps, n], ["m", "steps", "n"])],
        ),
        (
            "elim_construct (VM 1T)",
            col(times, "elim_construct_med_us"),
            [("init_nodes", [init_nodes], ["init_nodes"]),
             ("strips", [strips], ["strips"]),
             ("steps", [steps], ["steps"]),
             ("equal (= init - final)", [equal], ["equal"])],
        ),
        (
            "elimination (VM 1T in-ctx)",
            col(times, "elimination_med_us"),
            [("steps", [steps], ["steps"]),
             ("3 cases (bw, tw, eq)", [bot_wins, top_wins, equal], ["bot_wins", "top_wins", "equal"]),
             ("steps + puts", [steps, puts], ["steps", "puts"]),
             ("steps + puts + put_bytes", [steps, puts, put_bytes], ["steps", "puts", "put_bytes"])],
        ),
        (
            "elim_seal (VM 1T)",
            col(times, "elim_seal_med_us"),
            [("bands", [bands], ["bands"]),
             ("bands + bands_long", [bands, bands_long], ["bands", "bands_long"]),
             ("bands + bands_long + final_nodes", [bands, bands_long, final_nodes], ["bands", "bands_long", "final_nodes"]),
             ("steps", [steps], ["steps"])],
        ),
        (
            "induction total (VM 1T)",
            col(times, "induction_med_us"),
            [("steps", [steps], ["steps"]),
             ("3 cases (bw, tw, eq)", [bot_wins, top_wins, equal], ["bot_wins", "top_wins", "equal"]),
             ("steps + init_nodes + bands", [steps, init_nodes, bands], ["steps", "init_nodes", "bands"]),
             ("steps + bands + bands_long + put_bytes", [steps, bands, bands_long, put_bytes], ["steps", "bands", "bands_long", "put_bytes"])],
        ),
        (
            "wiring (VM 1T)",
            col(times, "wiring_med_us"),
            [("m (tour_len)", [m], ["m"]),
             ("m + bands", [m, bands], ["m", "bands"]),
             ("m + mtf_runs", [m, mtf_runs], ["m", "mtf_runs"]),
             ("m + bands + strips", [m, bands, strips], ["m", "bands", "strips"])],
        ),
        (
            "chase_or_walk (VM 1T direct)",
            col(times, "chase_or_walk_med_us"),
            [("m (tour_len)", [m], ["m"]),
             ("m + num_pages", [m, num_pages], ["m", "num_pages"]),
             ("m + m*miss256 (machine)", [m, m_miss256], ["m", "m*miss256"])],
        ),
        (
            "spelling (VM 1T direct)",
            col(times, "spelling_med_us"),
            [("m (tour_len)", [m], ["m"]),
             ("n (spelled_len)", [n], ["n"]),
             ("m + n", [m, n], ["m", "n"]),
             ("m + long_spells", [m, long_spells], ["m", "long_spells"]),
             ("m + long_spells + evac_codes", [m, long_spells, evac_codes], ["m", "long_spells", "evac_codes"])],
        ),
        (
            "settled_walk (VM 1T min, walktime)",
            vm_walk_min,
            [("m (tour_len)", [m], ["m"]),
             ("m + long_spells + rle1_runs", [m, long_spells, rle1_runs], ["m", "long_spells", "rle1_runs"]),
             ("m + m*miss256 (machine)", [m, m_miss256], ["m", "m*miss256"])],
        ),
        (
            "settled_walk (i9 1T min, #m3)",
            i9_w1_min,
            [("m (tour_len)", [m], ["m"]),
             ("m + n", [m, n], ["m", "n"]),
             ("m + long_spells", [m, long_spells], ["m", "long_spells"]),
             ("m + long_spells + rle1_runs", [m, long_spells, rle1_runs], ["m", "long_spells", "rle1_runs"]),
             ("m + m*miss256 (machine)", [m, m_miss256], ["m", "m*miss256"])],
        ),
        (
            "settled_walk (i9 1T med, #m3)",
            i9_w1_med,
            [("m (tour_len)", [m], ["m"]),
             ("m + long_spells + rle1_runs", [m, long_spells, rle1_runs], ["m", "long_spells", "rle1_runs"])],
        ),
        (
            "settled_walk (i9 1T jcc32 min)",
            i9_w1_jcc_min,
            [("m (tour_len)", [m], ["m"]),
             ("m + long_spells + rle1_runs", [m, long_spells, rle1_runs], ["m", "long_spells", "rle1_runs"])],
        ),
        (
            "settled_walk (i9 10T min, #m3)",
            i9_w10_min,
            [("m (tour_len)", [m], ["m"]),
             ("m + long_spells + rle1_runs", [m, long_spells, rle1_runs], ["m", "long_spells", "rle1_runs"]),
             ("m + m*miss256 (machine)", [m, m_miss256], ["m", "m*miss256"])],
        ),
        (
            "rle1 (VM 1T direct)",
            col(times, "rle1_med_us"),
            [("out_bytes", [out_bytes], ["out_bytes"]),
             ("rle1_runs", [rle1_runs], ["rle1_runs"]),
             ("n + rle1_runs + rle1_extra", [n, rle1_runs, rle1_extra], ["n", "rle1_runs", "rle1_extra"])],
        ),
        (
            "crc (VM 1T direct)",
            col(times, "crc_med_us"),
            [("out_bytes", [out_bytes], ["out_bytes"]),
             ("n (spelled_len)", [n], ["n"])],
        ),
        (
            "TOTAL Open decode (VM 1T)",
            vadd(
                col(times, "huffman_scan_med_us"),
                col(times, "mtf_rle2_med_us"),
                col(times, "pass1_med_us"),
                col(times, "induction_med_us"),
                col(times, "wiring_med_us"),
                col(times, "chase_or_walk_med_us"),
                col(times, "spelling_med_us"),
                col(times, "rle1_med_us"),
                col(times, "crc_med_us"),
            ),
            [("m + steps", [m, steps], ["m", "steps"]),
             ("m + steps + n", [m, steps, n], ["m", "steps", "n"]),
             ("m + steps + huff_syms + mtf_runs", [m, steps, huff_syms, mtf_runs], ["m", "steps", "huff_syms", "mtf_runs"])],
        ),
    ]

    summary = {"stages": {}}
    for st_name, y, models in stage_specs:
        if mean(y) == 0:
            continue
        print(f"\n--- {st_name} | mean={mean(y):.2f} us, sd={std(y):.2f} us, cv={std(y)/mean(y):.3f}, total={sum(y)/1e3:.2f} ms ---")
        st_rec = {"mean_us": mean(y), "sd_us": std(y), "total_ms": sum(y)/1e3, "models": {}}
        for m_name, cols, cnames in models:
            fit = ols_fit(y, cols, cnames, intercept=True)
            topc = top_resid_corrs(fit["resid"], set(cnames), k=3)
            beta_str = ", ".join(f"{nm}={val:.5g}" for nm, val in zip(fit["names"], fit["beta"]))
            topc_str = ", ".join(f"{nm}:{r:+.3f}" for nm, r in topc)
            print(
                f"  [{m_name:36s}] R2={fit['r2']:.4f} adjR2={fit['adj_r2']:.4f} "
                f"RMSE={fit['rmse_us']:6.2f}us (CV={fit['cv_rmse']*100:4.1f}%) "
                f"int%={fit['intercept_share']*100:+5.1f}% | {beta_str}"
            )
            print(f"      resid top corrs: {topc_str}")
            st_rec["models"][m_name] = {
                "r2": fit["r2"],
                "adj_r2": fit["adj_r2"],
                "rmse_us": fit["rmse_us"],
                "cv_rmse": fit["cv_rmse"],
                "intercept_share": fit["intercept_share"],
                "beta": dict(zip(fit["names"], fit["beta"])),
                "resid_top_corrs": topc,
            }
        summary["stages"][st_name] = st_rec

    print("\n" + "=" * 80)
    print("3. ELIMINATION LINEAGE (A, B, V6, Z) — PER-BLOCK FITS & CROSS-ARM ANALYSIS")
    print("=" * 80)
    a_us = col(lineage, "a_med_us")
    b_us = col(lineage, "b_med_us")
    v6_us = col(lineage, "v6_med_us")
    z_us = col(lineage, "z_med_us")
    z_batches = col(lineage, "z_batches")
    z_spirals = col(lineage, "z_spirals")
    z_splices = col(lineage, "z_splices")
    z_prev_reads = col(lineage, "z_prev_reads")
    z_run_exits = col(lineage, "z_run_exits")

    b_prev_reads = vadd(vscale(2.0, steps), vscale(2.0, self_close), vadd(bot_wins, top_wins), vscale(3.0, equal))
    v6_prev_reads = [2.0 + 2.0 * sc + bw + tw + 3.0 * eq for sc, bw, tw, eq in zip(self_close, bot_wins, top_wins, equal)]

    print(f"  Total steps (A=B=V6):    {int(sum(steps)):,}")
    print(f"  Total Z batches:         {int(sum(z_batches)):,} ({100*sum(z_batches)/sum(steps):.2f}% of steps; pure trace zb={int(sum(zb)):,}, spirals={int(sum(z_spirals))})")
    print(f"  Total Z splices:         {int(sum(z_splices)):,} ({100*sum(z_splices)/sum(steps):.2f}% of A/B/V6 steps)")
    print(f"  Total puts (A=B=V6=Z):   {int(sum(puts)):,} (unchanged)")
    print(f"  Total prev reads:  B={int(sum(b_prev_reads)):,} ({sum(b_prev_reads)/sum(steps):.2f}/step), V6={int(sum(v6_prev_reads)):,} ({sum(v6_prev_reads)/sum(steps):.2f}/step), Z={int(sum(z_prev_reads)):,} ({sum(z_prev_reads)/sum(steps):.2f}/step)")
    print(f"  Total Z run exits:       {int(sum(z_run_exits)):,} ({sum(z_run_exits)/sum(steps):.3f}/step)")

    for arm_name, y in [("A (verbatim)", a_us), ("B (unchecked)", b_us), ("V6 (reg-hoist 16b)", v6_us), ("Z (Zorich)", z_us)]:
        f1 = ols_fit(y, [steps], ["steps"])
        f2 = ols_fit(y, [bot_wins, top_wins, equal], ["bot_wins", "top_wins", "equal"])
        f3 = ols_fit(y, [steps, puts, put_bytes], ["steps", "puts", "put_bytes"])
        ns_per_step = sum(y) * 1000.0 / sum(steps)
        print(f"\n  Arm {arm_name:20s}: total={sum(y)/1e3:6.2f} ms ({ns_per_step:5.2f} ns/step)")
        print(f"    ~ steps:               R2={f1['r2']:.4f} RMSE={f1['rmse_us']:.2f}us (CV={f1['cv_rmse']*100:.1f}%) slope={f1['beta'][1]*1e3:.2f} ns/step, int={f1['beta'][0]:.2f}us")
        print(f"    ~ bw+tw+eq:            R2={f2['r2']:.4f} RMSE={f2['rmse_us']:.2f}us (CV={f2['cv_rmse']*100:.1f}%) bw={f2['beta'][1]*1e3:.2f} tw={f2['beta'][2]*1e3:.2f} eq={f2['beta'][3]*1e3:.2f} ns")
        print(f"    ~ steps+puts+putbytes: R2={f3['r2']:.4f} RMSE={f3['rmse_us']:.2f}us (CV={f3['cv_rmse']*100:.1f}%)")
        if arm_name.startswith("Z"):
            fz1 = ols_fit(y, [z_batches], ["z_batches"])
            fz2 = ols_fit(y, [z_batches, puts], ["z_batches", "puts"])
            fz3 = ols_fit(y, [z_batches, z_prev_reads, puts], ["z_batches", "z_prev_reads", "puts"])
            print(f"    ~ z_batches:           R2={fz1['r2']:.4f} RMSE={fz1['rmse_us']:.2f}us (CV={fz1['cv_rmse']*100:.1f}%) slope={fz1['beta'][1]*1e3:.2f} ns/batch")
            print(f"    ~ z_batches+puts:      R2={fz2['r2']:.4f} RMSE={fz2['rmse_us']:.2f}us (CV={fz2['cv_rmse']*100:.1f}%)")
            print(f"    ~ zb+zprev+puts:       R2={fz3['r2']:.4f} RMSE={fz3['rmse_us']:.2f}us (CV={fz3['cv_rmse']*100:.1f}%)")
            zb_ratio = vdiv(z_us, b_us)
            batch_frac = vdiv(z_batches, steps)
            print(f"    Z/B per-block ratio: median={median(zb_ratio):.4f}, IQR=[{percentile(zb_ratio,25):.4f}, {percentile(zb_ratio,75):.4f}]")
            print(f"    corr(Z/B, z_batches/steps)={corr(zb_ratio, batch_frac):+.3f}, corr(Z/B, z_prev_reads/steps)={corr(zb_ratio, vdiv(z_prev_reads, steps)):+.3f}, corr(Z/B, z_run_exits/steps)={corr(zb_ratio, vdiv(z_run_exits, steps)):+.3f}")

    print("\n" + "=" * 80)
    print("4. CROSS-CHECK: i9 vs VM PER-BLOCK SETTLED WALK")
    print("=" * 80)
    print(f"  corr(i9 1T min, VM 1T min) = {corr(i9_w1_min, vm_walk_min):.4f}")
    print(f"  corr(i9 1T min, m)         = {corr(i9_w1_min, m):.4f} (R2 = {corr(i9_w1_min, m)**2:.4f})")
    print(f"  corr(VM 1T min, m)         = {corr(vm_walk_min, m):.4f} (R2 = {corr(vm_walk_min, m)**2:.4f})")
    print(f"  ratio mean(VM) / mean(i9)  = {mean(vm_walk_min)/mean(i9_w1_min):.3f}x ({mean(vm_walk_min):.1f} vs {mean(i9_w1_min):.1f} us)")
    r_i9 = ols_fit(i9_w1_min, [m], ["m"])["resid"]
    r_vm = ols_fit(vm_walk_min, [m], ["m"])["resid"]
    print(f"  corr(i9_resid_after_m, VM_resid_after_m) = {corr(r_i9, r_vm):+.4f}")
    print("  i9 resid after m top corrs:", top_resid_corrs(r_i9, {"m"}, k=6))
    print("  VM resid after m top corrs:", top_resid_corrs(r_vm, {"m"}, k=6))

    vm_elim_ctx = col(times, "elimination_med_us")
    print(f"\n  corr(VM in-ctx elimination, standalone A) = {corr(vm_elim_ctx, a_us):.4f}")
    print(f"  sum(VM in-ctx elim) = {sum(vm_elim_ctx)/1e3:.2f} ms vs standalone A = {sum(a_us)/1e3:.2f} ms (ratio {sum(vm_elim_ctx)/sum(a_us):.3f}x)")

    (RES / "analysis-summary.json").write_text(json.dumps(summary, indent=2))
    print("\nSaved analysis-summary.json")


if __name__ == "__main__":
    main()
