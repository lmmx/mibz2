"""Score direct-route-wall-ledger runs under PROTOCOL.md's frozen rules.

python3 -I analyze.py NAME=RUN.jsonl [NAME=RUN.jsonl ...]
"""

import gzip
import json
import math
import random
import sys
from collections import defaultdict
from statistics import median


def summarise(s):
    m = s["marks"]
    span = m[4] - m[3]
    w = len(s["events"])
    busy = {k: 0 for k in range(6)}
    fsys = fusr = fflt = 0
    ends, n_plan = [], 0
    for ev in s["events"]:
        last = 0
        for k, _i, a, b in ev:
            if k == 6:
                fflt += _i
                fsys += a
                fusr += b
                continue
            busy[k] += b - a
            if k in (0, 1):
                last = max(last, b)
            n_plan += k == 0
        ends.append(last)
    work = busy[0] + busy[1]
    wu = [u[0] for u in s["usage"]]
    wsys = [u[1] for u in s["usage"]]
    api = s["api_ns"]
    return {
        "api_ms": api / 1e6,
        "W": w,
        "u": work / (w * span),
        "stall": busy[2] / (w * span),
        "plan_ms": busy[0] / 1e6,
        "finish_ms": busy[1] / 1e6,
        "take_ms": busy[2] / 1e6,
        "prefix_share": (m[3] - m[0]) / api,
        "cand_ms": (m[1] - m[0]) / 1e6,
        "alloc_ms": (m[3] - m[2]) / 1e6,
        "suffix_ms": (m[5] - m[4]) / 1e6,
        "span_ms": span / 1e6,
        "tail_ms": (max(ends) - min(ends)) / 1e6,
        "user_ms": s["user_us"] / 1e3,
        "sys_ms": s["sys_us"] / 1e3,
        "sys_share": s["sys_us"] / max(1, s["user_us"] + s["sys_us"]),
        "minflt": s["minflt"],
        "worker_user_ms": sum(wu) / 1e3,
        "worker_sys_ms": sum(wsys) / 1e3,
        "free_ms": s["free_ns"] / 1e6,
        "free_sys_ms": s["free_sys_us"] / 1e3,
        "madvise_rc": s["madvise_rc"],
        "plans": n_plan,
        "huff_ms": busy[3] / 1e6,
        "finish_sys_ms": fsys / 1e3,
        "finish_user_ms": fusr / 1e3,
        "finish_flt": fflt,
        "front_ms": (busy[4] + busy[5]) / 1e6,
        "rest_ms": (busy[0] - busy[3] - busy[4] - busy[5]) / 1e6,
    }


def gm_ci(ratios, seed=3612, n=10_000):
    logs = [math.log(r) for r in ratios]
    gm = math.exp(sum(logs) / len(logs))
    rng = random.Random(seed)
    boots = []
    for _ in range(n):
        smp = [rng.choice(logs) for _ in logs]
        boots.append(math.exp(sum(smp) / len(smp)))
    boots.sort()
    return gm, boots[int(0.025 * n)], boots[int(0.975 * n) - 1]


def main():
    verdict_huge = {}
    for arg in sys.argv[1:]:
        name, path = arg.split("=", 1)
        opener = gzip.open if path.endswith('.gz') else open
        rows = [json.loads(line) for line in opener(path, 'rt')]
        assert all(r["ok"] for r in rows), "output mismatch present"
        cells = defaultdict(list)
        byround = defaultdict(dict)
        for r in rows:
            s = summarise(r)
            cells[(r["workers"], r["arm"])].append(s)
            byround[(r["workers"], r["round"])][r["arm"]] = s
        print(f"=== {name}: {len(rows)} samples, all outputs exact")
        keys = ["api_ms", "u", "stall", "plan_ms", "finish_ms", "take_ms", "cand_ms",
                "alloc_ms", "suffix_ms", "tail_ms", "user_ms", "sys_ms", "sys_share",
                "minflt", "worker_sys_ms", "free_ms", "free_sys_ms", "plans", "huff_ms", "front_ms", "rest_ms", "finish_sys_ms", "finish_user_ms", "finish_flt"]
        for (w, arm), ss in sorted(cells.items()):
            med = {k: median(x[k] for x in ss) for k in keys}
            print(f"  W={w} {arm:5s} " + " ".join(
                f"{k}={med[k]:.4g}" for k in keys) + f" madvise_rc={ss[0]['madvise_rc']}")
        for w in sorted({w for w, _ in cells}):
            pl = cells[(w, "plain")]
            mu, ms = median(x["u"] for x in pl), median(x["stall"] for x in pl)
            if w > 1:
                b = ("WORK-BOUND" if mu >= 0.90 and ms <= 0.07 else
                     "ORDER-BOUND" if ms >= 0.15 else "MIXED")
                shr = median(x["sys_share"] for x in pl)
                print(f"  rule1 W={w}: {b} (u={mu:.3f}, stall={ms:.3f})")
                print(f"  rule2 W={w}: {'MATERIAL' if shr >= 0.10 else 'NOT-MATERIAL'} "
                      f"(sys share {shr:.3f})")
            if not any(a == "huge" for ww, a in cells if ww == w):
                continue
            rr = [v["huge"]["api_ms"] / v["plain"]["api_ms"]
                  for (ww, _r), v in byround.items() if ww == w and len(v) == 2]
            cr = [(v["huge"]["user_ms"] + v["huge"]["sys_ms"]) /
                  (v["plain"]["user_ms"] + v["plain"]["sys_ms"])
                  for (ww, _r), v in byround.items() if ww == w and len(v) == 2]
            fr = [(v["huge"]["api_ms"] + v["huge"]["free_ms"]) /
                  (v["plain"]["api_ms"] + v["plain"]["free_ms"])
                  for (ww, _r), v in byround.items() if ww == w and len(v) == 2]
            g = gm_ci(rr)
            print(f"  rule3 W={w}: huge/plain api {g[0]:.4f} [{g[1]:.4f}, {g[2]:.4f}] "
                  f"cpu {gm_ci(cr)[0]:.4f} [{gm_ci(cr)[1]:.4f}, {gm_ci(cr)[2]:.4f}] "
                  f"api+free {gm_ci(fr)[0]:.4f} [{gm_ci(fr)[1]:.4f}, {gm_ci(fr)[2]:.4f}] "
                  f"n={len(rr)}")
            verdict_huge[(name, w)] = g
    for w in sorted({w for _, w in verdict_huge}):
        gs = [g for (n, ww), g in verdict_huge.items() if ww == w]
        if all(g[2] < 0.97 for g in gs):
            v = "ADVANCE-HUGE"
        elif any(g[1] > 1.0 for g in gs):
            v = "HARM"
        else:
            v = "NO-GAIN"
        print(f"VERDICT rule3 W={w}: {v}")


if __name__ == "__main__":
    main()
