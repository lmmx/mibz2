#!/usr/bin/env python3
"""Bytes waiting against blocks waiting in the admission-window receipt (frozen rule in README).

Usage: analyse.py WINDOW_RUN TIMELINE_RUN
  WINDOW_RUN    extracted pool-admission-window/run-20261208T100913Z (raw_runs.jsonl, score.json)
  TIMELINE_RUN  extracted oracle-crossing-timeline/run-20261207T090829Z (per-block reference)

Reads only; prints JSON. Block sizes come from ../pool-output-writeback-bounds/blocks_x4.tsv and
are asserted equal to each traced child's own record.
"""

import json
import math
import os
import random
import statistics
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "pooltrace-wait-attribution"))
import attribute  # noqa: E402  (frozen feature code, unchanged)

TRACED = {"PW9Ca0nLt": 9, "PW18Ca0nLt": 18, "PCa0nLt": 36, "PW72Ca0nLt": 72}
UNTRACED = {"PW9Ca0nL": 9, "PW18Ca0nL": 18, "PCa0nL": 36, "PW72Ca0nL": 72}
SEED = 20261208
BOOT = 2000
MIN_REF_NS = 50_000


def census():
    """Decoded bytes per block, stream order."""
    path = os.path.join(HERE, "..", "pool-output-writeback-bounds", "blocks_x4.tsv")
    with open(path) as f:
        next(f)
        return [int(line.split("\t")[1]) for line in f]


def imc(r, ev):
    """One memory-controller event's bytes over the timed decode, idle-corrected as physical.py does."""
    x = r["imc"][f"uncore_imc/data_{ev}/"]["bytes"]
    idle = r["imc_idle"]["event_rate_bps"][f"uncore_imc/data_{ev}/"]
    return x - idle * r["child"]["wall"]


def step_mean(intervals, lo, hi, weights):
    """Time-average over [lo, hi] of summed weight of the intervals covering each instant."""
    s = 0.0
    for (a, b), w in zip(intervals, weights):
        o = min(b, hi) - max(a, lo)
        if o > 0:
            s += o * w
    return s / (hi - lo)


def decode_level(r, sizes):
    """Per-decode N (blocks waiting), B (MB waiting), A (active decoders) and responses."""
    ch = r["child"]
    assert list(ch["block_sizes"]) == sizes, "census and child block sizes differ"
    blocks = attribute.worker_blocks(ch["timeline"])
    assert len(blocks) == len(sizes)
    lo = min(b["job"] for b in blocks)
    hi = max(b["taken"] for b in blocks)
    held = [(b["ready"], b["taken"]) for b in blocks]
    dec = [(b["start"], b["end"]) for b in blocks]
    full = [1.0 if sizes[b["block"]] >= 65536 else 0.0 for b in blocks]
    return {
        "round": r["round"],
        "window": TRACED[ch["arm"]],
        "N": step_mean(held, lo, hi, [1.0] * len(held)),
        "Nfull": step_mean(held, lo, hi, full),
        "B": step_mean(held, lo, hi, [sizes[b["block"]] / 1e6 for b in blocks]),
        "A": step_mean(dec, lo, hi, [1.0] * len(dec)),
        "wall": ch["wall"] * 1e3,
        "dram": (imc(r, "reads") + imc(r, "writes")) / 1e9,
        "writes": imc(r, "writes") / 1e9,
    }


def ols(X, y):
    """Least-squares coefficients."""
    return np.linalg.lstsq(np.asarray(X, float), np.asarray(y, float), rcond=None)[0]


def t1(dec, xkey, ykey):
    """Leave-one-window-out RMSE of y = c + a*A + x*X, and the full-data fit."""
    errs = []
    for w in TRACED.values():
        fit = [d for d in dec if d["window"] != w]
        test = [d for d in dec if d["window"] == w]
        beta = ols([[1, d["A"], d[xkey]] for d in fit], [d[ykey] for d in fit])
        for d in test:
            errs.append(d[ykey] - (beta[0] + beta[1] * d["A"] + beta[2] * d[xkey]))
    beta = ols([[1, d["A"], d[xkey]] for d in dec], [d[ykey] for d in dec])
    return math.sqrt(statistics.fmean(e * e for e in errs)), [float(b) for b in beta]


