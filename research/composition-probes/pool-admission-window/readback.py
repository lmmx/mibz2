#!/usr/bin/env python3
"""Readback of the admission-window receipt against three predictions frozen before it.

Usage: readback.py WINDOW_RUN TIMELINE_RUN
  WINDOW_RUN    extracted pool-admission-window/run-20261208T100913Z (raw_runs.jsonl)
  TIMELINE_RUN  extracted oracle-crossing-timeline/run-20261207T090829Z (per-block reference)

Reads only. The frozen verdict is physical.py's score.json; this script checks the
predictions registered beforehand by other records:
  - pool-walk-share README (walk and DRAM writes move together; walk excess halves where writes
    fall to 0.5 GB or less);
  - pool-worker-live-set README (DRAM rises with mean held blocks, steepest 5..18; refuted if
    moving held by >= 5 inside that range changes DRAM by < 0.3 GB);
  - pooltrace-wait-attribution README (its frozen F-model, coefficients unchanged, predicts each
    window arm's summed post-Huffman decode core-ms relative to window 36).
"""

import json
import math
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WAIT = os.path.join(HERE, "..", "pooltrace-wait-attribution")
sys.path.insert(0, WAIT)
import attribute  # noqa: E402  (frozen feature code, unchanged)

UNTRACED = {"PW9Ca0nL": 9, "PW18Ca0nL": 18, "PCa0nL": 36, "PW72Ca0nL": 72}
TRACED = {"PW9Ca0nLt": 9, "PW18Ca0nLt": 18, "PCa0nLt": 36, "PW72Ca0nLt": 72}
WALK_FLOOR_MS = 329.9  # pool-walk-share's stream reference


def rank(xs):
    """Ranks (0-based) of xs."""
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    r = [0] * len(xs)
    for k, i in enumerate(order):
        r[i] = k
    return r


def spearman(a, b):
    """Spearman rank correlation (no ties expected)."""
    return attribute.corr(rank(a), rank(b))


def imc(r, ev):
    """One memory-controller event's bytes over the timed decode, idle-corrected as physical.py does."""
    x = r["imc"][f"uncore_imc/data_{ev}/"]["bytes"]
    idle = r["imc_idle"]["event_rate_bps"][f"uncore_imc/data_{ev}/"]
    return x - idle * r["child"]["wall"]


