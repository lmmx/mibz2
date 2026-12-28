#!/usr/bin/env python3
"""The frozen rule of bench-call-scratch-i9 (README.md): `python3 score.py RUNS.jsonl [...]`.
cand-whole over stock-whole on `api_s` (the decode_parallel call alone), geometric mean of the paired
rounds' ratios with a 95% Student t interval on their logarithms."""

import json
import math
import sys
from collections import defaultdict

SMALL = ("small-0", "small-3", "small-6", "small-9")
HOLD = ("wikidata", "wikidata-x4")
GUARDS = {"text": 1.015, "random": 1.05, "records": 1.05}
T95 = {3: 3.182, 5: 2.571, 7: 2.365, 11: 2.201, 15: 2.131, 23: 2.069}


def interval(logs):
    n = len(logs)
    m = sum(logs) / n
    sd = math.sqrt(sum((v - m) ** 2 for v in logs) / (n - 1))
    half = T95[max(k for k in T95 if k <= n - 1)] * sd / math.sqrt(n)
    return tuple(math.exp(v) for v in (m - half, m, m + half))


def main(paths):
    runs = defaultdict(dict)
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            arm = r["arm"].split("@", 1)[0]
            if r.get("err") or r.get("termination", "success") != "success":
                sys.exit(f"INVALID: {arm} {r.get('corpus')}: {r.get('err')}")
            runs[r["corpus"].split(".")[0], arm][r["round"]] = r
    logs, rss = {}, {}
    for c in (*SMALL, *HOLD, *GUARDS):
        a, b = runs[c, "cand-whole"], runs[c, "stock-whole"]
        both = sorted(set(a) & set(b))
        if len(both) < 20:
            sys.exit(f"INVALID: {c}: {len(both)} pairs")
        if any(a[r]["hash"] != b[r]["hash"] for r in both):
            sys.exit(f"INVALID: hashes disagree on {c}")
        logs[c] = [math.log(a[r]["api_s"] / b[r]["api_s"]) for r in both]
        med = lambda d: sorted(d[r]["rss_kb"] for r in both)[len(both) // 2]
        rss[c] = med(a) / med(b)
    ok = True
    for c, v in logs.items():
        lo, est, hi = interval(v)
        good = c in SMALL or lo <= 1 or (c in GUARDS and est <= GUARDS[c])
        ok &= good
        print(f"{c}: {est:.4f} [{lo:.4f}, {hi:.4f}] rss {rss[c]:.3f} {'ok' if good else 'FAILS'}")
    # one value a round, the mean over the small files, so a slow round is not counted four times
    n = min(len(logs[c]) for c in SMALL)
    lo, est, hi = interval([sum(logs[c][i] for c in SMALL) / len(SMALL) for i in range(n)])
    print(f"small files pooled: {est:.4f} [{lo:.4f}, {hi:.4f}]")
    print("ACCEPT" if ok and hi < 1 else "NO GAIN" if ok else "GUARD")


if __name__ == "__main__":
    main(sys.argv[1:])