def implied_ms(dec, xkey, rng):
    """Wall implied by taking window 36's X down to window 9's, at window 36's A; round bootstrap."""

    def one(sample):
        beta = ols([[1, d["A"], d[xkey]] for d in sample], [d["wall"] for d in sample])
        x36 = statistics.median(d[xkey] for d in sample if d["window"] == 36)
        x9 = statistics.median(d[xkey] for d in sample if d["window"] == 9)
        return float(beta[2] * (x36 - x9))

    point = one(dec)
    rounds = sorted({d["round"] for d in dec})
    by = {k: [d for d in dec if d["round"] == k] for k in rounds}
    boot = []
    for _ in range(BOOT):
        pick = [rng.choice(rounds) for _ in rounds]
        boot.append(one([d for k in pick for d in by[k]]))
    boot.sort()
    return point, boot[int(0.025 * BOOT)], boot[int(0.975 * BOOT) - 1]


def block_level(rows_raw, ref, sizes):
    """attribute.py features plus FB, the held set weighted by census MB."""
    out = []
    for rnd, window, timeline in rows_raw:
        blocks = attribute.worker_blocks(timeline)
        size_of = {b["block"]: sizes[b["block"]] / 1e6 for b in blocks}
        feats = attribute.features(blocks, ref)
        held = {b["block"]: (b["ready"], b["taken"]) for b in blocks}
        span = {b["block"]: (b["start"], b["end"]) for b in blocks}
        # FB: same overlap rule as F, weighted by bytes; recompute over all other blocks
        ivals = sorted(held.items(), key=lambda kv: kv[1][0])
        for f in feats:
            if f["ref"] < MIN_REF_NS:
                continue
            lo, hi = span[f["block"]]
            s = 0.0
            for blk, (a, b) in ivals:
                if a >= hi:
                    break
                if blk == f["block"]:
                    continue
                o = min(b, hi) - max(a, lo)
                if o > 0:
                    s += o * size_of[blk]
            f["FB"] = s / (hi - lo)
            f["round"], f["window"] = rnd, window
            out.append(f)
    return out


def t2_design(rows, keys):
    """Window effects (36 is the base) plus A, H and the named held features."""
    X = []
    for r in rows:
        X.append(
            [1.0]
            + [1.0 if r["window"] == w else 0.0 for w in (9, 18, 72)]
            + [r["A"], r["H"]]
            + [r[k] for k in keys]
        )
    y = [math.log(r["cpu"] / r["ref"]) for r in rows]
    w = [r["ref"] for r in rows]
    return np.asarray(X), np.asarray(y), np.asarray(w, float)


def wfit(X, y, w):
    """Weighted least squares."""
    sw = np.sqrt(w)
    return np.linalg.lstsq(X * sw[:, None], y * sw, rcond=None)[0]


def t2(rows, rng):
    """Out-of-sample weighted RMSE (fit even rounds, test odd) for F and FB; joint bootstrap."""
    fit = [r for r in rows if r["round"] % 2 == 0]
    test = [r for r in rows if r["round"] % 2 == 1]
    res = {}
    for k in ("F", "FB"):
        beta = wfit(*t2_design(fit, [k]))
        Xt, yt, wt = t2_design(test, [k])
        e = yt - Xt @ beta
        res[f"oos_wrmse_{k}"] = float(math.sqrt((wt * e * e).sum() / wt.sum()))
        res[f"coef_{k}_alone"] = float(wfit(*t2_design(rows, [k]))[-1])
    X, y, w = t2_design(rows, ["F", "FB"])
    beta = wfit(X, y, w)
    res["joint_F"], res["joint_FB"] = float(beta[-2]), float(beta[-1])
    groups = {}
    for i, r in enumerate(rows):
        groups.setdefault((r["window"], r["round"]), []).append(i)
    keys = list(groups)
    bf, bb = [], []
    for _ in range(BOOT):
        idx = [i for _k in keys for i in groups[rng.choice(keys)]]
        b = wfit(X[idx], y[idx], w[idx])
        bf.append(float(b[-2]))
        bb.append(float(b[-1]))
    for name, v in (("joint_F_ci", bf), ("joint_FB_ci", bb)):
        v.sort()
        res[name] = [v[int(0.025 * BOOT)], v[int(0.975 * BOOT) - 1]]
    res["blocks"] = len(rows)
    res["corr_F_FB"] = attribute.corr([r["F"] for r in rows], [r["FB"] for r in rows])
    return res