def main():
    """Print the readback as JSON."""
    run, tl = sys.argv[1:3]
    rows = [json.loads(line) for line in open(f"{run}/raw_runs.jsonl")]
    out = {}

    # untraced: walk, reads, writes (idle-corrected as physical.py does per event)
    per = {}
    for r in rows:
        a = r["arm"]
        if a in UNTRACED:
            per.setdefault(a, []).append((imc(r, "reads"), imc(r, "writes")))
    score = json.load(open(f"{run}/score.json"))["summary"]
    walk = {a: score["arms"][a]["median_replay_walk_ns"] / 1e6 for a in UNTRACED}
    writes = {a: statistics.median(x[1] for x in per[a]) / 1e9 for a in UNTRACED}
    reads = {a: statistics.median(x[0] for x in per[a]) / 1e9 for a in UNTRACED}
    total = {a: score["arms"][a]["median_decode_bytes"] / 1e9 for a in UNTRACED}
    arms = list(UNTRACED)
    rho = spearman([walk[a] for a in arms], [writes[a] for a in arms])
    ctrl_excess = walk["PCa0nL"] - WALK_FLOOR_MS
    halved = {a: (walk[a] - WALK_FLOOR_MS) <= ctrl_excess / 2 for a in arms if writes[a] <= 0.5}
    out["walk_share"] = {
        "walk_ms": walk,
        "writes_gb": writes,
        "reads_gb": reads,
        "total_gb": total,
        "spearman_walk_writes": rho,
        "a_holds": rho >= 0.8,
        "b_windows_writes_le_0.5": halved,
        "b_holds": all(halved.values()) if halved else None,
    }

    # traced: held blocks against untraced DRAM
    expl = json.load(open(f"{run}/score.json"))["summary"]["explanation"]
    held = {untraced_of(t): expl[t]["mean_held_blocks"] for t in TRACED}
    act = {untraced_of(t): expl[t]["mean_active_decoders"] for t in TRACED}
    pairs = []
    for i, a in enumerate(arms):
        for b in arms[i + 1 :]:
            dh = held[b] - held[a]
            lo, hi = sorted((held[a], held[b]))
            inside = lo >= 5 - 1e-9 and hi <= 18 + 1e-9
            pairs.append(
                {
                    "from": a,
                    "to": b,
                    "d_held": dh,
                    "d_dram_gb": total[b] - total[a],
                    "inside_5_18": inside,
                    "d_active": act[b] - act[a],
                }
            )
    refuting = [
        p for p in pairs if p["inside_5_18"] and abs(p["d_held"]) >= 5 and abs(p["d_dram_gb"]) < 0.3
    ]
    testable = [p for p in pairs if p["inside_5_18"] and abs(p["d_held"]) >= 5]
    srt = sorted(arms, key=lambda a: held[a])
    mono = all(total[srt[i + 1]] > total[srt[i]] for i in range(len(srt) - 1))
    slopes = [
        (
            srt[i],
            srt[i + 1],
            (total[srt[i + 1]] - total[srt[i]]) / (held[srt[i + 1]] - held[srt[i]]),
        )
        for i in range(len(srt) - 1)
    ]
    out["live_set"] = {
        "held": held,
        "active": act,
        "monotone": mono,
        "slopes_gb_per_block": slopes,
        "testable_pairs": testable,
        "refuting_pairs": refuting,
        "verdict": ("NOT-TESTABLE" if not testable else "REFUTED" if refuting else "SURVIVES"),
    }

    # wait-attribution frozen model applied to the window arms
    fit = json.load(open(os.path.join(WAIT, "frozen-fit.json")))
    c, bF, bA, bH = fit["F"]["beta[c,F,A,H]"]
    ref = attribute.reference(tl)
    obs, pred, Fm, Am = {}, {}, {}, {}
    for r in rows:
        a = r["arm"]
        if a not in TRACED:
            continue
        blocks = attribute.worker_blocks(r["child"]["timeline"])
        feats = [x for x in attribute.features(blocks, ref) if x["ref"] >= attribute.MIN_REF_NS]
        o = sum(x["cpu"] for x in feats) / 1e6
        p = (
            sum(x["ref"] * math.exp(c + bF * x["F"] + bA * x["A"] + bH * x["H"]) for x in feats)
            / 1e6
        )
        w = sum(x["ref"] for x in feats)
        obs.setdefault(a, []).append(o)
        pred.setdefault(a, []).append(p)
        Fm.setdefault(a, []).append(sum(x["F"] * x["ref"] for x in feats) / w)
        Am.setdefault(a, []).append(sum(x["A"] * x["ref"] for x in feats) / w)
    med = {
        k: {a: statistics.median(v[a]) for a in v}
        for k, v in (("obs", obs), ("pred", pred), ("F", Fm), ("A", Am))
    }
    base = "PCa0nLt"
    rel = {}
    agree = True
    for a in TRACED:
        if a == base:
            continue
        po = med["pred"][a] / med["pred"][base] - 1
        oo = med["obs"][a] / med["obs"][base] - 1
        ok = True
        if abs(po) >= 0.03:
            ok = (po * oo > 0) and (0.5 <= oo / po <= 2.0)
        agree &= ok
        rel[a] = {
            "pred_rel": po,
            "obs_rel": oo,
            "agrees": ok,
            "dF": med["F"][a] - med["F"][base],
            "dA": med["A"][a] - med["A"][base],
        }
    fals = []
    tarms = list(TRACED)
    for i, a in enumerate(tarms):
        for b in tarms[i + 1 :]:
            dF = med["F"][b] - med["F"][a]
            dA = med["A"][b] - med["A"][a]
            if abs(dF) >= 4 and abs(dA) <= 0.5:
                pd = med["pred"][b] - med["pred"][a]
                od = med["obs"][b] - med["obs"][a]
                if od * pd < 0 or abs(od) < abs(pd) / 4:
                    fals.append((a, b, dF, dA, pd, od))
    eligible = [
        (a, b)
        for i, a in enumerate(tarms)
        for b in tarms[i + 1 :]
        if abs(med["F"][b] - med["F"][a]) >= 4 and abs(med["A"][b] - med["A"][a]) <= 0.5
    ]
    out["wait_attribution"] = {
        "median_core_ms": med,
        "relative_to_w36": rel,
        "falsification_eligible_pairs": eligible,
        "falsifying_pairs": fals,
        "verdict": "FALSIFIED" if fals else ("SURVIVES" if agree else "NOT-SURVIVED"),
    }
    # POST-HOC (not frozen): the one pair of windows whose concurrency is close, 18 against 72.
    sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "bench"))
    from mtf_fold import paired_ratio_ci, t_crit_95  # repo's paired-interval helpers

    by = {}
    for r in rows:
        by.setdefault(r["arm"], {})[r["round"]] = r
    rnds = sorted(by["PCa0nL"])

    def wall(a):
        return [by[a][k]["child"]["wall"] for k in rnds]

    def dram(a):
        return [imc(by[a][k], "reads") + imc(by[a][k], "writes") for k in rnds]

    def diff_ci(x, y):
        d = [p - q for p, q in zip(x, y)]
        m = statistics.fmean(d)
        h = t_crit_95(len(d) - 1) * statistics.stdev(d) / math.sqrt(len(d))
        return [m, m - h, m + h]

    out["posthoc_w72_vs_w18"] = {
        "standing": "post-hoc pairing chosen after reading the receipt; not the frozen rule",
        "wall_ratio": paired_ratio_ci(wall("PW72Ca0nL"), wall("PW18Ca0nL")),
        "dram_diff_gb": [v / 1e9 for v in diff_ci(dram("PW72Ca0nL"), dram("PW18Ca0nL"))],
        "time_weighted_active": [act["PW18Ca0nL"], act["PW72Ca0nL"]],
        "active_rel": act["PW72Ca0nL"] / act["PW18Ca0nL"] - 1,
        "held_blocks": [held["PW18Ca0nL"], held["PW72Ca0nL"]],
        "waiting_mb": [
            expl["PW18Ca0nLt"]["mean_waiting_bytes"] / 1e6,
            expl["PW72Ca0nLt"]["mean_waiting_bytes"] / 1e6,
        ],
        "decode_core_ms": [
            expl["PW18Ca0nLt"]["decode_sum_ns"] / 1e6,
            expl["PW72Ca0nLt"]["decode_sum_ns"] / 1e6,
        ],
        "walk_ms": [walk["PW18Ca0nL"], walk["PW72Ca0nL"]],
        "reader_busy_ms": [
            expl["PW18Ca0nLt"]["reader_busy_ns"] / 1e6,
            expl["PW72Ca0nLt"]["reader_busy_ns"] / 1e6,
        ],
    }
    json.dump(out, sys.stdout, indent=1, default=str)
    print()


def untraced_of(t):
    """The untraced twin of a traced arm."""
    return t[:-1]


if __name__ == "__main__":
    main()
