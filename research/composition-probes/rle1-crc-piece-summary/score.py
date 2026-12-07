#!/usr/bin/env python3
"""Frozen statistic (INVESTIGATION.md): per-round paired log ratio, mean and Student-t 95%
interval (df = rounds - 1), as wall ratios; rules S1-S3 at 4 threads."""
import json, math, statistics, sys
from collections import defaultdict

T975 = {14: 2.1448, 13: 2.1604, 12: 2.1788, 11: 2.2010, 10: 2.2281, 9: 2.2622, 8: 2.3060, 7: 2.3646}

def ratio(walls, a, b):
    d = [math.log(w[a] / w[b]) for w in walls.values() if a in w and b in w]
    m, s = statistics.mean(d), statistics.stdev(d)
    h = T975[len(d) - 1] * s / math.sqrt(len(d))
    return len(d), math.exp(m), math.exp(m - h), math.exp(m + h)

def main():
    rows = [json.loads(l) for p in sys.argv[1:] for l in open(p) if l.strip()]
    by = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        assert r["sha256"] == "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
        by[r["threads"]][r["round"]][r["arm"]] = r["wall_s"]
    verdict = {}
    for t in sorted(by):
        walls = by[t]
        med = {a: statistics.median(w[a] for w in walls.values()) for a in ("real", "bytes", "sumC", "sumR")}
        print(f"threads {t}: rounds {len(walls)}; median wall ms " + ", ".join(f"{a} {1000*v:.1f}" for a, v in med.items()))
        for a, b in (("sumC", "real"), ("sumR", "real"), ("bytes", "real"), ("sumC", "bytes"), ("sumC", "sumR")):
            n, g, lo, hi = ratio(walls, a, b)
            print(f"  {a}/{b}: {g:.4f} [{lo:.4f}, {hi:.4f}] (n={n})")
            if t == 4:
                verdict[(a, b)] = hi < 1
    print(f"S1 sumC/real < 1: {'PASS' if verdict[('sumC','real')] else 'FAIL'}")
    print(f"S2 sumR/real < 1: {'PASS' if verdict[('sumR','real')] else 'FAIL'}")
    print(f"S3 sumC/bytes < 1: {'PASS' if verdict[('sumC','bytes')] else 'FAIL'}")

if __name__ == "__main__":
    main()