def main():
    """Print the readback as JSON."""
    run, tl = sys.argv[1:3]
    sizes = census()
    assert len(sizes) == 1724 and sum(sizes) == 838_800_784
    rows = [json.loads(line) for line in open(f"{run}/raw_runs.jsonl")]
    traced = [r for r in rows if r["child"]["arm"] in TRACED]
    assert len(traced) == 48
    dec = [decode_level(r, sizes) for r in traced]
    out = {"decodes": len(dec)}

    med = {}
    for w in TRACED.values():
        ds = [d for d in dec if d["window"] == w]
        med[w] = {
            k: statistics.median(d[k] for d in ds)
            for k in ("N", "Nfull", "B", "A", "wall", "dram", "writes")
        }
    out["window_medians_traced"] = med
    expl = json.load(open(f"{run}/score.json"))["summary"]["explanation"]
    out["receipt_check"] = {
        TRACED[a]: {
            "N": expl[a]["mean_held_blocks"],
            "B": expl[a]["mean_waiting_bytes"] / 1e6,
            "A": expl[a]["mean_active_decoders"],
        }
        for a in TRACED
    }

    t1r = {}
    for y in ("wall", "dram", "writes"):
        for x in ("N", "B", "Nfull"):
            rm, beta = t1(dec, x, y)
            t1r[f"{y}~A+{x}"] = {"lowo_rmse": rm, "beta_c_A_X": beta}
    out["T1"] = t1r
    out["T1_within_window_corr"] = {}
    for y in ("wall", "dram"):
        for x in ("N", "B"):
            rs = []
            for w in TRACED.values():
                ds = [d for d in dec if d["window"] == w]
                rs.append(attribute.corr([d[x] for d in ds], [d[y] for d in ds]))
            out["T1_within_window_corr"][f"{y}:{x}"] = rs

    rng = random.Random(SEED)
    out["implied_ms"] = {x: implied_ms(dec, x, rng) for x in ("N", "B")}

    ref = attribute.reference(tl)
    raw = [(r["round"], TRACED[r["child"]["arm"]], r["child"]["timeline"]) for r in traced]
    out["T2"] = t2(block_level(raw, ref, sizes), random.Random(SEED))

    def better(a, b, margin):
        return a <= (1 - margin) * b

    T1 = out["T1"]
    b_t1 = all(
        better(T1[f"{y}~A+B"]["lowo_rmse"], T1[f"{y}~A+N"]["lowo_rmse"], 0.10)
        for y in ("wall", "dram")
    )
    n_t1 = all(
        better(T1[f"{y}~A+N"]["lowo_rmse"], T1[f"{y}~A+B"]["lowo_rmse"], 0.10)
        for y in ("wall", "dram")
    )
    T2 = out["T2"]
    b_t2 = (
        T2["oos_wrmse_FB"] < T2["oos_wrmse_F"]
        and T2["joint_FB_ci"][0] > 0
        and T2["joint_F_ci"][0] <= 0
    )
    n_t2 = (
        T2["oos_wrmse_F"] < T2["oos_wrmse_FB"]
        and T2["joint_F_ci"][0] > 0
        and T2["joint_FB_ci"][0] <= 0
    )
    out["tests"] = {"T1_bytes": b_t1, "T1_count": n_t1, "T2_bytes": b_t2, "T2_count": n_t2}
    out["verdict"] = (
        "BYTES-PREDICT" if b_t1 and b_t2 else "COUNT-PREDICTS" if n_t1 and n_t2 else "NOT-SEPARATED"
    )
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
